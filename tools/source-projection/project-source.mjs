#!/usr/bin/env node
// Project one freshly generated oracle document without decoding its values.
// Only JSON property names and the small mapping file are JSON.parse'd.
import { isUtf8 } from 'node:buffer';
import { createHash } from 'node:crypto';
import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const fail = message => { throw new Error(message); };
const isSpace = byte => byte === 32 || byte === 9 || byte === 10 || byte === 13;
const isDigit = byte => byte >= 48 && byte <= 57;
const isHex = byte => isDigit(byte) || byte >= 65 && byte <= 70 || byte >= 97 && byte <= 102;
const simpleEscapes = new Set([34, 92, 47, 98, 102, 110, 114, 116]);

/** A validating byte cursor. No source number or source string value is parsed. */
export class JsonSpans {
  constructor(bytes, { checkAllKeys = false } = {}) {
    if (!Buffer.isBuffer(bytes) || !isUtf8(bytes)) fail('Source must be valid UTF-8 bytes.');
    this.bytes = bytes;
    this.checkAllKeys = checkAllKeys;
    this.game = null;
    const root = this.object(this.space(0), 0, 'root');
    if (this.space(root.end) !== bytes.length) fail('Trailing bytes after source object.');
    this.root = root.fields;
  }

  space(index) {
    while (index < this.bytes.length && isSpace(this.bytes[index])) index++;
    return index;
  }

  string(index) {
    const bytes = this.bytes;
    if (bytes[index++] !== 34) fail(`Expected JSON string at byte ${index - 1}.`);
    while (index < bytes.length) {
      const byte = bytes[index++];
      if (byte === 34) return index;
      if (byte < 32) fail(`Unescaped control byte at ${index - 1}.`);
      if (byte !== 92) continue;
      const escape = bytes[index++];
      if (simpleEscapes.has(escape)) continue;
      if (escape !== 117) fail(`Invalid JSON escape at byte ${index - 1}.`);
      for (let count = 0; count < 4; count++) {
        if (!isHex(bytes[index++])) fail(`Invalid Unicode escape at byte ${index - 1}.`);
      }
    }
    fail('Unterminated JSON string.');
  }

  value(index, depth) {
    if (depth > 512) fail('Source JSON nesting exceeds 512.');
    const bytes = this.bytes;
    index = this.space(index);
    if (bytes[index] === 34) return this.string(index);
    if (bytes[index] === 123) return this.object(index, depth).end;
    if (bytes[index] === 91) {
      index = this.space(index + 1);
      if (bytes[index] === 93) return index + 1;
      for (;;) {
        index = this.space(this.value(index, depth + 1));
        if (bytes[index] === 93) return index + 1;
        if (bytes[index] !== 44) fail(`Expected array delimiter at byte ${index}.`);
        index = this.space(index + 1);
      }
    }
    if (bytes[index] === 116 || bytes[index] === 102 || bytes[index] === 110) {
      const literal = bytes[index] === 116 ? 'true' : bytes[index] === 102 ? 'false' : 'null';
      if (bytes.toString('ascii', index, index + literal.length) !== literal) fail(`Invalid literal at byte ${index}.`);
      return index + literal.length;
    }
    const start = index;
    if (bytes[index] === 45) index++;
    if (bytes[index] === 48) index++;
    else {
      if (!(bytes[index] >= 49 && bytes[index] <= 57)) fail(`Expected JSON value at byte ${start}.`);
      while (isDigit(bytes[index])) index++;
    }
    if (bytes[index] === 46) {
      index++;
      if (!isDigit(bytes[index])) fail(`Invalid fraction at byte ${index}.`);
      while (isDigit(bytes[index])) index++;
    }
    if (bytes[index] === 101 || bytes[index] === 69) {
      index++;
      if (bytes[index] === 43 || bytes[index] === 45) index++;
      if (!isDigit(bytes[index])) fail(`Invalid exponent at byte ${index}.`);
      while (isDigit(bytes[index])) index++;
    }
    return index;
  }

