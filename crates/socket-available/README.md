# Socket.Available platform adapter

This dependency-free path crate exposes only `available(&TcpStream) -> io::Result<i32>`, the current kernel count of unread bytes used by the original C1956 reply queue boundary. It does not read, peek, buffer, close or take ownership of the stream. Every syscall failure is returned as its original operating-system error; errors do not become a zero count.

The supported targets are Windows x86_64 and Linux x86_64, matching the native host's current local/Actions targets. Other targets receive an explicit compile error. Windows uses Winsock `ioctlsocket(FIONREAD)` with a pointer-sized SOCKET, 32-bit signed command and 32-bit unsigned result. Linux uses `ioctl(FIONREAD)` with an int descriptor, unsigned-long request and int result. The documented stack buffers stay live/aligned throughout each synchronous call. No generic raw-descriptor or arbitrary-ioctl API is public.

The native host and original workspace retain `unsafe_code = "forbid"`. This isolated crate defaults to `unsafe_code = "deny"`, with the sole platform implementation explicitly allowing and explaining its necessary FFI. It has its own standalone workspace and locked dependency-free graph.

Actual Windows Rust1.88 tests passed for unread bytes 0→6→4→0, full peer close, and the original OS error for a real dropped socket. Closed-handle tests serialize the crate's socket creation to prevent handle reuse. Linux execution remains pending the included Windows/Linux Actions matrix; it is not claimed as locally verified.

Commands: `cargo test --manifest-path crates/socket-available/Cargo.toml --locked --offline` and `cargo clippy --manifest-path crates/socket-available/Cargo.toml --all-targets --locked --offline -- -D warnings`.
