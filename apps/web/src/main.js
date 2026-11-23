'use strict';
/* Muse Jungle standalone shell. Build tokens are replaced by scripts/build-release.mjs. */
const ARENA_FILENAME = __ARENA_FILENAME_JSON__;
const ARENA_WASM_B64 = '__ARENA_WASM_B64__';
const ARENA_SHA256 = '__ARENA_SHA256__';
const WORKER_SRC = __WORKER_SRC_JSON__;
const ENGINE_GLUE_SRC = __ENGINE_GLUE_JSON__;
const ENGINE_WASM_B64 = '__ENGINE_WASM_B64__';
/* Identity is injected from the repo-root identity.json by the release
   build — the same source the Rust info() is generated from. */
const IDENTITY = __IDENTITY_JSON__;
const META = {
  title: IDENTITY.title, gameVersion: IDENTITY.gameVersion,
  model: IDENTITY.model, codeAgent: IDENTITY.codeAgent, modelPlatform: IDENTITY.modelPlatform,
  githubUrl: IDENTITY.githubUrl,
  engineVersion: IDENTITY.engineVersion, runtime: IDENTITY.runtime,
  rulesId: 'desktop-jungle-v2',
  rulesDigest: 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57',
};
const KIND_BY_CHAR = { R: 'Rat', C: 'Cat', D: 'Dog', W: 'Wolf', P: 'Leopard', T: 'Tiger', L: 'Lion', E: 'Elephant' };
const RANK_BY_NAME = { Rat: 1, Cat: 2, Dog: 3, Wolf: 4, Leopard: 5, Tiger: 6, Lion: 7, Elephant: 8 };
const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
const RED_TRAPS = new Set([52, 58, 60]), BLUE_TRAPS = new Set([2, 4, 10]);
const $ = (id) => document.getElementById(id);

function b64ToBytes(b64) {
  const bin = atob(b64); const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}
function decodeBoard(s) {
  const b = Array(63).fill(null);
  for (let i = 0; i < Math.min(63, s.length); i++) {
    const ch = s[i];
    if (ch === '.') continue;
    b[i] = { owner: ch === ch.toUpperCase() ? 'red' : 'blue', kind: KIND_BY_CHAR[ch.toUpperCase()] };
  }
  return b;
}