  object(index, depth, collect = null) {
    if (depth > 512) fail('Source JSON nesting exceeds 512.');
    const bytes = this.bytes;
    if (bytes[index] !== 123) fail(`Expected JSON object at byte ${index}.`);
    const fields = collect || this.checkAllKeys ? new Map() : null;
    index = this.space(index + 1);
    if (bytes[index] === 125) return { end: index + 1, fields };
    for (;;) {
      const keyStart = index;
      const keyEnd = this.string(index);
      // Names only: source values never pass through JS number conversion.
      const key = fields ? JSON.parse(bytes.toString('utf8', keyStart, keyEnd)) : null;
      if (fields?.has(key)) fail(`Duplicate ${collect ?? 'object'} property ${key}.`);
      index = this.space(keyEnd);
      if (bytes[index] !== 58) fail(`Expected object colon at byte ${index}.`);
      const start = this.space(index + 1);
      let end;
      if (collect === 'root' && key === 'Game') {
        const game = this.object(start, depth + 1, 'Game');
        this.game = game.fields;
        end = game.end;
      } else end = this.value(start, depth + 1);
      fields?.set(key, { key_start: keyStart, key_end: keyEnd, start, end, bytes: end - start });
      index = this.space(end);
      if (bytes[index] === 125) return { end: index + 1, fields };
      if (bytes[index] !== 44) fail(`Expected object delimiter at byte ${index}.`);
      index = this.space(index + 1);
    }
  }
}

function names(value, label) {
  if (!Array.isArray(value) || value.some(key => typeof key !== 'string' || !key)) fail(`${label} must be a string array.`);
  if (new Set(value).size !== value.length) fail(`${label} contains duplicate keys.`);
  return value;
}

export function mappingEntry(mapping, binary) {
  if (!mapping || mapping.schema !== 1 || !mapping.binaries || typeof mapping.binaries !== 'object' || Array.isArray(mapping.binaries)) fail('Mapping schema 1 and binaries are required.');
  if (!/^[a-z][a-z0-9_]*$/.test(binary)) fail(`Invalid test binary name ${binary}.`);
  if (!Object.hasOwn(mapping.binaries, binary)) fail(`Unmapped test binary: ${binary}.`);
  const entry = mapping.binaries[binary];
  if (!entry || typeof entry !== 'object' || Array.isArray(entry)) fail(`Invalid mapping entry for ${binary}.`);
  if (entry.mode === 'full') {
    if (typeof entry.reason !== 'string' || !entry.reason.trim()) fail(`Full mode requires a reviewed reason: ${binary}.`);
    if (entry.game_keys?.length || entry.top_level_keys?.length) fail(`Full mapping must not also select keys: ${binary}.`);
    return entry;
  }
  if (entry.mode !== 'project') fail(`Unsupported mapping mode for ${binary}.`);
  const game = names(entry.game_keys, `${binary}.game_keys`);
  const top = names(entry.top_level_keys, `${binary}.top_level_keys`);
  if (top.includes('Game')) fail(`Use game_keys or full mode instead of top_level_keys.Game: ${binary}.`);
  if (!game.length && !top.length) fail(`Empty projection for ${binary}.`);
  return entry;
}

/** Every copied value and every copied property name comes from the source. */
export function projectionParts(index, entry, binary) {
  const top = new Set(entry.top_level_keys);
  const game = new Set(entry.game_keys);
  for (const key of top) if (!index.root.has(key)) fail(`Missing top-level source key for ${binary}: ${key}.`);
  for (const key of game) if (!index.game?.has(key)) fail(`Missing Game source key for ${binary}: ${key}.`);
  const parts = [Buffer.from('{')];
  const fields = [];
  let rootCount = 0;
  const property = (key, span, target) => {
    target.push(index.bytes.subarray(span.key_start, span.key_end), Buffer.from(':'), index.bytes.subarray(span.start, span.end));
    fields.push({ scope: target === parts ? 'top_level' : 'Game', key, start: span.start, end: span.end, bytes: span.bytes, sha256: digest(index.bytes.subarray(span.start, span.end)) });
  };
  // Retain the source's relative property order as well as all raw value bytes.
  for (const [key, span] of index.root) {
    if (key === 'Game' && game.size) {
      if (rootCount++) parts.push(Buffer.from(','));
      parts.push(index.bytes.subarray(span.key_start, span.key_end), Buffer.from(':{'));
      const gameParts = [];
      let gameCount = 0;
      for (const [gameKey, gameSpan] of index.game) {
        if (!game.has(gameKey)) continue;
        if (gameCount++) gameParts.push(Buffer.from(','));
        property(gameKey, gameSpan, gameParts);
      }
      parts.push(...gameParts, Buffer.from('}'));
    } else if (top.has(key)) {
      if (rootCount++) parts.push(Buffer.from(','));
      property(key, span, parts);
    }
  }
  parts.push(Buffer.from('}'));
  return { parts, fields };
}

export function workflowBinaries(text) {
  const result = new Set();
  for (const line of text.split(/\r?\n/)) {
    if (!/^\s+parity\s+/.test(line)) continue;
    const match = /^\s+parity\s+([a-z][a-z0-9_]*)\s+\S+\s+\S+\s+\S+/.exec(line);
    if (!match) fail(`Unrecognized parity invocation: ${line.trim()}`);
    result.add(match[1]);
  }
  if (!result.size) fail('No literal parity invocations found in the workflow.');
  return [...result];
}

