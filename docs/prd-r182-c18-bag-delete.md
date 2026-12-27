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
for a later C38 event. This successor implements that actual debit and
receipt boundary; both previously held-back ordinary/mixed source cases
must match the source's successful physical state, frames, and receipt.
The C38 port covers the source paid/awakening-title actions and source
per-connection ownership, timing, learned skill, and duplicate predicates.
It does not open or fabricate BladeSong or BattlePass activity facts; R-222
remains partial for those activity paths.