/* ---------------- engine client (Worker, main-thread fallback) ---------------- */
class EngineClient {
  constructor() { this.mode = 'worker'; this.worker = null; this.seq = 0; this.pending = new Map(); this.ready = null; }
  async init(onProgress) {
    onProgress && onProgress(30, 'Starting engine worker…');
    try {
      const blob = new Blob([WORKER_SRC], { type: 'text/javascript' });
      this.worker = new Worker(URL.createObjectURL(blob));
      this.worker.onmessage = (ev) => {
        const { id, ok, result, error } = ev.data;
        const p = this.pending.get(id);
        if (p) { this.pending.delete(id); ok ? p.resolve(result) : p.reject(new Error(error)); }
      };
      this.worker.onerror = () => { /* fallback handled by timeout below */ };
      const info = await Promise.race([
        this.request('init', {}),
        new Promise((_, rej) => setTimeout(() => rej(new Error('worker timeout')), 8000)),
      ]);
      this.mode = 'worker';
      onProgress && onProgress(75, 'Engine ready in worker.');
      return info;
    } catch (e) {
      onProgress && onProgress(55, 'Worker unavailable — loading engine on main thread…');
      try { this.worker && this.worker.terminate(); } catch (_) {}
      this.worker = null;
      (0, eval)(ENGINE_GLUE_SRC);
      await window.wasm_bindgen(b64ToBytes(ENGINE_WASM_B64));
      this.mode = 'main';
      onProgress && onProgress(75, 'Engine ready on main thread.');
      return JSON.parse(window.wasm_bindgen.engine_info());
    }
  }
  request(type, payload) {
    if (this.worker) {
      const id = ++this.seq;
      return new Promise((resolve, reject) => {
        this.pending.set(id, { resolve, reject });
        this.worker.postMessage({ id, type, ...payload });
      });
    }
    // main-thread fallback (synchronous wasm-bindgen calls wrapped in promises)
    const w = window.wasm_bindgen;
    switch (type) {
      case 'init': return Promise.resolve(JSON.parse(w.engine_info()));
      case 'legal': return Promise.resolve(w.legal_moves_str(payload.board, payload.side));
      case 'apply': return Promise.resolve(JSON.parse(w.apply_move_str(payload.board, payload.side, payload.src, payload.dst, payload.quiet, payload.seen || '')));
      case 'choose': return Promise.resolve(w.choose_move_str(payload.board, payload.side, payload.budget, payload.level, payload.seed >>> 0, payload.quiet, payload.seen || ''));
      case 'opening': return Promise.resolve(w.opening_board_str());
      default: return Promise.reject(new Error('bad type'));
    }
  }
  async legal(board, side) {
    const s = await this.request('legal', { board, side });
    if (!s) return [];
    return s.split(';').map((p) => p.split(',').map(Number));
  }
  async chooseTimed(board, side, level, seed, quiet, seen) {
    if (level !== 'hard') {
      const budget = level === 'easy' ? 250 : 5000;
      const out = await this.request('choose', { board, side, budget, level, seed, quiet, seen });
      return parseChoose(out);
    }
    // Hard: 1-second wall-clock ceiling from this request. Re-search with a
    // calibrated node budget so the final search finishes inside ~880 ms.
    const deadline = Date.now() + 880;
    let out = await this.request('choose', { board, side, budget: 2000, level, seed, quiet, seen });
    let best = parseChoose(out);
    if (!best) return best;
    let elapsed = Date.now() - (deadline - 880);
    if (best.nodes >= 1900 && elapsed < 700) {
      const rate = best.nodes / Math.max(1, elapsed); // nodes per ms
      const remaining = deadline - Date.now();
      if (remaining > 120) {
        const budget = Math.max(2000, Math.floor(rate * remaining * 0.92));
        out = await this.request('choose', { board, side, budget, level, seed, quiet, seen });
        const second = parseChoose(out);
        if (second) best = second;
      }
    }
    return best;
  }
}
function parseChoose(out) {
  if (!out) return null;
  const [src, dst, nodes, score, depth] = out.split(',').map(Number);
  return { src, dst, nodes, score, depth };
}

/* ---------------- audio (synthesized, unlocked after a gesture) ---------------- */
const AudioFX = {
  ctx: null, muted: false,
  unlock() { if (!this.ctx) { try { this.ctx = new (window.AudioContext || window.webkitAudioContext)(); } catch (_) {} } if (this.ctx && this.ctx.state === 'suspended') this.ctx.resume(); },
  tone(freq, dur, type, gain, when = 0, slideTo) {
    if (!this.ctx || this.muted) return;
    const t = this.ctx.currentTime + when;
    const o = this.ctx.createOscillator(), g = this.ctx.createGain();
    o.type = type; o.frequency.setValueAtTime(freq, t);
    if (slideTo) o.frequency.exponentialRampToValueAtTime(slideTo, t + dur);
    g.gain.setValueAtTime(gain, t); g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(this.ctx.destination); o.start(t); o.stop(t + dur + 0.02);
  },
  select() { this.tone(660, 0.06, 'sine', 0.05); },
  move() { this.tone(420, 0.1, 'sine', 0.09, 0, 560); },
  capture() { this.tone(300, 0.18, 'square', 0.07, 0, 110); },
  win() { [523, 659, 784, 1046].forEach((f, i) => this.tone(f, 0.16, 'triangle', 0.09, i * 0.11)); },
  lose() { [392, 330, 262].forEach((f, i) => this.tone(f, 0.18, 'triangle', 0.08, i * 0.12)); },
  draw() { this.tone(440, 0.25, 'sine', 0.08); this.tone(440, 0.25, 'sine', 0.06, 0.3); },
};

/* ---------------- game state ---------------- */
const engine = new EngineClient();
const S = {
  screen: 'loading',
  mode: 'human', difficulty: 'hard', firstMover: 'human', // human|ai meaning for human mode
  boardStr: '', board: Array(63).fill(null), toPlay: 'red', firstSide: 'red',
  history: [], // {src,dst,mover,animal,captured,boardBefore,quietBefore,toPlayBefore}
  positions: [], // seen positions "boardStr+r|b": start + after every move (repetition counts)
  quiet: 0, status: 'playing', winner: null, reason: '',
  selected: null, legalForSelected: [], legalCache: [], flipped: false,
  aiThinking: false, generation: 0, aiVsAiRunning: false, humanSide: 'red',
  seed: 20261120,
};

