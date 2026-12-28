# Native host local activity configuration

The local operator commands inspect and update the same explicit
`DNF100_ACTIVITIES_FILE` used by the native host. They do not open any
listener or database connection, change players' balances, or start/restart
a service. Only a process with filesystem access to the configuration
directory and file should be permitted to run these commands.

* `dof100-native-host --activities-read` reads the configured snapshot,
  including its revision and migrated missing entries. Reads do not write
  defaults to disk.
* `dof100-native-host --activities-update <expected revision>` accepts a
  JSON object with `MasterEnabled` and `Changes` (an array of activity
  entries), from standard input. It validates the input and existing
  revision, preserves historical time anchors, and writes a new snapshot via
  an atomic replacement. If a known unsupported Journey combination is
  proposed, preflight fails and the original remains unchanged.

Concurrent cooperating local operator commands use a per-file lock and
revision check. A conflict requires the editor to re-read the snapshot;
it should not silently retry against a newer revision. If an interrupted
process leaves a lock file, verify no editor is active before performing
normal local operator cleanup. No remote or client request is permitted
to acquire this control.

Successful writes return the new snapshot and revision. Activities other
than the previously supported handlers are not implemented simply by
making their switch visible in this local configuration utility. The
native host refreshes supported Journey/weekly configuration and the
changed activity directory at command boundaries and the current
player's heartbeat. Unsupported profiles remain disabled; other handlers
may still need a controlled restart. No automatic restart or full
activity-directory redispatch is performed.

Evidence: the dedicated `rust-native-activity-control.yml` compares
local configuration against the pinned C# `ActivityControl`, validates
conflicts and invalid data, and exercises the actual Rust binary entry.
No source or Rust game network services are started by this suite.
