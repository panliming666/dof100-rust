# C1 title bead integration

The candidate targets `FreshRoot` dev `c1a8d2be81b08db83ca07f8595bc9188253f1f09` and Rust base `6b24e467`. It implements the 32 `TitleRolls` materials `490710808..490710839` on the two original titles `400330435` and `400330436`. Other direct beads retain their existing delivery status. Source PRD R-008 describes the older pet branch; this new higher-priority title branch does not complete all pet or enchanter operations.

## Source operations

- `JourneyBeads.cs:129`, `TryJourneyBeadAsync`: C272 first attempts a held direct bead before `PetBeads.cs:35` enters ordinary pet enchantment. Unsupported shape, no Selected, or no recognized held title material returns to that existing fallback. A recognized title request requires CurrentPlayer, Town, zero reserved context, original supply availability, and a ready cooldown.
- `JourneyBeads.cs:71`, `ApplyJourneyBead`: validate the unique source and target, source slot category and locks, title identity, worn slot mapping, enchantability and existing craft record; consume one, clear a spent source position, draw a weighted option, preserve the original raw craft object and unknown fields, verify the resulting typed record, then commit. Card zero permits drawing the same option again.
- `GameServer.cs`, C44 stackable use: the same held material opens the target window without consumption or SQL. The extended request may open a locked material; compact normalization rejects it. A long request may open in Dungeon; the subsequent C272 still requires Town. Instance and supplied/derived code are retained in ACK44, then the unchanged material receives N14.
- `CharStore.AccountCargoItems.cs:66`, `Packets.ApplyCraftAttributes`: when the matching record has `EnchantCard == 0` and both title values nonzero, Core153 receives `TitleTable` at bytes 97..99 and `TitleOption` at 99..101. Other existing attributes and raw legacy records remain intact.

## Host integration contract

Register `pub mod title_bead;`. The implementation deliberately leaves shared `game.rs` and `lib.rs` to the main integration owner.

For C272, derive the held material from the cached logical Selected view using the original effective inventory. Supply `Context` with the current-owner check, phase, trusted Unix seconds, trusted monotonic tick captured for this request, `PotionReadyAt[-item]`, and trusted supply availability. All 32 pinned materials have original Event 0. Pass the cached hidden fixed-material revision to `execute`; it checks raw physical and hidden authority after the draw. `None` means continue the original pet handler. A handled rejection is published through the returned outcome.

On success, before calling `publish`, adopt the saved physical character, saved owner snapshot, current-ID physical roster authority, current roster entry and accepted quests. Adopt `ready_at` even when the original cooldown is zero. Preserve sibling authority tokens, and preserve every token on rejection or save failure. The source logical projection is an outgoing/read view; it must not become the stored physical row. `publish` lazily sends ordered bag N14 deltas, worn N14 when applicable, ACK272, then worn detailed actor N2. The actor callback must use the real session context. A publication failure retains the already completed save and adopted runtime state.

For C44, call `open_dialog` in the existing adjustment-window chain. When `apply_selected` is true, apply the same cached Selected to its current roster entry/accepted cache without SQL or an authority refresh. `publish_open` sends ACK44 before lazily rendering N14. The ordinary C44 wrapper's other service, ownership and unsupported-feature guards remain in force.

## Input provenance and checks

The pinned resource `title-bead-catalog.json` is the exact metadata file from Actions `52502052325`, artifact `18136796111`, SHA256 `4502a05cf9654855ed3def88295b06a35519e35dc769221ef89871e31cb6fe4e`. It contains original mappings, weighted groups, target predicates and projection inputs. Zero-weight groups still advance the original option ordinal. Production entropy comes from `TrustedLootRandom`; request fields never provide a draw.

The dedicated `rust-native-title-bead.yml` pins C1 independently and executes only in Actions:

- `title_craft`: legacy zero-field compatibility; exact original 16 Core153 projections; eight original reparsed craft-record equality cases, including unchanged titles and array reference behavior.
- `title_bead`: every roll in all 32 original weighted domains, with invalid boundary rolls rejected.
- `actual_csharp_title_bead_sql_and_publication`: original `DispatchCoreAsync` supplies 79 request cases, including all 32 tables, two titles, bag/worn, source order, locks, malformed requests, cooldown bounds, stale raw/hidden authority, SQL failure, positive fixed materials, C44 and original pet fallback. SQL rows, globals/revision, logical Selected, roster and packets are compared.
- Its additional 18 source publication cases inject real original `WriteAsync` failures for every bag/worn/window send in zero and positive fixed-pool views. Native publisher callbacks compare SQL, cache and complete attempted/sent packet prefixes. Source TransportFailed is asserted. These are source/publisher component failure proofs, rather than a claim of 18 native socket transport-failure tests.
- Two real native TCP sessions exercise opening, world-trigger failure, title use, empty-source repeat, C7 and reselection with persisted title Core153 fields. A C637 barrier establishes request completion. Independent production RNG may select a different valid original option; only that exact original u16 option field is adapted after validating its original weighted band. All remaining compared response bytes stay strict. Reselection asserts persistence and title inventory fields; this is not a replacement for full C4 packet-family regression.

For SQL comparison, a representative roll inside the original observed option band reconstructs the source outcome. It does not recover or claim the original hidden random value. The original same-option craft-change predicate is separately checked without altering Source RNG. The dedicated public artifact contains only metadata; synthetic accounts, SQL snapshots, secrets, packet fixtures and raw logs remain temporary and private.

All local verification for these commits is static reading and `git diff --check`. Compilation, formatting, Clippy, original execution, SQL and native TCP remain pending the main owner's Actions run and production wiring.
