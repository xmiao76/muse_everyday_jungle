// Cross-build parity:
//  1. JS referee <-> Rust core (via the classic web wasm) on random games.
//  2. Arena component choose-move <-> web search_depth at equal seed+budget.
//  3. Arena component render <-> web render_frame_js, byte-identical.
import { instantiateEntrant, loadWebWasm, mulberry32, WASM_PATH } from './helpers.mjs';
import * as ref from '../harness/referee.mjs';

let failures = 0;
const check = (name, cond, extra = '') => {
  if (cond) console.log(`  PASS ${name}${extra ? ' — ' + extra : ''}`);
  else { console.log(`  FAIL ${name}${extra ? ' — ' + extra : ''}`); failures++; }
};

const toNumBoard = (board) => board.map((c) =>
  c ? (c.owner === 'blue' ? 8 : 0) + ref.ANIMALS.indexOf(c.kind) : null);
const toHist = (h) => h.map((m) => [m.src, m.dst]);

// ---- 1. referee vs Rust core on random games ----
console.log('== referee <-> core ==');
{
  const wasm = await loadWebWasm();
  for (const seed of [7, 1234, 20261120]) {
    const rng = mulberry32(seed);
    const st = ref.newGame(seed % 2 ? 'blue' : 'red');
    const eng = new wasm.Engine(st.firstSide);
    let plies = 0;
    while (st.status === 'playing' && plies < 120) {
      const rl = ref.legalMoves(st.board, st.toPlay);
      // Legal lists: referee vs a fresh engine replayed to the same history.
      const probe = new wasm.Engine(st.firstSide);
      for (const m of st.history) probe.apply(m.src, m.dst);
      const wl = JSON.parse(probe.legal());
      check(`seed ${seed} ply ${plies}: legal sets equal`,
        JSON.stringify(rl) === JSON.stringify(wl.map(([s, d]) => ({ src: s, dst: d }))));
      if (rl.length === 0) break;
      const mv = rl[Math.floor(rng() * rl.length)];
      // Engine live instance follows the same moves.
      eng.apply(mv.src, mv.dst);
      if (!ref.applyMove(st, mv.src, mv.dst)) { check(`referee applies ${mv.src}->${mv.dst}`, false); break; }
      const es = JSON.parse(eng.snapshot());
      check(`seed ${seed} ply ${plies}: snapshot equal`,
        es.rev === st.rev && es.to_play === st.toPlay && es.no_capture_plies === st.noCapturePlies &&
        es.status === st.status && (es.winner ?? null) === st.winner && es.reason === st.reason &&
        JSON.stringify(es.history) === JSON.stringify(toHist(st.history)) &&
        JSON.stringify(es.board) === JSON.stringify(toNumBoard(st.board)));
      if (es.status !== 'playing') break;
      plies++;
    }
    // undo_to must restore an exact earlier state.
    if (st.history.length >= 2) {
      const back = Math.floor(st.history.length / 2);
      const es = JSON.parse(eng.undo_to(back));
      const st2 = ref.newGame(st.firstSide);
      for (let i = 0; i < back; i++) ref.applyMove(st2, st.history[i].src, st.history[i].dst);
      check(`seed ${seed}: undo_to(${back}) exact`,
        es.rev === st2.rev && es.to_play === st2.toPlay &&
        JSON.stringify(es.board) === JSON.stringify(toNumBoard(st2.board)));
    }
  }
}

// ---- 2. component choose-move vs web search_depth ----
console.log('== component <-> web search ==');
{
  const wasm = await loadWebWasm();
  const positions = [];
  // opening, red to move
  positions.push(ref.newGame('red'));
  // midgame: 12 random plies
  {
    const st = ref.newGame('red');
    const rng = mulberry32(99);
    for (let i = 0; i < 12; i++) {
      const lm = ref.legalMoves(st.board, st.toPlay);
      const mv = lm[Math.floor(rng() * lm.length)];
      ref.applyMove(st, mv.src, mv.dst);
    }
    positions.push(st);
  }
  // synthetic capture-rich position
  {
    const st = ref.newGame('red');
    st.board = Array(63).fill(null);
    st.board[42] = { owner: 'red', kind: 'rat' };
    st.board[43] = { owner: 'blue', kind: 'elephant' };
    st.board[6] = { owner: 'blue', kind: 'dog' };
    st.history = []; st.rev = 0; st.toPlay = 'red';
    st.counts = new Map();
    positions.push(st);
  }
  const depths = { easy: 1, medium: 3, hard: 40 };
  for (const [pi, st] of positions.entries()) {
    for (const diff of ['easy', 'medium', 'hard']) {
      for (const budget of [1000, 20000]) {
        const seed = 4242 + pi;
        const { game } = await instantiateEntrant();
        game.init({ seat: st.toPlay, difficulty: diff, seed });
        const snap = ref.snapshotOf(st);
        const legal = ref.legalMoves(st.board, st.toPlay);
        const idx = game.chooseMove(snap, legal, budget);
        const raw = wasm.search_depth(
          JSON.stringify(toNumBoard(st.board)), st.toPlay,
          JSON.stringify(toHist(st.history)), st.firstSide,
          st.noCapturePlies, diff, seed, depths[diff], budget);
        const w = JSON.parse(raw);
        const c = legal[idx];
        check(`pos${pi}/${diff}/${budget}: same move`, c && c.src === w.src && c.dst === w.dst,
          `component ${c?.src}->${c?.dst} vs web ${w.src}->${w.dst}`);
      }
    }
  }
}

// ---- 3. render parity ----
console.log('== component <-> web render ==');
{
  const wasm = await loadWebWasm();
  const cases = [];
  const open = ref.newGame('red');
  cases.push(['opening unflipped', open, false, 1000]);
  cases.push(['opening flipped', open, true, 1000]);
  const mid = ref.newGame('red');
  const rng = mulberry32(5);
  for (let i = 0; i < 9; i++) {
    const lm = ref.legalMoves(mid.board, mid.toPlay);
    const mv = lm[Math.floor(rng() * lm.length)];
    ref.applyMove(mid, mv.src, mv.dst);
  }
  cases.push(['midgame settled', mid, false, 1000]);
  cases.push(['midgame anim 333', mid, false, 333]);
  cases.push(['midgame flipped', mid, true, 1000]);
  // terminal: force a den win deterministically
  const term = ref.newGame('red');
  term.board = Array(63).fill(null);
  term.board[2] = { owner: 'red', kind: 'cat' };
  term.board[0] = { owner: 'blue', kind: 'rat' };
  term.toPlay = 'red'; term.counts = new Map();
  ref.applyMove(term, 2, 3);
  cases.push(['terminal den', term, false, 1000]);
  cases.push(['terminal flipped', term, true, 1000]);
  for (const [name, st, flipped, progress] of cases) {
    const { game, frames } = await instantiateEntrant();
    game.init({ seat: 'red', difficulty: 'medium', seed: 1 });
    game.render(ref.snapshotOf(st), flipped, progress);
    const a = Buffer.from(frames[0].rgba);
    const b = Buffer.from(wasm.render_frame_js(
      JSON.stringify(toNumBoard(st.board)), st.toPlay,
      JSON.stringify(toHist(st.history)), st.status, st.winner ?? '',
      st.reason, flipped, progress));
    check(`${name}: frames byte-identical (${a.length} bytes)`, a.equals(b));
  }
}

console.log(failures === 0 ? '\nPARITY: ALL PASS' : `\nPARITY: ${failures} FAILURES`);
process.exit(failures === 0 ? 0 : 1);
