# c1 switch snapshot and command sequence candidate

Source pin: `c1a8d2be81b08db83ca07f8595bc9188253f1f09`. The existing 68d38 Source pins, `skill_switch_projection::inventory_body`, `change_packet`, old `switch_commands::execute` / `publish_skill_change`, tests and workflows remain available with their original behavior. No local execution was used.

## Production APIs and controller integration

- Export the new library module `skill_switch_c1`. It owns the single c1 full encoder. `town_login_ready::full_switch_body` is now a re-export; TownReady uses `skill_switch_c1::inventory_packets` rather than duplicating full-snapshot encoding or clear/replay rules.
- `full_switch_body(&SwitchLoadout, clear_skill)` produces the original c1 193-byte full N1361 body: skill u16, count 38, and 38 fixed target selectors. Missing targets use present=0, list=49, slot=65535. Duplicate target direct-encoder inputs retain Source's first-match behavior.
- `inventory_packets(&SwitchLoadout)` returns the ordered full-snapshot batch. A nonzero selected skill emits skill=0 with the same parts, followed by the selected skill with the same parts. Skill zero emits only one full snapshot.
- `change_packets(previous,current)` uses the full batch only when the usable skill changed. Otherwise it reuses the old proven N1360 delta encoder, including remove-before-add and empty-delta suppression.
- `upgrade_legacy_packet(EntryPacket)` is an optional common c1 publisher adapter for the remaining old full-snapshot callers. It translates only class 0 / N1361, using the already computed wire skill/list/slot references and the same full encoder. It emits the nonzero clear/replay batch and leaves already complete, indexed 38-selector packets unchanged. Other opcodes are untouched. It never invents item references or recomputes ActiveSwitch. Apply it only when the host deliberately selects c1 behavior; keep old 68 gates on their old publisher. It does not move C4's publication boundary.
- For actual C1421, replace the controller call with `switch_commands::execute_c1`; retain `SwitchResult::publish` and the original Selected/snapshot/roster adoption before ACK. This entry point reuses the existing command validation, storage/CAS, rollback and no-op behavior. It inserts the c1 full batch immediately after success ACK or an eligible failure ACK, and preserves the feedback suffix. Out-of-scope failures retain the lone failure ACK.
- Replace the controller's existing three `publish_skill_change` call sites with `publish_skill_change_c1` at the same proved post-core publication boundaries. The common ActiveSwitch/contract lookup and Source guard stay shared. Failure on a clear send stops the later replay.
- At each real C4 full-snapshot point, use the existing ActiveSwitch calculation once and publish `inventory_packets`. The c1 TownBurst snapshot is after auction-service publication, setting Phase=Town, and before clearing return-pending/setting the first-ready marker/GuildLogin. Do not replace an old early placeholder at its old position and call that the c1 order. Controller owns `game.rs`, Session and library wiring; none are changed here.

The source's post-command wrapper uses this synchronization for eligible Town commands beyond just C29/C483. This candidate preserves the current host admission/command coverage, and supplies the common c1 packet batch. It does not claim that unrelated asset commands have newly acquired complete core business support. The same-skill delta is checked against original SwitchPacket on real observed states; the old C18 core gate retains its prior evidence range.

Existing Rust full-snapshot producers outside the new C1421/TownReady APIs include `avatar_option_change.rs:597`, `career_preview.rs:291`, `career_change.rs:326`, `room_loading.rs:302/346`, `texture_ordinary.rs:532`, and `town_entry.rs:513/866`. The optional common publisher adapter covers their legacy wire shape without rewriting their old pinned planners. `main_bag_moves.rs:978` and `ordinary_gear_wear.rs:525` use `change_packet`; the adapter changes only their full N1361 branch, retaining actual N1360 deltas. These sites are a static integration inventory, not newly executed whole-feature claims.

## Original-source focused proof

New isolated project: `tools/csharp-switch-c1-oracle/Oracle.csproj`. It registers the original application's code-page provider and calls original DispatchAsync for all 17 steps. The role comes from original CreateCharacter with job 0, grow 1, and original AddExp to level 35. The source asserts skill 38 is optional/unlearned, learns it through C29, and uses C1421 to select then bind the actual worn starter weapon. No qualification flags or skill ranks are written into fixture JSON.

Cases cover initial/restored C4, selection, binding, repeated binding, malformed body, clearing/reselecting a skill, a real rollback trigger, reset/repeated reset, relearn, refund, rejected refund and final relearn. Source captures all command frames, before/after physical SQL and actual active loadouts. There are 22 full snapshots. Five separate actual Dispatch send-failure cases compare the exact rejected-command prefix and zero SQL. Another 43 original SwitchPacket examples exercise all 38 selectors, empty and maximum skills, first duplicate and an unlisted target.

Exact ignored tests, registered by the new precise-branch workflow:

1. `actual_csharp_c1_switch_full_and_change_sequences`: 43 original full bodies, 17 real command switch sequences, 22 snapshots, original delta comparisons.
2. `actual_csharp_c1_switch_commands_sql_and_send_prefixes`: 7 actual C1421 cases, 4 saves, original no-op/rejection/rollback, 7 post-core suffixes without extra writes, and all 5 actual Source failed-send prefixes. Physical accounts, character state/header, world revision/globals and documents are checked against Source.
3. `actual_native_c1_switch_sequences_tcp`: all 17 actual requests using Source login bytes and initial physical rows. C4 compares only the switch substream and successful selection ACK (not the entire C4 migration); C1421/C29/C483 compare their entire observed command frames, core saved switch/skills/SP fields and actual revision delta. Checksums, wire sequences and read-only C637 command completion barriers remain enforced.

Workflow `.github/workflows/rust-native-switch-c1.yml` triggers only `feat/prd-resume-switch-c1-20261229`, pins c1, and retains runner-private raw fixtures/logs. Only the aggregate integrity receipt and Actions formatting patch are uploaded. Environments: `CSHARP_SWITCH_C1_JSON`, `CN100_MYSQL_CONNECTION` with source prefix `dnf100_switch_c1_source_`, `RUST_SWITCH_C1_DATABASE` with `dnf100_switch_c1_rust_`, `RUST_SWITCH_C1_TCP_DATABASE` with `dnf100_switch_c1_tcp_`, temporary `CN100_SYNTHETIC_LOGIN_SECRET`, and `RUST_AUTH_TEST_PASSWORD`.

The workflow explicitly checks these full markers:

```
CSHARP_SWITCH_C1_PASS full=43 steps=17 faults=5 targets=38 clear-replay=true actual-dispatch=true
NATIVE_SWITCH_C1_PROJECTION_PASS full=43 steps=17 snapshots=22 targets=38 clear-replay=true legacy-encoder-preserved=true
NATIVE_SWITCH_C1_SQL_PASS commands=7 writes=4 suffixes=7 send-failures=5 ack-before-replay=true unchanged=true rollback=true
NATIVE_SWITCH_C1_TCP_PASS commands=17 c4=2 c1421=7 suffixes=7 targets=38 repeat=true rollback=true
```

The new focused tests are candidates pending actual Actions execution and controller wiring; no completed end-to-end claim is made here.
