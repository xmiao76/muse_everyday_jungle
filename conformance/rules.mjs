// Independent JS referee for desktop-jungle-v2 (mirrors jungle_prompt.md).
// Used by the conformance host to referee component matches; deliberately
// separate code from the Rust core so parity failures are detectable.
export const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
export const DEN = { red: 59, blue: 3 };
export const TRAPS = { red: [52, 58, 60], blue: [2, 4, 10] };
export const RANK = { rat: 1, cat: 2, dog: 3, wolf: 4, leopard: 5, tiger: 6, lion: 7, elephant: 8 };
export const ANIMALS = Object.keys(RANK);
const opp = (s) => (s === 'red' ? 'blue' : 'red');
const trapOwner = (sq) => (TRAPS.red.includes(sq) ? 'red' : TRAPS.blue.includes(sq) ? 'blue' : null);

export function openingBoard() {
  const b = Array(63).fill(null);
  const red = [48, 50, 54, 44, 46, 56, 62, 42];
  const blue = [14, 12, 8, 18, 16, 6, 0, 20];
  ANIMALS.forEach((a, i) => {
    b[red[i]] = { owner: 'red', kind: a };
    b[blue[i]] = { owner: 'blue', kind: a };
  });
  return b;
}

function effRank(board, sq) {
  const p = board[sq];
  if (!p) return 0;
  const t = trapOwner(sq);
  return t && t !== p.owner ? 0 : RANK[p.kind];
}
export function canCapture(board, src, dst) {
  const atk = board[src], def = board[dst];
  if (!atk || !def || atk.owner === def.owner) return false;
  const ea = effRank(board, src), ed = effRank(board, dst);
  if (ed === 0) return true;
  if (ea === 0) return false;
  if (atk.kind === 'rat' && def.kind === 'elephant') return true;
  if (atk.kind === 'elephant' && def.kind === 'rat') return false;
  return ea >= ed;
}
function destOk(board, side, src, dst) {
  if (dst === DEN[side]) return false;
  const t = board[dst];
  if (!t) return true;
  if (t.owner === side) return false;
  if (WATER.has(src) !== WATER.has(dst)) return false;
  return canCapture(board, src, dst);
}

export function legalMoves(board, side) {
  const out = [];
  const DIRS = [[-1, 0], [1, 0], [0, -1], [0, 1]];
  for (let src = 0; src < 63; src++) {
    const p = board[src];
    if (!p || p.owner !== side) continue;
    const r = Math.floor(src / 7), c = src % 7, srcWater = WATER.has(src);
    for (const [dr, dc] of DIRS) {
      const nr = r + dr, nc = c + dc;
      if (nr < 0 || nr > 8 || nc < 0 || nc > 6) continue;
      const dst = nr * 7 + nc;
      if (WATER.has(dst) && !srcWater) {
        if (p.kind === 'rat') {
          if (!board[dst]) out.push([src, dst]);
        } else if (p.kind === 'lion' || p.kind === 'tiger') {
          const traversed = [];
          let cr = nr, cc = nc, landing = null;
          for (;;) {
            const sq = cr * 7 + cc;
            if (WATER.has(sq)) {
              traversed.push(sq); cr += dr; cc += dc;
              if (cr < 0 || cr > 8 || cc < 0 || cc > 6) break;
            } else { landing = sq; break; }
          }
          if (landing !== null) {
            const allowed = p.kind === 'lion' ? [2, 3] : [2];
            const blocked = traversed.some((sq) => board[sq]?.kind === 'rat');
            if (allowed.includes(traversed.length) && !blocked && destOk(board, side, src, landing)) out.push([src, landing]);
          }
        }
      } else if (srcWater && !WATER.has(dst)) {
        if (!board[dst] && dst !== DEN[side]) out.push([src, dst]);
      } else if (destOk(board, side, src, dst)) {
        out.push([src, dst]);
      }
    }
  }
  out.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  return out.filter((m, i) => i === 0 || m[0] !== out[i - 1][0] || m[1] !== out[i - 1][1]);
}

export function positionKey(board, toPlay) {
  return board.map((p) => (p ? (p.owner === 'red' ? 'R' : 'B') + p.kind : '.')).join('') + '|' + toPlay;
}

export class Game {
  constructor(first = 'red') {
    this.board = openingBoard();
    this.firstSide = first;
    this.toPlay = first;
    this.history = [];
    this.noCapturePlies = 0;
    this.rev = 0;
    this.status = 'playing';
    this.winner = undefined;
    this.reason = '';
    // Repetition (v2): count the starting position and every produced one.
    this.posCounts = new Map([[positionKey(this.board, this.toPlay), 1]]);
  }
  snapshot() {
    return {
      rev: this.rev,
      board: this.board.map((p) => (p ? { owner: p.owner, kind: p.kind } : undefined)),
      firstSide: this.firstSide,
      toPlay: this.toPlay,
      history: this.history.map(([src, dst]) => ({ src, dst })),
      noCapturePlies: this.noCapturePlies,
      status: this.status,
      winner: this.winner,
      reason: this.reason,
    };
  }
  apply([src, dst]) {
    const mover = this.toPlay;
    const legal = legalMoves(this.board, mover);
    if (!legal.some(([a, b]) => a === src && b === dst)) throw new Error(`illegal move ${src}->${dst}`);
    const captured = !!this.board[dst];
    this.board[dst] = this.board[src];
    this.board[src] = null;
    this.history.push([src, dst]);
    this.rev += 1;
    this.noCapturePlies = captured ? 0 : this.noCapturePlies + 1;
    const o = opp(mover);
    this.toPlay = o;
    const key = positionKey(this.board, o);
    const produced = (this.posCounts.get(key) || 0) + 1;
    this.posCounts.set(key, produced);
    // terminal order: den, elimination, immobilization, repetition, no-capture
    if (dst === DEN[o]) { this.status = 'won'; this.winner = mover; this.reason = 'den'; }
    else if (!this.board.some((p) => p?.owner === o)) { this.status = 'won'; this.winner = mover; this.reason = 'elimination'; }
    else if (legalMoves(this.board, o).length === 0) { this.status = 'won'; this.winner = mover; this.reason = 'immobilization'; }
    else if (produced >= 3) { this.status = 'drawn'; this.winner = undefined; this.reason = 'repetition'; }
    else if (this.noCapturePlies >= 100) { this.status = 'drawn'; this.winner = undefined; this.reason = 'no-capture'; }
  }
}
