use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};

struct Clock {
    now: AtomicU64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    stream
}
fn http(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = connect(address);
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response
}
fn frame(stream: &mut TcpStream, context: &str) -> Vec<u8> {
    let mut header = [0u8; 16];
    stream
        .read_exact(&mut header)
        .unwrap_or_else(|e| panic!("{context} header: {e:?}"));
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream
        .read_exact(&mut frame[16..])
        .unwrap_or_else(|e| panic!("{context} body: {e:?}"));
    frame
}
fn closed(stream: &mut TcpStream, stage: &str) {
    let mut byte = [0];
    match stream.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("original C4 close boundary {stage}: {other:?}"),
    }
}
fn compare(stream: &mut TcpStream, source: &Value, stage: &str, index: usize) -> usize {
    let frames = source.as_array().unwrap();
    for (n, expected) in frames.iter().enumerate() {
        packet_support::compare(
            frame(
                stream,
                &format!(
                    "native options {stage} step{index} frame{n} expected-key={:?}",
                    &bytes(expected)[..3]
                ),
            ),
            &bytes(expected),
            &format!("native options {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

struct OptionsCleanup {
    sql: Conn,
    done: bool,
}
impl OptionsCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        self.sql
            .query_drop("DROP TRIGGER IF EXISTS native_options_fault")?;
        self.sql
            .query_drop("DROP TABLE IF EXISTS native_options_attempts")?;
        self.done = true;
        Ok(())
    }
}
impl Drop for OptionsCleanup {
    fn drop(&mut self) {
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("native options fixture cleanup: {error}");
        }
    }
}
#[test]
#[ignore = "real five original native settings routes with exact account and role projections, SQL rollback and relog; Actions only"]
fn actual_csharp_native_options_save_tcp() {
    let source = source();
    let case = &source["Game"]["SelectionWarm"]["NativeOptionsSaveTcpCase"];
    let (store, mut sql) = database();
    let mut cleanup = OptionsCleanup {
        sql: database().1,
        done: false,
    };
    let (initial, initial_rows) = seed(&mut sql, case);
    let owner = initial.account.id;
    let foreign = case["ForeignOwner"].as_str().unwrap();
    assert!(initial.globals["AccountCera"].get(foreign).is_none());
    assert_eq!(
        initial_rows
            .iter()
            .filter(|row| row.account_id == foreign)
            .count(),
        1
    );
    let mut store = Arc::new(store);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let start = |store: Arc<NativeMysqlStore>| {
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store,
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        (auth, auth_address, game, address)
    };
    let (mut auth, mut auth_address, mut game, mut address) = start(Arc::clone(&store));
    let mut connection: Option<TcpStream> = None;
    let mut compared = 0;
    let mut checkpoints = 0;
    let mut selects = 0;
    let mut exits = 0;
    let mut https = 0;
    let mut connects = 0;
    let mut restarts = 0;
    let mut changed = 0;
    let mut silent = 0;
    let mut invalid_binding = 0;
    let mut feedback_failure = 0;
    let mut binding_notifies = 0;
    let mut actual_attempts = 0;
    let mut opcodes = std::collections::BTreeMap::<u16, usize>::new();
    let mut pending_case: Option<(String, bool, bool)> = None;
    let mut last: Option<(i64, Value, Vec<String>, Value, u64)> = None;
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        eprintln!(
            "NATIVE_OPTIONS_TRACE step={index} kind={} label={} option={}",
            op["Kind"], op["Label"], op["OptionCase"]
        );
        match op["Kind"].as_str().unwrap(){
            "http"=>{https+=1;assert_eq!(http(auth_address,&bytes(&op["Body"])),bytes(&op["Response"]));}
            "connect"=>{connects+=1;let mut stream=connect(address);compared+=compare(&mut stream,&op["Responses"],"native-options",index);connection=Some(stream);}
            "exchange"=>{
                let stream=connection.as_mut().unwrap();let request=bytes(&op["Request"]);
                if request[..3]==[1,4,0]{selects+=1;}
                if let Some(label)=op["OptionCase"].as_str(){
                    let mut at=0;let mut keys=Vec::new();let mut setting_body=None;
                    while at<request.len(){
                        let len=u32::from_le_bytes(request[at+3..at+7].try_into().unwrap()) as usize;assert!(len>=13&&at+len<=request.len());
                        let frame=&request[at..at+len];let key=u16::from_le_bytes(frame[1..3].try_into().unwrap());keys.push(key);
                        if matches!(key,197|198|368|439|1932){assert!(setting_body.is_none());setting_body=Some(&frame[13..]);}
                        at+=len;
                    }
                    let code=op["Opcode"].as_u64().unwrap() as u16;*opcodes.entry(code).or_default()+=1;
                    let expect_keys=if label.ends_with("-bound-not-sent-main"){vec![585,code,469]}else{vec![code,469]};assert_eq!(keys,expect_keys);
                    let responses=op["Responses"].as_array().unwrap();
                    let barrier=bytes(responses.last().unwrap());assert_eq!(&barrier[..3],&[0,146,1]);
                    match op["ResponseKind"].as_str().unwrap(){
                        "silent"=>{assert_eq!(responses.len(),1);silent+=1;}
                        "binding"=>{
                            assert_eq!(code,198);assert_eq!(responses.len(),2);let p=bytes(&responses[0]);assert_eq!(&p[..3],&[0,184,1]);
                            let raw=setting_body.unwrap();assert_eq!(p[16],0);assert_eq!(&p[17..],raw);binding_notifies+=1;
                        }
                        "invalid-binding"|"save-failed"=>{
                            assert_eq!(responses.len(),3);for (i,frame) in responses[..2].iter().enumerate(){let p=bytes(frame);assert_eq!(&p[..3],&[0,232,1]);assert_eq!(p[16],2+i as u8);}
                            if op["ResponseKind"]=="invalid-binding"{assert_eq!(code,198);invalid_binding+=1;}else{feedback_failure+=1;}
                        }
                        other=>panic!("unknown source native settings response {other}"),
                    }
                    let wrote=op["Changed"]==true;let rejected=op["RejectedSave"]==true;
                    if wrote{changed+=1;}assert!(!(wrote&&rejected));
                    assert!(pending_case.replace((label.to_owned(),wrote,rejected)).is_none());
                }
                for part in request.chunks(3){stream.write_all(part).unwrap();}
                compared+=compare(stream,&op["Responses"],"native-options",index);
                if request[..3]==[1,3,0]{closed(stream,"native options");connection=None;exits+=1;}
            }
            "audit-on"=>sql.query_drop("CREATE TABLE native_options_attempts(field VARCHAR(32)) ENGINE=MyISAM").unwrap(),
            "fault-on"=>sql.query_drop("CREATE TRIGGER native_options_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO native_options_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native settings save failure'; END").unwrap(),
            "fault-off"=>sql.query_drop("DROP TRIGGER IF EXISTS native_options_fault").unwrap(),
            "restart-host"=>{assert!(connection.is_none());auth.stop();game.stop();store=Arc::new(database().0);(auth,auth_address,game,address)=start(Arc::clone(&store));restarts+=1;}
            "checkpoint"=>{
                let label=op["Label"].as_str().unwrap();let snapshot=store.account_snapshot(&owner).unwrap();assert_eq!(snapshot.revision,op["Revision"].as_i64().unwrap(),"{label} world revision");assert_eq!(snapshot.globals,op["Globals"],"{label} physical globals");
                let raw:Vec<String>=sql.query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").unwrap();let rows:Vec<CharacterRecord>=raw.iter().map(|r|serde_json::from_str(r).unwrap()).collect();
                let expected:Vec<CharacterRecord>=serde_json::from_value(op["Rows"].clone()).unwrap();assert_eq!(rows.len(),expected.len());for (row,expected) in rows.iter().zip(&expected){equal(row,expected,&format!("native options {label} actual role"));}
                let docs:Vec<(String,i64,String)>=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let documents=Value::Array(docs.into_iter().map(|(key,revision,raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect());
                assert_eq!(documents,op["Documents"],"{label} actual complete documents");
                let attempts:u64=sql.query_first("SELECT COUNT(*) FROM native_options_attempts").unwrap().unwrap();assert_eq!(op["Attempts"].as_u64().unwrap(),attempts,"{label} genuine SQL rejected attempt");
                if let Some((name,wrote,rejected))=pending_case.take(){
                    assert_eq!(name,label);
                    let (old_revision,old_globals,old_rows,old_docs,old_attempts)=last.as_ref().unwrap();
                    assert_eq!(snapshot.revision,*old_revision+i64::from(wrote),"{label} exact settings write/no-write");
                    assert_eq!(&raw,old_rows,"{label} no physical character rewrite");
                    assert_eq!(&documents,old_docs,"{label} no document rewrite");
                    assert_eq!(attempts,*old_attempts+u64::from(rejected),"{label} actual SQL attempted only on true rejected write");
                    if !wrote{assert_eq!(&snapshot.globals,old_globals,"{label} invalid/repeated/rejected complete globals unchanged");}
                    else{
                        let mut old=old_globals.clone();let mut current=snapshot.globals.clone();
                        old.as_object_mut().unwrap().remove("NativeOptions");current.as_object_mut().unwrap().remove("NativeOptions");
                        if old["AccountCera"].get(foreign).is_none(){
                            assert_eq!(current["AccountCera"][foreign],0);
                            old["AccountCera"].as_object_mut().unwrap().insert(foreign.to_owned(),serde_json::json!(0));
                        }
                        assert_eq!(old,current,"{label} settings only plus actually witnessed absent zero ledger");
                    }
                }
                last=Some((snapshot.revision,snapshot.globals,raw,documents,attempts));actual_attempts=attempts;checkpoints+=1;
            }
            other=>panic!("unknown source native settings operation {other}"),
        }
    }
    assert!(connection.is_none() && pending_case.is_none());
    assert_eq!((https, connects, selects, exits, restarts), (3, 3, 5, 3, 1));
    assert_eq!(
        opcodes.keys().copied().collect::<Vec<_>>(),
        vec![197, 198, 368, 439, 1932]
    );
    assert_eq!(actual_attempts, 4);
    assert_eq!(feedback_failure, 3);
    assert_eq!(binding_notifies, 3);
    assert!(invalid_binding >= 7);
    assert_eq!(
        checkpoints,
        operations
            .iter()
            .filter(|o| o["Kind"] == "checkpoint")
            .count()
    );
    assert!(checkpoints > 40);
    let final_snapshot = store.account_snapshot(&owner).unwrap();
    assert_eq!(
        final_snapshot.revision,
        case["AfterRevision"].as_i64().unwrap()
    );
    assert_eq!(final_snapshot.globals, case["AfterGlobals"]);
    let a = case["TargetId"].as_u64().unwrap();
    let b = case["SecondId"].as_u64().unwrap();
    let options = &final_snapshot.globals["NativeOptions"][&owner];
    assert_eq!(
        options["Characters"][a.to_string()]["StoryLevel"],
        case["InitialStoryLevel"]
    );
    assert_ne!(
        options["Characters"][a.to_string()]["Values"],
        options["Characters"][b.to_string()]["Values"]
    );
    assert_ne!(
        options["Characters"][a.to_string()]["Bindings"],
        options["Characters"][b.to_string()]["Bindings"]
    );
    assert_eq!(
        final_snapshot.globals["NativeOptions"][foreign]["Flags"],
        0x00020002u32
    );
    auth.stop();
    game.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_OPTIONS_SAVE_CSHARP_TCP_PASS frames={compared} checkpoints={checkpoints} changed={changed} silent={silent} invalid-binding={invalid_binding} binding-notifies={binding_notifies} feedback-failures={feedback_failure} SQL-attempts={actual_attempts} five-opcodes=true account-role-isolation=true fresh-host=true raw-StateJson-unchanged=true actual-http-tcp=true"
    );
}
