# R-182 C18 source boundary

Pinned source `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`,
`AuctionHouse.cs:7322`, `CharStore.Bag.cs:238`.

The ordinary deletion entry uses a fresh current-character read, not the
possibly stale Selected bag; the normal deletion is one atomic character
and fixed-material save, followed by the protobuf confirmation and N13.
The account's fixed quantities are never duplicated as per-role physical
rows. Per-request deletions cannot increase or touch an unrelated fixed
balance.

The source also clears its connection-local PaidSkillCubes on every C18.
A successful reason=2, canonical slot 367/item 3037/count 1–15 deletion
while in an active living dungeon writes a short-lived paid-skill receipt
for a later C38 event. That parent skill event is not yet implemented in
the native host. This candidate intentionally rejects the entire affected
request instead of consuming the cubes without the corresponding receipt,
including mixed-item requests. The source oracle observes the actual
successful receipt separately. Do not count R-182 as a whole until this
dependency and its teardown/replay behavior have been implemented and
validated. Ordinary source reason=2 outside that active context is not
silently treated as a skill payment.
