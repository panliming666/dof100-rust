# Public town resume production handoff

Branch: `integration/parallel-town-production-20261227`, based on root `0e7926a`.
Pinned Source: `panliming666/dof100` dev `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`.
This is independent of the frozen `e909` candidate. Nothing was merged, pushed or deployed. Local work was limited to reads/edits, Git and `cargo fmt`; build, clippy, tests, .NET, Source and SQL execution remain pending GitHub Actions.

The original B implementation from `51b07e3d7f698b15cb1bd0a60dc35949a6c559ac` is included here in `town_resume.rs`, its original Source oracle and ignored test. The test now consumes the actual production module rather than compiling a second nominal module by path. The earlier B branch and `08dabbf944e1075d15cb0f6239dc6a3a3d1635d2` remain unchanged. Do not cherry-pick the original three-file B commit again after this production commit. The pre-existing A `HANDOFF.md` was left untouched.

## Production behavior and API

- `town_entry.rs` accepts the `last_public_town` key without imposing a type on its value. Actual C4 Source evidence covers null, string, empty object, bad Town number, boolean, array and invalid direction. Saved-location Read/Allowed rules decide restoration independently; malformed saved data does not reject the whole role.
- `town_movement.rs` owns the single production module via `#[path = "town_resume.rs"] pub mod resume`. No `lib.rs` registration is needed to compile or test this branch. If root wants its original root-level module name, use `pub use town_movement::resume as town_resume;`, not a second `pub mod town_resume` declaration.
- Existing `plan`, `plan_unselected`, `plan_movement` and `poll_held` retain their previous signatures and opt-in behavior. The new `plan_with_resume(snapshot: Option<&NativeAccountSnapshot>, row: Option<&CharacterRecord>, opcode, body, context, ResumeAuthority)` and `poll_held_with_resume(row, context, authority)` accept the actual catalog and policy. The C15 selector still needs its snapshot, as before.
- The ordinary public movement extension admits only the 82 Source Regions, under explicit ordinary channel 22 / SpecialRunKind zero authority. Existing 38/0..6 and tutorial 130/142 support remains. PrivilegeOnly 35 is not silently added as public travel; unknown town/area pairs remain outside this implementation. Public movement does not invent a per-sample coordinate clamp or a level/quest travel guard: original Allowed checks still govern saving/restoring. Full special-channel travel routing remains the host's separate scope.
- C35-on-mat and held exits choose the real remembered Seria door before building N23/N24 packets. C36 parses the arrival, calls the actual-equivalent login-room resolve, applies the known BladeSong town correction (including retaining incoming Dir as Source does), and computes SeriaEntryTown before planning the remember boundary. Late movement uses the full Regions + PrivilegeOnly street rectangles; unknown rectangles do not grant travel.
- `ResumeMovementPlan` contains the movement, an optional `RememberTransition`, and `scene_runtime`. A C36 transition is `BeforeScene`; a direct/held exit transition is `AfterScene`. The transition's `resume::Runtime` is the Source state at the save call, not a later merged state. `scene_runtime` is the Source state during the actual N23/N24 writes: C36 changes Phase to Town only after both writes, while direct exits clear InLoginRoom in RememberPublicTown after writing.
- `execute_with_resume(store, authority, state, plan, current_owner, now, publisher)` is the production SQL/publication adapter. Its publisher receives each packet, exact scene runtime and current physical/logical state. BeforeScene saves run before publication; AfterScene saves run only after all writes succeed. It returns `ResumeExecution<E>` with snapshot/Selected, final or failure-prefix runtime, remember outcome, packets written and an optional publisher error. Thus tests exercise the production ordering adapter, not a test-only copy of the ordering.

`state.snapshot` is physical SQL authority. `state.selected` is the exact logical source row. On a successful remember, the service explicitly derives Selected using `source_selected_runtime`; raw StateJson CAS still compares only id/owner/exact string, preserving the Level-only stale-header success witness. Do not substitute the newer complete-header cache matching performed by `source_selected_physical`. Pure world saves update only the snapshot through `adopt_world_save`. The original zero-pool raw whitespace/escaped-key distinction is retained.

## Root host wiring still required

The branch deliberately does not edit `game.rs`, `lib.rs`, `store.rs`, global GameOracle registration or any workflow. It also does not touch `94caa77`, `073fa93`, `43cc11ab`, new 39/46 wrappers or daily-session work.

