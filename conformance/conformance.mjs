// Arena admission checklist + match behaviour, run against the exact release
// binary. Usage: node conformance/conformance.mjs [path-to.wasm]
import assert from 'node:assert';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';
import { Game, legalMoves } from './rules.mjs';
import { loadInstance, playMatch } from './host.mjs';

import { arenaFilename, gameTitle, loadIdentity } from '../scripts/identity.mjs';
import { basename } from 'node:path';
const wasmPath = process.argv[2] || `release/${arenaFilename()}`;
const fixturePath = 'build/fixture-opponent.wasm';
const bytes = readFileSync(wasmPath);
const sha = createHash('sha256').update(bytes).digest('hex');
console.log(`file: ${wasmPath}\nsha256: ${sha}`);

// 1 Size
assert.ok(bytes.length <= 25_165_824, 'size exceeds 24 MiB');
console.log(`1 size OK (${bytes.length} bytes)`);

// 2 Header
assert.equal(bytes.subarray(0, 8).toString('hex'), '0061736d0d000100', 'not a component preamble');
console.log('2 header OK (component preamble)');

// 3 Identity (hash reported above)
console.log('3 identity OK (sha256 above)');

// 4 Contract via wasm-tools component wit (when available)
try {
  const wit = execFileSync('wasm-tools', ['component', 'wit', wasmPath], { encoding: 'utf8' });
  assert.ok(wit.includes('import jungle:arena/display@1.0.0'), 'missing display import');
  assert.ok(wit.includes('export jungle:arena/game@1.0.0'), 'missing game export');
  assert.ok(!/wasi:/i.test(wit), 'WASI import present');
  const imports = [...wit.matchAll(/^  import /gm)].length;
  const exports_ = [...wit.matchAll(/^  export /gm)].length;
  assert.equal(imports, 1, 'must import exactly one interface');
  assert.equal(exports_, 1, 'must export exactly one interface');
  console.log('4 contract OK (wasm-tools component wit: only display import, only game export)');
} catch (e) {
  if (e.code === 'ENOENT') console.log('4 contract SKIPPED (wasm-tools not on PATH)');
  else throw e;
}

// 5-7 Transpilation, metadata, smoke test
const t0 = Date.now();
const inst = await loadInstance(wasmPath, 'release');
console.log(`5 transpilation OK via @bytecodealliance/jco-transpile 0.24.0 (${Date.now() - t0} ms)`);

const meta = inst.info();
assert.equal(meta.rulesId, 'desktop-jungle-v2');
assert.equal(meta.rulesDigest, 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57');
for (const [k, v] of Object.entries(meta)) {
  assert.equal(typeof v, 'string', k);
  assert.ok(v.length <= 160, `${k} longer than 160 chars`);
  if (k !== 'engineVersion' && k !== 'modelPlatform') assert.ok(v.length > 0, `${k} empty`);
}
assert.ok(meta.githubUrl.startsWith('https://github.com/'), 'githubUrl must be a public GitHub repo URL');
// Identity consistency: info() must equal identity.json field-for-field,
// and the file on disk must carry the identity-derived release filename.
const identity = loadIdentity();
assert.equal(basename(wasmPath), arenaFilename(identity), 'release filename does not match identity');
assert.equal(meta.title, gameTitle(identity), 'title must be composed from the identity parts');
assert.ok(!meta.title.includes(meta.gameVersion), 'title must never contain the version');
assert.deepEqual(
  {
    gameVersion: meta.gameVersion, model: meta.model, codeAgent: meta.codeAgent,
    modelPlatform: meta.modelPlatform, githubUrl: meta.githubUrl, engineVersion: meta.engineVersion,
    runtime: meta.runtime,
  },
  identity,
  'info() identity disagrees with identity.json',
);
console.log('6 metadata + identity consistency OK', meta);

inst.init({ seat: 'red', difficulty: 'medium', seed: 1 });
const g = new Game('red');
const opening = g.snapshot();
const legal = legalMoves(g.board, 'red').map(([src, dst]) => ({ src, dst }));
const idx = inst.chooseMove(opening, legal, 1000);
assert.ok(Number.isInteger(idx) && idx >= 0 && idx <= 23, `opening index ${idx} out of range`);
const fA = inst.render(opening, false, 1000);
const fB = inst.render(opening, true, 1000);
assert.equal(fA.rgba.length, 1_032_192);
assert.equal(fB.rgba.length, 1_032_192);
console.log(`7 smoke OK (choose-move opening index ${idx} at 1000 nodes; both orientations rendered)`);

// Determinism: fresh instance, second instance, renders in between
const inst2 = await loadInstance(wasmPath, 'release-2');
inst2.init({ seat: 'red', difficulty: 'medium', seed: 1 });
assert.equal(inst2.chooseMove(opening, legal, 1000), idx, 'second instance disagrees');
inst2.render(opening, false, 500);
inst2.render(opening, true, 1000);
assert.equal(inst2.chooseMove(opening, legal, 1000), idx, 'render changed the choice');
console.log('determinism OK (fresh/second instance, renders interleaved)');

// Flip changes only the view; settled frame byte-stable
assert.notDeepEqual(Buffer.from(fA.rgba), Buffer.from(fB.rgba), 'flip must change the frame');
const fA2 = inst.render(opening, false, 1000);
assert.deepEqual(Buffer.from(fA2.rgba), Buffer.from(fA.rgba), 'settled frame not byte-stable');
assert.ok(fA.rgba.every((_, i) => i % 4 !== 3 || fA.rgba[i] === 255), 'alpha must be 255 everywhere');
console.log('flip / byte-stability / opaque alpha OK');

// Full matches: vs fixture as Red, vs fixture as Blue, vs itself (both seats per match rendered)
async function freshPair() {
  const rel = await loadInstance(wasmPath, 'release-match');
  const fix = await loadInstance(fixturePath, 'fixture-match');
  return { rel, fix };
}
{
  const { rel, fix } = await freshPair();
  rel.init({ seat: 'red', difficulty: 'medium', seed: 20261120 });
  fix.init({ seat: 'blue', difficulty: 'medium', seed: 20261120 });
  const r = playMatch(rel, fix, { seed: 20261120, budget: 20000 });
  console.log('match release(Red) vs fixture(Blue):', r);
  assert.ok(['won', 'drawn'].includes(r.status), 'must end in a referee result, no forfeit');
}
{
  const { rel, fix } = await freshPair();
  fix.init({ seat: 'red', difficulty: 'medium', seed: 20261120 });
  rel.init({ seat: 'blue', difficulty: 'medium', seed: 20261120 });
  const r = playMatch(fix, rel, { seed: 20261120, budget: 20000 });
  console.log('match fixture(Red) vs release(Blue):', r);
  assert.ok(['won', 'drawn'].includes(r.status), 'must end in a referee result, no forfeit');
}
{
  const a = await loadInstance(wasmPath, 'self-a');
  const b = await loadInstance(wasmPath, 'self-b');
  a.init({ seat: 'red', difficulty: 'medium', seed: 20261120 });
  b.init({ seat: 'blue', difficulty: 'medium', seed: 20261120 });
  const r = playMatch(a, b, { seed: 20261120, budget: 20000 });
  console.log('match release vs itself:', r);
  assert.ok(['won', 'drawn'].includes(r.status), 'self-play must end in a referee result');
  assert.ok(['den', 'elimination', 'immobilization', 'repetition', 'no-capture'].includes(r.reason), `bad reason ${r.reason}`);
}
console.log('\nALL CONFORMANCE CHECKS PASS');
console.log(`sha256=${sha} size=${statSync(wasmPath).size}`);
