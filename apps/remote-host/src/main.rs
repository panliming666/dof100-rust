//! Independent single-world story server. Only the TLS listener is public.
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    campaign86,
    game::{
        NativeGameConfig,
        gateway::{GatewayHost, RelayMember, VerifiedPlayer},
    },
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, watch},
    time::{Instant, timeout},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
};
mod channel;
mod relay;
type Stream = tokio_rustls::server::TlsStream<TcpStream>;
const CHANNEL: u16 = 7001;
const GAME: u16 = 10019;
const RELAY: u16 = 20181;
const SETUP: Duration = Duration::from_secs(12);
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn setting(name: &str) -> io::Result<String> {
    env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| io::Error::other(format!("missing {name}")))
}
#[derive(Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Request {
    version: u32,
    action: String,
    account: String,
    password: String,
    ticket: String,
    pvf_sha256: String,
    port: u16,
}
struct Lease {
    player: VerifiedPlayer,
    ip: IpAddr,
    until: Instant,
    close: watch::Sender<()>,
    streams: Arc<Semaphore>,
    games: Arc<Semaphore>,
}
struct World {
    game: GatewayHost,
    accounts: AuthService<NativeMysqlStore>,
    leases: Mutex<HashMap<String, Arc<Lease>>>,
    attempts: Mutex<HashMap<IpAddr, (Instant, u8)>>,
    workers: Arc<Semaphore>,
    pvf: String,
    register: bool,
    relay: relay::Peers,
}
impl World {
    fn allow_attempt(&self, ip: IpAddr) -> bool {
        let Ok(mut map) = self.attempts.lock() else {
            return false;
        };
        map.retain(|_, (start, _)| start.elapsed() < Duration::from_secs(60));
        if map.len() >= 4096 && !map.contains_key(&ip) {
            return false;
        }
        let count = &mut map.entry(ip).or_insert((Instant::now(), 0)).1;
        *count = count.saturating_add(1);
        *count <= 16
    }
    fn purge(&self) {
        if let Ok(mut map) = self.leases.lock() {
            map.retain(|_, lease| {
                if Instant::now() >= lease.until {
                    lease.close.send_replace(());
                    false
                } else {
                    true
                }
            });
        }
    }
}
async fn reply(s: &mut Stream, data: Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(&data)?;
    s.write_u32_le(bytes.len() as u32).await?;
    s.write_all(&bytes).await?;
    s.flush().await
}
fn result(ok: bool, message: &str) -> Value {
    json!({"ok":ok,"message":message,"version":1})
}
fn valid_account(a: &str) -> bool {
    (1..=30).contains(&a.len())
        && a.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
// The launcher reserves 20 distinct local routes. Only live endpoints
// may open streams. Reserved slots have no listener on the server.
fn routes() -> Vec<u16> {
    [CHANNEL, GAME]
        .into_iter()
        .chain(20000..=20016)
        .chain([RELAY])
        .collect()
}
async fn authenticate(w: Arc<World>, ip: IpAddr, r: Request) -> io::Result<Value> {
    if !w.allow_attempt(ip) {
        return Ok(result(false, "尝试过于频繁，请稍后重试"));
    }
    if !w.pvf.eq_ignore_ascii_case(&r.pvf_sha256) {
        return Ok(result(false, "客户端资源版本不匹配"));
    }
    if !valid_account(&r.account) || !(1..=64).contains(&r.password.encode_utf16().count()) {
        return Ok(result(false, "账号或密码格式错误"));
    }
    let register = r.action == "register";
    if register && (!w.register || r.password.encode_utf16().count() < 8) {
        return Ok(result(false, "注册未开启或密码少于 8 位"));
    }
    let Ok(permit) = w.workers.clone().try_acquire_owned() else {
        return Ok(result(false, "服务繁忙"));
    };
    tokio::task::spawn_blocking(move||{
 let _permit=permit;
 let body=serde_json::to_vec(&json!({"account":r.account,"password":r.password}))?;
 let now=OffsetDateTime::now_utc();
 if register{
 return Ok(if w.accounts.register(&body,now.unix_timestamp()).map_err(|_|invalid())?.status==200{
 json!({"version":1,"ok":true,"account":r.account,"message":"注册成功"})
 }else{result(false,"注册失败")})
 }
 let Some(player)=w.game.verify(&body).map_err(|_|invalid())? else{return Ok(result(false,"账号或密码错误"))};
 let mut bytes=[0;32];getrandom::fill(&mut bytes).map_err(|_|invalid())?;
 let mut ticket=String::with_capacity(64);
 use std::fmt::Write;
 for b in bytes{write!(&mut ticket,"{b:02X}").unwrap();}
 let ttl=Duration::from_secs(8*3600);
 let expires=(now+ttl).format(&Rfc3339).map_err(|_|invalid())?;
 w.purge();
 let mut map=w.leases.lock().map_err(|_|invalid())?;
 if map.len()>=128{return Ok(result(false,"频道已满"))}
 map.insert(ticket.clone(),Arc::new(Lease{player,ip,until:Instant::now()+ttl,close:watch::channel(()).0,streams:Arc::new(Semaphore::new(24)),games:Arc::new(Semaphore::new(2))}));
 Ok(json!({"version":1,"ok":true,"account":r.account,"message":"登录成功","ticket":ticket,"expires":expires,"ports":routes()}))
 }).await?
}
struct Open {
    lease: Arc<Lease>,
    closed: watch::Receiver<()>,
    port: u16,
    game: Option<TcpStream>,
    _stream: tokio::sync::OwnedSemaphorePermit,
    _game: Option<tokio::sync::OwnedSemaphorePermit>,
}
async fn setup(s: &mut Stream, ip: IpAddr, w: &Arc<World>) -> io::Result<Option<Open>> {
    let n = s.read_u32_le().await?;
    if !(2..=8192).contains(&n) {
        return Err(invalid());
    }
    let mut body = vec![0; n as usize];
    s.read_exact(&mut body).await?;
    let r: Request = serde_json::from_slice(&body)?;
    if r.version != 1 {
        reply(s, result(false, "连接版本不匹配")).await?;
        return Ok(None);
    }
    if matches!(r.action.as_str(), "login" | "register") {
        let v = authenticate(w.clone(), ip, r).await?;
        reply(s, v).await?;
        return Ok(None);
    }
    let logout = r.action == "logout";
    let grant = {
        let mut map = w.leases.lock().map_err(|_| invalid())?;
        let v = map
            .get(&r.ticket)
            .filter(|v| v.ip == ip && Instant::now() < v.until)
            .map(|v| (v.clone(), v.close.subscribe()));
        if logout
            && v.is_some()
            && let Some(v) = map.remove(&r.ticket)
        {
            v.close.send_replace(());
        }
        v
    };
    let Some((lease, closed)) = grant else {
        reply(s, result(false, "请重新登录")).await?;
        return Ok(None);
    };
    if logout {
        reply(s, result(true, "")).await?;
        return Ok(None);
    }
    if r.action != "open" || !matches!(r.port, CHANNEL | GAME | RELAY) {
        reply(s, result(false, "频道未开放")).await?;
        return Ok(None);
    }
    let permit = lease
        .streams
        .clone()
        .try_acquire_owned()
        .map_err(|_| invalid())?;
    let (game, slot) = if r.port == GAME {
        let slot = lease
            .games
            .clone()
            .try_acquire_owned()
            .map_err(|_| invalid())?;
        let l = lease.clone();
        let Ok(socket) = tokio::task::spawn_blocking(move || l.player.open()).await? else {
            reply(s, result(false, "频道已满或暂时不可用")).await?;
            return Ok(None);
        };
        socket.set_nonblocking(true)?;
        (Some(TcpStream::from_std(socket)?), Some(slot))
    } else {
        (None, None)
    };
    reply(s, result(true, "")).await?;
    Ok(Some(Open {
        lease,
        closed,
        port: r.port,
        game,
        _stream: permit,
        _game: slot,
    }))
}
async fn handle(
    raw: TcpStream,
    acceptor: TlsAcceptor,
    ip: IpAddr,
    w: Arc<World>,
) -> io::Result<()> {
    raw.set_nodelay(true)?;
    let mut s = timeout(SETUP, acceptor.accept(raw)).await??;
    if let Some(mut o) = timeout(SETUP, setup(&mut s, ip, &w)).await?? {
        tokio::select! {
        biased;
        _=o.closed.changed()=>{},
        _=tokio::time::sleep_until(o.lease.until)=>{},
        res=async{
        match o.port{
        CHANNEL=>timeout(Duration::from_secs(60),channel::serve(&mut s,&w.game)).await?,
        GAME=>tokio::io::copy_bidirectional(&mut s,o.game.as_mut().ok_or_else(invalid)?).await.map(|_|()),
        RELAY=>relay::serve(&mut s,&o.lease.player,&w.relay).await,
        _=>Err(invalid())
        }
        }=>res?,
        }
    }
    timeout(SETUP, s.shutdown()).await?
}
#[tokio::main(worker_threads = 4)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var_os("DNF100_STAGE_LAUNCH_CONFIG").is_some() || campaign86::configured()?.is_none() {
        return Err("expected standalone story86 configuration".into());
    }
    campaign86::validate_release()?;
    let database = setting("DNF100_DATABASE")?;
    if !database.starts_with("rust86_") {
        return Err("use a new rust86_ schema".into());
    }
    let db = NativeMysqlConfig::local(
        setting("DNF100_DB_ADDRESS")?.parse()?,
        &database,
        &setting("DNF100_DB_USER")?,
        setting("DNF100_DB_PASSWORD")?,
    )?;
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag] if flag == "--initialize-empty" => {
            NativeMysqlStore::initialize_empty(db)?;
            return Ok(());
        }
        [] => {}
        _ => return Err("unknown arguments".into()),
    }
    let pvf = setting("DNF100_PVF_SHA256")?;
    if pvf.len() != 64 || !pvf.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid().into());
    }
    if campaign86::anton_enabled() && !campaign86::single_awakening() {
        return Err("Anton requires the radio I or J client profile".into());
    }
    let certs = CertificateDer::pem_file_iter(setting("DNF100_TLS_CERT")?)?
        .collect::<Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(setting("DNF100_TLS_KEY")?)?;
    let tls = TlsAcceptor::from(Arc::new(
        ServerConfig::builder_with_provider(
            tokio_rustls::rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)?,
    ));
    let addr: SocketAddr = setting("DNF100_REMOTE_BIND")?.parse()?;
    if addr.port() < 1024 || routes().contains(&addr.port()) {
        return Err("use a dedicated gateway port".into());
    }
    let store = Arc::new(NativeMysqlStore::open(db)?);
    let game = GatewayHost::start(
        store.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: RELAY,
            roster_slots: 50,
        },
    )?;
    let world = Arc::new(World {
        game,
        accounts: AuthService::new(store, Arc::new(PendingLogins::default())),
        leases: Mutex::default(),
        attempts: Mutex::default(),
        workers: Arc::new(Semaphore::new(4)),
        register: env::var("DNF100_REGISTRATION").as_deref() == Ok("1"),
        pvf,
        relay: Default::default(),
    });
    let server = TcpListener::bind(addr).await?;
    let limit = Arc::new(Semaphore::new(192));
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    println!("story86 TLS ready {addr}");
    loop {
        tokio::select! {
        _=tokio::signal::ctrl_c()=>break,
        _=tick.tick()=>world.purge(),
        incoming=server.accept()=>{
        let (raw,addr)=incoming?;
        let Ok(permit)=limit.clone().try_acquire_owned() else{continue};
        let acceptor=tls.clone();let w=world.clone();
        tokio::spawn(async move{let _guard=permit;let _=handle(raw,acceptor,addr.ip(),w).await;});
        }
        }
    }
    Ok(())
}