1. Generate/package the real catalog described below and create a single checked `TownResumeCatalog` instance. Supply the host's actual current ownership and explicit policy. Current native config does not yet carry arbitrary channel/SpecialRunKind/BladeSong authority; do not infer permissive values for unsupported channels.
2. Replace both the normal movement call (`game.rs` movement dispatch around baseline line 1013) and idle held-door call (`poll_town_door` around line 459) with the new opt-in plan + `execute_with_resume`. Adopt the returned snapshot and logical Selected. In the publication callback adopt the supplied scene runtime before writing each packet. If publication fails, retain `ResumeExecution`'s failure-prefix state/runtime before propagating its publisher error; do not execute an AfterScene save. Once successful, adopt the final runtime. Do not overwrite returned Selected from the old `plan.movement.character` clone.
3. Keep the existing socket suffix/presence/appearance hooks. The held Source path performs SyncTownPresence after its exit; the planner/executor here publishes area packets and leaves presence synchronization to the existing host layer.
4. Add C7 remember while Selected still names the old role and phase still names the old town, before `selected = None` / `apply_ordinary_deselection`. Source then clears Selected and unregisters/LeaveRest; preserve the existing coordinated C4 assignment-before-unregister behavior. C4 itself is not an unregister-time remember substitute.
5. Add disconnect remember before rest/online teardown under the command cleanup gate. Source also remembers on confirmed dungeon departure before copying PreDungeonTown fields. These sites are separate from movement. A role saved only on C7 would still miss closing the socket or entering a dungeon.

`execute_with_resume` does not invent a C7 festival/party/rest pipeline or a disconnect callback. Those remain root integration, and native TCP continuity has not been validated by these component tests.

## Source registration and genuine catalog

`NativeTownResumeFocusedOracle.Run(outputPath)` is a new independent runner. It reuses real CharStore initialization/account/role creation and existing PreviewStore isolation, then executes both `NativeTownResumeOracle.Read` and `NativeTownResumeMovementOracle.Read` completely. It does not replay the old 204/222 archive runner or import an old fixture.

Root can add a forwarding `resume` profile before the existing shared NativeFocusedOracle profile validation:

```csharp
if (profile == "resume") { await NativeTownResumeFocusedOracle.Run(outputPath); return; }
```

Program/FocusedOracle were intentionally not changed because those files belong to the other coordinator/CI work. The intended invocation after that registration is `--focused resume <output.json>`.

Required Source env: `FOCUSED_RUST_COMMIT` (actual exact tested Rust checkout SHA), `TOWN_RESUME_SOURCE_COMMIT` (actual source checkout SHA, must equal the fixed 68d38f pin), `CN100_MYSQL_CONNECTION` pointing to isolated `dnf100_auth_source_<digits>` or `dnf100_game_source_<digits>` on 127.0.0.1:33360 as cn100_audit, and `CSHARP_GAME_PREVIEW_DATABASE=dnf100_game_preview_<digits>`. Source/game/preview schemas must be pre-created/granted in Actions. The runner converts auth-source names to game-source names exactly as the other focused runner does. Source credentials are never output.

The output wraps `Game.InitialAccount`, `Game.TownResume` and `Game.TownResumeMovement`, with `Focused.Profile=resume`, exact Source/Rust pins, Complete and the exact two-component list. The sidecars are `<stem>-metadata.json` (common focused MetadataFile/MetadataSha256/MetadataKeys contract) and `<stem>-town-resume-catalog.json` (the direct production catalog with its own CatalogFile/SHA256). Catalog bytes are serialized from this run's actual Source Metadata only. No generated catalog resource was fabricated or checked in here. After the Actions checks succeed, root can package the catalog attachment under `resources/native-entry/town-resume-catalog.json` and initialize `TownResumeCatalog::from_source_json` once. Shipping runtime does not need C#, Source cases or MySQL Source schemas to load metadata.

The original Source oracle provides 754 rule cases, 48 real policy cases, 11 save cases, eight public/C7 cases, 12 restore cases (one actual C7 -> fresh CharStore/GameServer -> new C4 -> helper path), two pure-world-save cases and nine Read cases. New movement evidence provides 17 complete Source cases and seven actual C4 malformed-value admissions. Source ObservedStream records runtime, Selected, physical row, world JSON and revision for each successfully written frame. Three actual IOException fixtures stop at the first/second area write: direct exits retain the old SQL position without their after-scene save, while C36 retains its already committed save even if N23 fails. Transport-disconnect remembering remains a separate Source finally hook.

## Exact Actions targets and coverage limits

Run each ignored target separately with `--ignored --exact --nocapture`, requiring exactly one test pass:

```text
cargo test --manifest-path apps/native-host/Cargo.toml --locked --offline --test town_resume actual_csharp_town_resume_rules_and_sql_save_boundaries -- --ignored --exact --nocapture
cargo test --manifest-path apps/native-host/Cargo.toml --locked --offline --test town_resume_movement actual_csharp_town_resume_movement_admission_and_publication_boundaries -- --ignored --exact --nocapture
```

