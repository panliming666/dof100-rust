# Source projection binary mapping

This manifest was reviewed against Rust tree `1b899dda0dc4d4b7c14eab2a34bb6a52e7a59365` and the pinned original C# source `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`. It maps `CSHARP_AUTH_SOURCE_JSON` by Cargo integration-test binary, not by a single selected function.

The current [full workflow](../../.github/workflows/rust-native-host.yml) contains **121 exact invocations across 61 binaries**. The manifest covers those binaries, the existing focused `ordinary3_card_dispatch_transaction` consumer, and the separately reviewed daily consumer added below: **63 entries, 59 project and 4 full**. The full workflow itself is unchanged. A count here is a static inventory, not an execution result.

A later read-only delta review against candidate `e9094edd6a3b8aff9cb9ae9da18fc22be7d23be3` found **126 full-workflow invocations across the same 62 mapped binaries**. Its added stale-roster test reads `SelectionWarm.StaleCases`; retaining the whole `SelectionWarm` value already includes that evidence. The changed combat/card/selection consumer files add no new direct Game property beyond this map. No field-level pruning is introduced for that candidate.

The additional `daily_session` entry was read from `88412f79f029612b3aebfeb9c575228bbea8625f`, independently of this tree's source/workflow baseline. Its two new exact functions read the whole `DailySession` family, whose later nested case expansion needs no map edit. The file also imports `selection_packets.rs` as a test module; the entry retains that module's four-family union too. The daily production code and workflow are not copied into this tree.

## Contract and retained evidence

[binary-map.json](binary-map.json) uses:

```json
{
  "schema": 1,
  "source_commit": "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
  "binaries": {
    "example": {
      "mode": "project",
      "game_keys": ["InitialAccount", "SomeOriginalFamily"],
      "top_level_keys": []
    },
    "broad_harness": {
      "mode": "full",
      "reason": "Explicit reason for retaining the original full file."
    }
  }
}
```

For `project`, every named `Game` property is retained in full. All Cases, Stages, Commands, Frames, Captures, nested states, raw `StateJson` strings, SQL observations, and failure evidence inside those properties remain unchanged. Projection changes the outer envelope only. It must copy the original UTF-8 value spans rather than parse and reserialize selected values. No assertions or expected business values are reconstructed.

`top_level_keys` names only direct non-`Game` Source properties. All modular entries currently need only their listed `Game` values, so these arrays are empty. `Game` must not appear in `top_level_keys`; a harness requiring the complete Game object uses an explicit `full` entry.

The four `full` entries are `auth`, `game`, `roles`, and `town_rest_host`. They retain the original Source file, with no rewritten envelope. The first three are broad account/role/continuous protocol harnesses. The real TCP town-rest host harness is intentionally conservative in this first mapping.

An unknown binary, duplicate manifest key, unsupported mode, or missing required Source property is an error. There is no automatic full-file fallback, empty-array substitution, omission of required fields, or test skipping. New consumers require an explicit manifest review. An older Actions artifact missing a newly required field must fail rather than be relabelled as current evidence.

The Source commit and measured artifact's Rust commit must be recorded separately. This manifest pins C# semantics; it does not claim an older full artifact contains every field added by the reviewed Rust tree. The projection tool's input/output hashes and per-value byte measurements provide the artifact chain. Measured sizes belong to that tool's report, not to this static map.

## Dependency review

The union includes every function in each binary, even when the current full workflow selects only some of its ignored tests. A later `--exact` invocation in the same binary must not receive a smaller, single-function fixture.

Three nonliteral Game-key sites were traced to their complete caller sets:

- [tutorial_combat.rs](../../apps/native-host/tests/tutorial_combat.rs): `compare_legacy_cases(source_key, ...)` is called with `TutorialAdvanced` and `TutorialAccepted`. Both join the direct Growth, Gold, Completion, Combat and InitialAccount dependencies.
- [tutorial_life_transaction.rs](../../apps/native-host/tests/tutorial_life_transaction.rs): the `family` loop selects `TutorialDeath` and `TutorialRevival`, plus its direct `InitialAccount`.
- [room_session_transaction.rs](../../apps/native-host/tests/room_session_transaction.rs): the `name` loop selects `TutorialFinish` and `TutorialBossCheck`, in addition to the room, movement, completion and gold families read earlier.

