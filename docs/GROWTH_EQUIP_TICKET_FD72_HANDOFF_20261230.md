# F-120 equipment-slot completion tickets: fd72 candidate

This candidate implements the finite equipment-slot family at C44 and C507 action130. The reference is `panliming666/dof100` dev `fd72e69992bcdf9cf46257469944832420df8a28`; historical 68/c1 fixtures and their pins remain unchanged. F-120 remains a parent PRD card: this delivery neither adds PRD leaves nor claims the full growth/awakening or BattlePass systems.

## Production boundary

* Original `GameServer.GrowthTickets.cs:13`, `GameServer.cs:946/1015/1922`, `CharStore.CompletionTickets.cs:6/49`, `BattlePassLedger.cs:68/99/110`.
* All 17 original `CompletionTickets.Active` rules with Stage=0 and nonzero slot bit: `10158900`, `10303917..10303919`, `10319001..10319003`, `490009878`, `490025823`, `490025824`, `490025829`, `490710143..490710145`, `490711256..490711258`. These cover the original auxiliary/magic/ear slots, original levels 60/65/90, three Adventure products and three Monthly products. Catalog rules, two-quest chains, Single flags and original category boundaries are exported from fd72.
* Preserve current online owner, Town phase, original request shape/instance fields, unique held slot, allowed position/expansion, locks, effective periods/expiry, level, terminal quest/slot flag, and the 1000ms UTC last-use guard. Last-use is sampled after successful SQL adoption and before ACK. C4/C7 preserve this timestamp; C7 clears the separate pass-view/pending markers.
* C44 uses the old session Selected/raw/hidden authority. C507 action130 performs the original fresh `FindCharacter` equivalent after its guards. Raw-stale and same-value/advanced-hidden C44 reject, while the corresponding C507 succeeds without refreshing sibling session cache entries.
* One atomic role/world save consumes one item, runs original remaining-inventory hooks and commit projection, appends/deduplicates the original completed chain, removes accepted completions, and ORs the corresponding slot bit. No awakening branch/skill grant or unrelated reward is synthesized. Old role raw strings remain CAS inputs.
* Successful C44 ACK retains ticket and instance; C507 ACK retains action130. Original N14 default flags, summary/detail N2, skills N19, existing awakening/chain ACK34, N561, complete compressed N342, and N21 are emitted lazily. Projection marker is adopted only after N21 succeeds. Earlier SQL/frames remain on send failure.
* Type13 BattlePass fact is staged with the same role/world transaction, including original refresh/period/revision and rollback semantics. Its limited catalog also contains the original login fact needed by the shared view. C507's public post-dispatch pass view is a separate original save/publication boundary; C44 does not publish that HUD. The module does not implement general pass commands, claims, purchases or all fact types.
* Shared post-dispatch switch changes reuse the existing active-switch calculation and c1 clear/replay encoder. There is no second active-switch implementation.

Files: `src/growth_equip_ticket.rs`, `src/growth_equip_ticket/{service,pass,post}.rs`, `src/game_growth_equip_ticket.rs`, two finite resources and nine dedicated tests. The existing completion projection only exposes its two encoders at crate scope. Root's thin `game.rs` hook is `69eabfb1ff2cc0194cedadab5ad804a09e2e9311`; root's seven-parameter clock/activity/entropy constructor is `1446acc771d6512fdd6a42e35caa8bed994a8e72`. Both are included in the candidate history.

## Original source and local evidence

Private fixture root is `D:/dnf/rust-parity-audit/local-env/private-host-runs/`. Source archives, HTTP proof material and raw failure logs stay private; CI uploads only pins/hashes/static result markers.

| Original fixture | SHA256 | Actual scope |
|---|---|---|
| `20261229225256016-beb92d50/source.json` | `e898d61593ade3fabe5e8890111b01dd82a4729b907b667bddacd764a2e8022e` | Real held archives and CommitCompletionTicket, 17 rules × 2 inventory shapes = 34; store only |
| `20261229230050884-8dd59e22/source.json` | `5ee3ce695cadc9680e0482ba215086fb30c913f4b5ab296f67104fedcfa32b3d` | Actual HTTP/585/C8/C4, C44/C507 34 saves/340 frames, 34 repeats |
| `20261229232940312-aa5babbf/source.json` | `49baa599a90dd42111ac954d47cdd861fa20637745e656307781f5adf460a36b` | Managed pass enabled, actual type13 fact/refresh in 34 role commits, one real SQL rollback |
| `20261229234317245-311fa86c/source.json` | `d639b4b2d0fe8f9c6f655247a4364155fe64eb171016372788bf9dbca1b6aa18` | Actual C4 before managed activation of event2520, C44 then C507, 25 full frames/2 repeats |
| `20261229235840957-6a3341b5/source.json` | `68a4840502d92d7b6fbb88c041ba90ced4697d7e1b8bf12b23eca6345b07727c` | One positive, 35 boundaries including two DB failures, old raw/hidden vs fresh507, actual non-Town/C7, all 10 IO prefixes |

Pure reference: `D:/dnf/rust-parity-audit/local-env/private/growth-equip-ticket/pass-source.json`, SHA256 `f40a7dcc50ce9eb47df37023cefb17720548f033f408e118520000ccc83f8ace`: 21 actual ApplyCommittedPassFact cases, 20 actual byte-array readers, 14 original date boundaries. Native full outputs, errors and ledger ordering match. Metadata Rules/Production are separately compared with the checked-in resources.

Original archive construction uses CreateAccount/CreateCharacter, actual AddExp to the required level, original WithInventory and CommitCharacterState. Online tests use real Login/585/C8/C4. Legacy pass rotation is built by the original refresh method and persisted through SaveBattlePass. Activity activation uses the original managed control. Source IO recovery uses a fresh original HTTP session and stream because the original transport disposes the failed stream. No phase, identity, readiness or eligibility flag is forged.

