# Seed the isolated public Cargo cache

This Node 20+ tool reads one explicit generated `Cargo.lock` and seeds only the official unauthenticated crates.io cache. It never invokes Cargo, starts a build, changes the lock, reads Cargo configuration, uses an HTTP proxy, or changes TLS settings. HTTPS uses Node's built-in public CA roots, certificate verification and TLS 1.2 or newer. Download hosts are restricted to `index.crates.io` and `static.crates.io`; redirects stay within that allowlist.

For the current local native-host runner, use PowerShell:

```powershell
node ./tools/ci/seed-cargo-public-cache.mjs --lock ./apps/native-host/Cargo.lock --cargo-home D:/dnf/rust-parity-audit/local-env/cargo --concurrency 4
```

Then independently verify without downloading or creating files:

```powershell
node ./tools/ci/seed-cargo-public-cache.mjs --lock ./apps/native-host/Cargo.lock --cargo-home D:/dnf/rust-parity-audit/local-env/cargo --verify-only
```

The runner lock SHA256 at inspection was `b83fee0db388c910c426294a6591720f64dd713f322da80051ae1305d9013936`: 118 archives and 117 crate-name indexes. Read-only validation found 42 valid archives, 116 valid cached indexes and valid registry configuration. Missing inputs were 76 archives and the `3/f/fs2` sparse index. The maintenance checkout's different native-host lock has 117 archives and excludes fs2; select the runner lock explicitly.

Every existing required archive is checked against its lock SHA256, every required index against its binary framing and locked version/checksum, and registry config against the official public endpoints before any HTTP starts. A damaged or stale existing entry fails without being replaced. Downloads are bounded and checked before publication. Complete new files are published through an exclusive hard link from a temporary file, avoiding overwrites, including concurrent creation. The tool uses its own exclusive `.seed-public-cache.lock`; do not run a Cargo writer concurrently. An interrupted seed lock requires inspection before manual removal. A rerun revalidates and reuses already complete inputs.

The sparse encoding matches the inspected Cargo 1.88 cache: byte 3, little-endian schema maximum 2, NUL-terminated `etag: ...`, followed by NUL-terminated version/unchanged JSON pairs. New indexes retain only understood schema versions and cross-check each locked SHA256. Cargo's [cache format documentation](https://doc.rust-lang.org/beta/nightly-rustc/cargo/sources/registry/index/cache/struct.SummariesCache.html) describes these fields; the [registry index reference](https://doc.rust-lang.org/cargo/reference/registry-index.html) describes sparse paths and HTTPS fetching. The tool seeds archives/indexes only; Cargo can unpack public archives later when the main operator separately starts its chosen command.

Tests use temporary directories and a mock of Node's HTTPS transport, without network or builds:

```powershell
node --test ./tools/ci/seed-cargo-public-cache.test.mjs
```

All six tests passed on Node `v24.24.0`, including checksum/format rejection, preservation of bad existing files, read-only complete-cache verification and a measured maximum of four concurrent download tasks. Real downloading remains the main operator's explicit command above.

The coordinator subsequently ran the real seed against the stated 118-package lock and independently obtained a fully verified cache: 118 archives and 117 crate-name indexes. Local Rust 1.88 offline builds then succeeded. Cache availability is environment evidence, not application parity evidence. Select the lock of the candidate being tested; package counts can change across branches.
