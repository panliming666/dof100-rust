# F-120 first/second awakening tickets, fd72

Candidate is independent from the frozen 17 equipment-slot tickets. It contains their committed base, then the original nine Stage1/Stage2 products at C507 action119/action122. Source pin remains `fd72e69992bcdf9cf46257469944832420df8a28`. Historical 68/c1 data retain their original pins. This adds narrow evidence under F-120, not another PRD leaf or a claim that every completion-ticket system is finished.

## Original behavior and implementation

Sources: `GameServer.cs:946/1029` (fresh C507 row and HandleAwakeningTicketAsync), `CharStore.CompletionTickets.cs:6/16/38/49`, `AwakeningProfiles.cs:23`, `CharStore.Growth.cs:41`, `GameServer.CompletionTickets.cs:13/47`, `GameServer.Adventure.cs:250`.

Products: first awakening `10318999`, `490025821`, `490710141`, `490711254`; second awakening `10303916`, `10319000`, `490025826`, `490710142`, `490711255`. The original product/category/monthly/adventure metadata is exported without changing purchase eligibility. This feature consumes already-held tickets; it does not implement the shop.

* Original C507 action119/122 uses fresh FindCharacter after request/current-owner/Town guards. Match rule stage, profile/level, current stage exactly one earlier, preserved branch, inventory uniqueness/position/lock/period/expiry and UTC cooldown. C44/action130 and wrong-stage actions reject these products without spending them.
* TicketRoute excludes the actual Source Northmyre terminal set, prefers accepted routes, then completed-prefix count, and preserves original route order on ties. Raw profile records are the existing domain table, independently rechecked against all 195 fd72 profiles.
* Explicit GrantGrowthSkills refunds only newly free overlapping ranks with the **old career** definition and original discount, preserves higher ranks/slots, then grants current floors. It does not rerun expired-contract trimming, selection repricing, expert refresh or third-awakening logic.
* Consumption, quests, grow, skills/SP and type13 pass fact share the original role/world transaction. Original commit projection, fixed-material stripping and Source JSON encoding are reused; no new Cera delta or replacement authority token is synthesized.
* Lazy ACK507, N14, actor/skills/awakening/quest projection reuse the original 17-ticket projection block extracted to a shared seven-parameter function. No second skill/awakening packet encoder is introduced. Last-use is adopted after SQL and before ACK; projection marker is adopted only after N21 succeeds.
* Actual Source has an extra N1331 after grow changes, before switch/pass post-dispatch. The shared game post now emits that owned profile only when grow actually changes; unchanged-grow slot tickets do not gain an extra snapshot read or packet. Branch and equipment do not change during this transition; Source HeroChanged is false for the covered inputs.
* Root thin bridge `bca59769aac6f58161c3774964dca458ac018ad6` is included (equivalent local cherry `618712d872`): one module declaration plus apply before the slot-ticket handler. Existing three Session fields/post-dispatch are reused; no new Session state is added.

Files: `awakening_ticket.rs`, `awakening_ticket/service.rs`, `game_awakening_ticket.rs`, finite resource, dedicated Source project and three Native targets. Shared changes are one precise helper in `premium_reconcile.rs`, original projection extraction/re-export, grow-change post, module and thin routing. Parent bridge was merged at `93ba53008e0d15c1bb66975e012845dcaf08dd70`, incorporating the latest official `c808` lineage supplied by root.

## Actual evidence

Private root: `D:/dnf/rust-parity-audit/local-env/`. Fixtures/proofs and raw logs remain private.

| Input | SHA256 | Actual scope |
|---|---|---|
| `private/awakening-ticket/metadata.json` | `43a0c3dee8da14dd907ed78b981c013e12985b01dac0ad32341515f4e9500615` | Original nine rules, 195 profiles, 693 initial-skill cases, 96 branch flags, Northmyre terminals and four embedded blob hashes |
| `private-host-runs/20261230004005873-61b8459b/source.json` | `5f035045676dc5319e6ce4d355b0411cf40f9437a2f013259bc60ba8377e6005` | Actual Store18; ten second-awakening inputs first consume a real first-awakening ticket |
| `private-host-runs/20261230005230747-3c191fd4/source.json` | `67321e3bf9e4bafbafd311294c3bd35fb8006d77cae546b385c5ca9bf14cb3a7` | Original HTTP/585/C8/C4 plus 18 successful actions, 254 complete frames, 54 C44/action130/wrong-stage refusals, 18 repeats |
| `private-host-runs/20261230005211270-ef4d1c68/source.json` | `b54fccc9dadbb1cccb8f779d07e4a0221f362b1041dc6740ec5d7235b9bbea3f` | Separate old null-craft C4: first action succeeds, second C4 aborts in original ApplyCraftAttributes, complete partial frames/state retained; Source-only |

