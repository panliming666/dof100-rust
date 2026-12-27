# Raw Source projection handoff

This is an unconnected preparation for the full gate. It changes no workflow, source Oracle, Rust business code, test function, assertion, database configuration, or required status. Run the checks and integration only in GitHub Actions. Local work read source text and existing Actions evidence, calculated byte ranges for that evidence, and wrote this proposal; the new CLI and tests have not been executed locally.

## Measured input and map

[size-baseline-861f364.json](size-baseline-861f364.json) indexes the exact historical [Actions 52080261945](https://github.com/panliming666/dof100-rust/actions/runs/52080261945) artifact `17965489206`, materialized as `native-host-861f364/source.json`. Its `source-dev-commit.txt` is `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`.

- Full UTF-8 file: **287,510,652 bytes**.
- SHA256: `0f0e840c5453ab13c0702a5ca00528c771233f31e9ce4efa185b63e4531e098c`.
- Direct `Game` value span: **271,894,590 bytes**, across 87 direct values.

The report records absolute half-open raw byte spans, without decoding or reserializing values. Value sizes exclude the enclosing property name, colon and separator whitespace. Its historical per-binary sizes include the newly assembled outer punctuation and property names, so they can be compared with the full file. These are size observations, not timings or test results.

| Game value | Exact raw bytes |
| --- | ---: |
| OrdinaryThreePickup | 38,816,530 |
| TownTrace | 28,872,013 |
| TutorialCombat | 21,011,459 |
| SelectionMutations | 16,205,293 |
| OrdinaryThreeNetwork | 12,895,663 |
| TutorialAdvanced | 9,526,750 |
| TownMovement | 9,444,319 |
| OrdinaryThreeCardClaim | 7,716,669 |
| OrdinaryThreeSettlementFlow | 6,878,958 |
| OrdinaryThreeSettlement (duplicate alias) | 6,878,958 |

For fields present in this historical artifact, the map yields the following exact outer-envelope sizes while retaining the complete listed values:

| Binary | Historical projected bytes | Full original bytes |
| --- | ---: | ---: |
| ordinary3_combat | 3,165,974 | 287,510,652 |
| selection_switch | 5,943,258 | 287,510,652 |
| town_movement | 9,444,517 | 287,510,652 |
| ordinary3_network | 15,775,293 | 287,510,652 |
| ordinary3_pickup | 38,816,735 | 287,510,652 |
| tutorial_combat | 38,823,693 | 287,510,652 |

Seven current binary mappings need fields absent from that older artifact: `daily_session`, `ordinary3_auction_restore`, `ordinary3_card_dispatch_transaction`, `ordinary3_session_transaction`, `ordinary3_settlement_transaction`, `selection_packets`, and `selection_session_transaction`. The report lists each missing key and leaves its output size null. Do not trim the map or substitute old evidence to make those projections succeed. This historical file is used only for sizing; **runtime input must be the complete Source freshly generated in the same Actions job as Rust**.

[binary-map.json](binary-map.json) and [MAPPING.md](MAPPING.md) inventory every function and included helper in 63 binaries: 59 projected and 4 explicit full-file consumers (`auth`, `game`, `roles`, `town_rest_host`). The static baseline is Rust `1b899dda0dc4d4b7c14eab2a34bb6a52e7a59365`. A read-only delta against `e9094edd6a3b8aff9cb9ae9da18fc22be7d23be3` covers its 126 full-workflow invocations across 62 binaries. Its added `SelectionWarm.StaleCases` stays inside the complete `SelectionWarm` value, requiring no new direct key. The 63rd entry, `daily_session`, was reviewed separately at `88412f79f029612b3aebfeb9c575228bbea8625f`; it retains `DailySession` and the included selection_packets module's complete union. No daily business source or workflow was transplanted here.

## Byte preservation and failure behavior

[project-source.mjs](project-source.mjs) uses a UTF-8 byte cursor to validate JSON structure and record direct root/Game value ranges. It never passes a Source number or Source string value to `JSON.parse` or `JSON.stringify`. Only property names and the small mapping/manifest objects are decoded. UInt64 lexemes, ticks, exponents, raw string escapes, `StateJson` whitespace and property order inside each value therefore remain the original bytes. Direct source property names and their relative order are retained as well.

Projection only assembles new outer root/Game punctuation around selected complete value slices. There is no case, frame, stage, command, state, raw-string, world or document pruning. The complete original `source.json` remains untouched. Full entries reference its original absolute path rather than create four additional full copies.

Preflight rejects unknown binaries, duplicate mapping keys or selected keys, malformed JSON, unsupported modes, empty projections and missing requested Source fields. It discovers literal binary names from actual `parity` calls; a dynamic/unrecognized call fails instead of being skipped. Output directories must be empty to prevent stale projections being reused. Every mapping/key error is checked before projection files are written. Later filesystem errors leave no complete manifest or success marker.

`projection-manifest.json` is written last, with `complete: true`, exact C#/Rust commits, input/map SHA256, each binary's input selection, output path/bytes/SHA256 and original per-value ranges/bytes/SHA256. Its success marker means the projection completed; it does not mean any Rust parity test passed.

## Proposed Actions wiring, for root review

Keep the existing pinned C# checkout and original Source command first. Verify its original complete-source log markers, and retain the full source/log/metadata artifact. Then, in that same job and at the same Rust checkout, run:

```bash
node --test tools/source-projection/project-source.test.mjs
node tools/source-projection/project-source.mjs \
  --source "$GITHUB_WORKSPACE/artifacts/auth/source.json" \
  --mapping tools/source-projection/binary-map.json \
  --output-dir "$GITHUB_WORKSPACE/artifacts/auth/source-projections" \
  --source-commit "$(git -C .csharp-reference rev-parse HEAD)" \
  --rust-commit "$(git rev-parse HEAD)" \
  --workflow .github/workflows/rust-native-host.yml
```

This uses the Node 20+ runtime already needed by the runner's JavaScript actions and has no package dependencies. The full workflow is deliberately unchanged in this delivery.

Each existing `parity` invocation can resolve its binary's source path from the small manifest. For example, inside its existing function:

```bash
projection_manifest="$GITHUB_WORKSPACE/artifacts/auth/source-projections/projection-manifest.json"
projected_source="$(node -e '
  const fs = require("node:fs");
  const m = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
  const binary = process.argv[2];
  if (m.complete !== true || m.rust_commit !== process.env.GITHUB_SHA ||
      !Object.hasOwn(m.outputs, binary)) throw new Error("missing/current-commit projection");
  process.stdout.write(m.outputs[binary].output_file);
' "$projection_manifest" "$target")"
CSHARP_AUTH_SOURCE_JSON="$projected_source" cargo +1.88.0 test \
  --manifest-path apps/native-host/Cargo.toml --locked --offline --test "$target" \
  "$case_name" -- --ignored --exact --nocapture --test-threads=1
```

Keep the real pipeline's existing log capture, exit-code handling, `1 passed` assertion, Rust marker checks, Source marker checks and complete full gate. This example is not a replacement parity function. Leave `CSHARP_ENTRY_METADATA_JSON` unchanged: Premium and StoryHunt consume that independent metadata input. Preserve all existing database variables.

Upload the original full evidence plus the projections and manifest. The tool runs once per complete Source generation; all exact functions in a binary reuse its one projected file. No historical source download belongs in this wiring.

## Remaining validation

The authored Actions-only test file checks UInt64/ticks/exponents, raw `StateJson` escapes and UTF-8 bytes, unknown/missing mappings, duplicate decoded keys, malformed JSON, workflow discovery, unchanged full-file references and runtime output hashes. It has not been run locally. Root should first run it in Actions, then use the newly generated full Source for every mapping, compare every selected raw span/hash, and run the unchanged parity invocations with their markers. Report actual wall time and peak memory after that run; byte reductions alone are not a measured speedup.

Future binaries or new direct Game keys require a reviewed mapping change. New nested cases within an already retained value are automatically included. The historical sizing report is not a validator of candidate behavior and must not be used as expected current business data.