Actual native results (all owned schemas/users removed, ResourcesCleaned=true):

* `20261230001944613-bae0433a/summary.json`, producer `89726d045a6f69048496facfbe9fe932ef754e5d`: SQL34/340/34 repeats and real TCP34/340/34 repeats/33 reselections.
* `20261230001735275-34ef1a6b/summary.json`, producer `5cd5e2d6f6fab32fb9af634365816797bfe486c1`: managed activation SQL2 and real TCP2, 25 frames/2 repeats. C507 HUD and both hints compare completely.
* `20261230002129620-3bdfa33c/summary.json`, producer `aaf0f36b1b7f5c0ca12171b4d8dca8f6605951d2`: SQL35 (12 committed, 3 silent, 2 denied, 10 send faults), real TCP two sessions/four requests/22 frames demonstrating old44 rejection and fresh507 success for raw and hidden authority.
* Native plan34 and pure pass21/bytes20/dates14 were rerun at `05b7a41653`; output `private/growth-equip-ticket/final-pure.log`. Native pass SQL34 plus original trigger rollback1 was also rerun after the final production changes.
* Strict Rust1.88 Clippy passed for lib, host binary and all nine new test targets. Affected rustfmt/diff check pass. Both CI bash blocks pass `bash -n`; all nine PowerShell runners parse successfully. The workflow has not yet run remotely at this handoff.

The ten native IO cases use publication callbacks plus actual SQL to compare every original committed prefix; they are not claimed as ten physical TCP disconnect tests. Actual socket tests cover normal requests, repeats, reselect, activity post-dispatch and the raw/hidden authority distinction.

## Fresh C4 mailbox boundary discovered by the network test

The real level-100 C4 creates a mail. Native tests replay its observed original `CreatedAt` clock for C4 rather than the earlier HTTP timestamp; they still compare the complete raw document including CreatedAt/ExpiresAt, key and revision. No fixture or mail marker is changed.

Original fd72 AuctionHouse.Save serializes with the default framework encoder. Native's three auction-mailbox save points used plain Value.to_string, producing different physical string escapes. Root's `8ee8f7f9eed67dfd2fd255ae6f1144ca72be2d70` changes the two old entry/session writers; this candidate includes it as `d5a6991967`. Candidate `5cd5e2d6f6` changes the staged C4 `commit_auction_document -> commit_journey_payload` writer. All use the one existing `source_state_json` implementation. No document read/cache Value/CAS behavior changes. A temporary test-side encoding conversion was completely reverted before the successful results listed above.

Root additionally verified the existing Golden nine-command/533-frame and old pinned Journey SQL92/Projection70 suites for these writer changes; their old Source pins remain their own evidence. Root's equivalent writer integration chain ends at `d191b135ae45e89f40a8d4db637a23193bf25bb4`.

## Minimal replay

Default runner mode is Plan. Supply the existing isolated localhost33360 MySQL bin and private admin config only for Execute; do not print either proof contents or admin config.

* `tools/local-parity/growth-equip-ticket-native.ps1 -Execute -SourceFixture <host fixture above> -SourceFixtureSha256 <hash> -IncludeTcp -LoginProof <same directory/login-proof.json> -LoginProofSha256 ec84447fe00eac6656e6c490c6f0f2a7599f91e59b7878dfdb36078c18ce98a1`
* `growth-equip-pass-host-native.ps1` uses its own fixture above and proof hash `8891d5f741a46a99f2b82fc7068e27a8df0f5cce3dc41b7f5b1208c2d5238590`, also `-IncludeTcp`.
* `growth-equip-ticket-edges-native.ps1` uses its own fixture above and proof hash `79fdeb40b7ee5f81a61dd9e031eb6c7dbc8594933b62c70ab1a22b1aaf9847de`, also `-IncludeTcp`.
* `growth-equip-pass-native.ps1` uses the pass-store fixture/hash above, SQL34/rollback1.

All accept `-MysqlBin`, `-AdminDefaultsFile`, optional dedicated `-TargetDir`; proofs belong to their own source fixture. The native database prefix is `dnf100_growth_equip_rust_`; users are owned `cn100_audit_<12hex>`. They validate fixture/proof hashes, source pin, server identity and exact original markers before cleanup.

The precise Actions branch is `integration/prd-growth-equip-ticket-fd72-20261230`, workflow `rust-native-growth-equip-ticket-fd72.yml`. It builds fresh fd72/.NET10 using only the repository public offline feed, checks finite resource exports, recreates all Source suites in separate databases and runs the nine exact Native gates. Only static summary/hashes are uploaded; raw fixtures/proofs/logs and the isolated labelled MySQL container are cleaned.

## Explicit remaining scope

* Other completion tickets (awakening119/122, wind/story/other items), all BattlePass operations/facts and general activity/C4 pass-family admission remain outside this finite delivery.
* Normal dual-entry TCP covers all 17 products at original level100. Below-level/slot/terminal/lock/period/format/SQL/phase boundaries are original Source35 plus Native SQL; the four raw/hidden requests additionally have actual TCP evidence.
* No multi-client race or process-kill/unknown-commit claim is added. Host retains existing CommitOutcomeUnknown behavior. Source-style ordinary DB rejection rolls back and emits its original failure response.
* Source publications for original nonzero awakening, nonempty skill-switch and nonzero guild/social/premium contexts reuse existing original encoders/getters, but the new all-17 TCP fixture does not independently cover every such combination. Preserve their existing pinned scopes and test results.
