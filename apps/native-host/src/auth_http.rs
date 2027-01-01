use crate::{
    auth::{AuthReply, AuthService},
    store::{AccountRepository, StoreError},
};
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub struct AuthHttpServer {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
pub trait HostClock: Send + Sync {
    fn unix_millis(&self) -> io::Result<u64>;
    fn monotonic_millis(&self) -> io::Result<i64> {
        static START: OnceLock<Instant> = OnceLock::new();
        i64::try_from(START.get_or_init(Instant::now).elapsed().as_millis())
            .map_err(io::Error::other)
    }
}
pub struct SystemHostClock;
impl HostClock for SystemHostClock {
    fn unix_millis(&self) -> io::Result<u64> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        u64::try_from(now.as_millis()).map_err(io::Error::other)
    }
}
impl AuthHttpServer {
    pub fn start<R: AccountRepository + 'static>(
        listener: TcpListener,
        service: Arc<AuthService<R>>,
    ) -> io::Result<Self> {
        Self::start_with_clock(listener, service, Arc::new(SystemHostClock))
    }
    pub fn start_with_clock<R: AccountRepository + 'static>(
        listener: TcpListener,
        service: Arc<AuthService<R>>,
        clock: Arc<dyn HostClock>,
    ) -> io::Result<Self> {
        if !listener.local_addr()?.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "local authentication must bind loopback",
            ));
        }
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let mut clients = Vec::new();
            while !signal.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                        if clients.len() >= 64 {
                            clients.retain(|h: &JoinHandle<()>| !h.is_finished());
                        }
                        if clients.len() >= 64 {
                            continue;
                        }
                        let service = Arc::clone(&service);
                        let clock = Arc::clone(&clock);
                        clients.push(thread::spawn(move || {
                            let _ =
                                handle_connection(&mut stream, service.as_ref(), clock.as_ref());
                        }));
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
            for client in clients {
                let _ = client.join();
            }
        });
        Ok(Self {
            stop,
            thread: Some(handle),
        })
    }
    pub fn stop(mut self) {
        self.shutdown();
    }
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
impl Drop for AuthHttpServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn read_request(stream: &mut TcpStream) -> io::Result<(String, String, Vec<u8>)> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() >= 16384 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "HTTP header bounds",
            ));
        }
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let header = std::str::from_utf8(&head)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "HTTP header encoding"))?;
    let mut lines = header.split("\r\n");
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let method = first
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "HTTP method"))?
        .to_owned();
    let path = first
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "HTTP path"))?
        .to_owned();
    let mut length = 0;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                length = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "HTTP body length"))?;
            }
        }
    }
    if length > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "HTTP body bounds",
        ));
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    Ok((method, path, body))
}

fn handle_connection<R: AccountRepository>(
    stream: &mut TcpStream,
    service: &AuthService<R>,
    clock: &dyn HostClock,
) -> io::Result<()> {
    // Windows accepts may inherit nonblocking mode. A split header/body
    // must wait for the remaining bytes under the existing timeout.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let (method, path, body) = read_request(stream)?;
    let now = clock.unix_millis()?;
    let result: Result<AuthReply, StoreError> = match (method.as_str(), path.as_str()) {
        ("POST", "/auth/register") => {
            service.register(&body, i64::try_from(now / 1000).map_err(io::Error::other)?)
        }
        ("POST", "/auth/login") => service.login(&body, now),
        _ => Ok(AuthReply::error(404, "not found")),
    };
    // C# closes the request on backend failures, rather than confirming a login.
    let reply = result.map_err(io::Error::other)?;
    let status = match reply.status {
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "OK",
    };
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.status,
        status,
        reply.body.len()
    )?;
    stream.write_all(&reply.body)
}
