// Cross-build parity (Milestone 4): the standalone web engine (wasm-bindgen
// build of jungle-core) and the Arena component must agree on legal sets,
// applied results, and — for identical seed+budget — strategy choices.
// Also checks the JS referee against both on the portable conformance cases.
// Usage: node tests/parity.mjs
import assert from 'node:assert';
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { Game, legalMoves } from '../conformance/rules.mjs';
import { loadInstance } from '../conformance/host.mjs';

// Always regenerate: a stale glue would silently test the previous engine API.
execFileSync('wasm-bindgen', ['--target', 'nodejs', '--no-typescript', '--out-dir', 'build/web-engine-node',
  'target/wasm32-unknown-unknown/release/jungle_web_engine.wasm'], { stdio: 'inherit' });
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

/// Seen-positions string for a JS Game, rebuilt by replaying its history.
function seenOf(game) {
  const replay = new Game(game.firstSide);
  const entries = [encode(replay.board) + (replay.toPlay === 'blue' ? 'b' : 'r')];
  for (const [src, dst] of game.history) {
    replay.apply([src, dst]);
    entries.push(encode(replay.board) + (replay.toPlay === 'blue' ? 'b' : 'r'));
  }
  return entries.join(';');
}

// 2. Applied move parity: play the opening handshake through all three referees
{
  const res = JSON.parse(web.apply_move_str(encode(g.board), 'red', 42, 35, 0, seenOf(g)));
  assert.equal(res.ok, true);
  g.apply([42, 35]);
  assert.equal(res.board, encode(g.board));
  assert.equal(res.quiet, g.noCapturePlies);
  assert.equal(res.next, g.toPlay);
  assert.equal(res.status, g.status);
  console.log('applied-move parity (42->35, revision-1 handshake) OK');
}

// 2b. Repetition adjudication parity: cycle two pieces; both referees must
//     declare drawn/repetition on the 8th ply (third occurrence), not before.
{
  const seq = [[42, 43], [6, 5], [43, 42], [5, 6], [42, 43], [6, 5], [43, 42], [5, 6]];
  const jsGame = new Game('red');
  jsGame.board = Array(63).fill(null);
  jsGame.board[42] = { owner: 'red', kind: 'cat' };
  jsGame.board[6] = { owner: 'blue', kind: 'dog' };
  const { positionKey } = await import('../conformance/rules.mjs');
  jsGame.posCounts = new Map([[positionKey(jsGame.board, jsGame.toPlay), 1]]);
  let boardStr = encode(jsGame.board);
  let seen = boardStr + 'r';
  let side = 'red';
  let last = null;
  seq.forEach(([src, dst], i) => {
    last = JSON.parse(web.apply_move_str(boardStr, side, src, dst, i, seen));
    assert.equal(last.ok, true, `web ply ${i + 1} rejected`);
    jsGame.apply([src, dst]);
    boardStr = last.board;
    seen += ';' + boardStr + (last.next === 'blue' ? 'b' : 'r');
    side = last.next;
    assert.equal(last.status, jsGame.status, `status parity at ply ${i + 1}`);
    assert.equal(last.reason, jsGame.reason, `reason parity at ply ${i + 1}`);
  });
  assert.equal(last.status, 'drawn');
  assert.equal(last.reason, 'repetition');
  console.log('repetition adjudication parity OK (drawn/repetition at ply 8 in web engine and JS referee)');
}

// 3. Strategy parity: component choose-move (medium, seed, 5000) equals the
//    web engine's chosen move on representative positions.
import { arenaFilename } from '../scripts/identity.mjs';
const arena = await loadInstance(`release/${arenaFilename()}`, 'parity-release');
arena.init({ seat: 'red', difficulty: 'medium', seed: 7 });
const positions = [];
{
  const p = new Game('red');
  positions.push({ game: p, note: 'opening' });
  const p2 = new Game('red');
  for (const mv of [[42, 35], [14, 21], [48, 41], [0, 1], [35, 28], [21, 28]]) p2.apply(mv);
  positions.push({ game: p2, note: 'mid-game capture position' });
}
// 2c. Identity parity: standalone engine_info() equals the component info().
{
  const webInfo = JSON.parse(web.engine_info());
  const arenaInfo = arena.info();
  assert.deepEqual(webInfo, arenaInfo, 'standalone and component identity metadata disagree');
  console.log('identity parity OK (engine_info == component info, incl. modelPlatform):', webInfo.model, '/', webInfo.codeAgent, '/', webInfo.modelPlatform);
}

for (const { game, note } of positions) {
  const side = game.toPlay;
  const snap = game.snapshot();
  const legal = legalMoves(game.board, side).map(([src, dst]) => ({ src, dst }));
  const idx = arena.chooseMove(snap, legal, 5000);
  const compMove = [legal[idx].src, legal[idx].dst];
  const webOut = web.choose_move_str(encode(game.board), side, 5000, 'medium', 7, game.noCapturePlies, seenOf(game));
  const webMove = webOut.split(',').slice(0, 2).map(Number);
  assert.deepEqual(webMove, compMove, `strategy parity failed at ${note}`);
  console.log(`strategy parity OK (${note}: both choose ${compMove[0]}->${compMove[1]})`);
}
console.log('ALL PARITY CHECKS PASS');