Rust env: `CSHARP_AUTH_SOURCE_JSON`, `RUST_RESUME_TEST_DATABASE=dnf100_resume_rust_<digits>`, `RUST_AUTH_TEST_PASSWORD`, and `FOCUSED_RUST_COMMIT` for focused provenance. The tests use only their dedicated loopback schema, initialize its native tables, and clear only its fixture data. The shared Source reader verifies focused pin/component/completion fields and the catalog bytes' SHA256 and exact Metadata equivalence; it retains compatibility with a full Source document without a Focused wrapper.

Require `CSHARP_FOCUSED_RESUME_SOURCE_PASS`, `CSHARP_TOWN_RESUME_SOURCE_PASS`, `CSHARP_TOWN_RESUME_METADATA_SOURCE_PASS`, `CSHARP_TOWN_RESUME_MOVEMENT_SOURCE_PASS`, `RUST_TOWN_RESUME_SOURCE_PASS`, and `RUST_TOWN_RESUME_MOVEMENT_SOURCE_PASS`. Preserve exact source/Rust commit proof, both JSON sidecars, full Source document, logs and all test output as artifacts. Existing full-host gate remains required; this branch makes no test-pass claim before Actions runs.

The new movement target asserts 17 cases, seven admissions, 21 successfully written source frames, eight BeforeScene boundaries, three reached AfterScene boundaries and three real transport failure witnesses. Every retained frame is compared byte-for-byte, and its volatile/physical/logical/world/revision checkpoint is checked. It also tests full-catalog street acceptance versus outside-street late reports and retains the deliberate unknown-pair scope boundary. Unwitnessed/unfinished: root host registration and TCP flow; nonempty custom BladeSong whitelist beyond pinned configuration; complete special-channel routing; selected slot-header edits; ambiguous SQL commit results; full C7 festival/party/rest effects; production resource packaging and final host publication integration.

Source transport-prefix follow-up: the new movement Oracle decodes `stream.ToArray()` through a separate read-only MemoryStream because original WriteNativeAsync disposes the transport on IOException. The original exception, disposal, successful frame prefix and every SQL/runtime assertion remain unchanged; this follow-up was checked statically without executing Source locally.

## PRD resumed: production native-host integration

The previous independent focused gate was repaired without changing its assertions:
[run 52102934335](https://github.com/panliming666/dof100-rust/actions/runs/52102934335)
tested Rust `38bd8d5ee6c41239ae89decb0ae8b9058a363504` against
Source `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`. Both exact tests passed.
Artifact `17974080363` ZIP digest
`88f6bd6a24988cae323e2a955cce6bc6e920a730d81225d28aaa368dbeeaa69b`
was verified; the packaged `town-resume-catalog.json` is its direct
Source-generated file with SHA-256
`df8b2fabdfef429ba2f4f9154868a54e7a49f091529c96b830387b246b503368`.
The new gate checks the packaged bytes against its own regenerated Source catalog.

NativeGameServer now initializes that checked catalog; the production dispatcher
passes its explicit ordinary-channel policy, real peer/account ownership, current
physical SQL snapshot and existing logical Selected to the tested movement service.
C7 and transport close remember before Selected/online teardown; ordinary C16
calls the remember boundary before its pre-dungeon position/fatigue stage.
Idle held-door publication is serialized with the command gate. No test fixture
or C# execution is consulted by the shipping host.

New ignored test `actual_native_host_town_resume_roster_and_reconnect` uses the
production HTTP/TCP host and isolated MySQL. It compares the six actual landing
frames against real Source-dispatch frame evidence (normalizing only independent
connection sequence/checksum, which the live stream validates), checks C35
volatility, C7 persistence, C36 restore, disconnect persistence, and a fresh
host instance's reconnect. This does not claim independent full Source TCP
capture or complete special-channel/presence behavior. The prior two Source
targets remain unchanged. The new exact commit must pass all three focused
targets in Actions before integration; the integrated full host gate remains
required and this work has not merged into dev.

The production host candidate was independently rechecked against its downloaded
Actions evidence, [run 52103730247](https://github.com/panliming666/dof100-rust/actions/runs/52103730247),
Rust `149747e6ac711202eb276d0a82876f05056a5417`. All three exact targets
completed, and artifact `17973288469` ZIP SHA-256 was
`b1dc3e2a4dc87020087b60e42be2250f1cb4f5255fca2476cba382ab82f9574e`.
The native test saw `http=2 select=3 scene-frames=6 roster-save=1 disconnect-save=1`.
The regenerated Source catalog matches the shipped bytes.

A follow-up expands that native test with deterministic C623 held-door motion
and idle-loop publication after a true fresh host reconnect, and verifies all
seven actual Source malformed-value C4 admissions plus missing and out-of-range
Dir from original ReadCases. Each of nine fixtures must receive complete native
C4 and default-door Source frames and retain the exact saved-field value.
C623 publication is explicitly synchronized with the native C637 dispatcher
after the actual delayed frames; Source's save-before/after gates remain
unchanged. This follow-up is a candidate requiring its own exact Actions result.
