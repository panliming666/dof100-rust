# Focused source parity delivery

## Latest increment: existing daily pre-command service

Worktree `D:/dnf/rust-parity-audit/parallel-ci-daily`, branch
`integration/parallel-ci-daily-20261227`, is based on coordinator commit
`88412f79f029612b3aebfeb9c575228bbea8625f`. This next increment is independent of
the frozen `e9094ed` 126/full and 60/focused acceptance boundary. It changes
only the focused source entry point, the focused workflow, and this handoff.
No business, original Source oracle, full-workflow or library-registration file
is replaced, and no currently running workflow is cancelled.

`NativeDailySessionOracle.Read(connection, log, directory, prototype)` is the
actual four-argument asynchronous Source method from that baseline. The
selection profile now emits its complete result as `Game.DailySession`, with
the existing real account/role fixture and isolated PreviewStore. The two
new exact calls are:

- `daily_session::actual_csharp_daily_precommand_sql_frames_and_runtime_order`,
  requiring `NATIVE_DAILY_SESSION_SQL_CSHARP_PASS`.
- `daily_session::actual_csharp_daily_precommand_transport_failure_retains_saved_role`,
  requiring `NATIVE_DAILY_SESSION_TRANSPORT_CSHARP_PASS`.

Both also require `CSHARP_DAILY_SESSION_SOURCE_PASS` and the actual single-test
success line. They reuse `RUST_REST_TEST_DATABASE` and its existing audit
credentials. Counts become selection 31, combat 14, cards 17: **62 total**.
Selection has 13 complete Source components; the other two profiles are
unchanged. All earlier 60 tests and assertions remain intact.

The coverage attachment binds `DailySession.SourceCommit` to the same original
Source commit, records every actual top-level daily collection name and its
size, and records the case-field union. It does not impose a fixed 16-case
upper bound. The current original Oracle emits 16 Cases, but later period or
name-only CAS evidence can add cases/collections without being dropped by the
focused wrapper. The Rust consumers keep their own strong Source-case counts
and per-frame/state/SQL/transport assertions. This increment has only static
signature/key/marker review and Git whitespace checks; its runtime result must
come from a new same-commit Actions run after coordinator integration.

## Latest incremental delivery: stale roster

This follow-up is in `D:/dnf/rust-parity-audit/parallel-ci-stale`, branch
`integration/parallel-ci-stale-20261227`, based on coordinator `5a5da1b` plus
a copy of the 59-target delivery `ad68860c616b4a5d14f5c9d508462fe57f4a2b9b`
(`b076d19` in this worktree). Apply the 59-target delivery first if needed, then
this follow-up. There is no duplicate registration of the warm SQL test: it was
already part of that 59-target commit.

Only the focused workflow and this handoff change. The original complete
`NativeSelectionWarmOracle.Read` already emits `StaleCases`, so the focused
source entry point needs no new call or payload transformation. The new exact
target is
`selection_packets::actual_csharp_selection_stale_roster_refreshes_only_after_unregistration`,
requiring `NATIVE_SELECTION_STALE_ROSTER_CSHARP_PASS` together with the real
`CSHARP_SELECTION_WARM_SOURCE_PASS`. Counts become selection 29, combat 14,
cards 17: **60 total**.

Coverage now records the actual warm source commit and all three arrays:
main 3, OtherCases 2, StaleCases 2, total 7. The original source commit pin
assertion remains, as do every packet/state/SQL assertion and all other 59
exact targets. This does not change packet sequence, challenge ordering,
BeforeArad, inventory admission, C46 or any acceptance fix. The prior 54-run
observations below remain fixed to their original commit. This increment has
only source inspection and Git whitespace validation; Actions execution is
still owned by the coordinator.

## Latest delivery: pending, transport and complete dispatch

The current isolated worktree is
`D:/dnf/rust-parity-audit/parallel-ci-pending`, branch
`integration/parallel-ci-pending-20261227`, based on exact coordinator commit
`1b899dda0dc4d4b7c14eab2a34bb6a52e7a59365`. The coordinator already integrated
the prior slimming, 53-target and warm deliveries into its mainline. Apply only
this latest follow-up commit on that baseline or a descendant; no old Source,
business, test, library-registration or full-workflow file is replaced.

This follow-up changes only `FocusedOracle.cs`, `rust-native-focus.yml` and this
handoff. It retains all 54 previous exact tests and adds five existing original
Source/Rust targets, for **59 total: selection 28, combat 14, cards 17**.