function argumentsFor(argv) {
  const args = { binaries: [] };
  const single = new Set(['source', 'mapping', 'output-dir', 'rust-commit', 'source-commit', 'workflow']);
  for (let at = 0; at < argv.length; at += 2) {
    const flag = argv[at]?.replace(/^--/, '');
    const value = argv[at + 1];
    if (!argv[at]?.startsWith('--') || !value || value.startsWith('--')) fail('Expected --name value arguments.');
    if (flag === 'binary') args.binaries.push(value);
    else if (single.has(flag) && args[flag] === undefined) args[flag] = value;
    else fail(`Unknown or repeated argument: ${argv[at]}.`);
  }
  for (const key of ['source', 'mapping', 'output-dir', 'rust-commit', 'source-commit']) {
    if (!args[key]) fail(`Required argument --${key}.`);
  }
  for (const key of ['rust-commit', 'source-commit']) {
    if (!/^[0-9a-f]{40}$/.test(args[key])) fail(`--${key} must be an exact lowercase Git commit.`);
  }
  if (!args.workflow && !args.binaries.length) fail('Select binaries using --workflow and/or --binary.');
  return args;
}

export async function main(argv) {
  const args = argumentsFor(argv);
  const input = resolve(args.source);
  const output = resolve(args['output-dir']);
  const mappingPath = resolve(args.mapping);
  const [bytes, mappingBytes] = await Promise.all([readFile(input), readFile(mappingPath)]);
  new JsonSpans(mappingBytes, { checkAllKeys: true });
  const mapping = JSON.parse(mappingBytes.toString('utf8'));
  if (mapping.source_commit !== args['source-commit']) fail('Mapping source_commit differs from the exact source checkout.');
  const requested = [...new Set([
    ...(args.workflow ? workflowBinaries(await readFile(args.workflow, 'utf8')) : []),
    ...args.binaries,
  ])];
  const index = new JsonSpans(bytes);
  const plans = requested.map(binary => {
    const entry = mappingEntry(mapping, binary);
    if (entry.mode === 'full') return { binary, entry };
    // All missing-key errors occur before writing any projection.
    const project = projectionParts(index, entry, binary);
    return { binary, entry, project };
  });
  await mkdir(output, { recursive: true });
  if ((await readdir(output)).length) fail('Output directory must be empty to prevent stale projection reuse.');
  const sourceSha = digest(bytes);
  const manifest = {
    schema: 1, complete: false,
    source_commit: args['source-commit'], rust_commit: args['rust-commit'],
    source_file: input, source_bytes: bytes.length, source_sha256: sourceSha,
    mapping_file: mappingPath, mapping_sha256: digest(mappingBytes),
    workflow_file: args.workflow ? resolve(args.workflow) : null,
    outputs: {},
  };
  for (const { binary, entry, project } of plans) {
    if (entry.mode === 'full') {
      manifest.outputs[binary] = { mode: 'full', reason: entry.reason, output_file: input, output_bytes: bytes.length, output_sha256: sourceSha, top_level_keys: null, game_keys: null };
      continue;
    }
    const destination = resolve(output, `${binary}.json`);
    if ([input, mappingPath, args.workflow && resolve(args.workflow)].includes(destination)) fail('Projection would overwrite an input.');
    const hash = createHash('sha256');
    let length = 0;
    for (const chunk of project.parts) { hash.update(chunk); length += chunk.length; }
    // AsyncIterable avoids a second full-size Buffer and never reserializes JSON.
    async function* chunks() { yield* project.parts; }
    await writeFile(destination, chunks(), { flag: 'wx' });
    manifest.outputs[binary] = { mode: 'project', output_file: destination, output_bytes: length, output_sha256: hash.digest('hex'), top_level_keys: entry.top_level_keys, game_keys: entry.game_keys, fields: project.fields };
  }
  manifest.complete = true;
  const manifestFile = resolve(output, 'projection-manifest.json');
  await writeFile(manifestFile, `${JSON.stringify(manifest, null, 2)}\n`, { flag: 'wx' });
  console.log(`SOURCE_PROJECTION_PASS binaries=${requested.length} source_bytes=${bytes.length} source_sha256=${sourceSha} manifest=${basename(manifestFile)}`);
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  main(process.argv.slice(2)).catch(error => {
    console.error(`SOURCE_PROJECTION_FAIL ${error.message}`);
    process.exitCode = 1;
  });
}
