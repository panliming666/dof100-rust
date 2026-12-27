# F239 original Terranium sale

Pinned source `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`,
`GameServer.Terranium.cs` original window, location and per-account daily
sale logic. C707/C885 establish a connection-local character/account/NPC/day
window. C4/C36/C37 and subsequent query reset it. Only the original three
eligible NPCs, original completed quest and level, phase and coordinate
distance admit the special C22. The sale caps the account-wide total at
80 per China 06:00 service day, credits exactly 6666 per stone and commits
the selected role's counters, materials and Gold together. The ordinary
price route cannot price a time stone. C21 purchases and exchanges remain
deferred and never fall through to a generic purchase. No credit is
published until the native world transaction succeeds.

Gate requires original C# query+sale records, actual physical SQL parity,
real native C4/C36/C22/C707/C885 multi-role TCP, repeated/relogin/no-window
denial, actual overlapping requests and a service-day advance.
