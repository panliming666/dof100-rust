# C331 signed legacy command replacement

Base Rust dev `b520b2a4319c27ca104b880402771f86e96f889a`; Source c1 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`. Scope: PRD R-133 / F-150, replacement and clearing of a canonical signed-32-bit legacy command dictionary. C30 is revival-coin refill and C31 is quest acceptance; neither is newly implemented here. C28, C29, C778 and C1421 retain their existing scope.

Original `GameServer.SkillCommands.cs:26..32` reads `Dictionary<int,byte[]>`. In `SaveSkillCommands:35..62`, every old entry participates in the count/equality test before a complete replacement. Negative and zero detached keys do not appear in N19, but removing them is a real save. The original handler `:79..90` emits only ACK331; it does not refresh N19 while the client is applying the command map.

Rust's display reader already accepts signed keys and ignores nonpositive keys. Its replacement reader instead used `BTreeMap<u32,...>`, so an admitted negative-key archive could render N19 and then fail parsing on a valid C331 replacement/clear. The production change keeps signed i32 keys in the previous map and in the positive submitted-map comparison. New wire IDs remain the existing nonzero u16 IDs, and the existing legal sequence, known/learned-skill, phase, ownership, raw state, material token, storage and failure checks stay in place. The old 68-pinned tests and source pins are untouched.

The Source project `tools/csharp-skill-command-legacy-oracle` creates each account/role through original APIs, preserves every original qualification and learned skill, and only supplies the legacy `skill_commands` data field through original CommitCharacterState. Each case enters with actual original C4. Dungeon and unselected cases use actual C120/C7. The selected command skill comes from the role's actual positive learned skills. No skill ranks, completed quests or access flags are fabricated.

The 20 observations cover negative-only maps, negative plus visible command, i32 minimum/maximum, zero plus negative keys, positive unchanged maps, repeated clear/replacement, invalid length/terminal/duplicate IDs, rejected save followed by a successful retry, Dungeon edits, C7 rejection and an actual ACK-send failure after commit/adoption. Expected aggregate: 9 writes, 5 rejected commands, one failed send. These are scoped legacy data cases, not a claim that every unusual JSON value/key spelling is newly admitted.

The existing C331 host directly uses the corrected planner, so no `game.rs`, library registration or shared save primitive change is required. Other outstanding C28/C331 questions (header-only CAS and adopting unrelated cached roster rows) remain separate work, with their existing admission and behavior preserved in this candidate.

## Focused gates

- Source input env `CN100_MYSQL_CONNECTION`: loopback 127.0.0.1:33360, user cn100_audit, digit-suffixed database prefix `dnf100_skill_command_legacy_source_`. Synthetic secret `CN100_SYNTHETIC_LOGIN_SECRET` is the existing temporary 32-hex fixture secret. Oracle takes one explicit output JSON path.
- Rust input `CSHARP_SKILL_COMMAND_LEGACY_JSON` is bounded to 64 MiB. Databases are `RUST_SKILL_COMMAND_LEGACY_DATABASE` (prefix `dnf100_skill_command_legacy_rust_`) and `RUST_SKILL_COMMAND_LEGACY_TCP_DATABASE` (prefix `dnf100_skill_command_legacy_tcp_`), using `RUST_AUTH_TEST_PASSWORD`.
- `actual_csharp_signed_command_replacement_sql_and_ack_failure` in target `skill_command_legacy`: exact ACK/count, full accounts/characters/world/documents, Source Selected and before/after N19, exact-byte zero-write paths, rollback and committed/adopted state before failed ACK.
- `actual_native_signed_command_replacement_tcp`: 19 real requests across 13 source-qualified owners, actual C4, before/after N19 via original C485 request, no mid-edit N19, repeat/retry, exact ACK bytes and world revision delta, all other role fields and assets/globals conserved, plus 11 C7/C4 rereads. C4 is a prerequisite here; its full packet/migration acceptance is not claimed. C637 barriers, packet checksum and sequence checks are enforced.
- New workflow `rust-native-skill-command-legacy.yml` triggers only `feat/prd-skill-command-legacy-20261229`. Raw Source inputs/frames/login bytes and logs stay runner-private; existing aggregate integrity reporting and cleanup are reused.

Markers:

```
CSHARP_SKILL_COMMAND_LEGACY_PASS cases=20 writes=9 rejected=5 send-failures=1 original-c4=true signed-keys=true
NATIVE_SKILL_COMMAND_LEGACY_SQL_PASS cases=20 writes=9 rejected=5 send-failures=1 signed-keys=true conserved=true
NATIVE_SKILL_COMMAND_LEGACY_TCP_PASS owners=13 requests=19 reselect=11 signed-keys=true repeats=true rollback=true
```

Local Rust 1.88 formatting and strict Clippy for the new target passed using its own `local-env/target-skill-command-legacy`. Source/SQL/TCP execution is still pending controller verification; creating the gates does not establish business acceptance.
