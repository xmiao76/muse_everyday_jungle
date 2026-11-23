// Head-to-head strength: release engine vs frozen greedy baseline.
// Colours swap every game; the first 6 plies are sampled from the legal list
// with a per-game seeded RNG so every game is a distinct position, then both
// engines play it out. Usage: node scripts/selfplay.mjs [games=40] [budget=20000]
import { loadInstance } from '../conformance/host.mjs';
import { Game, legalMoves } from '../conformance/rules.mjs';
import { arenaFilename } from './identity.mjs';

const GAMES = Number(process.argv[2] || 40);
const BUDGET = Number(process.argv[3] || 20000);

const release = await loadInstance(`release/${arenaFilename()}`, 'strength-release');
const baseline = await loadInstance('build/baseline-opponent.wasm', 'strength-baseline');

function rng(seed) {
  let s = (seed ^ 0x9e3779b9) >>> 0;
  return () => {
    s = (s + 0x9e3779b9) >>> 0;
    let z = s;
    z = Math.imul(z ^ (z >>> 30), 0xbf58476d);
    z = Math.imul(z ^ (z >>> 27), 0x94d049bb);
    return ((z ^ (z >>> 31)) >>> 0) / 4294967296;
  };
}

function playGame(releaseIsRed, seed) {
  release.init({ seat: releaseIsRed ? 'red' : 'blue', difficulty: 'medium', seed });
  baseline.init({ seat: releaseIsRed ? 'blue' : 'red', difficulty: 'medium', seed });
  const seats = releaseIsRed ? { red: release, blue: baseline } : { red: baseline, blue: release };
  const game = new Game('red');
  const rand = rng(seed);
  let plies = 0;
  while (game.status === 'playing' && plies < 2000) {
    const legal = legalMoves(game.board, game.toPlay).map(([src, dst]) => ({ src, dst }));
    let idx;
    if (plies < 6) {
      idx = Math.floor(rand() * legal.length);
    } else {
      idx = seats[game.toPlay].chooseMove(game.snapshot(), legal, BUDGET);
    }
    if (!Number.isInteger(idx) || idx < 0 || idx >= legal.length) {
      return { status: 'forfeited', winner: game.toPlay === 'red' ? 'blue' : 'red', reason: 'invalid-move', plies };
    }
    game.apply([legal[idx].src, legal[idx].dst]);
    plies++;
  }
  return { status: game.status, winner: game.winner, reason: game.reason, plies };
}

let w = 0, d = 0, l = 0;
const t0 = Date.now();
for (let i = 0; i < GAMES; i++) {
  const releaseIsRed = i % 2 === 0;
  const seed = 1000 + i;
  const r = playGame(releaseIsRed, seed);
  let outcome;
  if (r.status === 'drawn') { outcome = 'draw'; d++; }
  else if ((r.winner === 'red') === releaseIsRed) { outcome = 'win'; w++; }
  else { outcome = 'loss'; l++; }
  console.log(`game ${i + 1}: release=${releaseIsRed ? 'red' : 'blue'} seed=${seed} -> ${outcome} (${r.reason}, ${r.plies} plies)`);
}
const n = w + d + l;
const score = (w + 0.5 * d) / n;
const z = 1.96, den = 1 + (z * z) / n;
const centre = (score + (z * z) / (2 * n)) / den;
const half = (z * Math.sqrt((score * (1 - score)) / n + (z * z) / (4 * n * n))) / den;
console.log(`\nrelease (medium, alpha-beta) vs baseline (greedy 1-ply): W${w} D${d} L${l} in ${n} games at ${BUDGET} nodes`);
console.log(`score ${(score * 100).toFixed(1)}%  Wilson 95% CI [${((centre - half) * 100).toFixed(1)}%, ${((centre + half) * 100).toFixed(1)}%]`);
console.log(`elapsed ${((Date.now() - t0) / 1000).toFixed(1)}s`);
if (score <= 0.5) { console.error('FAIL: release does not outscore baseline'); process.exit(1); }