| Profile | Additional original Source read | Output key | Exact Rust target |
| --- | --- | --- | --- |
| selection | Existing complete warm read, including OtherCases | `Game.SelectionWarm` | `selection_session_transaction::actual_csharp_selection_session_sql_warm_unregister_and_hud_cache` |
| selection | `NativeSelectionTransportOracle.Read` | `Game.SelectionTransport` | `selection_session_transaction::actual_csharp_selection_session_sql_transport_prefix_and_durable_cache` |
| combat | `NativeOrdinaryThreeNetworkOracle.ReadPublishFailures` | `Game.OrdinaryThreePublishFailures` | `ordinary3_session_transaction::actual_csharp_ordinary_three_original_transport_failures_keep_each_prior_save` |
| combat | `NativeOrdinaryThreeReceiptOracle.Read` | `Game.OrdinaryThreeReceipt` | `ordinary3_session_transaction::actual_csharp_ordinary_three_existing_receipt_resolves_current_row_without_new_grant` |
| cards | `NativeOrdinaryThreeCardNetworkOracle.Read` | `Game.OrdinaryThreeCardNetwork` | `ordinary3_card_dispatch_transaction::full_dispatch::actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications` |

The four added reads are actual four-argument asynchronous source methods in
this baseline. The warm SQL case consumes the already complete warm component;
no duplicate warm source run was added. CardNetwork now has its real dedicated
Rust consumer, so it is collected in this batch (unlike the historical 53/54
batch descriptions below). Component counts are selection 12, combat 12, cards
9. StoryHunt-only sidecar, exact byte hash, current Rust SHA provenance and all
existing isolated database names/env remain unchanged; full card dispatch uses
`RUST_CARD_TEST_DATABASE`.

`source-coverage.json` now records the current original generated structure:
Warm main 3 plus OtherCases 2 (total 5), SelectionTransport 7; pickup-selected
7 families/14 commands, original publish failures 6, receipt 9 families/18
commands; card claims 32 plus ServiceCases 7, CardNetwork 4 families/15
commands, C46 publish failures 7. The C46 opcode multiset is retained as
`[32,34,34,35,35,37,37]`, with frequency statistics rather than collapsing the
repeated level-specific cases to four unique opcodes. These counts match this
exact source/test revision and must be synchronized with future original
source/test additions; they are not permission to truncate arrays. All
per-packet, per-state, raw JSON, SQL and transport assertions stay unchanged.

## Observed previous run, not a result for this follow-up

Run `52088773835` is fixed at coordinator `0e7926a75d7fb16046ab7c16b0d3202189640499`.
It finished with 47/54 exact tests passing: selection 22/26, combat 11/12,
cards 14/16. All three profiles generated their actual source and passed
provenance/API/coverage checks. The seven failures and their log/attachment
references are recorded separately in
`D:/dnf/rust-parity-audit/ci-evidence-52088773835.md`. They concern packet-header
sequence, nested JSON key ordering, inventory admission/inverse shape, a
pickup Source ACK precondition, the old C46 write-count expectation, and a
one-second mail timestamp difference. This group did not change those business,
fixture or acceptance checks. In particular the old four-case C46 run is not
evidence that this newer seven-case implementation failed.

The previous run was not cancelled or rerun. This new 59-target commit still
requires its own same-commit Actions run and the existing full gate. Local work
was limited to source inspection and Git whitespace checks. Historical delivery
details follow; the latest table and counts above take precedence.

The initial A branch starts at `f210df7`. The latest warm-selection follow-up is
in `D:/dnf/rust-parity-audit/parallel-ci-warm`, branch
`integration/parallel-ci-warm-20261227`, based on coordinator mainline `e53943e`.
That baseline includes `cfea672` host C4 integration and `1123123` actual warm
source/test methods. It then applies copies of the previous two deliveries:
`0fdc37d` is original `1890910e1ba29d8a65db7e98e4f366848fe90c75`, and `7045124`
is original `8ccb100d3f769615e143552d92379d1614aa4c3f`. Do not apply both copies
of the same patch. Existing business/source/test implementations are unchanged
by this follow-up.
The C# reference remains pinned to
`68d38fbd5e2a26e6cbef6a500325a27299ddac1f` in `panliming666/dof100`.
The delivery is for the original coordinator to review, cherry-pick, and run in
GitHub Actions. It has not been pushed or merged into `dev`.

## Scope

- `tools/csharp-auth-oracle/FocusedOracle.cs`: a minimal real CharStore fixture
  and profile-specific calls into the existing source oracles.
- `tools/csharp-auth-oracle/Program.cs`: an explicit focused entry point; the
  existing full run and `--entry-metadata` entry point stay available.
- `.github/workflows/rust-native-focus.yml`: a separate matrix fast lane for
  selection, combat, and cards, retaining exact ignored-test and marker checks.

## Validation boundary

Only source inspection, Git checks, formatting where applicable, and
`git diff --check` are permitted locally. Compilation, .NET execution, database
execution, and Rust tests must run in GitHub Actions. No local runtime parity
pass is claimed. The existing `rust-native-host.yml` full gate is still required
for merge, and this focused delivery does not prove the complete host login,
selection, and town-entry chain.

