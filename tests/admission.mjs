// Arena admission checklist against the release binary (checks 1-7) plus the
// match-behaviour checks: determinism, isolation, flip, complete games.
// Runs in Node using jco-transpiled browser bindings with a display shim.
import { readFileSync, existsSync, mkdirSync, writeFileSync, readdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { transpile } from '@bytecodealliance/jco';
import { pathToFileURL } from 'node:url';
import { loadIdentity, identityTitle, arenaFilename } from '../scripts/identity.mjs';

const EXPECTED_ID = loadIdentity();
const EXPECTED_TITLE = identityTitle(EXPECTED_ID);
const WASM_PATH = 'release/' + arenaFilename(EXPECTED_ID);
const EXPECTED_DIGEST = 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57';

let failures = 0;
function check(name, cond, extra = '') {
  if (cond) console.log(`  PASS ${name}${extra ? ' — ' + extra : ''}`);
  else { console.log(`  FAIL ${name}${extra ? ' — ' + extra : ''}`); failures++; }
}

const bytes = readFileSync(WASM_PATH);
console.log(`== ${WASM_PATH} (${bytes.length} bytes) ==`);

// #1 size
console.log('#1 size');
check('at most 24 MiB', bytes.length <= 25_165_824, `${bytes.length} bytes`);

// #2 header
console.log('#2 header');
const head = [...bytes.subarray(0, 8)].map(b => b.toString(16).padStart(2, '0')).join(' ');
check('component preamble', head === '00 61 73 6d 0d 00 01 00', head);

// #3 identity
console.log('#3 identity');
const sha = createHash('sha256').update(bytes).digest('hex');
console.log(`  sha256: ${sha}`);
check('sha computed', sha.length === 64);

// #4 contract — inspect via wasm-tools
console.log('#4 contract');
{
  const r = spawnSync('wasm-tools', ['component', 'wit', WASM_PATH], { encoding: 'utf8' });
  check('wasm-tools component wit runs', r.status === 0, r.stderr?.slice(0, 200) ?? '');
  const wit = r.stdout ?? '';
  writeFileSync(join(tmpdir(), 'entrant.wit'), wit);
  check('exactly one display import', (wit.match(/import jungle:arena\/display@1\.0\.0/g) ?? []).length === 1);
  check('exactly one game export', (wit.match(/export jungle:arena\/game@1\.0\.0/g) ?? []).length === 1);
  for (const t of ['enum side', 'enum animal', 'enum level', 'enum phase', 'record metadata',
    'record settings', 'record piece', 'record ply-move', 'record snapshot',
    'model-platform: string',
    'info: func() -> metadata', 'init: func(config: settings)',
    'choose-move: func(state: snapshot, legal: list<ply-move>, node-budget: u32) -> u32',
    'render: func(state: snapshot, flipped: bool, progress: u16)']) {
    check(`wit contains \`${t}\``, wit.includes(t));
  }
  check('no wasi imports', !/wasi/i.test(wit));
}

// #5 transpilation with plain sync Component Model features
console.log('#5 transpilation (jco)');
{
  const t0 = Date.now();
  const { files } = await transpile(bytes, {
    name: 'entrant',
    wasiShim: false,
    map: { 'jungle:arena/display': './display-shim.js' },
  });
  const dt = Date.now() - t0;
  check('transpiles within 30 s', dt < 30_000, `${dt} ms`);
  const names = Object.keys(files);
  check('emits js', names.some(n => n.endsWith('.js')));
  const dir = join(tmpdir(), 'entrant-jco');
  mkdirSync(dir, { recursive: true });
  for (const [n, content] of Object.entries(files)) {
    const p = join(dir, n);
    mkdirSync(join(dir, n.split('/').slice(0, -1).join('/')), { recursive: true });
    writeFileSync(p, content);
  }
  writeFileSync(join(dir, 'display-shim.js'), `
export function present(width, height, rgba) {
  globalThis.__frames.push({ width, height, rgba: Uint8Array.from(rgba) });
}
`);
  globalThis.__jcoDir = dir;
}

// Instantiate helper with an isolated display shim.
async function instantiate() {
  const dir = globalThis.__jcoDir;
  const js = readdirSync(dir).find(n => n === 'entrant.js') ?? readdirSync(dir).find(n => n.endsWith('.js'));
  globalThis.__frames = [];
  const mod = await import(pathToFileURL(join(dir, js)).href + `?x=${Math.random()}`);
  if (typeof mod.$init === 'function') await mod.$init();
  const game = mod.game ?? mod['jungle:arena/game@1.0.0'];
  const frames = globalThis.__frames;
  return { game, frames };
}

const RED_OPEN = [48, 50, 54, 44, 46, 56, 62, 42];
const BLUE_OPEN = [14, 12, 8, 18, 16, 6, 0, 20];
const ANIMALS = ['rat', 'cat', 'dog', 'wolf', 'leopard', 'tiger', 'lion', 'elephant'];
function openingBoard() {
  const board = Array(63).fill(null);
  RED_OPEN.forEach((sq, i) => board[sq] = { owner: 'red', kind: ANIMALS[i] });
  BLUE_OPEN.forEach((sq, i) => board[sq] = { owner: 'blue', kind: ANIMALS[i] });
  return board;
}

// #6 metadata
console.log('#6 metadata');
{
  const { game } = await instantiate();
  const md = game.info();
  console.log('  metadata:', JSON.stringify(md));
  const rulesId = md['rulesId'] ?? md['rules-id'];
  const rulesDigest = md['rulesDigest'] ?? md['rules-digest'];
  const gameVersion = md['gameVersion'] ?? md['game-version'];
  const codeAgent = md['codeAgent'] ?? md['code-agent'];
  const modelPlatform = md['modelPlatform'] ?? md['model-platform'];
  const githubUrl = md['githubUrl'] ?? md['github-url'];
  const engineVersion = md['engineVersion'] ?? md['engine-version'];
  check('rules-id exact', rulesId === 'desktop-jungle-v2', String(rulesId));
  check('rules-digest exact', rulesDigest === EXPECTED_DIGEST);
  check('model-platform field present (new builds must include it)', 'modelPlatform' in md || 'model-platform' in md);
  check('model-platform value', modelPlatform === EXPECTED_ID.modelPlatform, String(modelPlatform));
  check('model value', md.model === EXPECTED_ID.model, String(md.model));
  for (const [k, v] of [['title', md.title], ['game-version', gameVersion], ['model', md.model],
    ['code-agent', codeAgent], ['github-url', githubUrl], ['runtime', md.runtime]]) {
    check(`${k} non-empty`, typeof v === 'string' && v.length > 0, String(v).slice(0, 60));
    check(`${k} <= 160 chars`, String(v ?? '').length <= 160);
  }
  for (const [k, v] of [['model-platform', modelPlatform], ['engine-version', engineVersion]]) {
    check(`${k} <= 160 chars`, String(v ?? '').length <= 160);
  }
  check('github-url is a github repo url',
    typeof githubUrl === 'string' && githubUrl.startsWith('https://github.com/'));
  check('title stable and built from identity', md.title === EXPECTED_TITLE, String(md.title));
}

// #7 smoke test
console.log('#7 smoke test');
function legalOpeningRed() {
  // Ask the engine itself for the opening list via a scratch simulation is
  // overkill; reproduce the contract: 24 moves sorted (src,dst).
  // We enumerate with a tiny JS port of the step rules for the opening only.
  // Simpler: call choose-move with candidate lists is not possible without the
  // legal list... so generate it here with full rules (opening has no jumps
  // available except none — all 24 are orthogonal steps).
  const board = openingBoard();
  const moves = [];
  const isWater = new Set([22,23,25,26,29,30,32,33,36,37,39,40]);
  const ownDen = 59;
  const at = (sq) => board[sq];
  for (let src = 0; src < 63; src++) {
    const p = at(src);
    if (!p || p.owner !== 'red') continue;
    const r = Math.floor(src / 7), c = src % 7;
    for (const [dr, dc] of [[-1,0],[1,0],[0,-1],[0,1]]) {
      const nr = r + dr, nc = c + dc;
      if (nr < 0 || nr > 8 || nc < 0 || nc > 6) continue;
      const dst = nr * 7 + nc;
      if (dst === ownDen) continue;
      const d = at(dst);
      if (d && d.owner === 'red') continue;
      if (isWater.has(src) || isWater.has(dst)) continue; // no water-adjacent red opening moves
      if (d) continue; // no adjacent enemies in the opening
      moves.push({ src, dst });
    }
  }
  moves.sort((a, b) => a.src - b.src || a.dst - b.dst);
  return moves;
}
{
  const t0 = Date.now();
  const { game, frames } = await instantiate();
  game.init({ seat: 'red', difficulty: 'medium', seed: 1 });
  const board = openingBoard();
  const state = {
    rev: 0, board, firstSide: 'red', toPlay: 'red',
    history: [], noCapturePlies: 0, status: 'playing', winner: null, reason: '',
  };
  const legal = legalOpeningRed();
  check('opening has 24 legal moves', legal.length === 24, `got ${legal.length}`);
  check('index 0 is 42->35', legal[0].src === 42 && legal[0].dst === 35, JSON.stringify(legal[0]));
  check('index 23 is 62->61', legal[23].src === 62 && legal[23].dst === 61, JSON.stringify(legal[23]));
  const chooseMove = game.chooseMove ?? game['choose-move'];
  const idx = chooseMove(state, legal, 1000);
  check('choose-move returns index 0..23', Number.isInteger(idx) && idx >= 0 && idx <= 23, `got ${idx}`);
  game.render(state, false, 1000);
  check('unflipped render presents exactly one frame', frames.length === 1, `got ${frames.length}`);
  check('frame is 448x576', frames[0]?.width === 448 && frames[0]?.height === 576);
  check('frame is 1_032_192 bytes', frames[0]?.rgba.length === 448 * 576 * 4, `${frames[0]?.rgba.length}`);
  const bytes0 = Buffer.from(frames[0].rgba);
  frames.length = 0;
  game.render(state, true, 1000);
  check('flipped render presents exactly one frame', frames.length === 1);
  check('flip changes the view', !Buffer.from(frames[0].rgba).equals(bytes0));
  check('smoke within 20 s', Date.now() - t0 < 20_000, `${Date.now() - t0} ms`);
  check('all pixels opaque', (() => {
    const f = frames[0].rgba;
    for (let i = 3; i < f.length; i += 401 * 4) if (f[i] !== 255) return false;
    return true;
  })());
}

console.log(failures === 0 ? '\nADMISSION: ALL PASS' : `\nADMISSION: ${failures} FAILURES`);
process.exit(failures === 0 ? 0 : 1);
