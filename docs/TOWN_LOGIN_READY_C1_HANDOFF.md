# c1 first TownReady integration candidate

Source pin: `c1a8d2be81b08db83ca07f8595bc9188253f1f09`. This candidate covers the first-login branch at `GameServer.cs:851..866`, not the separate dungeon-return appearance replay. No local test, compiler, formatter, database or client execution was used.

## Host integration owned by the controller

1. Export `pub mod town_login_ready` from the host library.
2. Preserve a nullable `town_login_ready_since` on the actual connection Session. It is set only at the original successful TownBurst boundary: after the full switch inventory writes, clearing return-pending, and before GuildLogin (`GameServer.cs:2339..2343`). A later GuildLogin failure therefore does not undo it.
3. In the existing post-dispatch appearance hook, call `town_login_ready::begin` before the dungeon-return branch. Pass the actual marker, Selected presence, phase, return-pending and request opcode. If true, call `publish` and return. Do not require a readiness body size or CurrentPlayer ownership check. Source accepts either C143 or C1715 here.
4. The marker is cleared before every getter and send; retain that mutation on send/getter failure. Do not clear it at C7 or at the start of another C4: Source has no such assignments. Selected=null makes the old marker dormant; a later successful C4 overwrites it.
5. Supply lazy actor callbacks using the real existing summary/details builders and context; false is summary, true is details. Supply the existing `skill_switch_projection::active_switch` with actual contract state, not a second active-switch implementation. Reuse the host's normal sequential packet publisher so failures preserve their exact sent prefix.
6. Source c1 N1361 full snapshots have 38 targets and a 193-byte body, including absent target selectors (list=49, slot=65535). `full_switch_body` exports this encoder. Source toggles nonzero skills by sending the same parts first with skill=0 and then the selected skill. The old 68d38 delta/full fixtures remain unchanged and retain their original range; the controller may later migrate the other real full-snapshot call sites deliberately.

This branch performs no SQL writes. It sends avatar bag, actor summary and actor details only when Source GetWornAvatars is nonempty; it then sends the actual internal weapon slot 11 if present, then the literal-key-present switch snapshot. Empty switch archives still have a full empty 38-target snapshot. The legacy return-pending branch must retain its own order, pets/gauge/peer/party behavior.

## Focused verification entry points

- Source project: `tools/csharp-town-login-ready-oracle/Oracle.csproj`, one explicit output path. Environment `CN100_MYSQL_CONNECTION`, temporary `CN100_SYNTHETIC_LOGIN_SECRET` from the existing fixture initializer. Database prefix `dnf100_town_ready_source_`, digit suffix, loopback port 33360, user cn100_audit.
- Source marker: `CSHARP_TOWN_LOGIN_READY_PASS cases=21 zero-sql=true marker-from-townburst=true full-targets=38`.
- Source JSON environment for Rust: `CSHARP_TOWN_LOGIN_READY_JSON` (bounded 64 MiB).
- Exact ignored SQL/publisher test: `actual_csharp_first_town_ready_zero_sql_and_send_boundaries`; database environment `RUST_TOWN_READY_DATABASE`, prefix `dnf100_town_ready_rust_`.
- Exact ignored native TCP test: `actual_native_first_town_ready_tcp_and_repeat`; database environment `RUST_TOWN_READY_TCP_DATABASE`, prefix `dnf100_town_ready_tcp_`.
- Both Rust databases use `RUST_AUTH_TEST_PASSWORD`. Actual TCP uses Source login bytes and physical pre-C4 input; it does not set a fabricated marker.
- Rust SQL marker: `NATIVE_TOWN_LOGIN_READY_SOURCE_SQL_PASS cases=21 eligible=14 send-failures=10 zero-sql=true full-targets=38`.
- Rust TCP marker: `NATIVE_TOWN_LOGIN_READY_TCP_PASS cases=4 marker-from-c4=true repeat=true unselected=true zero-sql=true full-targets=38`.

The 21 Source cases retain four normal archives and repeated readiness, ten send-prefix failures, wrong readiness, selected-null after real C7, and a real C120 transition out of Town. Archives are created through original APIs. The nonempty switch prerequisite uses original AddExp, C29 if necessary, C1421, C7 and C4; prerequisite failure remains a source test failure. SQL snapshots include physical characters, accounts, world and all documents, compared unchanged. TCP validates checksum/sequence and uses C637 completion barriers. All raw fixtures, names, login bytes and packet content stay private to the Actions runner.

These are new candidate tests, not a claim that the entire C4 migration or existing dungeon-return branch has passed against c1.
