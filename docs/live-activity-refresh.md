# Runtime supported activity display (A-004)

This implements reload of the existing supported Journey/weekly attendance
configuration at native command boundaries and the current role's original
heartbeat. Initial roster/selection and changed-only activity display use
one visibility builder; disabled permanent channel activity IDs are
unchanged. A valid operator revision can open or close the supported
activity without reselecting. Repeating an unchanged directory does not
send another display; newly opened weekly attendance publishes its
existing town page without replacing the account ledger.

Each session breaks its accumulated online-time sample when the effective
configuration generation changes, including invalid/rollback intervals.
Existing reward handlers use the current accepted snapshot for the entire
serialized command. Invalid, unsupported, stale and conflicting
same-revision file views close the supported activity rather than open
anything unimplemented. Returning an identical last-known valid snapshot
or publishing a newer valid revision permits normal operation again.

The dedicated source oracle produces actual C# visibility records for
seven supported operator snapshots. The Rust TCP/MySQL fixture exercises
runtime revision transitions, unchanged display suppression, invalid and
stale fail-closed behavior, window refresh, and denial of disabled claims.
Existing local operator configuration tests are also focused regressions.

Remaining scope: this is not a full activity catalog, nor a generic
calendar/date implementation for activities whose handlers are missing.
It does not model an external file change during a single already
executing durable transaction. Changes are observed at the next command
boundary; no remote management endpoint or auto-restart is added.
