# Account social privacy

R-125 / F-090 account block editing is restricted to the authenticated,
currently selected owner on the local native server. It resolves target
characters against the local server roster and rejects self-blocks,
ambiguous targets, duplicate accounts, oversized/malformed fields, and
unavailable records. Mutations preserve unrelated world and account
state and use the existing revision-checked save boundary; a concurrent
or failed write is not reported as success. The original same-note
operation does not save a new revision.

The account-wide list follows a player's own role switch. The
recipient-side `private_message_allowed` privacy predicate uses only
server-owned account identities and must be applied before delivering
private chat. The predicate's direction and account scope are tested. The local
named-chat path also uses this check at delivery; see
[Local named chat (F-085)](private-chat-local.md) for scope and evidence.

The dedicated social privacy workflow compares 15 pinned C# account
block edits using its real local MySQL storage, then exercises the Rust
native local TCP entry with an independently initialized MySQL fixture.
The source oracle uses only the local CharStore and synthetic accounts.
No external game services or accounts are involved.