The only complete `Game` root alias is in [game.rs](../../apps/native-host/tests/game.rs), which is explicitly full. [auth.rs](../../apps/native-host/tests/auth.rs) consumes top-level account/password/clock/operation/world fields. [roles.rs](../../apps/native-host/tests/roles.rs) consumes broad top-level catalogs and Game families. Both are full rather than a guessed partial envelope.

Three test-source inclusions enlarge the binary union:

- [selection_session_transaction.rs](../../apps/native-host/tests/selection_session_transaction.rs) imports `selection_packets.rs` using `#[path]`. Its binary therefore retains SelectionFailures, SelectionMutations, SelectionPackets, SelectionTransport and SelectionWarm. Imported packet tests remain genuine consumers even if a selected SQL function reads fewer keys.
- [ordinary3_card_dispatch_transaction.rs](../../apps/native-host/tests/ordinary3_card_dispatch_transaction.rs) uses `include!("ordinary3_card_session_transaction.rs")`. Its union retains InitialAccount, OrdinaryThreeCardClaim, OrdinaryThreeCardFlow, OrdinaryThreeCardNetwork, and OrdinaryThreeCardUi. The exact full-dispatch test remains unchanged; the new `host_tcp::actual_source_ordinary_three_cards_native_tcp_and_idle` reads the pinned source draw pools and pre-C4 native SQL fixture.
- `daily_session.rs` at commit `88412f79f029612b3aebfeb9c575228bbea8625f` imports `selection_packets.rs` using `#[path]`. Its complete binary therefore retains DailySession, SelectionFailures, SelectionMutations, SelectionPackets and SelectionWarm.

The other `#[path]` helpers are `support/appearance.rs`, `support/entry_frame.rs` (which itself imports appearance), and `support/native_world.rs`. They operate on caller-supplied packet/state values and do not open Source files or select more Game properties. No production module under `apps/native-host/src`, `crates/domain/src`, or `crates/wire/src` reads either Source evidence environment variable.

Two binaries also open the independent `CSHARP_ENTRY_METADATA_JSON` input:

- `selection_story_hunt` reads its `StoryHunt` property.
- `premium_state` reads its `Premium` property.

That metadata file and environment variable are outside this Source projection and must remain intact. Those names must not be mistaken for top-level fields of `CSHARP_AUTH_SOURCE_JSON`.

## Complete binary map

The exact-count column inventories the unchanged full workflow at the reviewed revision. A zero means the binary exists and is consumed by the focused extension, not that its functions were skipped or removed. Current full-workflow scheduling is not expanded by this manifest.

