# Role friend records and current presence (R-023 / F-089)

Friend records belong to one authenticated current character, not to the
whole account. The local edit resolves the exact target name against the
server-owned roster, rejects self/ambiguous/malformed targets and
over-limit records, and saves only actual additions or removals through
the existing revision-checked character save boundary. No-op operations
retain the original storage; stale IDs are pruned only when a real edit
is committed. Rejected or failed writes return the original failure
receipt and no successful list publication.

Selection and successful edits publish the source-compatible friend
list sorted by the original ordinal name relation. Presence is taken only
from the current server-owned role binding and its eligible town/dungeon
phase. Watchers are restricted to roles whose own persistent friend IDs
name the changed player. A generation-checked local writer delivers each
updated view on selection, release or disconnection; a sibling role has
its own independent list.

The focused oracle exercises fourteen actual pinned C# parser/store/list
cases on an isolated MySQL fixture, including no-op and persistence
faults. Rust tests the native local TCP route and actual isolated SQL
storage, independent sibling lists, online-to-offline changes, role
switching and logout. No external roster, account or relay is accessed.
