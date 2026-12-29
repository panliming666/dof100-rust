import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import https from 'node:https';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PassThrough } from 'node:stream';
import test from 'node:test';
import { REGISTRY, lockedPackages, makeSparseCache, officialDownload, seedPublicCache, sha256, sparsePath, validateSparseCache } from './seed-cargo-public-cache.mjs';

const sample = (name = 'fs2', version = '0.4.3', bytes = Buffer.from('public-cache-unit-fixture')) => ({ name, version, checksum: sha256(bytes), bytes });
const record = pkg => ({ name: pkg.name, vers: pkg.version, deps: [], cksum: pkg.checksum, features: {}, yanked: false });
const lockText = packages => `version = 4\n\n[[package]]\nname = "local-host"\nversion = "0.1.0"\n\n${packages.map(pkg =>
  `[[package]]\nname = "${pkg.name}"\nversion = "${pkg.version}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "${pkg.checksum}"\n`).join('\n')}`;
const encode = pkg => makeSparseCache(Buffer.from(`${JSON.stringify(record(pkg))}\n`), pkg.name, [pkg], '"official-etag"');

async function fixture(packages, archives = true) {
  const root = await mkdtemp(join(tmpdir(), 'cargo-public-seed-unit-'));
  const lock = join(root, 'Cargo.lock'); const cargoHome = join(root, 'cargo');
  const cache = join(cargoHome, 'registry', 'cache', REGISTRY);
  const index = join(cargoHome, 'registry', 'index', REGISTRY);
  await mkdir(cache, { recursive: true }); await mkdir(index, { recursive: true });
  await writeFile(lock, lockText(packages));
  await writeFile(join(index, 'config.json'), JSON.stringify({ dl: 'https://static.crates.io/crates', api: 'https://crates.io' }));
  for (const pkg of packages) {
    const file = join(index, '.cache', sparsePath(pkg.name));
    await mkdir(join(file, '..'), { recursive: true }); await writeFile(file, encode(pkg));
    if (archives) await writeFile(join(cache, `${pkg.name}-${pkg.version}.crate`), pkg.bytes);
  }
  return { root, lock, cargoHome, cache, index, log() {} };
}

test('generated lock parsing keeps versions/checksums and rejects unrecognized sources or malformed fields', () => {
  const pkg = sample(); const raw = lockText([pkg]);
  assert.deepEqual(lockedPackages(raw), [{ name: pkg.name, version: pkg.version, checksum: pkg.checksum }]);
  assert.throws(() => lockedPackages(raw.replace('version = 4', 'version = 2')));
  assert.throws(() => lockedPackages(raw.replace('https://github.com/rust-lang/crates.io-index', 'https://private.invalid/index')));
  assert.throws(() => lockedPackages(raw.replace(`checksum = "${pkg.checksum}"`, `checksum = '${pkg.checksum}'`)));
  assert.throws(() => lockedPackages(raw + `checksum = "${pkg.checksum}"\n`));
  assert.throws(() => lockedPackages(raw.replace('name = "fs2"', 'name = "../fs2"')));
  assert.throws(() => lockedPackages('version = 4\n[[package]]\nname="local"\nversion="0.1.0"\n'));
});

test('Cargo 1.88 sparse framing, fs2 shard and locked SHA are preserved', () => {
  const pkg = sample(); const encoded = encode(pkg);
  assert.equal(sparsePath('fs2'), '3/f/fs2');
  assert.equal(sparsePath('A'), '1/a'); assert.equal(sparsePath('AB'), '2/ab');
  assert.equal(sparsePath('Native-TLS'), 'na/ti/native-tls');
  assert.deepEqual(encoded.subarray(0, 5), Buffer.from([3, 2, 0, 0, 0]));
  assert.equal(validateSparseCache(encoded, pkg.name, [pkg]), 1);
  assert.throws(() => validateSparseCache(encoded.subarray(0, encoded.length - 1), pkg.name, [pkg]));
  assert.throws(() => validateSparseCache(encoded, pkg.name, [{ ...pkg, checksum: '0'.repeat(64) }]));
  assert.throws(() => validateSparseCache(Buffer.concat([Buffer.from([2]), encoded.subarray(1)]), pkg.name, [pkg]));
  const future = { ...record(pkg), v: 3 };
  assert.throws(() => makeSparseCache(Buffer.from(JSON.stringify(future)), pkg.name, [pkg], '"etag"'));
  assert.throws(() => makeSparseCache(Buffer.from(JSON.stringify(record(pkg))), pkg.name, [pkg], 'bad\r\netag'));
});