## Entry point and evidence contract

Run the existing `tools/csharp-auth-oracle/Oracle.csproj` assembly with
`--focused <selection|combat|cards> <output JSON path>`. It writes the source
JSON and a sibling `<output-stem>-metadata.json` in the same invocation. Set
`CSHARP_AUTH_SOURCE_JSON` to the source JSON and `CSHARP_ENTRY_METADATA_JSON` to
that sibling for the existing Rust tests.

`Focused` records the profile, fixed C# `SourceCommit`, optional checked
`RustCommit`, `Complete`, output component names, metadata keys, and the sidecar
filename and SHA256 of its exact bytes. The workflow
sets `FOCUSED_RUST_COMMIT` to the exact checked-out `github.sha`, checks both Git
revisions and the generated provenance, and keeps the source and Rust logs in
one profile artifact. Completion markers are emitted only after both evidence
files have been written. `Complete` describes that profile's original-oracle
collection, not complete-host parity.

| Profile | Exact ignored test invocations | `Game` component keys (besides `InitialAccount`) | Sidecar metadata |
| --- | ---: | --- | --- |
| `selection` | 26 | `SelectionSwitch`, `SelectionMutations`, `SelectionFragments`, `SelectionPackets`, `SelectionWarm`, `SelectionFailures`, `SelectionFixedShape`, `SelectionStoryHunt`, `SelectionAccepted`, `SelectionSync`, `SelectionAllowance` | `StoryHunt` |
| `combat` | 12 | `OrdinaryThreeCombat`, `OrdinaryThreeCombatFlow`, `OrdinaryThreePickup`, `OrdinaryThreeNetwork`, `OrdinaryThreeSelectedBoundaries`, `OrdinaryThreePickupSelectedBoundaries`, `OrdinaryThreeNetworkFailures`, `OrdinaryThreePickupNetworkFailures`, `OrdinaryThreePickupLoadFailures`, `OrdinaryThreeNetworkGuards` | `{}` |
| `cards` | 16 | `OrdinaryThreeSettlementFlow`, `OrdinaryThreeSettlementPublishFailures`, `OrdinaryThreeCardUi`, `OrdinaryThreeCardClaim`, `OrdinaryThreeCardFlow`, `OrdinaryThreeCardCycle`, `OrdinaryThreeCardSelection`, `JourneyCardHandoff` | `{}` |

The source JSON omits the unused role copy, the duplicate settlement alias, and
the former inline metadata copy. Only the selection reward-definition test
consumes the `StoryHunt` sidecar; combat/card metadata required by assertions
remains in its original `Game` component. No cases, frames, stage rows, SQL
evidence, or assertions were trimmed. The workflow saves `source-sizes.json`
and logs both file sizes so Actions can quantify the focused payload reduction.

The workflow lists each exact integration-test target, test name, source marker,
and Rust marker in its `parity` calls and emits the same mapping as `targets.tsv`.
Each call requires an exit success, exactly one passed ignored test, and its own
source and Rust markers. Each profile also requires its expected invocation
count and its profile completion marker.

## Isolated databases and coordinator integration

The focused entry point accepts only `127.0.0.1:33360`, user `cn100_audit`, a
nonempty password, numeric `dnf100_game_source_*` (or an auth-source name which
is explicitly mapped to the game-source name), and a separate numeric
`dnf100_game_preview_*` database. The source fixture uses real
`CreateAccount`/`CreateCharacter`; the account snapshot is captured before role
creation. Each existing component oracle uses `NativeGameOracle.PreviewStore`
to reset its isolated preview from this minimal source fixture.

The workflow provisions a separate runner and pinned MySQL container for each
matrix profile. Numeric database suffixes include run ID, run attempt, and
profile code. It exports `CN100_MYSQL_CONNECTION`,
`CSHARP_GAME_PREVIEW_DATABASE`, `RUST_AUTH_TEST_PASSWORD`,
`RUST_REST_TEST_DATABASE`, `RUST_ORDINARY_TEST_DATABASE`,
`RUST_CARD_TEST_DATABASE`, and `RUST_JOURNEY_TEST_DATABASE`.

The initial delivery is `9dd7de473ca871f1d05dd0d8bd5e94c0fbcf8881`;
the follow-up payload reduction is a separate commit. Cherry-pick both in order
when starting from the original baseline. No module registration or existing full
workflow change is needed for A. The new workflow triggers on `dev` and
`integration/**` changes in its listed paths or by `workflow_dispatch`. Its
`native-host-focus-${{ github.ref }}` concurrency group may cancel only older
focused runs on that ref. The original `native-host-${{ github.ref }}` full run
is untouched. Artifacts are named by profile, Rust SHA, and run attempt.

