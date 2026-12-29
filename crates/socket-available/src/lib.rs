//! The single safe operation corresponding to .NET Socket.Available.
//! No ownership changes, data reads, peek approximation, or arbitrary ioctl.
use std::{io, net::TcpStream};

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
compile_error!("dof100-socket-available supports Windows x86_64 and Linux x86_64 only");

/// Query the socket's current kernel unread-byte count. All operating-system
/// failures remain io::Error, including a closed or otherwise invalid socket.
pub fn available(stream: &TcpStream) -> io::Result<i32> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        platform_available(stream.as_raw_socket() as usize)
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        platform_available(stream.as_raw_fd())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn platform_available(socket: usize) -> io::Result<i32> {
    #[link(name = "Ws2_32")]
    unsafe extern "system" {
        fn ioctlsocket(socket: usize, command: i32, value: *mut u32) -> i32;
        fn WSAGetLastError() -> i32;
    }
    let mut bytes = 0u32;
    // SAFETY: Winsock SOCKET is pointer-sized, long is i32 and ULONG is u32.
    // FIONREAD writes exactly one ULONG to this live aligned local variable.
    // The public caller borrows a TcpStream for the synchronous call; no socket
    // ownership transfers. An invalid socket is an OS error, not a dereference.
    if unsafe { ioctlsocket(socket, 0x4004667f, &mut bytes) } != 0 {
        // SAFETY: WSAGetLastError takes no pointers and reads this thread's last
        // Winsock error immediately after the failed call, before other I/O.
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
    }
    i32::try_from(bytes).map_err(|_| io::Error::other("socket available exceeds Int32"))
}

#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn platform_available(socket: i32) -> io::Result<i32> {
    unsafe extern "C" {
        fn ioctl(fd: i32, command: usize, value: *mut i32) -> i32;
    }
    let mut bytes = 0i32;
    // SAFETY: Linux ioctl's descriptor is int and request is unsigned long.
    // FIONREAD writes exactly one int to this live aligned local variable.
    // This fixed three-argument C declaration matches this ioctl invocation;
    // neither the descriptor nor the local buffer escapes the call.
    if unsafe { ioctl(socket, 0x541b, &mut bytes) } != 0 {
        return Err(io::Error::last_os_error());
    }
    if bytes < 0 {
        return Err(io::Error::other("negative socket available"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Mutex,
        time::{Duration, Instant},
    };
    static SOCKET_TEST: Mutex<()> = Mutex::new(());
    #[test]
    fn real_socket_exact_unread_consumption_and_peer_close() {
        let _guard = SOCKET_TEST.lock().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        assert_eq!(available(&server).unwrap(), 0);
        client.write_all(&[1, 2, 3, 4, 5, 6]).unwrap();
        let start = Instant::now();
        while available(&server).unwrap() != 6 {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::yield_now();
        }
        server.read_exact(&mut [0; 2]).unwrap();
        assert_eq!(available(&server).unwrap(), 4);
        server.read_exact(&mut [0; 4]).unwrap();
        assert_eq!(available(&server).unwrap(), 0);
        drop(client);
        assert_eq!(server.read(&mut [0]).unwrap(), 0);
        assert_eq!(available(&server).unwrap(), 0);
    }
    #[test]
    fn real_closed_socket_returns_the_operating_system_error() {
        let _guard = SOCKET_TEST.lock().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        #[cfg(windows)]
        let raw = {
            use std::os::windows::io::AsRawSocket;
            server.as_raw_socket() as usize
        };
        #[cfg(target_os = "linux")]
        let raw = {
            use std::os::fd::AsRawFd;
            server.as_raw_fd()
        };
        // This crate's socket tests serialize so no other test can reuse the
        // just-closed socket handle before this private implementation check.
        drop(server);
        let error = platform_available(raw).unwrap_err();
        #[cfg(windows)]
        assert_eq!(error.raw_os_error(), Some(10038));
        #[cfg(target_os = "linux")]
        assert_eq!(error.raw_os_error(), Some(9));
    }
}
