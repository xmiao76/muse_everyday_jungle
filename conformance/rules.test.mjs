// Portable conformance + adjudication cases (jungle_prompt.md) against the JS referee.
import assert from 'node:assert';
import { Game, legalMoves, positionKey } from './rules.mjs';

const cases = [
  ['lion-short', { 21: 'red:lion', 0: 'blue:rat' }, [21, 24], true],
  ['lion-long', { 15: 'red:lion', 0: 'blue:rat' }, [15, 43], true],
  ['tiger-short', { 21: 'red:tiger', 0: 'blue:rat' }, [21, 24], true],
  ['tiger-long', { 15: 'red:tiger', 0: 'blue:rat' }, [15, 43], false],
  ['jump-own-rat', { 15: 'red:lion', 29: 'red:rat', 0: 'blue:cat' }, [15, 43], false],
  ['jump-enemy-rat', { 21: 'red:tiger', 23: 'blue:rat' }, [21, 24], false],
  ['jump-capture', { 21: 'red:tiger', 24: 'blue:dog' }, [21, 24], true],
  ['jump-stronger', { 21: 'red:tiger', 24: 'blue:elephant' }, [21, 24], false],
  ['rat-swims', { 21: 'red:rat', 0: 'blue:cat' }, [21, 22], true],
  ['cat-cannot-swim', { 21: 'red:cat', 0: 'blue:rat' }, [21, 22], false],
  ['water-to-land', { 22: 'red:rat', 21: 'blue:elephant' }, [22, 21], false],
  ['land-to-water', { 21: 'red:rat', 22: 'blue:rat' }, [21, 22], false],
  ['water-capture', { 22: 'red:rat', 23: 'blue:rat' }, [22, 23], true],
  ['rat-elephant', { 42: 'red:rat', 43: 'blue:elephant' }, [42, 43], true],
  ['elephant-rat', { 42: 'red:elephant', 43: 'blue:rat' }, [42, 43], false],
  ['equal-rank', { 42: 'red:dog', 43: 'blue:dog' }, [42, 43], true],
  ['trapped-elephant', { 51: 'red:cat', 52: 'blue:elephant' }, [51, 52], true],
  ['trapped-rat', { 51: 'red:elephant', 52: 'blue:rat' }, [51, 52], true],
  ['trapped-attacker', { 10: 'red:tiger', 11: 'blue:cat' }, [10, 11], false],
  ['leave-trap-empty', { 10: 'red:tiger', 0: 'blue:cat' }, [10, 11], true],
  ['own-den', { 58: 'red:cat', 0: 'blue:rat' }, [58, 59], false],
  ['enemy-den', { 2: 'red:cat', 0: 'blue:rat' }, [2, 3], true],
  ['friendly-occupied', { 42: 'red:cat', 43: 'red:elephant', 0: 'blue:rat' }, [42, 43], false],
];
function sparse(spec) {
  const b = Array(63).fill(null);
  for (const [sq, v] of Object.entries(spec)) {
    const [owner, kind] = v.split(':');
    b[Number(sq)] = { owner, kind };
  }
  return b;
}
for (const [name, spec, mv, expected] of cases) {
  const legal = legalMoves(sparse(spec), 'red');
  assert.equal(legal.some(([a, b]) => a === mv[0] && b === mv[1]), expected, name);
}
// Opening handshake
{
  const g = new Game('red');
  const legal = legalMoves(g.board, 'red');
  assert.equal(legal.length, 24);
  assert.deepEqual(legal[0], [42, 35]);
  assert.deepEqual(legal[23], [62, 61]);
  g.apply([42, 35]);
  const s = g.snapshot();
  assert.equal(s.rev, 1);
  assert.equal(s.board[42], undefined);
  assert.deepEqual(s.board[35], { owner: 'red', kind: 'elephant' });
  assert.equal(s.noCapturePlies, 1);
  assert.deepEqual(s.history, [{ src: 42, dst: 35 }]);
  assert.equal(s.toPlay, 'blue');
}
// Adjudication
function adjud(spec, quiet, mv, expect) {
  const g = new Game('red');
  g.board = sparse(spec);
  g.noCapturePlies = quiet;
  g.posCounts = new Map([[positionKey(g.board, g.toPlay), 1]]);
  g.apply(mv);
  assert.equal(g.noCapturePlies, expect.quiet, 'quiet');
  assert.equal(g.status, expect.status, 'status');
  assert.equal(g.winner, expect.winner, 'winner');
  assert.equal(g.reason, expect.reason, 'reason');
}
adjud({ 2: 'red:cat', 0: 'blue:rat' }, 99, [2, 3], { quiet: 100, status: 'won', winner: 'red', reason: 'den' });
adjud({ 42: 'red:rat', 43: 'blue:elephant' }, 99, [42, 43], { quiet: 0, status: 'won', winner: 'red', reason: 'elimination' });
adjud({ 2: 'red:dog', 7: 'red:cat', 0: 'blue:rat' }, 99, [2, 1], { quiet: 100, status: 'won', winner: 'red', reason: 'immobilization' });
adjud({ 42: 'red:cat', 6: 'blue:dog' }, 98, [42, 43], { quiet: 99, status: 'playing', winner: undefined, reason: '' });
adjud({ 42: 'red:cat', 6: 'blue:dog' }, 99, [42, 43], { quiet: 100, status: 'drawn', winner: undefined, reason: 'no-capture' });
adjud({ 42: 'red:wolf', 43: 'blue:cat', 6: 'blue:dog' }, 99, [42, 43], { quiet: 0, status: 'playing', winner: undefined, reason: '' });
// Repetition rows (v2): cycle cat/dog back and forth; the starting position
// (Red to move) occurs at plies 0, 4 and 8.
{
  const seq = [[42, 43], [6, 5], [43, 42], [5, 6], [42, 43], [6, 5], [43, 42], [5, 6]];
  const g = new Game('red');
  g.board = sparse({ 42: 'red:cat', 6: 'blue:dog' });
  g.posCounts = new Map([[positionKey(g.board, g.toPlay), 1]]);
  for (const mv of seq.slice(0, 7)) g.apply(mv);
  assert.equal(g.noCapturePlies, 7);
  assert.equal(g.status, 'playing');
  assert.equal(g.reason, '');
  g.apply(seq[7]);
  assert.equal(g.noCapturePlies, 8);
  assert.equal(g.status, 'drawn');
  assert.equal(g.winner, undefined);
  assert.equal(g.reason, 'repetition');
  assert.equal(g.rev, 8);
  assert.equal(g.toPlay, 'red');
  // repetition is checked before the no-capture limit
  const q = new Game('red');
  q.board = sparse({ 42: 'red:cat', 6: 'blue:dog' });
  q.noCapturePlies = 92;
  q.posCounts = new Map([[positionKey(q.board, q.toPlay), 1]]);
  for (const mv of seq) q.apply(mv);
  assert.equal(q.noCapturePlies, 100);
  assert.equal(q.status, 'drawn');
  assert.equal(q.reason, 'repetition');
}
console.log('JS referee: all conformance + adjudication cases pass');