The main coordinator subsequently reported baseline `c5819c3` with 119 full
gates. This branch intentionally changes no existing source oracle or global
registration. Apply the focused commits on that latest mainline; do not replace
its `GameOracle.cs` registrations or service APIs with this branch's older
baseline. The original 48 focused targets are retained; this service follow-up
adds five existing mainline targets, for 53 total.

## Service follow-up

Apply the payload reduction `1890910e1ba29d8a65db7e98e4f366848fe90c75`, then
the separate service follow-up commit announced by this group, on the current
coordinator mainline. The service commit changes only the focused entry point,
the new focused workflow, and this handoff. Its parent includes source APIs
from `4aa95bb`; it is not intended to replace existing full source registration.

Added exact Rust test names:

- `selection_session_transaction::actual_csharp_selection_session_sql_all_stages_packets_runtime_and_cached_document`
- `selection_session_transaction::actual_csharp_selection_session_sql_rejected_saves_and_transport_survivors`
- `ordinary3_session_transaction::actual_csharp_ordinary_three_pickup_stale_selected_rejection_keeps_socket_and_assets`
- `ordinary3_cards::actual_csharp_ordinary_three_card_raw_state_cas_witnesses`
- `ordinary3_settlement_transaction::actual_csharp_ordinary_three_settlement_original_transport_failures_keep_prior_commits`

Selection uses the existing complete `SelectionPackets` and `SelectionFailures`
source reads and their real markers. Combat adds the actual
`ReadPickupSelectedBoundaries` source read. Cards retains the updated original
`CardClaim.Read` raw-state and service witnesses and adds the actual
`NativeOrdinaryThreeSettlementPublishOracle.Read` result. All new tests use
existing profile schemas and environment variables. No extra full history is
replayed. The current base has no literal `Scope_Source` marker; no fictional
marker was introduced. Existing scope and source assertions remain intact, and
the original source reads include later source fixture fixes when the
coordinator applies this patch on its latest mainline.

`NativeOrdinaryThreeCardNetworkOracle.Read` is not collected by this fast lane
yet: the current focused Rust targets do not consume that component. Its
six-room setup would add unasserted payload and repeated parse cost. Add it
together with its real dedicated Rust consumer when one is registered,
preserving the original full-gate registration meanwhile.

## Warm selection and current source coverage follow-up

After applying the payload reduction and 53-target service commits above, apply
this warm-selection follow-up on the current coordinator mainline. It depends
on the actual `NativeSelectionWarmOracle.Read` and Rust warm test introduced by
`1123123`. The latest focused set has 54 exact targets: selection 26, combat 12,
cards 16. It adds only the real
`selection_packets::actual_csharp_selection_warm_c4_hud_and_unregistration_boundaries`
test with `CSHARP_SELECTION_WARM_SOURCE_PASS` and
`NATIVE_SELECTION_WARM_PACKETS_CSHARP_PASS`. The focused entry point invokes the
original warm Oracle directly and emits `Game.SelectionWarm` with all three
actual repeated-C4 cases, complete frames, runtime, SQL save audit, HUD and rest
evidence. There is no historical archive replay or source/test reimplementation.

The two selection-session SQL targets, pickup-selected and card raw-CAS tests,
and C46 transport test remain registered from the prior 53-target delivery.
Updated source and test implementations are supplied by the current mainline,
not copied from this worktree into the coordinator's older files. Their existing
exact targets already execute the newer receipt, source publication and card
publisher/transport helpers; this patch does not create duplicate test targets
for private helper functions.

`source-coverage.json` is computed from this invocation's actual source JSON and
records the exact Rust/C# revisions and profile coverage. The workflow requires
three warm cases, seven pickup-selected families with fourteen commands and
fourteen original raw-CAS rejections, thirty-two ordinary card-claim families
plus seven service families, and four C46 publish-failure cases with opcodes
32/34/35/37. These checks establish that the intended current source families
were generated; all existing per-packet, per-state and SQL assertions still run
unchanged. Source bytes and metadata bytes continue to be saved separately in
`source-sizes.json` so payload and repeated parsing costs are observable.

The root coordinator reported run `52086165232` selection job `161054001111`
passing the original 23 targets in about four minutes with a 1.49 MB ZIP. That
observation applies to the original fast lane. The later slimming, service and
warm follow-ups still require their own same-commit GitHub Actions runs. This
group did not run compilation, .NET, database or test execution locally and did
not modify the separate acceptance group's combat/card failure fixes.

## Outstanding verification

- Static review located all 54 referenced test functions, Rust markers, and
  source markers in the current tree. `git diff --cached --check` passed.
- Run all three focused matrix legs in GitHub Actions; no execution result is
  available from this local-only editing session.
- Run the existing full native-host source parity gate before merge.
- This delivery does not wire the separately developed C4/combat/card services,
  change the host protocol dispatch, deploy a server, or establish a client
  end-to-end result.
