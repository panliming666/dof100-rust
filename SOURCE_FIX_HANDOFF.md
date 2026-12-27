# Source fixture unblock: closed stream capture and card peer

Base: `e9094edd6a3b8aff9cb9ae9da18fc22be7d23be3`.
Branch: `integration/parallel-source-fixture-fixes-20261227`.
Original C# semantics remain pinned to `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`.

This isolated change addresses two Source-generation failures observed in the
[frozen focused run 52090365181](https://github.com/panliming666/dof100-rust/actions/runs/52090365181).
Neither affected profile reached its focused completion/provenance marker or
ran its Rust exact targets. These are separate from the older seven failures
in run 52088773835.

## Actual failures and minimal changes

- Combat [job 161067480988](https://github.com/panliming666/dof100-rust/actions/runs/52090365181/job/161067480988),
  2026-12-27 09:50:25 UTC: `ReadPublishFailures` reached the original C39
  transport failure, after which `Frames` tried to seek a disposed stream and
  raised `ObjectDisposedException`. `OrdinaryThreeNetworkOracle.Frames` now
  decodes a read-only `MemoryStream` over the original stream's `ToArray()`
  bytes. This matches the existing settlement-publish capture approach. It
  retains the exact written prefix without reopening or changing the failed
  transport, dispatch, exception, packet bytes, or SQL observations.
- Cards [job 161067481029](https://github.com/panliming666/dof100-rust/actions/runs/52090365181/job/161067481029),
  2026-12-27 09:50:20 UTC: the new external peer-counter case required another
  same-account character, but the original Seed chain had cleared the roster
  to its selected character. `OrdinaryThreeCardNetworkOracle.Read` now creates
  a dedicated same-account peer through the real `CharStore.CreateCharacter`
  after Seed, in an actual free configured roster slot. All four variants
  build this prerequisite independently. The original later peer lookup,
  `GrantDungeonLoot`, counter assertions, full C4/C16/C37 setup, six-room
  clears, card paths, and all captured observations remain in place.

Only the two Source harness files above and this handoff are changed. No
business code, original FreshRoot source, tests, expected packets, selected
case arrays, workflow gates, profiles, root registrations, or acceptance
repairs are changed. A peer created in the initial focused fixture would be
removed by Seed; placing its real creation after Seed is necessary for both
the focused runner and the full Source runner.

## Required verification

Local work was limited to source inspection, editing, Git, and whitespace
checks. No local build, tests, .NET execution, database or service execution
was performed. No runtime pass is claimed.

After cherry-pick, use GitHub Actions to regenerate complete Source evidence
and run the frozen focused combat/card targets and the full gate. Preserve
the existing completion/provenance/coverage checks. In particular, verify:

- `CSHARP_ORDINARY3_PUBLISH_SOURCE_PASS` and the complete combat profile,
  including original receipt and pickup-selected evidence;
- `CSHARP_ORDINARY3_CARD_NETWORK_SOURCE_PASS`, four families / 15 commands,
  and its exact `full_dispatch::actual_csharp_ordinary_three_card_full_dispatch_sql_and_publications`
  Rust target;
- the existing seven C46 publish cases and complete card profile, followed
  by the full native-host source parity gate.

No push or deployment is part of this isolated handoff. The root coordinator
owns integration, Actions execution and merge delivery.
