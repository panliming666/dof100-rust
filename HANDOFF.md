# Focused source parity delivery

This isolated branch starts at `f210df7`. The C# reference remains pinned to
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
| `selection` | 23 | `SelectionSwitch`, `SelectionMutations`, `SelectionFragments`, `SelectionPackets`, `SelectionFailures`, `SelectionFixedShape`, `SelectionStoryHunt`, `SelectionAccepted`, `SelectionSync`, `SelectionAllowance` | `StoryHunt` |
| `combat` | 11 | `OrdinaryThreeCombat`, `OrdinaryThreeCombatFlow`, `OrdinaryThreePickup`, `OrdinaryThreeNetwork`, `OrdinaryThreeSelectedBoundaries`, `OrdinaryThreeNetworkFailures`, `OrdinaryThreePickupNetworkFailures`, `OrdinaryThreePickupLoadFailures`, `OrdinaryThreeNetworkGuards` | `{}` |
| `cards` | 14 | `OrdinaryThreeSettlementFlow`, `OrdinaryThreeCardUi`, `OrdinaryThreeCardClaim`, `OrdinaryThreeCardFlow`, `OrdinaryThreeCardCycle`, `OrdinaryThreeCardSelection`, `JourneyCardHandoff` | `{}` |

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
baseline. The 48 focused targets listed here are the explicit fast-lane set;
new mainline service targets and their dedicated source keys still need to be
added by the coordinator if they are to run in this fast lane.

## Outstanding verification

- Static review located all 48 referenced test functions, Rust markers, and
  source markers in the current tree. `git diff --cached --check` passed.
- Run all three focused matrix legs in GitHub Actions; no execution result is
  available from this local-only editing session.
- Run the existing full native-host source parity gate before merge.
- This delivery does not wire the separately developed C4/combat/card services,
  change the host protocol dispatch, deploy a server, or establish a client
  end-to-end result.
