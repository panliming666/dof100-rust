# F-108 local practice room domain

This is an isolated Rust domain implementation of the original practice-specific state transitions, not a new native-host route.

## Original boundary

Frozen C# commit `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`,
`GameServer.FreeDuel.cs` blob `b8a595983ad92b90a6532dc9bc055d47282e3dcc`.
The mother requires the original current-player duel lobby, channel 13 or 8, Town 10 and area 0 or 4.
The practice creation additionally requires level 50 or above, no party, no formal duel room,
the original creation envelope, and the permitted mode/difficulty. No admission is created here.

The model retains one private local practice state. It accepts only a byte-identical repeated creation,
rejects other active room operations, preserves the local callback's silence, and exposes no reward.
Creation adopts state before publication; explicit exit clears after the original three removal intents
and before the two lobby-restoration intents. Failure prefixes and disconnect cleanup are covered.

## Remaining integration

The actual duel lobby mother is not connected in the native host. The module is not called by the
host, does not grant a channel, area, role authority, network endpoint, or formal room, and emits only
abstract publication intents, not client packets. Other operations remain for the existing
caller to route. No persistence, asset change, ranking, or reward is implemented.

The dedicated Actions gate checks the pinned original source bytes and six Rust domain tests.
It does not run the C# or Rust host or simulate an authenticated lobby. Consequently F-108 remains
partially implemented and has no client-entry completion claim.
