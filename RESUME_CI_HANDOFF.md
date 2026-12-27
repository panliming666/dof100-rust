# Independent public town resume CI

This branch is based on `4962d1d34dae30e36fd928ea3d0b6cb1d499ffd3`, independently of the frozen e909 candidate and the main full/daily work. It adds only the `resume` forwarding case in `FocusedOracle.cs`, the new `.github/workflows/rust-native-resume.yml`, and this handoff. Existing selection/combat/cards profiles, Program behavior, the full gate, business code and acceptance assertions are unchanged.

The entry is `--focused resume <output.json>`. Forwarding occurs before the old three-profile validation and calls the existing `NativeTownResumeFocusedOracle.Run` directly. The helper initializes a real account/role, executes both original complete resume Source Oracles, and writes Source, metadata and the genuine production catalog together. No archive replay or historical Source artifact is used.

## Actions isolation and pins

- Rust checkout is explicitly `github.sha`, and its actual `git rev-parse HEAD` must agree before Source or tests execute. `FOCUSED_RUST_COMMIT` is taken from that verified actual HEAD.
- The actual C# checkout is fixed to `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`; `TOWN_RESUME_SOURCE_COMMIT` is taken from that checkout and checked against the pin.
- Rust 1.88.0 uses locked fetch followed by offline targeted clippy and exact tests. Formatting is checked in Actions. .NET uses the existing 10.0.x setup. Checkout, setup-dotnet and upload-artifact retain the existing pinned Actions SHAs.
- MySQL retains `docker.io/library/mysql@sha256:40cbe63f35f4ebcf8261d4bf3eceabce8a7d0043fef38b36315206a0c91a60ea`, bound only to `127.0.0.1:33360` in this runner. Its container has a dedicated resume label and cleanup trap.
- Numeric suffix `${GITHUB_RUN_ID}${GITHUB_RUN_ATTEMPT}4` creates/grants `dnf100_game_source_<digits>`, `dnf100_game_preview_<digits>`, and `dnf100_resume_rust_<digits>`. The runner is given the game-source name directly, avoiding an uncreated auth-to-game translation.
- Push triggering is restricted to `ci/town-resume-*`, with `workflow_dispatch` retained. Root can publish this local integration branch to a remote CI reference such as `ci/town-resume-20261227`. The existing dev/integration branch filters in the old full/focus workflows do not match that reference and are left unchanged.
- Concurrency is `native-host-resume-${github.ref}` with cancellation disabled. It does not share the old focus/full groups or cancel their runs.

The Source environment is `CN100_MYSQL_CONNECTION`, `CSHARP_GAME_PREVIEW_DATABASE`, `TOWN_RESUME_SOURCE_COMMIT` and `FOCUSED_RUST_COMMIT`. Both Rust targets retain `CSHARP_AUTH_SOURCE_JSON`, `CSHARP_ENTRY_METADATA_JSON`, `RUST_RESUME_TEST_DATABASE`, `RUST_AUTH_TEST_PASSWORD`, `TOWN_RESUME_SOURCE_COMMIT` and `FOCUSED_RUST_COMMIT` in the same shell. All fixture SQL uses the dedicated resume schema.

## Exact tests and evidence requirements

Each invocation selects one real ignored test with `--ignored --exact --nocapture --test-threads=1` and checks the actual `test result: ok. 1 passed; 0 failed; 0 ignored;` line and its own Rust/Source markers:

| Binary | Exact test | Rust marker |
| --- | --- | --- |
| town_resume | actual_csharp_town_resume_rules_and_sql_save_boundaries | RUST_TOWN_RESUME_SOURCE_PASS |
| town_resume_movement | actual_csharp_town_resume_movement_admission_and_publication_boundaries | RUST_TOWN_RESUME_MOVEMENT_SOURCE_PASS |

The four Source markers are `CSHARP_FOCUSED_RESUME_SOURCE_PASS`, `CSHARP_TOWN_RESUME_SOURCE_PASS`, `CSHARP_TOWN_RESUME_METADATA_SOURCE_PASS`, and `CSHARP_TOWN_RESUME_MOVEMENT_SOURCE_PASS`. The overall `CSHARP_FOCUSED_SOURCE_COMPLETE profile=resume` marker is also required. Metadata may be logged twice because both genuine components extract it; the workflow checks existence, not a fabricated occurrence count.

The provenance step checks exact focused schema/profile/pins/completion and component order; the two-component Game envelope; same-directory metadata/catalog filenames; both exact sidecar byte SHA256 hashes; and equality between the direct catalog, metadata.TownResume, and both components' Metadata. Catalog schema and structure are checked, including all 92 distinct region pairs (82 public and ten privilege-only), typed rectangles, 20 distinct exits into public regions, and the Source BladeSong list.

Coverage remains complete: TownResume rule/store/public/restore/policy/world/read counts are 754/11/8/12/48/2/9. Movement has all 17 variants, seven actual C4 malformed-value admissions, 21 successful per-frame checkpoints, and three genuine IOException prefix witnesses. The existing Rust tests retain every byte/state/raw-CAS/SQL assertion; the workflow does not replace them with counts.

`artifacts/resume/` keeps all three Source JSON files in the same directory, complete Source/log/world evidence, exact commit text files, provenance hashes, coverage summary, both Rust logs, target/marker inventory and final result. The artifact name includes exact Rust SHA and attempt. Nothing packages or writes a runtime resource automatically: root can obtain the real catalog attachment only after this gate passes.

## Source capture dependency and remaining host work

The base 4962 movement Source capture has a separate, identified disposed-stream issue in its transport-failure samples: original SendAsync disposes the stream on IOException, while the old capture sought the original MemoryStream. The B owner's independent fix is `59b3e2f22cfed02c8b49618e1094e7cc0e954305`, which decodes a new reader over `stream.ToArray()`. Cherry-pick that Source-only capture fix before launching this isolated branch. This CI patch does not change the original dispose, exceptions, source results or test assertions. Without the capture fix, complete helper markers are absent and the gate correctly fails during Source generation.

This is a component/SQL gate. C7/disconnect/C36/C16/held host wiring, catalog resource packaging, native TCP continuity, full special-channel policy and the existing complete-host gate remain separate root work described in `TOWN_RESUME_HANDOFF.md`. No deployment or PVF change is performed.

Local work was restricted to static reads, these three file edits and Git formatting checks. No local build, clippy, test, .NET, database, client or projection execution was performed. All execution and pass claims await GitHub Actions.