test('verify-only validates a complete cache without creating files or touching the lock', async () => {
  const pkg = sample(); const f = await fixture([pkg]);
  try {
    const beforeLock = await readFile(f.lock); const beforeNames = await readdir(f.cargoHome);
    const result = await seedPublicCache({ ...f, verifyOnly: true });
    assert.equal(result.existingArchives, 1); assert.equal(result.existingIndexes, 1);
    assert.deepEqual(await readFile(f.lock), beforeLock);
    assert.deepEqual(await readdir(f.cargoHome), beforeNames);
  } finally { await rm(f.root, { recursive: true, force: true }); }
});

test('bad existing archive or sparse entry fails before HTTP and remains byte-identical', async () => {
  for (const kind of ['archive', 'index']) {
    const pkg = sample(); const f = await fixture([pkg]);
    const file = kind === 'archive' ? join(f.cache, `${pkg.name}-${pkg.version}.crate`) : join(f.index, '.cache', sparsePath(pkg.name));
    const bad = Buffer.from('existing-bad-file-must-stay'); await writeFile(file, bad);
    const original = https.get; let calls = 0;
    https.get = () => { calls++; throw new Error('HTTP must not start before existing-file validation'); };
    try {
      await assert.rejects(seedPublicCache(f));
      assert.equal(calls, 0); assert.deepEqual(await readFile(file), bad);
      assert.ok(!(await readdir(f.cargoHome)).includes('.seed-public-cache.lock'));
    } finally { https.get = original; await rm(f.root, { recursive: true, force: true }); }
  }
});

test('seed uses at most four public HTTPS tasks, built-in TLS verification and exclusive complete-file publication', async () => {
  const packages = Array.from({ length: 8 }, (_, index) => sample(`fixture${index}`, '1.0.0', Buffer.from(`fixture-${index}`)));
  const f = await fixture(packages, false); const original = https.get;
  let active = 0; let peak = 0; let requests = 0;
  https.get = (url, options, callback) => {
    assert.equal(url.protocol, 'https:'); assert.equal(url.hostname, 'static.crates.io');
    assert.equal(options.rejectUnauthorized, true); assert.equal(options.minVersion, 'TLSv1.2');
    assert.ok(options.ca.length > 100); assert.notEqual(options.agent, https.globalAgent);
    requests++; active++; peak = Math.max(peak, active);
    const request = new EventEmitter(); request.setTimeout = () => request;
    request.destroy = error => request.emit('error', error);
    setTimeout(() => {
      const pkg = packages.find(pkg => url.pathname === `/crates/${pkg.name}/${pkg.name}-${pkg.version}.crate`);
      assert.ok(pkg);
      const response = new PassThrough(); response.statusCode = 200; response.headers = {};
      callback(response); response.end(pkg.bytes); active--;
    }, 5);
    return request;
  };
  try {
    const before = await readFile(f.lock);
    await seedPublicCache({ ...f, concurrency: 4 });
    assert.equal(requests, 8); assert.equal(peak, 4); assert.equal(active, 0);
    assert.deepEqual(await readFile(f.lock), before);
    for (const pkg of packages) assert.deepEqual(await readFile(join(f.cache, `${pkg.name}-${pkg.version}.crate`)), pkg.bytes);
    assert.ok(!(await readdir(f.cache)).some(file => file.endsWith('.tmp')));
    const result = await seedPublicCache({ ...f, verifyOnly: true }); assert.equal(result.existingArchives, 8);
  } finally { https.get = original; await rm(f.root, { recursive: true, force: true }); }
});

test('outside HTTPS hosts and concurrency above four are rejected before I/O', async () => {
  await assert.rejects(officialDownload('http://index.crates.io/3/f/fs2', 100, null));
  await assert.rejects(officialDownload('https://private.invalid/3/f/fs2', 100, null));
  await assert.rejects(officialDownload('https://index.crates.io:444/3/f/fs2', 100, null));
  await assert.rejects(seedPublicCache({ lock: 'unused', cargoHome: 'unused', concurrency: 5 }));
});
