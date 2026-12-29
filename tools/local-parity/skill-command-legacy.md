# C331 signed legacy command local runner

The controller runs this runner against the frozen signed-key candidate. Its default is Plan: no child compiler, Git command, credential read, database connection or resource creation occurs. It validates the candidate's own workflow contract and lists exactly these two tests:

```powershell
pwsh -NoProfile -File tools/local-parity/skill-command-legacy.ps1
```

It reuses the audited leaf helpers from tracked `inventory.ps1` through PowerShell AST function imports; the inventory entry point is never invoked. Execution requires the controller's prepared Windows .NET 10/Rust 1.88/MSVC environment and isolated loopback MySQL, and must be explicit:

```powershell
pwsh -NoProfile -File tools/local-parity/skill-command-legacy.ps1 `
  -Execute `
  -RepoRoot D:/dnf/rust-parity-audit/INTEGRATED_CANDIDATE `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/MYSQL_ZIP/bin `
  -AdminDefaultsFile D:/dnf/rust-parity-audit/local-env/PRIVATE_ADMIN.cnf
```

`ToolRoot`, `CSharpRepo`, `DotnetExe` and `CargoTargetDir` can be supplied explicitly. Source must be clean c1 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`; the candidate must be clean too. Missing tools/dependencies fail rather than downloading replacements. The default target directory is `target-skill-command-legacy`. Only the two owned Rust files are formatted-checked; strict Clippy checks the new target. The runner does not edit either checkout.

The controller's existing localhost instance must use port 33360, bind to loopback, and have local_infile disabled. The server UUID is captured and rechecked at cleanup. Admin defaults accept only client user/password/host/port/protocol with the fixed local endpoint; login-path and inherited MySQL overrides are disabled by the existing helper. The suite holds the same `host-parity.lock` used by the host runner because it uses the fixed temporary `cn100_audit` user. It separately holds `locks/freshroot-c1-build.lock` for restore/build/source export. C# restore uses only the four SHA512-verified public packages from `CSharpRepo/100CN/构建支持/离线包`, an isolated cleared NuGet config/cache, and explicit MSBuild restore properties; private NuGet configuration is not read.

Every execution creates a digit-suffixed set of three schemas: `dnf100_skill_command_legacy_source_`, `_rust_`, and `_tcp_`. Only successful CREATE operations are added to the ownership receipt. Cleanup only drops the exact recorded names after checking prefix, suffix, membership and the same server UUID; it drops `cn100_audit` only if this run successfully created that user. A pre-existing user or colliding schema is not adopted or removed. No existing service is started/stopped and no player or deployed database is used.

The original Source project runs all 20 observations, then both exact Rust tests run in workflow order:

1. `actual_csharp_signed_command_replacement_sql_and_ack_failure`: 20 Source-derived cases, 9 writes, 5 rejections, committed/adopted state before one failed ACK, complete SQL and panel comparisons.
2. `actual_native_signed_command_replacement_tcp`: 13 source-qualified owners, 19 requests, 11 C7/C4 rereads, before/after N19, repeat/retry, rollback, exact C331 ACK, revision and conservation checks.

The runner requires each exact function and its complete marker exactly once in the candidate's own workflow. Removing a test, changing its count/marker or using an old Source pin fails contract validation; the runner does not substitute a smaller suite. Raw synthetic credentials, frames, source metadata and logs stay inside the run's private ACL directory under `private-host-runs`. Console output contains fixed result markers, compiler codes/assertion locations and bounded checkpoints only. The private summary records candidate SHA, source pin, test names and cleanup status. Environment or compilation success alone is not business acceptance.
