# fd72 C19 custody replay supplement

Scope: PR391 MythLight 490023249 main/personal/account moves plus the already delivered PR390 account boxes 490710858, 490711115 and 490711030. This is an additional restoration/publication boundary, not a complete C19 or complete C4 claim. The historical 43 store cases and 12 TCP cases remain unchanged.

## Source boundaries

Pinned original: fd72e69992bcdf9cf46257469944832420df8a28.

- GameServer.cs general C19 success: ACK19, main N13, ReplayBagProtection, remaining replies.
- General-main rejection uses a manually constructed main N13/worn resync and does **not** replay locks. An oversized main request may send FAIL only.
- GameServer.PersonalCargo.cs / CharStore.AccountCargoItems.cs success use SendItemMain13Async before warehouse N13. Its main N13 is immediately followed by ReplayBagProtection.
- GameServer.CargoCountResync.cs personal/account oversized rejection adopts the fresh role, then FAIL/main N13/replay/warehouse N13. There is no save.
- WithInventory sorts the full bag by slot. A prior Commit can nevertheless return an unsorted Updated cached row when its fixed-material token is unchanged. ReplaceFixedRows preserves that raw cached row at equal counts. Requested authority must preserve this old input while verifying the exact stripped physical state.
- Withdrawal plus a remaining 8474 craft record with string Type is genuinely reachable through the original Commit + ApplyTicketRow. Original C19 commits, sends ACK19, then the main getter throws InvalidOperationException. This supplement preserves that exact boundary; the malformed record is not rewritten to manufacture admission.

## Production

`custody_replay::after_main` calls the sole `bag_protection_replay::replay` reader at the actual per-frame send point. It recognizes only uncompressed class0/op13/body[0]==0, and only main success or the explicit storage routes. It does not treat list12 warehouse packets as main packets. The reader preserves aliases, original key order, ignored values, and lazy errors.

Requested APIs return prepared state, the successfully constructed packet prefix, and a deferred publication error. Historical execute APIs retain their prior error behavior through a bridge. CommitOutcomeUnknown remains distinct. The host adopts the committed prepared state before emitting ACK, writes/replays each frame, then propagates any later getter error.

Trusted RequestedRoster is required for the additional positive-pool cached-shape inverse. Selected raw bytes must equal that witness; owner/role/hidden revision must match. Fixed counts and canonical fixed rows are validated, then removing those rows must yield the current SQL StateJson byte-for-byte. No Value-equivalent whitespace, altered nonfixed row, changed unknown field, or new token is substituted for the raw CAS input. Old role headers retain the original source semantics.

The UniqueAvatar default JSON string formatter is moved, unchanged, into the single crate-internal `source_state_json::state` module. UniqueAvatar retains an alias. Requested/fd72 confirmed-box final physical saves and positive runtime projections reuse it; previous CAS input is untouched. Numeric formatting is unchanged.

## Independent source proof and commands

New `tools/csharp-custody-replay-oracle` references the already built fd72 original assembly. `custody-replay-source.ps1` defaults to Plan, verifies original fixture/assembly hashes and source pin, and uses an isolated database/user. It does not rebuild FreshRoot or rerun the original 43/12 source set.

Source marker: `CSHARP_FD72_CUSTODY_REPLAY_PASS cases=17 normal=13 getter=2 io=2`.

Source17 producer: 26ed23a3a86395a718c8c9e40a5fdcf2c799e3e2.
Source SHA256: ba70657837ddf623714e7f88fb502aae7d69a7fda843846f6541ab57ed72cf36.

Native exact tests (same fixture):

- `--test custody_replay actual_fd72_custody_replay_sql_prefixes`: 17 cases, 10 commits, 2 committed getter faults, 2 send faults, 86 exact prefix frames; complete role raw strings, world, all accounts, documents, Selected and hidden authority.
- `--test custody_replay_tcp actual_fd72_custody_replay_native_tcp`: real HTTP proof, 585/8/C4/637 setup, then 13 real C19 commands/80 exact frames/6 commits. Includes successful and rejected main, successful/oversized personal and account, and all three boxes successful/oversized. C637 is the real command completion barrier. The full C4 setup packets are intentionally outside this assertion scope. Getter and injected transport failures are SQL/callback tests, not real TCP fault claims.

`custody-replay-native.ps1` verifies both frozen source hashes, defaults to Plan, creates only its uniquely named isolated Rust schema/user, runs both exact tests, and cleans owned resources. It does not rebuild Source. Private synthetic identity/proof and raw logs stay outside the repository.

Old PR391 source43/12 remains reusable at SHA256 074d8a4171179f62549c109fcd090fe398438f401be952f433aaa793f4fac815. New17 is independent. No PVF edits, account qualifications, rewards, item classifications, or historical source pins are changed.
