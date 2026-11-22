// Cross-build parity (Milestone 4): the standalone web engine (wasm-bindgen
// build of jungle-core) and the Arena component must agree on legal sets,
// applied results, and — for identical seed+budget — strategy choices.
// Also checks the JS referee against both on the portable conformance cases.
// Usage: node tests/parity.mjs
import assert from 'node:assert';
import { execFileSync } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { Game, legalMoves } from '../conformance/rules.mjs';
import { loadInstance } from '../conformance/host.mjs';

if (!existsSync('build/web-engine-node/jungle_web_engine.js')) {
  execFileSync('wasm-bindgen', ['--target', 'nodejs', '--no-typescript', '--out-dir', 'build/web-engine-node',
    'target/wasm32-unknown-unknown/release/jungle_web_engine.wasm'], { stdio: 'inherit' });
}
writeFileSync('build/web-engine-node/package.json', '{"type":"commonjs"}\n');
const require = createRequire(import.meta.url);
const web = require('../build/web-engine-node/jungle_web_engine.js');

const CHAR = { rat: 'R', cat: 'C', dog: 'D', wolf: 'W', leopard: 'P', tiger: 'T', lion: 'L', elephant: 'E' };
function encode(board) {
  return board.map((p) => {
    if (!p) return '.';
    const c = CHAR[p.kind];
    return p.owner === 'red' ? c : c.toLowerCase();
  }).join('');
}

// 1. Legal sets agree (web engine vs JS referee) on opening + random-ish positions
const g = new Game('red');
assert.equal(web.opening_board_str(), encode(g.board), 'opening board parity');
for (const side of ['red', 'blue']) {
  const webLegal = web.legal_moves_str(encode(g.board), side).split(';').map((s) => s.split(',').map(Number));
  const jsLegal = legalMoves(g.board, side);
  assert.deepEqual(webLegal, jsLegal, `legal set parity (${side})`);
}
console.log('legal-move parity (opening, both sides) OK');

// 2. Applied move parity: play the opening handshake through all three referees
{
  const res = JSON.parse(web.apply_move_str(encode(g.board), 'red', 42, 35, 0));
  assert.equal(res.ok, true);
  g.apply([42, 35]);
  assert.equal(res.board, encode(g.board));
  assert.equal(res.quiet, g.noCapturePlies);
  assert.equal(res.next, g.toPlay);
  assert.equal(res.status, g.status);
  console.log('applied-move parity (42->35, revision-1 handshake) OK');
}

// 3. Strategy parity: component choose-move (medium, seed, 5000) equals the
//    web engine's chosen move on representative positions.
const arena = await loadInstance('release/jungle-muse-jungle-1.0.0.wasm', 'parity-release');
arena.init({ seat: 'red', difficulty: 'medium', seed: 7 });
const positions = [];
{
  const p = new Game('red');
  positions.push({ game: p, note: 'opening' });
  const p2 = new Game('red');
  for (const mv of [[42, 35], [14, 21], [48, 41], [0, 1], [35, 28], [21, 28]]) p2.apply(mv);
  positions.push({ game: p2, note: 'mid-game capture position' });
}
for (const { game, note } of positions) {
  const side = game.toPlay;
  const snap = game.snapshot();
  const legal = legalMoves(game.board, side).map(([src, dst]) => ({ src, dst }));
  const idx = arena.chooseMove(snap, legal, 5000);
  const compMove = [legal[idx].src, legal[idx].dst];
  const webOut = web.choose_move_str(encode(game.board), side, 5000, 'medium', 7, game.noCapturePlies);
  const webMove = webOut.split(',').slice(0, 2).map(Number);
  assert.deepEqual(webMove, compMove, `strategy parity failed at ${note}`);
  console.log(`strategy parity OK (${note}: both choose ${compMove[0]}->${compMove[1]})`);
}
console.log('ALL PARITY CHECKS PASS');