| Binary source | Full workflow exact count | Mode | Required Game values / full input | Review note |
| --- | ---: | --- | --- | --- |
| [`account_cargo`](../../apps/native-host/tests/account_cargo.rs) | 1 | project | `AccountCargo` | Complete literal Game-key union for every function in this binary. |
| [`adventure_session`](../../apps/native-host/tests/adventure_session.rs) | 1 | project | `InitialAccount`, `TutorialAccepted`, `TutorialAdvanced`, `TutorialNetworkChains` | Reads three tutorial dispatch families; support/native_world normalizes only values supplied by the test. |
| [`auth`](../../apps/native-host/tests/auth.rs) | 1 | full | complete original Source | Original HTTP/TCP authentication and top-level native state. |
| [`cargo_period`](../../apps/native-host/tests/cargo_period.rs) | 2 | project | `CargoPeriods` | Complete literal Game-key union for every function in this binary. |
| [`completion_projection`](../../apps/native-host/tests/completion_projection.rs) | 1 | project | `CompletionProjection`, `InitialAccount` | Complete literal Game-key union for every function in this binary. |
| [`completion_projection_transaction`](../../apps/native-host/tests/completion_projection_transaction.rs) | 1 | project | `CompletionProjection`, `InitialAccount` | Complete literal Game-key union for every function in this binary. |
| `daily_session` (88412f79) | 0 | project | `DailySession`, `SelectionFailures`, `SelectionMutations`, `SelectionPackets`, `SelectionWarm` | Two new daily exact functions plus the imported selection_packets test module; pending independent root integration. |
| [`elite_deployment`](../../apps/native-host/tests/elite_deployment.rs) | 2 | project | `EliteDeployment` | Complete literal Game-key union for every function in this binary. |
| [`elite_loading`](../../apps/native-host/tests/elite_loading.rs) | 4 | project | `EliteLoading` | Complete literal Game-key union for every function in this binary. |
| [`game`](../../apps/native-host/tests/game.rs) | 1 | full | complete original Source | Full continuous HTTP/TCP entry and town-history harness aliases the Game root. |
| [`journey`](../../apps/native-host/tests/journey.rs) | 3 | project | `Journey`, `JourneyPickup`, `JourneyProjection` | Complete literal Game-key union for every function in this binary. |
| [`journey_transaction`](../../apps/native-host/tests/journey_transaction.rs) | 3 | project | `InitialAccount`, `Journey`, `JourneyCardHandoff`, `JourneyProjection` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_auction_restore`](../../apps/native-host/tests/ordinary3_auction_restore.rs) | 1 | project | `InitialAccount`, `JourneyRestore` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_card_dispatch_transaction`](../../apps/native-host/tests/ordinary3_card_dispatch_transaction.rs) | 0 | project | `InitialAccount`, `OrdinaryThreeCardClaim`, `OrdinaryThreeCardFlow`, `OrdinaryThreeCardNetwork`, `OrdinaryThreeCardUi` | Includes ordinary3_card_session_transaction.rs; union retains Claim and Flow plus TCP draw pools and entry seeds. |
| [`ordinary3_card_session_transaction`](../../apps/native-host/tests/ordinary3_card_session_transaction.rs) | 2 | project | `InitialAccount`, `OrdinaryThreeCardClaim`, `OrdinaryThreeCardFlow` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_cards`](../../apps/native-host/tests/ordinary3_cards.rs) | 7 | project | `InitialAccount`, `OrdinaryThreeCardClaim`, `OrdinaryThreeCardCycle`, `OrdinaryThreeCardFlow`, `OrdinaryThreeCardSelection` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_combat`](../../apps/native-host/tests/ordinary3_combat.rs) | 2 | project | `InitialAccount`, `OrdinaryThreeCombat`, `OrdinaryThreeCombatFlow` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_entry`](../../apps/native-host/tests/ordinary3_entry.rs) | 1 | project | `InitialAccount`, `TownMovement` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_exit`](../../apps/native-host/tests/ordinary3_exit.rs) | 1 | project | `InitialAccount`, `OrdinaryThreeExit` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_exit_transaction`](../../apps/native-host/tests/ordinary3_exit_transaction.rs) | 1 | project | `InitialAccount`, `OrdinaryThreeExit` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_guards`](../../apps/native-host/tests/ordinary3_guards.rs) | 1 | project | `InitialAccount`, `OrdinaryThreeCombat`, `OrdinaryThreeNetworkGuards` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_network`](../../apps/native-host/tests/ordinary3_network.rs) | 4 | project | `InitialAccount`, `OrdinaryThreeCombat`, `OrdinaryThreeNetwork`, `OrdinaryThreeNetworkFailures`, `OrdinaryThreePickupLoadFailures`, `OrdinaryThreePickupNetworkFailures` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_object`](../../apps/native-host/tests/ordinary3_object.rs) | 1 | project | `InitialAccount`, `OrdinaryThreeObject` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_pickup`](../../apps/native-host/tests/ordinary3_pickup.rs) | 1 | project | `InitialAccount`, `OrdinaryThreePickup` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_room`](../../apps/native-host/tests/ordinary3_room.rs) | 1 | project | `OrdinaryThreeRoom` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_session_transaction`](../../apps/native-host/tests/ordinary3_session_transaction.rs) | 4 | project | `InitialAccount`, `OrdinaryThreeCombat`, `OrdinaryThreeNetwork`, `OrdinaryThreeNetworkFailures`, `OrdinaryThreePickupLoadFailures`, `OrdinaryThreePickupNetworkFailures`, `OrdinaryThreePickupSelectedBoundaries`, `OrdinaryThreePublishFailures`, `OrdinaryThreeReceipt`, `OrdinaryThreeSelectedBoundaries` | Includes all current combat/pickup/publish/receipt functions, even those not yet in full.yml. |
| [`ordinary3_settlement`](../../apps/native-host/tests/ordinary3_settlement.rs) | 3 | project | `InitialAccount`, `OrdinaryThreeCardUi`, `OrdinaryThreeSettlementFlow` | Complete literal Game-key union for every function in this binary. |
| [`ordinary3_settlement_transaction`](../../apps/native-host/tests/ordinary3_settlement_transaction.rs) | 3 | project | `InitialAccount`, `OrdinaryThreeCardUi`, `OrdinaryThreeSettlementFlow`, `OrdinaryThreeSettlementPublishFailures` | Complete literal Game-key union for every function in this binary. |
| [`personal_cargo`](../../apps/native-host/tests/personal_cargo.rs) | 1 | project | `PersonalCargo` | Complete literal Game-key union for every function in this binary. |
| [`premium_state`](../../apps/native-host/tests/premium_state.rs) | 2 | project | `PremiumState` | CSHARP_ENTRY_METADATA_JSON.Premium is a separate unchanged input, not a root Source key. |
| [`roles`](../../apps/native-host/tests/roles.rs) | 1 | full | complete original Source | Broad top-level and Game/catalog families kept as the original file. |
| [`room_loading`](../../apps/native-host/tests/room_loading.rs) | 1 | project | `RoomLoading` | Complete literal Game-key union for every function in this binary. |
| [`room_session_transaction`](../../apps/native-host/tests/room_session_transaction.rs) | 1 | project | `InitialAccount`, `OrdinaryThreeRoom`, `RoomLoading`, `TownExit`, `TownMovement`, `TutorialBossCheck`, `TutorialCompletion`, `TutorialFinish`, `TutorialGold` | Dynamic name loop additionally reads TutorialFinish and TutorialBossCheck. |
| [`room_transition`](../../apps/native-host/tests/room_transition.rs) | 1 | project | `RoomTransition` | Complete literal Game-key union for every function in this binary. |
| [`selection_accepted`](../../apps/native-host/tests/selection_accepted.rs) | 2 | project | `SelectionAccepted` | Complete literal Game-key union for every function in this binary. |
| [`selection_allowance`](../../apps/native-host/tests/selection_allowance.rs) | 1 | project | `SelectionAllowance` | Complete literal Game-key union for every function in this binary. |
| [`selection_fragments`](../../apps/native-host/tests/selection_fragments.rs) | 1 | project | `SelectionFragments` | Complete literal Game-key union for every function in this binary. |
| [`selection_mutations`](../../apps/native-host/tests/selection_mutations.rs) | 2 | project | `SelectionMutations` | Complete literal Game-key union for every function in this binary. |
| [`selection_packets`](../../apps/native-host/tests/selection_packets.rs) | 5 | project | `SelectionFailures`, `SelectionMutations`, `SelectionPackets`, `SelectionWarm` | All functions include normal/fixed/cached/failure/Warm packet families. |
| [`selection_session_transaction`](../../apps/native-host/tests/selection_session_transaction.rs) | 3 | project | `SelectionFailures`, `SelectionMutations`, `SelectionPackets`, `SelectionTransport`, `SelectionWarm` | #[path] selection_packets.rs imports that whole test module; union additionally retains SelectionMutations. |
| [`selection_story_hunt`](../../apps/native-host/tests/selection_story_hunt.rs) | 2 | project | `SelectionStoryHunt` | CSHARP_ENTRY_METADATA_JSON.StoryHunt is a separate unchanged input, not a root Source key. |
| [`selection_switch`](../../apps/native-host/tests/selection_switch.rs) | 8 | project | `SelectionFixedShape`, `SelectionSwitch` | Complete literal Game-key union for every function in this binary. |
| [`selection_sync`](../../apps/native-host/tests/selection_sync.rs) | 2 | project | `SelectionSync` | Complete literal Game-key union for every function in this binary. |
| [`selection_transaction`](../../apps/native-host/tests/selection_transaction.rs) | 1 | project | `SelectionFixedShape`, `SelectionMutations` | Complete literal Game-key union for every function in this binary. |
| [`skill_switch_projection`](../../apps/native-host/tests/skill_switch_projection.rs) | 2 | project | `SkillSwitch` | Complete literal Game-key union for every function in this binary. |
| [`social_state`](../../apps/native-host/tests/social_state.rs) | 1 | project | `SocialState` | Complete literal Game-key union for every function in this binary. |
| [`switch_loading`](../../apps/native-host/tests/switch_loading.rs) | 1 | project | `SwitchLoading` | Complete literal Game-key union for every function in this binary. |
| [`town_exit`](../../apps/native-host/tests/town_exit.rs) | 1 | project | `InitialAccount`, `TownExit` | Complete literal Game-key union for every function in this binary. |
| [`town_movement`](../../apps/native-host/tests/town_movement.rs) | 1 | project | `InitialAccount`, `TownMovement` | Complete literal Game-key union for every function in this binary. |
| [`town_rest`](../../apps/native-host/tests/town_rest.rs) | 4 | project | `InitialAccount`, `TownRest`, `TownRestClock`, `TownRestNetwork` | Complete literal Game-key union for every function in this binary. |
| [`town_rest_host`](../../apps/native-host/tests/town_rest_host.rs) | 1 | full | complete original Source | Conservative full-file path for the real TCP host lifecycle. |
| [`town_rest_selection_sessions`](../../apps/native-host/tests/town_rest_selection_sessions.rs) | 1 | project | `InitialAccount`, `TownRestSelectionSessions` | Complete literal Game-key union for every function in this binary. |
| [`town_rest_session`](../../apps/native-host/tests/town_rest_session.rs) | 2 | project | `InitialAccount`, `OrdinaryThreeExit`, `TownRest`, `TownRestExitReadiness` | Complete literal Game-key union for every function in this binary. |
| [`town_rest_transaction`](../../apps/native-host/tests/town_rest_transaction.rs) | 3 | project | `InitialAccount`, `TownRest`, `TownRestNetwork`, `TownRestSelectionSessions` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_advanced_network`](../../apps/native-host/tests/tutorial_advanced_network.rs) | 1 | project | `InitialAccount`, `TutorialAdvancedNetwork` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_bootstrap`](../../apps/native-host/tests/tutorial_bootstrap.rs) | 1 | project | `InitialAccount`, `TutorialBootstrap` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_bootstrap_transaction`](../../apps/native-host/tests/tutorial_bootstrap_transaction.rs) | 1 | project | `InitialAccount`, `TutorialBootstrap` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_combat`](../../apps/native-host/tests/tutorial_combat.rs) | 6 | project | `InitialAccount`, `TutorialAccepted`, `TutorialAdvanced`, `TutorialCombat`, `TutorialCompletion`, `TutorialGold`, `TutorialGrowth` | compare_legacy_cases(source_key) additionally selects TutorialAdvanced and TutorialAccepted. |
| [`tutorial_finish`](../../apps/native-host/tests/tutorial_finish.rs) | 2 | project | `TutorialBossCheck`, `TutorialFinish` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_flags`](../../apps/native-host/tests/tutorial_flags.rs) | 1 | project | `TutorialFlags` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_life`](../../apps/native-host/tests/tutorial_life.rs) | 3 | project | `TutorialDeath`, `TutorialLifeNetwork`, `TutorialRevival` | Complete literal Game-key union for every function in this binary. |
| [`tutorial_life_transaction`](../../apps/native-host/tests/tutorial_life_transaction.rs) | 1 | project | `InitialAccount`, `TutorialDeath`, `TutorialRevival` | Dynamic family loop selects TutorialDeath and TutorialRevival. |
| [`tutorial_transaction`](../../apps/native-host/tests/tutorial_transaction.rs) | 1 | project | `InitialAccount`, `TutorialFlags` | Complete literal Game-key union for every function in this binary. |

## Integration and verification boundary

Generate a projection once per binary from the same complete Source produced for the exact Rust commit under test. Reuse that binary's path for each of its exact invocations. Preserve `CSHARP_ENTRY_METADATA_JSON`, database environment variables, packet/state assertions, the original Source log markers, and the full gate's required status. The tool must report the original input path for `full` entries rather than write a reduced substitute.

This mapping introduces no workflow wiring and changes no business code, Oracle, fixture case, or acceptance assertion. Local work was limited to reading source/workflow text and writing this manifest/document. Projection execution, schema validation, hash verification and test execution remain for the authorized Actions work.
