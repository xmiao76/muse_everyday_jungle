// Match behaviour the Arena relies on, against the release binary:
// deterministic choices, isolated instances, flip semantics, and complete
// games (medium, seed 20261120, 20k nodes, 5s/move) as Red, as Blue, and
// self-play — every revision rendered by both boards.
import { instantiateEntrant } from './helpers.mjs';
import * as ref from '../harness/referee.mjs';
import { createFixture } from '../harness/fixture.mjs';

let failures = 0;
const check = (name, cond, extra = '') => {
  if (cond) console.log(`  PASS ${name}${extra ? ' — ' + extra : ''}`);
  else { console.log(`  FAIL ${name}${extra ? ' — ' + extra : ''}`); failures++; }
};

const BUDGET = 20000;
const SEED = 20261120;
const MOVE_MS = 5000;

// ---- determinism + isolation + flip ----
console.log('== determinism / isolation / flip ==');
{
  const snap = ref.snapshotOf(ref.newGame('red'));
  const legal = ref.legalMoves(ref.openingBoard(), 'red');
  const a = await instantiateEntrant();
  a.game.init({ seat: 'red', difficulty: 'medium', seed: SEED });
  const i1 = a.game.chooseMove(snap, legal, BUDGET);
  const b = await instantiateEntrant();
  b.game.init({ seat: 'red', difficulty: 'medium', seed: SEED });
  const i2 = b.game.chooseMove(snap, legal, BUDGET);
  check('same index in a fresh instance', i1 === i2, `${i1} vs ${i2}`);
  a.use();
  a.game.render(snap, false, 200);
  a.game.render(snap, true, 667);
  a.game.render(snap, false, 1000);
  const i3 = a.game.chooseMove(snap, legal, BUDGET);
  check('same index after renders in between', i1 === i3);
  check('flipped settled frame differs', !Buffer.from(a.frames[1].rgba).equals(Buffer.from(a.frames[2].rgba)));
  check('unflipped repeat render identical', Buffer.from(a.frames[0].rgba).equals(Buffer.from(a.frames[2].rgba)));
  // isolation: drive the two instances on divergent positions
  const st2 = ref.newGame('blue');
  const snap2 = ref.snapshotOf(st2);
  const legal2 = ref.legalMoves(st2.board, 'blue');
  const j1 = b.game.chooseMove(snap2, legal2, BUDGET);
  const i4 = a.game.chooseMove(snap, legal, BUDGET);
  check('instances isolated (no cross-talk)', i4 === i1 && j1 >= 0 && j1 < legal2.length, `j1=${j1}`);
}

// ---- complete games ----
async function playGame(redPlayer, bluePlayer, label) {
  // redPlayer/bluePlayer: {choose(snap, legal, budget)->idx, render(snap, flipped, progress)}
  const st = ref.newGame('red');
  let plies = 0;
  let renders = 0;
  let maxMoveMs = 0;
  while (st.status === 'playing' && plies < 600) {
    const snap = ref.snapshotOf(st);
    const legal = ref.legalMoves(st.board, st.toPlay);
    if (!legal.length) { check(`${label}: referee always supplies moves`, false); break; }
    const player = st.toPlay === 'red' ? redPlayer : bluePlayer;
    const t0 = Date.now();
    const idx = player.choose(snap, legal, BUDGET);
    const dt = Date.now() - t0;
    maxMoveMs = Math.max(maxMoveMs, dt);
    if (!(Number.isInteger(idx) && idx >= 0 && idx < legal.length)) {
      check(`${label}: index in list (got ${idx})`, false);
      return null;
    }
    const mv = legal[idx];
    if (!ref.applyMove(st, mv.src, mv.dst)) { check(`${label}: referee commits`, false); return null; }
    const after = ref.snapshotOf(st);
    // Both boards render every revision; the blue seat views it flipped.
    redPlayer.render(after, false, 1000);
    bluePlayer.render(after, true, 1000);
    renders += 2;
    if (plies % 2 === 0) redPlayer.render(after, false, 400); // mid-animation path
    plies++;
  }
  const ok = st.status === 'won' || st.status === 'drawn';
  const forfeit = st.reason === 'timeout' || st.reason === 'trap' || st.reason === 'invalid-move';
  check(`${label}: ends in referee result`, ok && !forfeit,
    `${st.status}/${st.winner ?? '-'} / ${st.reason} at rev ${st.rev}`);
  check(`${label}: every revision rendered by both boards`, renders === st.rev * 2, `${renders} renders`);
  check(`${label}: all moves within 5 s`, maxMoveMs < MOVE_MS, `max ${maxMoveMs} ms`);
  return st;
}

console.log('== complete games (medium, seed 20261120, 20k nodes) ==');
// Entrant as Red vs fixture as Blue
{
  const e = await instantiateEntrant();
  e.game.init({ seat: 'red', difficulty: 'medium', seed: SEED });
  const fFrames = [];
  const f = createFixture({ present: (w, h, rgba) => fFrames.push({ w, rgba }) });
  f.init({ seat: 'blue', difficulty: 'medium', seed: SEED });
  await playGame(
    { choose: (s, l, b) => e.game.chooseMove(s, l, b), render: (s, fl, p) => { e.use(); e.game.render(s, fl, p); } },
    { choose: (s, l) => f.chooseMove(s, l), render: (s, fl, p) => f.render(s, fl, p) },
    'entrant-Red vs fixture-Blue');
}
// Entrant as Blue vs fixture as Red
{
  const e = await instantiateEntrant();
  e.game.init({ seat: 'blue', difficulty: 'medium', seed: SEED });
  const f = createFixture({ present: () => {} });
  f.init({ seat: 'red', difficulty: 'medium', seed: SEED });
  await playGame(
    { choose: (s, l) => f.chooseMove(s, l), render: (s, fl, p) => f.render(s, fl, p) },
    { choose: (s, l, b) => e.game.chooseMove(s, l, b), render: (s, fl, p) => { e.use(); e.game.render(s, fl, p); } },
    'fixture-Red vs entrant-Blue');
}
// Self-play: two instances of the release file
{
  const r = await instantiateEntrant();
  r.game.init({ seat: 'red', difficulty: 'medium', seed: SEED });
  const b = await instantiateEntrant();
  b.game.init({ seat: 'blue', difficulty: 'medium', seed: SEED });
  await playGame(
    { choose: (s, l, bd) => r.game.chooseMove(s, l, bd), render: (s, fl, p) => { r.use(); r.game.render(s, fl, p); } },
    { choose: (s, l, bd) => b.game.chooseMove(s, l, bd), render: (s, fl, p) => { b.use(); b.game.render(s, fl, p); } },
    'entrant self-play');
}

console.log(failures === 0 ? '\nMATCH: ALL PASS' : `\nMATCH: ${failures} FAILURES`);
process.exit(failures === 0 ? 0 : 1);
