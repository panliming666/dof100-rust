// Run only in GitHub Actions: node --test tools/source-projection/project-source.test.mjs
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { JsonSpans, main, mappingEntry, projectionParts, workflowBinaries } from './project-source.mjs';

const sourceCommit = '68d38fbd5e2a26e6cbef6a500325a27299ddac1f';
const rustCommit = '1111111111111111111111111111111111111111';
const original = Buffer.from(String.raw` {
  "outside" : -0.0,
  "Game" : {
    "\u0042ig":18446744073709551615,
    "Ticks":638900000000000001,
    "Exponential":1e+30,
    "Row": {"StateJson":" {\"gold\":18446744073709551615,\"key\":\"\\u0067old\"} ","Unicode":"é😀"},
    "Unrelated":{"old":false}
  }
} `);
const entry = { mode: 'project', top_level_keys: ['outside'], game_keys: ['Big', 'Ticks', 'Exponential', 'Row'] };
const mapping = { schema: 1, source_commit: sourceCommit, binaries: { selected: entry, auth: { mode: 'full', reason: 'Original complete auth document.' } } };
const raw = (index, map, key) => {
  const span = map.get(key);
  return index.bytes.subarray(span.start, span.end);
};

test('projection preserves UInt64, ticks, exponent, raw StateJson and UTF-8 bytes', () => {
  const index = new JsonSpans(original);
  const projection = projectionParts(index, mappingEntry(mapping, 'selected'), 'selected');
  const output = Buffer.concat(projection.parts);
  const projected = new JsonSpans(output);
  for (const key of entry.game_keys) assert.deepEqual(raw(projected, projected.game, key), raw(index, index.game, key));
  assert.deepEqual(raw(projected, projected.root, 'outside'), Buffer.from('-0.0'));
  assert.deepEqual(raw(projected, projected.game, 'Big'), Buffer.from('18446744073709551615'));
  assert.deepEqual(raw(projected, projected.game, 'Ticks'), Buffer.from('638900000000000001'));
  assert.deepEqual(raw(projected, projected.game, 'Exponential'), Buffer.from('1e+30'));
  assert.ok(output.includes(Buffer.from(String.raw`"\u0042ig":18446744073709551615`)));
  assert.equal(projected.game.has('Unrelated'), false);
  assert.equal(projection.fields.length, 5);
  for (const field of projection.fields) {
    const bytes = original.subarray(field.start, field.end);
    assert.equal(field.bytes, bytes.length);
    assert.equal(field.sha256, createHash('sha256').update(bytes).digest('hex'));
  }
});

test('unknown binary, missing keys and ambiguous/full mappings fail explicitly', () => {
  const index = new JsonSpans(original);
  assert.throws(() => mappingEntry(mapping, 'unmapped'), /Unmapped test binary/);
  assert.throws(() => projectionParts(index, { ...entry, game_keys: ['Absent'] }, 'selected'), /Missing Game source key/);
  assert.throws(() => projectionParts(index, { ...entry, top_level_keys: ['Absent'] }, 'selected'), /Missing top-level source key/);
  assert.throws(() => mappingEntry({ ...mapping, binaries: { selected: { ...entry, game_keys: ['Big', 'Big'] } } }, 'selected'), /duplicate keys/);
  assert.throws(() => mappingEntry({ ...mapping, binaries: { selected: { ...entry, top_level_keys: ['Game'] } } }, 'selected'), /instead of top_level_keys.Game/);
  assert.throws(() => mappingEntry({ ...mapping, binaries: { auth: { mode: 'full' } } }, 'auth'), /reviewed reason/);
});

test('scanner rejects malformed JSON, duplicate decoded direct keys and invalid UTF-8', () => {
  for (const invalid of ['{"Game":{"x":01}}', '{"Game":{"x":1e}}', '{"Game":{"array":[1,]}}', '{"Game":{"x":1,}}', '{"Game":{"x":"\\q"}}', '{"Game":{}} trailing', String.raw`{"Game":{"Big":1,"\u0042ig":2}}`]) {
    assert.throws(() => new JsonSpans(Buffer.from(invalid)), undefined, invalid);
  }
  assert.throws(() => new JsonSpans(Buffer.from([123, 34, 120, 34, 58, 34, 255, 34, 125])), /UTF-8/);
  assert.throws(() => new JsonSpans(Buffer.from('{"binaries":{"same":{},"same":{}}}'), { checkAllKeys: true }), /Duplicate object property/);
});

test('workflow discovery unions literal binaries and rejects dynamic invocations', () => {
  assert.deepEqual(workflowBinaries('  parity selected first first MARKER\n  parity selected second second MARKER\n  parity auth case log MARKER\n'), ['selected', 'auth']);
  assert.throws(() => workflowBinaries('  parity "$target" case log MARKER\n'), /Unrecognized parity invocation/);
  assert.throws(() => workflowBinaries('parity() {\n}\n'), /No literal parity/);
});

test('runtime manifest binds input/output bytes and full mode references unchanged input', async () => {
  const directory = await mkdtemp(join(tmpdir(), 'source-projection-actions-'));
  try {
    const source = join(directory, 'source.json');
    const map = join(directory, 'map.json');
    const output = join(directory, 'projected');
    await writeFile(source, original);
    await writeFile(map, JSON.stringify(mapping));
    const args = ['--source', source, '--mapping', map, '--output-dir', output, '--source-commit', sourceCommit, '--rust-commit', rustCommit];
    await main([...args, '--binary', 'selected', '--binary', 'auth']);
    const manifest = JSON.parse(await readFile(join(output, 'projection-manifest.json'), 'utf8'));
    assert.equal(manifest.complete, true);
    assert.equal(manifest.source_sha256, createHash('sha256').update(original).digest('hex'));
    assert.equal(manifest.outputs.auth.output_file, resolve(source));
    assert.equal(manifest.outputs.auth.output_sha256, manifest.source_sha256);
    const projected = await readFile(manifest.outputs.selected.output_file);
    assert.equal(manifest.outputs.selected.output_bytes, projected.length);
    assert.equal(manifest.outputs.selected.output_sha256, createHash('sha256').update(projected).digest('hex'));
    assert.deepEqual(await readFile(source), original);
    await assert.rejects(() => main([...args, '--binary', 'selected']), /must be empty/);
    await assert.rejects(() => main([...args, '--binary', 'unknown']), /Unmapped test binary/);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