Host proof beside the normal host fixture has SHA256 `0a1fa62124629a8ecf22685d62a28d605b220cbf646ce0a83015e705b8879c9a`. Never print its contents. Reference DLL SHA256 is `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`; local Source runners verify that hash and the clean fd72 checkout before reuse. CI instead builds the exact source checkout with .NET10/public offline packages.

Qualification is real creation branch + actual AddExp. Each second-awakening archive has a real preceding first-ticket CommitCompletionTicket. No direct high grow nibble or CurrentPlayer/phase/entitlement flag is written to force success. Ordinary host and legacy-null host are explicit distinct modes; the old null input was not silently rewritten into an ordinary archive.

Source host itself completed all assertions and emitted its actual 254-frame PASS. Its first wrapper had predicted 236, so that wrapper summary records `missing-pass-marker` with cleanup=true. The extra eighteen packets are the observed N1331 post, not dropped frames. The wrapper was corrected to require 254; the original fixture/proof were preserved and reused. CI checks the corrected marker on fresh Source, without relying on that failed wrapper status.

Native:

* Metadata9/195/693/96 and complete raw plan18 passed. All four original embedded blob hashes match the existing historical catalog; its old source pin was not relabelled.
* SQL18/254 frames/54 refusals/18 repeats passed with all role fields/raw strings, accounts, complete documents, world revision/state and current-ID-only cache adoption.
* `private-host-runs/20261230011018475-35fd92b5/summary.json`, producer `8f5bc61435efee3a7bbf94d073c08394f4e0b425`: SQL and **real TCP** both passed; TCP selects 18 original roles and compares all 254 frames, 54 refusals and 18 repeats. ResourcesCleaned=true. TCP duration 46s.
* The first C4's original Finished[5]/[6] timestamp precedes its mail timestamp by one second. The test Clock starts at the actual original challenge timestamp and switches to the actual mail timestamp only after observing the real corresponding commit in its own isolated world. It never changes fixtures, role qualification, hidden tokens or stored state. All world/document values and raw document bytes still compare exactly. Later ordinary entries with no new Finished fact use their observed mail clock directly. No widened time window is used.
* After the dev-lineage merge `93ba53008e`, strict Rust1.88 Clippy passed for lib/bin/new three targets and affected old slot/publication targets (exit0, 27.14s).
* Final merged production replay: `private-host-runs/20261230013007388-8f71b035/summary.json`, producer `3a6ba7f6656157222a79a6b5ec648d31ae748b10`, Status=passed, IncludesTcp=true, ResourcesCleaned=true. SQL18/254/54/18 and real TCP18 selections/254/54/18 all passed again with the unchanged Source/proof hashes above. This follows restoration of the original isolated MySQL UUID/datadir. A preceding preflight collided with the copied slot-ticket suite lock; only the test lock name was isolated, with no production changes.

## Replay and CI

Default PowerShell mode is Plan. Local Native replay:

`tools/local-parity/awakening-ticket-native.ps1 -Execute -MysqlBin <isolated MySQL bin> -AdminDefaultsFile <private admin cnf> -SourceFixture <normal-host source above> -SourceFixtureSha256 67321e3bf9e4bafbafd311294c3bd35fb8006d77cae546b385c5ca9bf14cb3a7 -IncludeTcp -LoginProof <same directory/login-proof.json> -LoginProofSha256 0a1fa62124629a8ecf22685d62a28d605b220cbf646ce0a83015e705b8879c9a`

Source runners: `awakening-ticket-source.ps1` (Store18), `awakening-ticket-host-source.ps1` (`--host-normal`), `awakening-ticket-legacy-source.ps1` (unchanged old null archive, `--host`). Each uses owned schemas/users and optional verified original DLL, never private NuGet sources. The normal fixture is reused for SQL then TCP in one initialized isolated schema.

Workflow `rust-native-awakening-ticket-fd72.yml`, branch `integration/prd-awakening-ticket-fd72-20261230`: fixed fd72/.NET10.0.100/Rust1.88, original metadata/store/normal host/legacy exception, four exact Native gates, affected strict compilation, pinned/limited isolated MySQL, private logs and only static summary/hashes uploaded. Both bash blocks pass bash-n; four PowerShell runners parse successfully. Remote execution is root's responsibility.

## Remaining scope

* Live Store/SQL/TCP product cases use job0/branch1 at level100. Other jobs/branches have actual profile/floor/catalog conformance, not a new all-career end-to-end claim. Paid overlap refund cases, contracted/custom old skill combinations, additional level/cooldown/failure/concurrency boundaries remain subsequent independent coverage.
* Native reproduction of the null-craft C4 failure prefix is not claimed by this ticket delivery. Store18 preserves the original nullable archive; normal host is a different explicit input.
* No source/host claim is added for Wind ticket490025838, third awakening, unrelated completion products, general BattlePass operations or every C4 output. C4 is an actual prerequisite here; the compared ticket batches and full physical state are the stated scope.
