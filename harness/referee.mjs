// Independent Jungle v2 referee (mirrors crates/jungle-core exactly).
// Used by the conformance host, the fixture opponent and the match tests.
export const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
export const TRAPS = { red: new Set([52, 58, 60]), blue: new Set([2, 4, 10]) };
export const DENS = { red: 59, blue: 3 };
export const ANIMALS = ['rat', 'cat', 'dog', 'wolf', 'leopard', 'tiger', 'lion', 'elephant'];
export const RANK = Object.fromEntries(ANIMALS.map((a, i) => [a, i + 1]));
export const RED_OPEN = [48, 50, 54, 44, 46, 56, 62, 42];
export const BLUE_OPEN = [14, 12, 8, 18, 16, 6, 0, 20];

export const opp = (s) => (s === 'red' ? 'blue' : 'red');

export function openingBoard() {
  const b = Array(63).fill(null);
  RED_OPEN.forEach((sq, i) => { b[sq] = { owner: 'red', kind: ANIMALS[i] }; });
  BLUE_OPEN.forEach((sq, i) => { b[sq] = { owner: 'blue', kind: ANIMALS[i] }; });
  return b;
}

const isTrapOf = (sq, owner) => TRAPS[owner].has(sq);
const effRank = (p, sq) => (isTrapOf(sq, opp(p.owner)) ? 0 : RANK[p.kind]);

export function canCapture(att, attSq, def, defSq) {
  if (effRank(def, defSq) === 0) return true;
  if (effRank(att, attSq) === 0) return false;
  if (att.kind === 'rat' && def.kind === 'elephant') return true;
  if (att.kind === 'elephant' && def.kind === 'rat') return false;
  return effRank(att, attSq) >= effRank(def, defSq);
}

function jumpLanding(board, src, dr, dc, kind) {
  const r = Math.floor(src / 7), c = src % 7;
  let water = 0;
  for (let k = 1; ; k++) {
    const nr = r + dr * k, nc = c + dc * k;
    if (nr < 0 || nr > 8 || nc < 0 || nc > 6) return null;
    const sq = nr * 7 + nc;
    if (WATER.has(sq)) {
      const p = board[sq];
      if (p && p.kind === 'rat') return null;
      if (p) return null;
      water++;
    } else {
      if (water === 0) return null;
      const ok = kind === 'lion' ? (water === 2 || water === 3) : kind === 'tiger' ? water === 2 : false;
      return ok ? sq : null;
    }
  }
}

export function legalMoves(board, side) {
  const out = [];
  const ownDen = DENS[side];
  for (let src = 0; src < 63; src++) {
    const p = board[src];
    if (!p || p.owner !== side) continue;
    const r = Math.floor(src / 7), c = src % 7;
    for (const [dr, dc] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
      const nr = r + dr, nc = c + dc;
      if (nr < 0 || nr > 8 || nc < 0 || nc > 6) continue;
      const dst = nr * 7 + nc;
      if (dst === ownDen) continue;
      const d = board[dst];
      if (d && d.owner === side) continue;
      const sw = WATER.has(src), dw = WATER.has(dst);
      if (p.kind === 'rat') {
        if (!sw && !dw) {
          if (!d || canCapture(p, src, d, dst)) out.push({ src, dst });
        } else if (sw && dw) {
          if (!d) out.push({ src, dst });
          else if (d.kind === 'rat' && canCapture(p, src, d, dst)) out.push({ src, dst });
        } else {
          if (!d) out.push({ src, dst });
        }
      } else if (p.kind === 'lion' || p.kind === 'tiger') {
        if (!sw && dw) {
          const land = jumpLanding(board, src, dr, dc, p.kind);
          if (land == null || land === ownDen) continue;
          const l = board[land];
          if (l && l.owner === side) continue;
          if (!l || canCapture(p, src, l, land)) out.push({ src, dst: land });
        } else if (sw || dw) {
          continue;
        } else if (!d || canCapture(p, src, d, dst)) {
          out.push({ src, dst });
        }
      } else {
        if (sw || dw) continue;
        if (!d || canCapture(p, src, d, dst)) out.push({ src, dst });
      }
    }
  }
  out.sort((a, b) => a.src - b.src || a.dst - b.dst);
  return out;
}

const keyOf = (board, toPlay) =>
  board.map((c) => (c ? (c.owner === 'red' ? 'R' : 'B') + c.kind[0] + c.kind : '.')).join(',') + '|' + toPlay;

export function newGame(first = 'red') {
  const board = openingBoard();
  return {
    board, firstSide: first, toPlay: first, history: [],
    noCapturePlies: 0, status: 'playing', winner: null, reason: '',
    rev: 0, counts: new Map([[keyOf(board, first), 1]]),
  };
}

export function pieceCount(st, side) {
  return st.board.filter((p) => p && p.owner === side).length;
}

/** Apply a legal move; returns false if illegal. */
export function applyMove(st, src, dst) {
  if (st.status !== 'playing') return false;
  const mover = st.toPlay;
  const p = st.board[src];
  if (!p || p.owner !== mover) return false;
  if (!legalMoves(st.board, mover).some((m) => m.src === src && m.dst === dst)) return false;
  const captured = st.board[dst] != null;
  st.board[dst] = p;
  st.board[src] = null;
  st.history.push({ src, dst });
  st.rev++;
  st.noCapturePlies = captured ? 0 : st.noCapturePlies + 1;
  const foe = opp(mover);
  const finish = (status, winner, reason) => {
    st.status = status; st.winner = winner; st.reason = reason;
  };
  if (dst === DENS[mover === 'red' ? 'blue' : 'red']) finish('won', mover, 'den');
  else if (pieceCount(st, foe) === 0) finish('won', mover, 'elimination');
  else if (legalMoves(st.board, foe).length === 0) finish('won', mover, 'immobilization');
  else {
    const k = keyOf(st.board, foe);
    const n = (st.counts.get(k) ?? 0) + 1;
    st.counts.set(k, n);
    if (n >= 3) finish('drawn', null, 'repetition');
    else if (st.noCapturePlies >= 100) finish('drawn', null, 'no-capture');
  }
  st.toPlay = foe;
  return true;
}

/** Official snapshot for the entrant interface (camelCase browser bindings). */
export function snapshotOf(st) {
  return {
    rev: st.rev,
    board: st.board.map((c) => (c ? { owner: c.owner, kind: c.kind } : null)),
    firstSide: st.firstSide,
    toPlay: st.toPlay,
    history: st.history.map((m) => ({ ...m })),
    noCapturePlies: st.noCapturePlies,
    status: st.status,
    winner: st.winner,
    reason: st.reason,
  };
}
