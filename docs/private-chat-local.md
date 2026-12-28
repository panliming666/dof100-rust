# Local named chat (F-085)

The isolated native server handles valid role whispers, one-to-one chat,
and adventure-name whispers on its existing ordinary channel. Sender and
recipient identities come only from the authenticated, currently selected
server-owned roles and the existing online peer registry. Recipient phase
and owner generation are checked immediately before delivery; a roster,
retired, or switched binding cannot receive the prior role's message.

The recipient's account block list controls delivery. Blocked, missing,
ambiguous, and stale recipients produce the same unavailable status.
Sender speech standing and a host-monotonic 250 ms delay limit spurious
messages. Public, nearby, guild, and party chat are separate PRD paths
and are not claimed complete here.

The focused local source oracle generates expected named chat request,
recipient, sender echo and unavailable bodies from the pinned C# helper
and synthetic MySQL roster. The Rust fixture runs real local TCP clients
against an independent database, including aliases, target ambiguity,
account privacy changes, rate limiting, stale/switch generation and
speech restriction. There is no new remote endpoint or external relay.
