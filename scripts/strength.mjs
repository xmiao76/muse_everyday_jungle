// Strength report: head-to-head matches with colours swapped.
// Pairings: hard@20k vs medium@20k, hard@20k vs easy@20k, hard@20k vs fixture,
// hard@100k vs hard@20k (budget scaling). Wilson 95% CI on the score.
import { instantiateEntrant } from '../tests/helpers.mjs';
import * as ref from '../harness/referee.mjs';
import { createFixture } from '../harness/fixture.mjs';

const GAMES_PER_PAIRING = 4; // 2 seeds x colours swapped
const SEEDS = [20261120, 777001];

function ciWilson(wins, draws, n) {
  const score = (wins + 0.5 * draws) / n;
  const z = 1.96;
  const d = 1 + (z * z) / n;
  const c = score + (z * z) / (2 * n);
  const m = z * Math.sqrt((score * (1 - score)) / n + (z * z) / (4 * n * n));
  return [Math.max(0, (c - m) / d), Math.min(1, (c + m) / d)];
}

async function playGame(red, blue, seed, maxPlies = 400) {
  const st = ref.newGame('red');
  while (st.status === 'playing' && st.rev < maxPlies) {
    const snap = ref.snapshotOf(st);
    const legal = ref.legalMoves(st.board, st.toPlay);
    const t0 = Date.now();
    const idx = st.toPlay === 'red' ? red.choose(snap, legal) : blue.choose(snap, legal);
    const dt = Date.now() - t0;
    if (dt > 5000) return { result: 'forfeit-time', winner: st.toPlay === 'red' ? 'blue' : 'red', rev: st.rev };
    if (!Number.isInteger(idx) || idx < 0 || idx >= legal.length)
      return { result: 'forfeit-range', winner: st.toPlay === 'red' ? 'blue' : 'red', rev: st.rev };
    const mv = legal[idx];
    ref.applyMove(st, mv.src, mv.dst);
  }
  return { result: st.status, winner: st.winner, reason: st.reason, rev: st.rev };
}

function entrant(seat, difficulty, seed, budget) {
  let g = null;
  const ready = (async () => {
    const e = await instantiateEntrant();
    e.game.init({ seat, difficulty, seed });
    g = e.game;
  })();
  return {
    init: ready,
    choose: (snap, legal) => g.chooseMove(snap, legal, budget),
    name: `${difficulty}@${budget >= 1000 ? budget / 1000 + 'k' : budget}`,
  };
}
function fixture() {
  const f = createFixture({ present() {} });
  f.init({});
  return { init: Promise.resolve(), choose: (s, l) => f.chooseMove(s, l), name: 'fixture(idx0)' };
}

const results = [];
async function pairing(nameA, mkA, nameB, mkB) {
  let wA = 0, wB = 0, draws = 0;
  const lines = [];
  for (const seed of SEEDS) {
    for (const swap of [false, true]) {
      const A = mkA(seed), B = mkB(seed);
      await A.init; await B.init;
      const red = swap ? B : A, blue = swap ? A : B;
      const r = await playGame(red, blue, seed);
      let line;
      if (r.result === 'won') {
        const aWon = (r.winner === 'red') !== swap;
        if (aWon) wA++; else wB++;
        line = `${aWon ? nameA : nameB} won (${r.winner}, ${r.reason}, rev ${r.rev})`;
      } else if (r.result === 'drawn') {
        draws++;
        line = `draw (${r.reason}, rev ${r.rev})`;
      } else {
        line = `FORFEIT-ish: ${r.result}`;
        if ((r.winner === 'red') !== swap) wA++; else wB++;
      }
      lines.push(`    seed ${seed} ${swap ? '(swapped)' : '(straight)'}: ${line}`);
    }
  }
  const n = SEEDS.length * 2;
  const [lo, hi] = ciWilson(wA, draws, n);
  results.push({ nameA, nameB, wA, wB, draws, n, lo, hi, lines });
}

const H = (seat, seed, budget) => entrant(seat, 'hard', seed, budget);
const M = (seat, seed, budget) => entrant(seat, 'medium', seed, budget);
const E = (seat, seed, budget) => entrant(seat, 'easy', seed, budget);

await pairing('hard@20k', (s) => H('red', s, 20000), 'medium@20k', (s) => M('blue', s, 20000));
await pairing('hard@20k', (s) => H('red', s, 20000), 'easy@20k', (s) => E('blue', s, 20000));
await pairing('hard@20k', (s) => H('red', s, 20000), 'fixture', () => fixture());
await pairing('hard@100k', (s) => H('red', s, 100000), 'hard@20k', (s) => H('blue', s, 20000));

console.log('\n===== STRENGTH REPORT =====');
for (const r of results) {
  console.log(`${r.nameA} vs ${r.nameB}: ${r.wA}W-${r.draws}D-${r.wB}L in ${r.n} (score ${(r.wA + r.draws / 2) / r.n} 95% CI [${r.lo.toFixed(2)}, ${r.hi.toFixed(2)}])`);
  for (const l of r.lines) console.log(l);
}
