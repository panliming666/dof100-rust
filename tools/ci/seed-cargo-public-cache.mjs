#!/usr/bin/env node
// Seed public crates.io inputs only. Never invoke Cargo or read Cargo config.
import { createHash, randomBytes } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { link, lstat, mkdir, open, readFile, unlink } from 'node:fs/promises';
import https from 'node:https';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { rootCertificates } from 'node:tls';
import { pathToFileURL } from 'node:url';

export const REGISTRY = 'index.crates.io-1949cf8c6b5b557f';
const SOURCE = 'registry+https://github.com/rust-lang/crates.io-index';
const MAX_INDEX = 64 * 1024 * 1024;
const MAX_ARCHIVE = 256 * 1024 * 1024;
const utf8 = new TextDecoder('utf-8', { fatal: true });
const checksum = /^[a-f0-9]{64}$/;
const crateName = /^[A-Za-z0-9_-]{1,64}$/;
const versionName = /^[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;
const fail = message => { throw new Error(message); };
export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');

/** Deliberately accept only generated lock v3/v4 fields needed for crates.io. */
export function lockedPackages(text) {
  if (!/^version\s*=\s*[34]\s*(?:#.*)?$/m.test(text)) fail('Expected generated Cargo.lock version 3 or 4.');
  const packages = [];
  const seen = new Set();
  for (const block of text.split(/^\[\[package\]\]\s*$/m).slice(1)) {
    const fields = {};
    for (const key of ['name', 'version', 'source', 'checksum']) {
      const rows = [...block.matchAll(new RegExp(`^${key}\\s*=\\s*("(?:[^"\\\\]|\\\\.)*")\\s*(?:#.*)?$`, 'gm'))];
      if ([...block.matchAll(new RegExp(`^${key}\\s*=`, 'gm'))].length !== rows.length) fail(`Unsupported generated lock string: ${key}.`);
      if (rows.length > 1) fail(`Duplicate package field: ${key}.`);
      if (rows.length) fields[key] = JSON.parse(rows[0][1]);
    }
    if (!crateName.test(fields.name ?? '') || !versionName.test(fields.version ?? '')) fail('Invalid package identity in lock.');
    if (fields.source === undefined) {
      if (fields.checksum !== undefined) fail('Unexpected checksum on a local package.');
      continue;
    }
    if (fields.source !== SOURCE) fail(`Unsupported non-crates.io source for ${fields.name}.`);
    if (!checksum.test(fields.checksum ?? '')) fail(`Missing lock SHA256 for ${fields.name}.`);
    const key = `${fields.name}@${fields.version}`;
    if (seen.has(key)) fail(`Duplicate locked registry package: ${key}.`);
    seen.add(key);
    packages.push({ name: fields.name, version: fields.version, checksum: fields.checksum });
  }
  if (!packages.length) fail('The lock has no public registry packages; pass the native-host Cargo.lock.');
  return packages;
}

export function sparsePath(name) {
  if (!crateName.test(name)) fail('Invalid crate name.');
  const lower = name.toLowerCase();
  if (lower.length === 1) return `1/${lower}`;
  if (lower.length === 2) return `2/${lower}`;
  if (lower.length === 3) return `3/${lower[0]}/${lower}`;
  return `${lower.slice(0, 2)}/${lower.slice(2, 4)}/${lower}`;
}

function indexRow(bytes, name, encodedVersion) {
  let row;
  try { row = JSON.parse(utf8.decode(bytes)); } catch { fail(`Malformed index JSON for ${name}.`); }
  if (!row || typeof row !== 'object' || Array.isArray(row)
      || typeof row.name !== 'string' || row.name.toLowerCase() !== name.toLowerCase()
      || !versionName.test(row.vers ?? '') || !checksum.test(row.cksum ?? '')
      || !Array.isArray(row.deps) || !row.features || typeof row.features !== 'object'
      || Array.isArray(row.features) || typeof row.yanked !== 'boolean'
      || row.v !== undefined && (!Number.isInteger(row.v) || row.v < 1)) {
    fail(`Invalid public index record for ${name}.`);
  }
  if (encodedVersion !== undefined && row.vers !== encodedVersion) fail(`Index version/JSON mismatch for ${name}.`);
  return row;
}

function verifyLockedRows(rows, packages) {
  const byVersion = new Map();
  for (const row of rows) {
    if (byVersion.has(row.vers)) fail(`Duplicate index version for ${row.name}@${row.vers}.`);
    byVersion.set(row.vers, row);
  }
  for (const pkg of packages) {
    const row = byVersion.get(pkg.version);
    if (!row || (row.v ?? 1) > 2 || row.cksum !== pkg.checksum) {
      fail(`Index does not match lock SHA256/version: ${pkg.name}@${pkg.version}; existing files are never replaced.`);
    }
  }
}

export function validateSparseCache(bytes, name, packages) {
  if (bytes.length < 8 || bytes.length > MAX_INDEX || bytes[0] !== 3 || bytes.readUInt32LE(1) !== 2) {
    fail(`Unsupported Cargo sparse cache header for ${name}; expected [3,2,0,0,0].`);
  }
  let position = 5;
  const part = () => {
    const end = bytes.indexOf(0, position);
    if (end < 0) fail(`Unterminated sparse cache field for ${name}.`);
    const result = bytes.subarray(position, end); position = end + 1; return result;
  };
  const etag = utf8.decode(part());
  if (!/^etag: (?:W\/)?"[\x20-\x21\x23-\x7e]*"$/.test(etag)) fail(`Invalid sparse ETag for ${name}.`);
  const rows = [];
  while (position < bytes.length) {
    const version = utf8.decode(part());
    if (!versionName.test(version)) fail(`Invalid cached version for ${name}.`);
    rows.push(indexRow(part(), name, version));
  }
  if (!rows.length) fail(`Empty sparse cache for ${name}.`);
  verifyLockedRows(rows, packages);
  return rows.length;
}

export function makeSparseCache(bytes, name, packages, etag) {
  if (!/^(?:W\/)?"[\x20-\x21\x23-\x7e]*"$/.test(etag ?? '')) fail(`Official index omitted a usable ETag for ${name}.`);
  if (!bytes.length || bytes.length > MAX_INDEX || bytes.includes(0)) fail(`Invalid index download for ${name}.`);
  const text = utf8.decode(bytes);
  const rows = []; const parts = [Buffer.from([3, 2, 0, 0, 0]), Buffer.from(`etag: ${etag}\0`)];
  for (const line of text.split('\n')) {
    if (!line.length) continue;
    const raw = Buffer.from(line);
    const row = indexRow(raw, name);
    // Cargo 1.88 understands index schema <=2. Keep original JSON bytes.
    if ((row.v ?? 1) > 2) continue;
    rows.push(row); parts.push(Buffer.from(`${row.vers}\0`), raw, Buffer.from([0]));
  }
  verifyLockedRows(rows, packages);
  const result = Buffer.concat(parts);
  validateSparseCache(result, name, packages);
  return result;
}

function validateConfig(bytes) {
  let config;
  try { config = JSON.parse(utf8.decode(bytes)); } catch { fail('Malformed crates.io registry config.'); }
  if (!config || config.dl !== 'https://static.crates.io/crates' || config.api !== 'https://crates.io'
      || config['auth-required'] !== undefined && config['auth-required'] !== false
      || Object.keys(config).some(key => !['dl', 'api', 'auth-required'].includes(key))) {
    fail('Registry config must describe the public, unauthenticated crates.io endpoints.');
  }
}

async function presentFile(path) {
  try {
    const stat = await lstat(path);
    if (!stat.isFile() || stat.isSymbolicLink()) fail(`Cache entry is not a regular file: ${path}.`);
    return stat;
  } catch (error) { if (error.code === 'ENOENT') return null; throw error; }
}
async function directory(path) {
  await mkdir(path, { recursive: true });
  const stat = await lstat(path);
  if (!stat.isDirectory() || stat.isSymbolicLink()) fail(`Cache directory must not be a symlink: ${path}.`);
}
async function digestFile(path) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest('hex');
}
async function archiveValid(path, pkg) {
  const stat = await presentFile(path);
  if (!stat) return false;
  if (stat.size > MAX_ARCHIVE || await digestFile(path) !== pkg.checksum) {
    fail(`Existing archive SHA256 mismatch: ${pkg.name}@${pkg.version}; preserved without overwrite.`);
  }
  return true;
}
async function indexValid(path, name, packages) {
  const stat = await presentFile(path);
  if (!stat) return false;
  if (stat.size > MAX_INDEX) fail(`Oversized existing sparse cache for ${name}.`);
  validateSparseCache(await readFile(path), name, packages); return true;
}

/** Built-in public CA roots only; no proxy/global agent/custom Cargo settings. */
export function officialDownload(url, maximum, agent, signal, redirects = 0) {
  const target = new URL(url);
  if (target.protocol !== 'https:' || !['static.crates.io', 'index.crates.io'].includes(target.hostname)
      || target.username || target.password || target.port && target.port !== '443') {
    return Promise.reject(new Error('Download URL is outside the public crates.io HTTPS allowlist.'));
  }
  return new Promise((resolveDownload, reject) => {
    const request = https.get(target, {
      agent, signal, rejectUnauthorized: true, ca: rootCertificates, minVersion: 'TLSv1.2',
      headers: { 'User-Agent': 'dof100-public-cargo-cache-seed/1', 'Accept-Encoding': 'identity' },
    }, response => {
      if ([301, 302, 303, 307, 308].includes(response.statusCode)) {
        response.resume();
        if (redirects >= 3 || !response.headers.location) { reject(new Error('Unexpected crates.io redirect.')); return; }
        officialDownload(new URL(response.headers.location, target), maximum, agent, signal, redirects + 1).then(resolveDownload, reject);
        return;
      }
      if (response.statusCode !== 200) { response.resume(); reject(new Error(`Public download HTTP ${response.statusCode} for ${target.pathname}.`)); return; }
      if (response.headers['content-encoding'] && response.headers['content-encoding'] !== 'identity') {
        response.resume(); reject(new Error('Unexpected HTTP content encoding.')); return;
      }
      const chunks = []; let size = 0;
      response.on('data', chunk => {
        size += chunk.length;
        if (size > maximum) { response.destroy(new Error('Public download exceeded size bound.')); return; }
        chunks.push(chunk);
      });
      response.on('error', reject);
      response.on('aborted', () => reject(new Error('Public HTTPS response was truncated.')));
      response.on('end', () => resolveDownload({ bytes: Buffer.concat(chunks), etag: response.headers.etag }));
    });
    request.setTimeout(30_000, () => request.destroy(new Error('Public HTTPS download timed out.')));
    request.on('error', reject);
  });
}

async function publishNew(path, bytes, validate) {
  await directory(dirname(path));
  const temporary = join(dirname(path), `.cargo-seed-${process.pid}-${randomBytes(8).toString('hex')}.tmp`);
  let handle;
  try {
    handle = await open(temporary, 'wx', 0o600);
    await handle.writeFile(bytes); await handle.sync(); await handle.close(); handle = null;
    try { await link(temporary, path); }
    catch (error) { if (error.code !== 'EEXIST') throw error; }
    // A concurrently created entry is accepted only after the same validation.
    if (!await validate()) fail('Published cache entry disappeared.');
  } finally {
    if (handle) await handle.close();
    await unlink(temporary).catch(error => { if (error.code !== 'ENOENT') throw error; });
  }
}

export async function seedPublicCache({ lock, cargoHome, concurrency = 4, verifyOnly = false, log = console.log }) {
  if (!Number.isInteger(concurrency) || concurrency < 1 || concurrency > 4) fail('Concurrency must be 1..4.');
  if (!isAbsolute(lock) || !isAbsolute(cargoHome)) fail('Pass absolute --lock and --cargo-home paths.');
  if (process.env.NODE_TLS_REJECT_UNAUTHORIZED === '0') fail('TLS verification is disabled in the environment; restore it before running.');
  const lockBytes = await readFile(lock);
  const lockHash = sha256(lockBytes);
  const packages = lockedPackages(utf8.decode(lockBytes));
  const cache = join(cargoHome, 'registry', 'cache', REGISTRY);
  const index = join(cargoHome, 'registry', 'index', REGISTRY);
  const config = join(index, 'config.json');
  const indexGroups = new Map();
  for (const pkg of packages) {
    const key = pkg.name.toLowerCase();
    if (!indexGroups.has(key)) indexGroups.set(key, []);
    indexGroups.get(key).push(pkg);
  }
  let ownedLock;
  const gate = join(cargoHome, '.seed-public-cache.lock');
  if (!verifyOnly) {
    await directory(cargoHome);
    ownedLock = await open(gate, 'wx', 0o600).catch(error => {
      if (error.code === 'EEXIST') fail('A cache seed lock already exists; inspect it before retrying.');
      throw error;
    });
  }
  const agent = new https.Agent({ keepAlive: true, maxSockets: concurrency, maxTotalSockets: concurrency, proxyEnv: {} });
  const abort = new AbortController();
  try {
    if (ownedLock) await ownedLock.writeFile(`pid=${process.pid}\nlock-sha256=${lockHash}\n`);
    // Refuse malformed existing inputs before starting any download.
    for (const path of [cargoHome, join(cargoHome, 'registry'), join(cargoHome, 'registry', 'cache'), cache,
      join(cargoHome, 'registry', 'index'), index, join(index, '.cache')]) {
      try { const stat = await lstat(path); if (!stat.isDirectory() || stat.isSymbolicLink()) fail(`Invalid cache directory: ${path}.`); }
      catch (error) { if (error.code !== 'ENOENT') throw error; }
    }
    const missingArchives = []; const missingIndexes = [];
    for (const pkg of packages) {
      if (!await archiveValid(join(cache, `${pkg.name}-${pkg.version}.crate`), pkg)) missingArchives.push(pkg);
    }
    for (const [name, versions] of indexGroups) {
      const path = join(index, '.cache', sparsePath(name));
      // Validate existing path parents, including shard directories.
      for (let parent = dirname(path); relative(index, parent) && !relative(index, parent).startsWith('..'); parent = dirname(parent)) {
        try { const stat = await lstat(parent); if (!stat.isDirectory() || stat.isSymbolicLink()) fail(`Invalid sparse parent: ${parent}.`); }
        catch (error) { if (error.code !== 'ENOENT') throw error; }
      }
      if (!await indexValid(path, name, versions)) missingIndexes.push([name, versions]);
    }
    const needsConfig = !await presentFile(config);
    if (!needsConfig) validateConfig(await readFile(config));
    const plan = { packages: packages.length, indexes: indexGroups.size, existingArchives: packages.length - missingArchives.length,
      missingArchives: missingArchives.length, existingIndexes: indexGroups.size - missingIndexes.length, missingIndexes: missingIndexes.length, lockSha256: lockHash };
    log(`CARGO_PUBLIC_CACHE_PLAN ${JSON.stringify(plan)}`);
    if (verifyOnly) {
      if (missingArchives.length || missingIndexes.length || needsConfig) fail('Public Cargo cache is incomplete.');
      log('CARGO_PUBLIC_CACHE_VERIFIED'); return plan;
    }
    for (const path of [join(cargoHome, 'registry'), join(cargoHome, 'registry', 'cache'), cache,
      join(cargoHome, 'registry', 'index'), index, join(index, '.cache')]) await directory(path);
    const tasks = [];
    if (needsConfig) tasks.push(async () => {
      const { bytes } = await officialDownload('https://index.crates.io/config.json', 16_384, agent, abort.signal);
      validateConfig(bytes);
      await publishNew(config, bytes, async () => { if (!await presentFile(config)) return false; validateConfig(await readFile(config)); return true; });
    });
    for (const [name, versions] of missingIndexes) tasks.push(async () => {
      const { bytes, etag } = await officialDownload(`https://index.crates.io/${sparsePath(name)}`, MAX_INDEX, agent, abort.signal);
      const encoded = makeSparseCache(bytes, name, versions, etag);
      const path = join(index, '.cache', sparsePath(name));
      await publishNew(path, encoded, () => indexValid(path, name, versions));
      log(`CARGO_PUBLIC_INDEX_ADDED ${name}`);
    });
    for (const pkg of missingArchives) tasks.push(async () => {
      const name = encodeURIComponent(pkg.name); const version = encodeURIComponent(pkg.version);
      const { bytes } = await officialDownload(`https://static.crates.io/crates/${name}/${name}-${version}.crate`, MAX_ARCHIVE, agent, abort.signal);
      if (sha256(bytes) !== pkg.checksum) fail(`Downloaded archive SHA256 mismatch for ${pkg.name}@${pkg.version}.`);
      const path = join(cache, `${pkg.name}-${pkg.version}.crate`);
      await publishNew(path, bytes, () => archiveValid(path, pkg));
      log(`CARGO_PUBLIC_ARCHIVE_ADDED ${pkg.name}@${pkg.version}`);
    });
    let next = 0; let failure;
    const workers = Array.from({ length: Math.min(concurrency, tasks.length) }, async () => {
      while (!failure && next < tasks.length) {
        const task = tasks[next++];
        try { await task(); }
        catch (error) { failure ??= error; abort.abort(); }
      }
    });
    await Promise.all(workers);
    if (failure) throw failure;
    if (sha256(await readFile(lock)) !== lockHash) fail('Cargo.lock changed during the seed; lock was not modified by this script.');
    for (const pkg of packages) if (!await archiveValid(join(cache, `${pkg.name}-${pkg.version}.crate`), pkg)) fail('Missing archive after seed.');
    for (const [name, versions] of indexGroups) if (!await indexValid(join(index, '.cache', sparsePath(name)), name, versions)) fail('Missing index after seed.');
    validateConfig(await readFile(config));
    log(`CARGO_PUBLIC_CACHE_SEEDED packages=${packages.length} indexes=${indexGroups.size} lock-sha256=${lockHash}`);
    return plan;
  } finally {
    agent.destroy();
    if (ownedLock) { await ownedLock.close(); await unlink(gate); }
  }
}

function options(args) {
  const result = {};
  for (let index = 0; index < args.length; index++) {
    const key = args[index];
    if (key === '--verify-only') { if (result.verifyOnly) fail('Duplicate --verify-only.'); result.verifyOnly = true; continue; }
    const field = { '--lock': 'lock', '--cargo-home': 'cargoHome', '--concurrency': 'concurrency' }[key];
    if (!field || result[field] !== undefined || !args[index + 1] || args[index + 1].startsWith('--')) fail('Usage: --lock ABS_Cargo.lock --cargo-home ABS_DIR [--concurrency 1..4] [--verify-only]');
    result[field] = args[++index];
  }
  if (!result.lock || !result.cargoHome) fail('Both --lock and --cargo-home are required.');
  if (result.concurrency !== undefined) result.concurrency = Number(result.concurrency);
  return result;
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  Promise.resolve().then(() => seedPublicCache(options(process.argv.slice(2))))
    .catch(error => { console.error(`CARGO_PUBLIC_CACHE_FAILED ${error.message}`); process.exitCode = 1; });
}