function show(screen) {
  S.screen = screen;
  for (const id of ['loading', 'menu', 'howto', 'game']) $(id).classList.toggle('active', id === screen);
  window.scrollTo({ top: 0 });
}
function segInit(id, cb) {
  const el = $(id);
  el.addEventListener('click', (e) => {
    const btn = e.target.closest('button'); if (!btn) return;
    [...el.querySelectorAll('button')].forEach((b) => b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'));
    cb(btn.dataset.value);
  });
}

/* ---------------- board drawing (mirrors the Arena renderer) ---------------- */
const canvas = () => $('board');
function cellXY(sq) {
  const disp = S.flipped ? 62 - sq : sq;
  return [(disp % 7) * 64, Math.floor(disp / 7) * 64];
}
function drawPieceShape(ctx, piece, cx, cy) {
  const fill = piece.owner === 'red' ? '#c0392b' : '#2471a3';
  const edge = piece.owner === 'red' ? '#7e2118' : '#144a6e';
  const cream = piece.owner === 'red' ? '#fae8cd' : '#def0fa';
  ctx.beginPath(); ctx.arc(cx + 2, cy + 3, 27, 0, 7); ctx.fillStyle = 'rgba(0,0,0,.28)'; ctx.fill();
  ctx.beginPath(); ctx.arc(cx, cy, 27, 0, 7); ctx.fillStyle = edge; ctx.fill();
  ctx.beginPath(); ctx.arc(cx, cy, 24, 0, 7); ctx.fillStyle = fill; ctx.fill();
  const fy = cy - 4;
  ctx.fillStyle = cream; ctx.strokeStyle = cream;
  // ears / mane
  if (piece.kind === 'Lion') {
    ctx.fillStyle = '#b0742c';
    for (let a = 0; a < 12; a++) { const ang = a * Math.PI / 6; ctx.beginPath(); ctx.arc(cx + Math.cos(ang) * 15, fy + Math.sin(ang) * 15, 5, 0, 7); ctx.fill(); }
    ctx.fillStyle = cream;
  } else if (piece.kind === 'Elephant') {
    ctx.beginPath(); ctx.arc(cx - 13, fy - 2, 7, 0, 7); ctx.arc(cx + 13, fy - 2, 7, 0, 7); ctx.fill();
  } else if (['Cat', 'Wolf', 'Leopard', 'Tiger'].includes(piece.kind)) {
    for (const s of [-1, 1]) { ctx.beginPath(); ctx.moveTo(cx + s * 12, fy - 9); ctx.lineTo(cx + s * 7, fy - 17); ctx.lineTo(cx + s * 4, fy - 8); ctx.closePath(); ctx.fill(); }
  } else if (piece.kind === 'Dog') {
    ctx.fillRect(cx - 16, fy - 12, 5, 11); ctx.fillRect(cx + 11, fy - 12, 5, 11);
  } else if (piece.kind === 'Rat') {
    ctx.beginPath(); ctx.arc(cx - 10, fy - 12, 5, 0, 7); ctx.arc(cx + 10, fy - 12, 5, 0, 7); ctx.fill();
  }
  ctx.beginPath(); ctx.arc(cx, fy, 11, 0, 7); ctx.fillStyle = cream; ctx.fill();
  ctx.strokeStyle = '#20302a'; ctx.fillStyle = '#20302a'; ctx.lineWidth = 1.4;
  if (piece.kind === 'Tiger') { for (const dx of [-7, 0, 7]) { ctx.beginPath(); ctx.moveTo(cx + dx, fy - 13); ctx.lineTo(cx + dx, fy - 8); ctx.stroke(); } }
  if (piece.kind === 'Leopard') { for (const [dx, dy] of [[-7, -6], [5, -9], [8, 0], [-9, 2]]) { ctx.beginPath(); ctx.arc(cx + dx, fy + dy, 1.4, 0, 7); ctx.fill(); } }
  if (piece.kind === 'Elephant') {
    ctx.strokeStyle = cream; ctx.lineWidth = 3; ctx.beginPath(); ctx.moveTo(cx, fy - 2); ctx.lineTo(cx, fy + 11); ctx.stroke();
    ctx.strokeStyle = '#fff'; ctx.lineWidth = 1.4;
    ctx.beginPath(); ctx.moveTo(cx - 6, fy + 6); ctx.lineTo(cx - 8, fy + 10); ctx.moveTo(cx + 6, fy + 6); ctx.lineTo(cx + 8, fy + 10); ctx.stroke();
  }
  if (piece.kind === 'Rat') { ctx.strokeStyle = cream; ctx.lineWidth = 1.6; ctx.beginPath(); ctx.moveTo(cx + 10, fy + 6); ctx.quadraticCurveTo(cx + 18, fy + 9, cx + 19, fy + 12); ctx.stroke(); }
  ctx.fillStyle = '#20302a';
  ctx.beginPath(); ctx.arc(cx - 4, fy - 3, 1.5, 0, 7); ctx.arc(cx + 4, fy - 3, 1.5, 0, 7); ctx.fill();
  if (piece.kind !== 'Elephant') { ctx.beginPath(); ctx.arc(cx, fy + 3, 2, 0, 7); ctx.fill(); }
  // rank pips
  ctx.fillStyle = 'rgba(255,255,255,.9)';
  for (let i = 0; i < RANK_BY_NAME[piece.kind]; i++) ctx.fillRect(cx - 21 + i * 3, cy - 22, 2, 2);
  // label plate
  const label = piece.kind.toUpperCase();
  ctx.font = 'bold 8px Consolas, monospace';
  const w = ctx.measureText(label).width;
  ctx.fillStyle = '#18201b'; ctx.fillRect(cx - w / 2 - 3, cy + 13, w + 6, 11);
  ctx.fillStyle = '#fff'; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  ctx.fillText(label, cx, cy + 18.5);
}

function drawBoard(anim) {
  const cv = canvas(); if (!cv) return;
  const ctx = cv.getContext('2d');
  const movingSq = anim ? anim.dst : -1;
  for (let sq = 0; sq < 63; sq++) {
    const [x, y] = cellXY(sq);
    const r = Math.floor(sq / 7), c = sq % 7;
    let base;
    if (WATER.has(sq)) base = (r + c) % 2 ? '#357098' : '#3a7ca5';
    else if (sq === 3 || sq === 59) base = '#7a5430';
    else if (RED_TRAPS.has(sq) || BLUE_TRAPS.has(sq)) base = (r + c) % 2 ? '#e6bc76' : '#e8c480';
    else base = (r + c) % 2 ? '#decb90' : '#e9d8a4';
    ctx.fillStyle = base; ctx.fillRect(x, y, 64, 64);
    if (WATER.has(sq)) {
      ctx.strokeStyle = '#96c8e4'; ctx.lineWidth = 1.4;
      for (const wy of [20, 42]) { ctx.beginPath(); for (let k = 0; k < 8; k++) { const wx = x + 8 + k * 6; ctx.moveTo(wx, y + wy + (k % 2) * 3); ctx.lineTo(wx + 4, y + wy + (k % 2) * 3); } ctx.stroke(); }
    }
    if (RED_TRAPS.has(sq) || BLUE_TRAPS.has(sq)) {
      ctx.strokeStyle = '#a85c20'; ctx.lineWidth = 1.6;
      ctx.beginPath(); ctx.arc(x + 32, y + 32, 17, 0, 7); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(x + 24, y + 24); ctx.lineTo(x + 40, y + 40); ctx.moveTo(x + 40, y + 24); ctx.lineTo(x + 24, y + 40); ctx.stroke();
    }
    if (sq === 3 || sq === 59) {
      ctx.fillStyle = '#54381e'; ctx.fillRect(x + 12, y + 18, 40, 34);
      ctx.fillStyle = '#342414'; ctx.fillRect(x + 16, y + 22, 32, 26);
      ctx.beginPath(); ctx.arc(x + 32, y + 32, 6, 0, 7); ctx.fillStyle = '#f0cd78'; ctx.fill();
      ctx.beginPath(); ctx.arc(x + 32, y + 32, 3, 0, 7); ctx.fillStyle = '#54381e'; ctx.fill();
    }
    ctx.strokeStyle = '#607056'; ctx.lineWidth = 1; ctx.strokeRect(x + 0.5, y + 0.5, 63, 63);
  }
  // last-move highlight
  const last = S.history[S.history.length - 1];
  if (last && !anim) {
    for (const [sq, col, w] of [[last.src, 'rgba(255,235,150,.95)', 3], [last.dst, 'rgba(255,200,40,.95)', 4]]) {
      const [x, y] = cellXY(sq); ctx.strokeStyle = col; ctx.lineWidth = w; ctx.strokeRect(x + 2, y + 2, 60, 60);
    }
  }
  // selection + legal indicators
  if (S.selected !== null && !anim) {
    const [x, y] = cellXY(S.selected);
    ctx.strokeStyle = '#fff3b0'; ctx.lineWidth = 4; ctx.strokeRect(x + 3, y + 3, 58, 58);
    ctx.strokeStyle = '#e9bc63'; ctx.lineWidth = 2; ctx.strokeRect(x + 6, y + 6, 52, 52);
    for (const [s, d] of S.legalForSelected) {
      const [dx, dy] = cellXY(d);
      const isCap = !!S.board[d];
      ctx.beginPath(); ctx.arc(dx + 32, dy + 32, isCap ? 26 : 9, 0, 7);
      if (isCap) { ctx.strokeStyle = '#ffdf6b'; ctx.lineWidth = 5; ctx.stroke(); ctx.strokeStyle = '#c0392b'; ctx.lineWidth = 2; ctx.stroke(); }
      else { ctx.fillStyle = 'rgba(255,224,102,.85)'; ctx.fill(); ctx.strokeStyle = '#7a5a12'; ctx.lineWidth = 1.5; ctx.stroke(); }
    }
  }
  for (let sq = 0; sq < 63; sq++) {
    const p = S.board[sq];
    if (!p || sq === movingSq && anim) continue;
    if (anim && sq === anim.src) continue;
    const [x, y] = cellXY(sq);
    drawPieceShape(ctx, p, x + 32, y + 28);
  }
  if (anim) {
    const [fx, fy] = cellXY(anim.src), [tx, ty] = cellXY(anim.dst);
    const t = anim.t;
    const x = fx + (tx - fx) * t, y = fy + (ty - fy) * t;
    drawPieceShape(ctx, anim.piece, x + 32, y + 28);
  }
}
function animateMove(src, dst, piece, done) {
  const start = performance.now(), dur = 260;
  function frame(now) {
    const t = Math.min(1, (now - start) / dur);
    const ease = 1 - Math.pow(1 - t, 2);
    drawBoard({ src, dst, piece, t: ease });
    if (t < 1) requestAnimationFrame(frame); else done && done();
  }
  requestAnimationFrame(frame);
}

/* ---------------- turn flow ---------------- */
function isHumanTurn() {
  if (S.status !== 'playing') return false;
  if (S.mode === 'ai') return false;
  return S.toPlay === S.humanSide;
}
function updateUI() {
  const banner = $('turnBanner');
  const over = S.status !== 'playing';
  const sideName = S.toPlay === 'red' ? 'Red' : 'Blue';
  $('turnDot').className = 'dot ' + (over ? 'over' : S.toPlay);
  banner.className = 'turn-banner ' + (over ? 'over' : S.toPlay);
  let text;
  if (S.status === 'won') text = `${S.winner === 'red' ? 'Red' : 'Blue'} wins — ${reasonText(S.reason)}!`;
  else if (S.status === 'drawn') text = `Draw — ${reasonText(S.reason)}.`;
  else if (S.mode === 'ai') text = `${sideName} to move${S.aiThinking ? ' — thinking…' : ''}`;
  else text = isHumanTurn() ? `Your turn (${sideName}) — select a piece` : `${sideName} (AI) to move${S.aiThinking ? ' — thinking…' : ''}`;
  $('turnText').textContent = text;
  $('undoBtn').disabled = S.history.length === 0 || S.aiThinking;
  const ol = $('historyList');
  ol.innerHTML = '';
  S.history.forEach((h, i) => {
    const li = document.createElement('li');
    li.textContent = `${h.mover === 'red' ? 'Red' : 'Blue'} ${h.animal} ${h.src} → ${h.dst}${h.captured ? ' × ' + h.captured : ''}`;
    ol.appendChild(li);
  });
  ol.parentElement.scrollTop = ol.parentElement.scrollHeight || 1e6;
  const histEl = $('historyList'); histEl.scrollTop = histEl.scrollHeight;
  drawBoard();
}
function reasonText(r) {
  return { den: 'entered the den', elimination: 'captured every opposing animal', immobilization: 'opponent has no legal moves', repetition: 'the same position occurred for the third time', 'no-capture': '100 plies without a capture', timeout: 'timeout', trap: 'engine fault', 'invalid-move': 'invalid move' }[r] || r;
}

async function refreshLegal() {
  S.legalCache = await engine.legal(S.boardStr, S.toPlay);
}

async function doApply(src, dst, animate = true) {
  const piece = S.board[src];
  const capturedPiece = S.board[dst];
  const res = await engine.request('apply', { board: S.boardStr, side: S.toPlay, src, dst, quiet: S.quiet, seen: S.positions.join(';') });
  if (!res.ok) return false;
  S.positions.push(res.board + (res.next === 'blue' ? 'b' : 'r'));
  const rec = {
    src, dst, mover: S.toPlay, animal: piece.kind, captured: capturedPiece ? capturedPiece.kind : null,
    boardBefore: S.boardStr, quietBefore: S.quiet, toPlayBefore: S.toPlay,
  };
  S.history.push(rec);
  if (animate && piece) {
    await new Promise((resolve) => animateMove(src, dst, piece, resolve));
  }
  S.boardStr = res.board; S.board = decodeBoard(res.board);
  S.quiet = res.quiet; S.status = res.status; S.winner = res.winner || null; S.reason = res.reason || '';
  S.toPlay = res.next; S.selected = null; S.legalForSelected = [];
  if (S.status === 'won') { if (S.mode === 'ai' || S.winner === S.humanSide) AudioFX.win(); else AudioFX.lose(); }
  else if (S.status === 'drawn') AudioFX.draw();
  else if (capturedPiece) AudioFX.capture(); else AudioFX.move();
  await refreshLegal();
  updateUI();
  return true;
}

async function aiTurn(gen) {
  if (S.status !== 'playing' || gen !== S.generation) return;
  S.aiThinking = true; updateUI();
  try {
    const t0 = Date.now();
    const choice = await engine.chooseTimed(S.boardStr, S.toPlay, S.difficulty, S.seed + S.history.length * 7919, S.quiet, S.positions.join(';'));
    if (gen !== S.generation || S.status !== 'playing') return; // stale reply suppressed
    if (!choice) { S.aiThinking = false; updateUI(); return; }
    S.aiThinking = false;
    const elapsed = Date.now() - t0;
    S.lastAiMs = elapsed;
    await doApply(choice.src, choice.dst, true);
  } finally {
    if (gen === S.generation) { S.aiThinking = false; updateUI(); }
  }
  if (gen !== S.generation) return;
  if (S.status === 'playing' && !isHumanTurn()) {
    if (S.mode === 'ai') {
      await new Promise((r) => setTimeout(r, 420));
      aiTurn(gen);
    } else {
      aiTurn(gen);
    }
  }
}

async function startGame() {
  S.generation++;
  const gen = S.generation;
  S.boardStr = await engine.request('opening', {});
  S.board = decodeBoard(S.boardStr);
  // first mover: human mode -> human first means human side moves first (human side = red's seat colour by first mover choice)
  if (S.mode === 'human') {
    S.humanSide = S.firstMover === 'human' ? 'red' : 'blue';
    S.firstSide = 'red';
    S.toPlay = 'red';
    // If AI moves first, AI is red; human is blue. Flip board for human perspective.
    S.flipped = S.humanSide === 'blue';
  } else {
    S.firstSide = S.firstMover === 'ai' ? 'blue' : 'red';
    // AI vs AI: firstMover 'human' label means Red first, 'ai' means Blue first in the UI wording below.
    S.toPlay = S.firstSide;
    S.flipped = false;
  }
  S.history = []; S.quiet = 0; S.status = 'playing'; S.winner = null; S.reason = '';
  S.positions = [S.boardStr + (S.toPlay === 'blue' ? 'b' : 'r')];
  S.selected = null; S.legalForSelected = []; S.aiThinking = false;
  $('flipBtn').textContent = S.flipped ? 'Unflip board' : 'Flip board';
  await refreshLegal();
  // If AI-vs-AI and Blue first, replay orientation: the board layout is fixed; only toPlay changes.
  show('game'); updateUI();
  if (S.status === 'playing' && !isHumanTurn()) aiTurn(gen);
}

function undo() {
  if (S.aiThinking || S.history.length === 0) return;
  S.generation++; // suppress stale AI replies
  S.aiVsAiRunning = false;
  let steps = 1;
  if (S.mode === 'human') steps = S.toPlay === S.humanSide ? 2 : 1;
  steps = Math.min(steps, S.history.length);
  let target = null;
  for (let i = 0; i < steps; i++) target = S.history.pop();
  if (!target) return;
  S.boardStr = target.boardBefore; S.board = decodeBoard(S.boardStr);
  S.positions.length = S.history.length + 1; // drop the undone positions too
  S.quiet = target.quietBefore; S.toPlay = target.toPlayBefore;
  S.status = 'playing'; S.winner = null; S.reason = '';
  S.selected = null; S.legalForSelected = [];
  refreshLegal().then(updateUI);
}

/* ---------------- input ---------------- */
function pointerSquare(ev) {
  const cv = canvas();
  const rect = cv.getBoundingClientRect();
  const px = (ev.clientX - rect.left) / rect.width * 448;
  const py = (ev.clientY - rect.top) / rect.height * 576;
  const dispC = Math.floor(px / 64), dispR = Math.floor(py / 64);
  if (dispC < 0 || dispC > 6 || dispR < 0 || dispR > 8) return null;
  const disp = dispR * 7 + dispC;
  return S.flipped ? 62 - disp : disp;
}

/* ---------------- download ---------------- */
async function sha256Hex(bytes) {
  try {
    const h = await crypto.subtle.digest('SHA-256', bytes);
    return [...new Uint8Array(h)].map((b) => b.toString(16).padStart(2, '0')).join('');
  } catch (_) { return ARENA_SHA256; }
}
async function downloadWasm() {
  const bytes = b64ToBytes(ARENA_WASM_B64);
  const blob = new Blob([bytes], { type: 'application/wasm' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = ARENA_FILENAME;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 4000);
}

/* ---------------- boot ---------------- */
async function boot() {
  document.title = META.title; // composed game title (identity-derived)
  // static identity blocks
  $('metaBlock').innerHTML =
    `<div><b>Model:</b> ${META.model}</div><div><b>Code agent:</b> ${META.codeAgent}</div>` +
    (META.modelPlatform ? `<div><b>Model platform:</b> ${META.modelPlatform}</div>` : '') +
    `<div><b>Engine:</b> v${META.engineVersion} &nbsp;•&nbsp; <b>Runtime:</b> ${META.runtime}</div>` +
    `<div><b>Game version:</b> ${META.gameVersion} &nbsp;•&nbsp; <b>Rules:</b> ${META.rulesId}</div>` +
    `<div><b>Source:</b> <a href="${META.githubUrl}" target="_blank" rel="noreferrer">${META.githubUrl}</a></div>`;
  if (META.modelPlatform) $('footerIdentity').textContent = ` · Model platform ${META.modelPlatform}`;
  $('wasmFileName').textContent = ARENA_FILENAME;
  $('wasmHash').textContent = ARENA_SHA256;
  $('rulesDigest').textContent = META.rulesDigest;
  segInit('modeSeg', (v) => {
    S.mode = v;
    $('firstLabelHuman').textContent = v === 'ai' ? 'Red first' : 'Human first (plays Red)';
    $('firstLabelAi').textContent = v === 'ai' ? 'Blue first' : 'AI first (plays Red, you are Blue)';
  });
  segInit('diffSeg', (v) => { S.difficulty = v; });
  segInit('firstSeg', (v) => { S.firstMover = v; });
  $('playBtn').addEventListener('click', () => { AudioFX.unlock(); startGame(); });
  $('howBtn').addEventListener('click', () => show('howto'));
  $('howBackBtn').addEventListener('click', () => show('menu'));
  $('menuBtn').addEventListener('click', () => show('menu'));
  $('downloadBtn').addEventListener('click', downloadWasm);
  $('downloadBtn2').addEventListener('click', downloadWasm);
  $('newGameBtn').addEventListener('click', () => { S.generation++; S.aiVsAiRunning = false; startGame(); });
  $('restartBtn').addEventListener('click', () => { S.generation++; startGame(); });
  $('undoBtn').addEventListener('click', undo);
  $('flipBtn').addEventListener('click', (e) => { S.flipped = !S.flipped; e.target.textContent = S.flipped ? 'Unflip board' : 'Flip board'; drawBoard(); });
  $('muteBtn').addEventListener('click', (e) => { AudioFX.muted = !AudioFX.muted; e.target.textContent = AudioFX.muted ? 'Unmute' : 'Mute'; });
  $('backMenuBtn').addEventListener('click', () => { S.generation++; S.aiVsAiRunning = false; show('menu'); });
  document.addEventListener('pointerdown', () => AudioFX.unlock(), { once: true });
  canvas().addEventListener('click', async (ev) => {
    AudioFX.unlock();
    if (S.screen !== 'game' || S.aiThinking || !isHumanTurn()) return;
    const sq = pointerSquare(ev);
    if (sq === null) return;
    if (S.selected !== null) {
      const mv = S.legalForSelected.find(([, d]) => d === sq);
      if (mv) {
        const gen = S.generation;
        S.selected = null; S.legalForSelected = [];
        await doApply(mv[0], mv[1], true);
        if (S.status === 'playing' && !isHumanTurn()) aiTurn(gen);
        return;
      }
    }
    const p = S.board[sq];
    if (p && p.owner === S.toPlay) {
      S.selected = sq;
      S.legalForSelected = S.legalCache.filter(([s]) => s === sq);
      AudioFX.select();
    } else {
      S.selected = null; S.legalForSelected = [];
    }
    drawBoard();
  });
  // loading sequence
  const setProgress = (pct, msg) => { $('loadBar').style.width = pct + '%'; $('loadMsg').textContent = msg; };
  setProgress(12, 'Preparing the jungle…');
  await new Promise((r) => setTimeout(r, 60));
  const info = await engine.init(setProgress);
  S.engineInfo = info; S.engineMode = engine.mode;
  $('engineModeLine').textContent = `Engine running in: ${engine.mode === 'worker' ? 'Web Worker' : 'main thread (fallback)'} • Runtime: ${META.runtime}`;
  // verify embedded arena bytes hash for display honesty
  const actual = await sha256Hex(b64ToBytes(ARENA_WASM_B64));
  if (actual) $('wasmHash').textContent = actual;
  setProgress(100, 'Ready!');
  await new Promise((r) => setTimeout(r, 250));
  show('menu');
}
window.__MUSE_JUNGLE__ = {
  get state() { return { boardStr: S.boardStr, toPlay: S.toPlay, status: S.status, winner: S.winner, reason: S.reason, history: S.history.map((h) => [h.src, h.dst]), quiet: S.quiet, engineMode: engine.mode, mode: S.mode, difficulty: S.difficulty, lastAiMs: S.lastAiMs || 0, flipped: S.flipped, positionsTracked: S.positions.length }; },
  startGame, undo,
  setOptions(o) { Object.assign(S, o); },
  async humanMove(src, dst) {
    if (!isHumanTurn()) return false;
    const ok = await doApply(src, dst, false);
    if (ok && S.status === 'playing' && !isHumanTurn()) await aiTurn(S.generation);
    return ok;
  },
  async aiStep() { if (S.status === 'playing' && !isHumanTurn()) await aiTurn(S.generation); },
  downloadWasm,
};
document.addEventListener('DOMContentLoaded', boot);
