# Fixed title bead local runner

`forest-title.ps1` defaults to Plan. It performs the dedicated C1 fixed-title contract only: Source65 metadata/130 projection pairs, 181 original requests, 18 publication failures, strict SQL/state/frame comparisons, and native TCP window → failed save → successful bag/worn use → empty repeat → C7/reselection. Fixed-card packets are compared without random-field adaptation.

```powershell
pwsh -NoProfile -File tools/local-parity/forest-title.ps1 -Plan
```

Only the main operator should run the following when its local MySQL/Source slots are available:

```powershell
pwsh -NoProfile -File tools/local-parity/forest-title.ps1 -Execute `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/mysql/mysql-8.4.13.1-winx64/bin `
  -AdminDefaultsFile <absolute-existing-local-admin-defaults-file>
```

It inherits the delivered title runner's isolation contract: Windows/Rust 1.88, jobs 2/debug 0, no database startup, explicit loopback-only port 33360 with local_infile disabled, server UUID verified before allocation/run/cleanup, and a shared `locks/freshroot-c1-build.lock`. Only successful CREATE results for this run's `dnf100_forest_source_<23digits>` and `dnf100_forest_rust_<23digits>` schemas and fresh `cn100_forest_<12hex>` user are eligible for cleanup. It preserves all preexisting schemas/users and records ownership privately. The target is `local-env/target-forest-title`.

The four original public offline NuGet files are SHA512 pinned. RestoreConfigFile, RestorePackagesPath, RestoreSources and disabled fallback/additional sources are global properties for referenced C1 projects too. Private CLI/package/artifact directories and logs use a DACL limited to the current user/SYSTEM. Console output uses fixed bounded markers/categories. The script preserves all native/Source assertions, additionally runs the three pure Forest unit tests and the delivered ordinary title tests, and never publishes fixture JSON or packet logs.

Both C# and Rust retain the CI default `cn100_audit` when their new `RUST_FOREST_TITLE_SQL_USER` variable is absent. The dedicated runner supplies only its verified fresh `cn100_forest_<12hex>` identity. The Source and Rust schema-prefix checks stay strict. This fixture carrier changes no game authorization.

The script was parsed and its default Plan executed. Local Source metadata65/130 and native pure/check/Clippy evidence are recorded separately; Source181/publication18/SQL/TCP remain pending the main operator's complete run.
