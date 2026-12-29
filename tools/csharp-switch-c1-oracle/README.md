# c1 SwitchPacket pure preflight on Windows

`Program.cs --pure <output.json>` branches before every connection/environment lookup, CharStore construction, account operation and MySQL connection. It calls the original c1 `GameServer.SwitchPacket` for 43 fixed serialization examples. Each example contains its original full body, skill-zero body and the two original deltas to/from an empty same-skill list. The full SQL/Dispatch oracle keeps its separate one-output-path mode and its original 17-step/5-failure assertions.

Use the prepared, trusted local .NET 10 SDK, fixed Rust 1.88.0 and existing public offline NuGet packages. The controller runs one build at a time; this delivery did not execute FreshRoot or compete for its build directory.

```powershell
pwsh -NoProfile -File tools/csharp-switch-c1-oracle/run-pure.ps1 `
  -CSharpCheckout D:/dnf/rust-parity-audit/csharp-dev-20261229 `
  -LocalEnvironmentRoot D:/dnf/rust-parity-audit/local-env
```

Defaults within the local environment root are `dotnet/dotnet.exe`, `rustup/toolchains/1.88.0-x86_64-pc-windows-msvc/bin`, `nuget-feed`, `cargo`, and shared Cargo `target`. Each can be supplied by the script's explicit `DotnetExecutable`, `RustToolchainDirectory`, `PublicNugetFeed`, `CargoCacheDirectory`, and `CargoTargetDirectory` parameters. Existing MSVC linker setup is inherited from the controller's terminal. No installation, automatic download, SQL, socket or Actions operation is performed.

The script checks the clean C# checkout pin `c1a8d2be81b08db83ca07f8595bc9188253f1f09` before and after the operation, verifies SDK major 10 and rustc 1.88.0, and validates the four package archives against the same published SHA512 values tracked in `tools/local-toolchain-bootstrap/bootstrap.sh`: Npgsql 9.0.3, MySqlConnector 3.0.0, Microsoft.Extensions.Logging.Abstractions 10.0.15 and Microsoft.Extensions.DependencyInjection.Abstractions 10.0.15. Only these archives are copied into a fresh per-run offline feed. Restore uses an explicit generated `NuGet.Config` with cleared sources and a fresh package cache; it does not load or copy a private user NuGet configuration/cache. NuGet audit is disabled for this offline restore. The public SDK/runtime and Cargo caches are reused; missing dependencies fail rather than falling back to online sources.

Source compilation and pure export are protected by `local-env/locks/freshroot-c1-build.lock` with exclusive sharing. The controller should coordinate other FreshRoot builds using the same lock. After the pure metadata and its SHA256 have been produced, the source lock is released, and the script runs exactly:

```text
cargo test --manifest-path apps/native-host/Cargo.toml --locked --offline --test skill_switch_c1_pure actual_csharp_c1_switch_pure_serialization -- --ignored --exact --nocapture --test-threads=1
```

The native host library must already contain the controller's normal module registration for the submitted c1 candidate; the script does not edit `lib.rs` or game/session code. The pure target imports the same owned production projection file and public legacy encoder/types. It checks all 43 original full bodies and deltas, nonzero clear/replay bodies, legacy-wire upgrades and idempotent projection of already-full packets. The dedicated environment is `CSHARP_SWITCH_C1_PURE_JSON`, bounded to 1 MiB. It never consumes the full SQL fixture or claims that a saved character or client operation succeeded.

Each run gets a new `local-env/runs/switch-c1-pure-<id>` directory. The console exposes only phase/result, fixed pin, counts, metadata hash and the output directory. `switch-c1-pure.json`, `switch-c1-pure.sha256` and `summary.txt` are pure serialization metadata/integrity outputs; the local `private.log` records compiler diagnostics without being printed or uploaded. No fixtures with login bytes or account records are generated in this mode. Per-process environment changes are restored at exit.

Expected markers are:

```text
CSHARP_SWITCH_C1_PURE_PASS full=43 targets=38 original-switch-packet=true mysql=false
NATIVE_SWITCH_C1_PURE_PASS full=43 targets=38 legacy-upgrade=true original-deltas=true mysql=false tcp=false
```

This is a pure projection preflight. SQL persistence, actual Dispatch, transport prefixes, C4 readiness and whole-flow acceptance retain their separate focused tests and evidence.
