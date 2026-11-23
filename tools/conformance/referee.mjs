// Independent JS referee for desktop-jungle-v2, written directly from
// jungle_prompt.md. Used by the conformance host/runner as the cross-check
// against the Rust engine (the Arena-side rules live here, not in entrants).
export const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
export const DEN = { red: 59, blue: 3 };
export const TRAPS = { red: [52, 58, 60], blue: [2, 4, 10] };
export const ANIMALS = ["rat", "cat", "dog", "wolf", "leopard", "tiger", "lion", "elephant"];
export const RANK = Object.fromEntries(ANIMALS.map((a, i) => [a, i + 1]));
export const OPENING = { red: [48, 50, 54, 44, 46, 56, 62, 42], blue: [14, 12, 8, 18, 16, 6, 0, 20] };
export const opp = (s) => (s === "red" ? "blue" : "red");
const onEnemyTrap = (sq, side) => TRAPS[opp(side)].includes(sq);

export function openingBoard() {
  const b = Array(63).fill(null);
  for (const side of ["red", "blue"])
    ANIMALS.forEach((a, i) => (b[OPENING[side][i]] = { owner: side, kind: a }));
  return b;
}

function canCaptureLand(att, attSq, def, defSq) {
  if (onEnemyTrap(defSq, def.owner)) return true;
  if (onEnemyTrap(attSq, att.owner)) return false;
  if (att.kind === "rat" && def.kind === "elephant") return true;
  if (att.kind === "elephant" && def.kind === "rat") return false;
  return RANK[att.kind] >= RANK[def.kind];
}

export function legalMoves(board, side) {
  const out = [];
  const ownDen = DEN[side];
  for (let src = 0; src < 63; src++) {
    const p = board[src];
    if (!p || p.owner !== side) continue;
    const r = Math.floor(src / 7), c = src % 7;
    for (const [dr, dc] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
      const nr = r + dr, nc = c + dc;
      if (nr < 0 || nr > 8 || nc < 0 || nc > 6) continue;
      const dst = nr * 7 + nc;
      if (dst === ownDen) continue;
      const t = board[dst];
      if (t && t.owner === side) continue;
      const dstWater = WATER.has(dst), srcWater = WATER.has(src);
      if (dstWater) {
        if (p.kind !== "rat") continue;
        if (t && !(srcWater && t.kind === "rat")) continue;
      } else if (srcWater) {
        if (t) continue;
      } else if (t && !canCaptureLand(p, src, t, dst)) continue;
      out.push({ src, dst });
    }
    if ((p.kind === "lion" || p.kind === "tiger") && !WATER.has(src)) {
      for (const [dr, dc] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
        let lr = r + dr, lc = c + dc;
        if (lr < 0 || lr > 8 || lc < 0 || lc > 6 || !WATER.has(lr * 7 + lc)) continue;
        const path = [];
        while (lr >= 0 && lr <= 8 && lc >= 0 && lc <= 6 && WATER.has(lr * 7 + lc)) {
          path.push(lr * 7 + lc); lr += dr; lc += dc;
        }
        if (lr < 0 || lr > 8 || lc < 0 || lc > 6) continue;
        const landing = lr * 7 + lc;
        const lenOk = p.kind === "lion" ? path.length === 2 || path.length === 3 : path.length === 2;
        if (!lenOk) continue;
        if (path.some((s) => board[s]?.kind === "rat")) continue;
        if (landing === ownDen) continue;
        const t = board[landing];
        if (t && t.owner === side) continue;
        if (t && !canCaptureLand(p, src, t, landing)) continue;
        out.push({ src, dst: landing });
      }
    }
  }
  out.sort((a, b) => a.src - b.src || a.dst - b.dst);
  return out.filter((m, i) => i === 0 || m.src !== out[i - 1].src || m.dst !== out[i - 1].dst);
}

const keyOf = (board, toPlay) =>
  board.map((c) => (c ? (c.owner === "red" ? 0 : 8) + RANK[c.kind] : 0)).join(",") + "|" + toPlay;

export class Referee {
  constructor(first = "red") {
    this.board = openingBoard();
    this.first = first;
    this.toPlay = first;
    this.history = [];
    this.quiet = 0;
    this.rev = 0;
    this.status = "playing";
    this.winner = null;
    this.reason = "";
    this.counts = new Map([[keyOf(this.board, this.toPlay), 1]]);
  }
  snapshot() {
    return {
      rev: this.rev,
      board: this.board.map((c) => (c ? { ...c } : null)),
      firstSide: this.first,
      toPlay: this.toPlay,
      history: this.history.map((m) => ({ ...m })),
      noCapturePiles: this.quiet,
      noCapturePiles_: this.quiet,
      status: this.status,
      winner: this.winner,
      reason: this.reason,
    };
  }
  // WIT-shaped snapshot as jco bindings expect (option = undefined for none)
  witSnapshot() {
    return {
      rev: this.rev,
      board: this.board.map((c) => (c ? { owner: c.owner, kind: c.kind } : undefined)),
      firstSide: this.first,
      toPlay: this.toPlay,
      history: this.history.map((m) => ({ ...m })),
      noCapturePlies: this.quiet,
      status: this.status,
      winner: this.winner ?? undefined,
      reason: this.reason,
    };
  }
  apply({ src, dst }) {
    const mover = this.toPlay, enemy = opp(mover);
    const captured = !!this.board[dst];
    this.board[dst] = this.board[src];
    this.board[src] = null;
    this.quiet = captured ? 0 : this.quiet + 1;
    this.history.push({ src, dst });
    this.rev += 1;
    this.toPlay = enemy;
    const k = keyOf(this.board, enemy);
    const occ = (this.counts.get(k) ?? 0) + 1;
    this.counts.set(k, occ);
    if (dst === DEN[enemy]) [this.status, this.winner, this.reason] = ["won", mover, "den"];
    else if (!this.board.some((c) => c?.owner === enemy)) [this.status, this.winner, this.reason] = ["won", mover, "elimination"];
    else if (legalMoves(this.board, enemy).length === 0) [this.status, this.winner, this.reason] = ["won", mover, "immobilization"];
    else if (occ >= 3) [this.status, this.reason] = ["drawn", "repetition"];
    else if (this.quiet >= 100) [this.status, this.reason] = ["drawn", "no-capture"];
  }
}
