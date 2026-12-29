# fd72 bag protection edit candidate

Source pin: fd72e69992bcdf9cf46257469944832420df8a28. PRD mapping: F-113, a narrow native entry delivery, not completion of every protected-item consumer or every source category.

## Production scope

- C267/C268 set/clear equipment protection; C705/C706 set/clear position protection. Original 3-byte and padded 8/16-byte bodies, current actor ownership and Town guards are preserved.
- Source bounds remain3..360. A set requires one visible held row, the actual known source category and unlocked capacity. C267 requires the equipment category. Categories outside the existing verified equipment/material/ordinary-template catalogs remain an explicit implementation boundary; they do not produce a fabricated Source Fail20.
- Existing canonical keys are no-op success. Removing a missing canonical key is also no-op success. These return the original selected raw string and do not consult/save durable CAS. Real edits use the original raw/owner/fixed-pool authority and existing no-Cera-delta character transaction. Ordinary rejected/rolled-back saves return the source failure; unknown commit outcomes remain distinct.
- The original ACK is published after adopting the saved role. Equipment operations then send N251. Position operations send only their ACK. Map insertion order is preserved. Physical serialization uses the single shared Source string formatter.
- Restoration reuses only `bag_protection_replay`; the duplicate prototype reader and prototype C4 hook have been removed. Real C4 restoration uses the already delivered c1 switch publication hook in dev1c29.

## Actual evidence

The original account and its starter character are created through public store APIs, authenticated through real HTTP, and selected through585/8/C4/637. Two original C19 unequip commands establish the held equipment; no item/eligibility is minted to satisfy the protection checks.

The original15 lock operations are retained:10 saves,3 rejected requests and2 successful no-ops,23 reply frames. Native SQL checks the complete role raw strings, world, accounts and documents; per-send publication adopts the selected row before ACK. Ordered restore4 and all4 source transport-failure prefixes are checked with the sole shared reader.

Actual Native TCP repeats that qualified chain, compares all117 first-C4 frames and3 original world saves, both unequip command batches, all15 edits and23 replies, then a real C19 attempt to move protected equipment. The protected move emits the original FAIL19 and leaves all storage unchanged. C7/C4 restores all4 remaining protection entries after the complete switch publication. The original channel Unix varint is validated within3seconds; all its other fields are exact. Compressed notifications validate full headers and complete inflated bodies.

Original source full fixture producer26eae2521 includes the additional protected-move witness. The earlier immutable755a complete file remains unchanged. Source/Nativesummary records and temporary login proofs remain private. No client/PVF edits or real accounts are involved.

## Integration and remaining work

Dependencies: dev1c29 (single replay and true c1 C4 hook) and the independent fresh-C4 wallet fix67ce. The wallet issue was discovered by the new original-created-account input, fixed at the original SaveFile boundary, and independently tested without this protection module. Its regression/source entry are346b80aad/12d3cf27d.

This delivery does not claim arbitrary unknown-category coverage, every legacy JSON shape, or all sell/trade/disassemble/use-item consumer routes. The actual C19 protected-gear rejection is covered; successful ordinary C19/storage paths beyond the separately delivered fd72 MythLight/three-box scope retain their own restoration coverage requirements. Historic68 evidence remains pinned separately.

Local commands: `bag-protection-source.ps1` defaults to Plan and may reference a hash-verified already-built fd72 DLL; `bag-protection-native.ps1` defaults to Plan and verifies the full immutable source and login-proof hashes before its isolated SQL/TCP run. `-IncludeTcp` runs the complete new chain. Temporary resources are owned by unique schema/user names and cleaned. The precise branch workflow is `rust-native-bag-protection.yml`; it prints only fixed summaries and removes private fixtures.
