# C272/C44 local Source, SQL and TCP runner

The runner is limited to the existing title-bead contract: pinned C1 Source `c1a8d2be81b08db83ca07f8595bc9188253f1f09`, 79 original request cases, 18 publication failures, 16 Core153 projections, eight record-change comparisons, and the existing complete SQL/packet/native TCP assertions. It does not reduce case counts or substitute a pure component for the routed server.

Default invocation is Plan and starts no process or database:

```powershell
pwsh -NoProfile -File tools/local-parity/title-bead.ps1 -Plan
```

Execution requires the caller's existing isolated MySQL 8.4 instance and its explicitly supplied admin client defaults file:

```powershell
pwsh -NoProfile -File tools/local-parity/title-bead.ps1 -Execute `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/mysql/mysql-8.4.13.1-winx64/bin `
  -AdminDefaultsFile <absolute-path-to-existing-local-admin-defaults-file>
```

`-RepoRoot`, `-CSharpRepo`, `-ToolRoot`, `-DotnetExe`, `-PublicNugetFeed` and `-CargoTargetDir` are explicit optional paths. Defaults select this script's repository, the existing C1 checkout, local-env, public pinned offline packages from the C1 repository, and the already warmed independent `local-env/target-title-native` target. Rust is 1.88 with two jobs and DEV/TEST debug 0. It never starts MySQL or changes a listener.

The existing admin file is accepted only for the client section and user/password/loopback host/port 33360/TCP options. MySQL also receives explicit loopback endpoint, no-login-paths, disabled local infile and disabled reconnect flags; inherited MYSQL endpoint/password settings are removed from child environments. The runner probes the actual port, bind address, local_infile setting and server UUID before allocation, again around execution, and before cleanup. A different UUID blocks destructive cleanup.

Only this run's successful CREATE operations enter its private ownership ledger. Source and Rust schemas have fresh numeric suffixes and prefixes `dnf100_game_source_` and `dnf100_title_bead_rust_`. A fresh `cn100_title_` user receives grants only on those two schemas. Cleanup checks both recorded identity and strict name formats and drops only confirmed schemas and the confirmed user. It never reuses or resets another test schema, changes a preexisting user, or removes a database after an unconfirmed CREATE. `initialize_empty` still receives an entirely empty Rust schema.

Source restore/build/execution uses the shared `local-env/locks/freshroot-c1-build.lock`. The script also has its own suite lock; a busy lock causes a bounded failure instead of competing with the current owner. It verifies the C1 checkout and both working trees before running. Each run has isolated dotnet artifacts, CLI home and NuGet package/cache directories. Four original public offline nupkg files are SHA512 checked; feeds/fallbacks/plugins are cleared. `RestoreConfigFile`, `RestorePackagesPath` and `RestoreSources` are global MSBuild properties so referenced Source Directory.Build.props cannot replace them. The dotnet executable and its version result use distinct variables.

Original and Rust fixture tools retain the CI default SQL user. The dedicated runner can provide only a `cn100_title_` user with a 12-character lowercase hex suffix through `RUST_TITLE_BEAD_SQL_USER`; both sides check that format, the exact loopback endpoint and dedicated schema prefixes. This is a fixture credential carrier, not a change to any game authorization.

Private logs, fixture JSON, ownership records and the final summary stay under `local-env/private-title-runs`. The DACL is protected and limited to the current Windows user and SYSTEM, using access sections only. Ephemeral SQL and synthetic login secrets are generated per run, are passed through child environments rather than command arguments, and are redacted from private text logs. Public output is limited to fixed pass/failure categories, safe compiler/assertion locations and bounded checkpoint/type markers. No raw packets or account documents are uploaded.

The script has been parsed and its default Plan path executed. Its Source/SQL/TCP execution is intentionally separate from the completed local check/Clippy/pure-test preflight; only an actual successful dedicated run establishes these additional results. Private `summary.json` records the exact Rust commit and cleanup result on either success or failure.
