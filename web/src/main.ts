// Jungle — muse-spark-1.3 · muse-spark-1.3-contributor · official: standalone shell controller.
import { JungleAudio } from './audio';
import { BoardView } from './board';
import {
  loadWasm, createEngine, parseSnapshot, legalFrom,
  SearchDriver, type Snapshot, type WasmEngine as Engine,
} from './engine';
import { META } from './meta';
import wasmB64 from './assets/component.wasm.b64?raw';

type Mode = 'human' | 'aivai';
type Diff = 'easy' | 'medium' | 'hard';

const $ = <T extends HTMLElement = HTMLElement>(id: string) => {
  const el = document.getElementById(id) as T | null;
  if (!el) throw new Error(`missing #${id}`);
  return el;
};

const DIFF_NOTES: Record<Diff, string> = {
  easy: 'Easy weakens play on purpose: depth-1 search with a playful pick among the top 5 moves.',
  medium: 'Medium weakens play on purpose: depth-3 search, picking among near-best moves (within 25cp).',
  hard: 'Hard plays at full strength with about 1 second of thought per move.',
};
const REASON_TEXT: Record<string, string> = {
  den: 'Den stormed — a piece entered the enemy den.',
  elimination: 'All enemy pieces were captured.',
  immobilization: 'The other side has no legal moves left.',
  repetition: 'The same position occurred for the third time.',
  'no-capture': '100 plies passed without a capture.',
};

const audio = new JungleAudio();
const canvas = $('board') as HTMLCanvasElement;
const board = new BoardView(canvas);
const driver = new SearchDriver();

let engine: Engine | null = null;
let snap: Snapshot | null = null;
let mode: Mode = 'human';
let humanSide: 'red' | 'blue' = 'red';
let difficulty: Diff = 'medium';
let firstSide: 'red' | 'blue' = 'red';
let seed = 1;
let aiThinking = false;
let paused = false;
let aivaiTimer = 0;
let lastEval: string = '—';
let muted = false;

function show(name: 'loading' | 'menu' | 'game') {
  for (const s of ['loading', 'menu', 'game']) {
    $(`screen-${s}`).classList.toggle('visible', s === name);
  }
}
function openModal(id: string) { $(id).classList.remove('hidden'); }
function closeModal(id: string) { $(id).classList.add('hidden'); }

function sideToMoveAt(rev: number): 'red' | 'blue' {
  const firstIsRed = firstSide === 'red';
  const redToMove = (rev % 2 === 0) === firstIsRed;
  return redToMove ? 'red' : 'blue';
}

function cap(s: string) { return s[0].toUpperCase() + s.slice(1); }

function cellPiece(sq: number): number | null {
  if (!snap) return null;
  return snap.board[sq];
}

// ---------- game flow ----------

function newGame() {
  driver.cancelAll();
  window.clearTimeout(aivaiTimer);
  closeModal('modal-result');
  aiThinking = false;
  paused = false;
  seed = (Math.random() * 0xffffffff) >>> 0;
  engine = createEngine(firstSide);
  board.flipped = false;
  board.selected = null;
  refresh(JSON.parse(engine.snapshot()));
  $('p-mode').textContent = mode === 'human' ? `Human vs AI (you: ${cap(humanSide)})` : 'AI vs AI';
  $('p-diff').textContent = cap(difficulty);
  $('p-seed').textContent = String(seed >>> 0);
  $('p-you').textContent = mode === 'human' ? cap(humanSide) : '—';
  $('btn-pause')!.textContent = 'Pause';
  updateAiVisibility();
  show('game');
  maybeAiMove();
}

function refresh(next: Snapshot) {
  snap = next;
  board.legal = engine ? legalFrom(engine) : [];
  board.selected = null;
  board.draw(snap);
  // panel
  $('p-eval').textContent = lastEval;
  $('p-quiet').textContent = `${snap.no_capture_plies}/100`;
  $('mv-count').textContent = `(${snap.rev} plies)`;
  const turn = $('turn-badge');
  if (snap.status === 'playing') {
    turn.textContent = `${cap(snap.to_play)} to move`;
    turn.classList.toggle('blue', snap.to_play === 'blue');
    turn.classList.remove('over');
    $('game-msg').textContent =
      mode === 'human' && snap.to_play === humanSide ? 'Your move — select a glowing piece.' : '';
  } else {
    turn.textContent = snap.status === 'drawn' ? 'Draw' : `${cap(snap.winner!)} wins`;
    turn.classList.add('over');
    showResult();
  }
  renderHistory();
}

function renderHistory() {
  if (!snap) return;
  const ol = $('history') as HTMLOListElement;
  ol.innerHTML = '';
  snap.history.forEach(([s, d], i) => {
    const mover = sideToMoveAt(i);
    const li = document.createElement('li');
    const n = Math.floor(i / 2) + 1;
    li.innerHTML = `<b>${i % 2 === 0 ? n + '.' : '…'} ${cap(mover)}</b> ${s}→${d}`;
    ol.appendChild(li);
  });
  ol.scrollTop = ol.scrollHeight;
}

function showResult() {
  if (!snap || snap.status === 'playing') return;
  const t = $('res-title'), sub = $('res-sub');
  if (snap.status === 'drawn') {
    t.textContent = 'Draw';
    sub.textContent = REASON_TEXT[snap.reason] ?? snap.reason;
    audio.draw();
  } else {
    t.textContent = `${cap(snap.winner!)} wins`;
    sub.textContent = REASON_TEXT[snap.reason] ?? snap.reason;
    if (mode === 'human') {
      const humanWon = snap.winner === humanSide;
      if (humanWon) audio.win(); else audio.lose();
    } else audio.win();
  }
  $('game-msg').textContent = `${t.textContent} — ${sub.textContent}`;
  openModal('modal-result');
}

function moveDelay(): number {
  return mode === 'aivai' ? 420 : 60;
}

async function maybeAiMove() {
  if (!snap || !engine || snap.status !== 'playing') return;
  const aiTurn = mode === 'aivai' ? true : snap.to_play !== humanSide;
  if (!aiTurn || aiThinking || paused) return;
  aiThinking = true;
  $('think-badge').classList.remove('hidden');
  const myEngine = engine;
  try {
    const t0 = performance.now();
    const res = await driver.search(snap, difficulty, (seed + (snap.rev * 97)) >>> 0, difficulty === 'hard' ? 1000 : difficulty === 'medium' ? 500 : 250);
    if (myEngine !== engine || !snap) return; // game restarted meanwhile
    const elapsed = performance.now() - t0;
    const aiSide = snap.to_play;
    const captured = snap.board[res.dst] != null;
    const raw = myEngine.apply(res.src, res.dst);
    const next = parseSnapshot(raw);
    // Eval from Red's perspective, in pawns.
    const redScore = aiSide === 'red' ? res.score : -res.score;
    lastEval = res.single ? 'forced' : Math.abs(res.score) >= 999900 ? 'mate' : `${redScore >= 0 ? '+' : ''}${(redScore / 100).toFixed(1)}`;
    if (captured) audio.capture(); else audio.move();
    await board.animateMove(next);
    if (myEngine !== engine) return;
    refresh(next);
    void elapsed;
  } catch (e) {
    if ((e as Error)?.message !== 'stale') console.error('AI move failed', e);
  } finally {
    if (myEngine === engine) {
      aiThinking = false;
      $('think-badge').classList.add('hidden');
      if (mode === 'aivai' && !paused && snap?.status === 'playing') {
        window.clearTimeout(aivaiTimer);
        aivaiTimer = window.setTimeout(() => void maybeAiMove(), moveDelay());
      }
    }
  }
}

// ---------- human input ----------

canvas.addEventListener('pointermove', (ev) => {
  const sq = board.eventSquare(ev);
  if (sq !== board.hover) { board.hover = sq; if (snap && !board.animating) board.draw(snap); }
});

canvas.addEventListener('pointerdown', () => audio.unlock());
canvas.addEventListener('click', (ev) => {
  audio.unlock();
  if (!snap || !engine || snap.status !== 'playing' || aiThinking || board.animating) return;
  if (mode === 'aivai') return;
  if (snap.to_play !== humanSide) { $('game-msg').textContent = 'Wait for the AI…'; return; }
  const sq = board.eventSquare(ev);
  if (sq == null) return;
  const piece = cellPiece(sq);
  const isOwn = piece != null && ((humanSide === 'red' && piece < 8) || (humanSide === 'blue' && piece >= 8));
  if (board.selected == null) {
    if (isOwn) { board.selected = sq; audio.select(); board.draw(snap); }
    return;
  }
  if (sq === board.selected) { board.selected = null; board.draw(snap); return; }
  const mv = board.legal.find(([s, d]) => s === board.selected && d === sq);
  if (mv) {
    const captured = snap.board[sq] != null;
    const next = parseSnapshot(engine.apply(mv[0], mv[1]));
    lastEval = '—';
    if (captured) audio.capture(); else audio.move();
    const done = board.animateMove(next);
    board.selected = null;
    void done.then(() => { refresh(next); void maybeAiMove(); });
    board.draw(next);
  } else if (isOwn) {
    board.selected = sq; audio.select(); board.draw(snap);
  } else {
    board.selected = null; board.draw(snap);
  }
});

// ---------- controls ----------

function updateAiVisibility() {
  $('aivai-controls').classList.toggle('hidden', mode !== 'aivai');
  $('side-row').style.display = mode === 'human' ? '' : 'none';
}

$('btn-start').addEventListener('click', () => {
  audio.unlock();
  mode = ($('opt-mode') as HTMLSelectElement).value as Mode;
  difficulty = ($('opt-diff') as HTMLSelectElement).value as Diff;
  firstSide = ($('opt-first') as HTMLSelectElement).value as 'red' | 'blue';
  humanSide = ($('opt-side') as HTMLSelectElement).value as 'red' | 'blue';
  lastEval = '—';
  newGame();
});

$('opt-diff').addEventListener('change', () => {
  $('diff-note').textContent = DIFF_NOTES[($('opt-diff') as HTMLSelectElement).value as Diff];
});
$('diff-note').textContent = DIFF_NOTES.medium;
$('opt-mode').addEventListener('change', () => {
  const m = ($('opt-mode') as HTMLSelectElement).value;
  $('side-row').style.display = m === 'human' ? '' : 'none';
});

$('btn-menu').addEventListener('click', () => {
  driver.cancelAll();
  window.clearTimeout(aivaiTimer);
  aiThinking = false;
  closeModal('modal-result');
  show('menu');
});
$('btn-new').addEventListener('click', () => { lastEval = '—'; newGame(); });
$('btn-rematch').addEventListener('click', () => { lastEval = '—'; newGame(); });
$('btn-tomenu').addEventListener('click', () => {
  closeModal('modal-result');
  driver.cancelAll();
  window.clearTimeout(aivaiTimer);
  show('menu');
});
document.querySelectorAll('[data-close]').forEach((b) =>
  b.addEventListener('click', () => (b.closest('.modal') as HTMLElement).classList.add('hidden')),
);
$('btn-how').addEventListener('click', () => openModal('modal-how'));

$('btn-pause').addEventListener('click', () => {
  paused = !paused;
  $('btn-pause')!.textContent = paused ? 'Resume' : 'Pause';
  if (!paused) void maybeAiMove();
  else { driver.cancelAll(); window.clearTimeout(aivaiTimer); aiThinking = false; $('think-badge').classList.add('hidden'); }
});

$('btn-undo').addEventListener('click', () => {
  if (!engine || !snap) return;
  driver.cancelAll();
  window.clearTimeout(aivaiTimer);
  aiThinking = false;
  $('think-badge').classList.add('hidden');
  const h = snap.rev;
  let target: number;
  if (mode === 'human') {
    target = -1;
    for (let r = h - 1; r >= 0; r--) {
      if (sideToMoveAt(r) === humanSide) { target = r; break; }
    }
    if (target < 0) { $('game-msg').textContent = 'Nothing to undo.'; return; }
  } else {
    if (h === 0) { $('game-msg').textContent = 'Nothing to undo.'; return; }
    paused = true;
    $('btn-pause')!.textContent = 'Resume';
    target = h - 1;
  }
  closeModal('modal-result');
  lastEval = '—';
  refresh(parseSnapshot(engine.undo_to(target)));
  audio.select();
});

$('btn-flip').addEventListener('click', () => {
  board.flipped = !board.flipped;
  board.selected = null;
  if (snap) board.draw(snap);
});

$('btn-mute').addEventListener('click', () => {
  muted = !muted;
  audio.setMuted(muted);
  $('btn-mute')!.textContent = muted ? 'Unmute' : 'Mute';
});

// ---------- download ----------

function b64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64.trim());
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', bytes as BufferSource);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

$('btn-download').addEventListener('click', async () => {
  const status = $('dl-status');
  try {
    const bytes = b64ToBytes(wasmB64);
    let hash = '(unavailable)';
    try {
      hash = await sha256Hex(bytes);
      if (hash !== META.sha256) {
        status.textContent = `Hash mismatch! got ${hash}, expected ${META.sha256}. Do not upload.`;
        return;
      }
    } catch { status.textContent = 'Downloaded without hash check (crypto unavailable).'; }
    const blob = new Blob([bytes as BlobPart], { type: 'application/wasm' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = META.fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 5000);
    status.textContent = `Saved ${META.fileName} — SHA-256 ${hash}. Upload it on the Arena Upload page.`;
  } catch (e) {
    console.error(e);
    status.textContent = 'Download failed in this browser. Try the hosted site or a Chromium browser.';
  }
});

// ---------- menu meta ----------

function fillMeta() {
  const rows: [string, string][] = [
    ['Title', META.title],
    ['Version', META.gameVersion],
    ['Model', META.model],
    ['Code agent', META.codeAgent],
  ];
  // The brief requires the platform shown whenever it is non-empty.
  if (META.modelPlatform) rows.push(['Model platform', META.modelPlatform]);
  rows.push(
    ['GitHub', META.githubUrl],
    ['Engine', `${META.engineVersion} · ${META.runtime}`],
    ['Rules', `${META.rulesId} · ${META.rulesDigest.slice(0, 12)}…`],
    ['File', META.fileName],
  );
  $('meta-list').innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join('');
  $('dl-hash').textContent = META.sha256;
  // The visible site name is the derived identity title, never hand-typed.
  document.querySelectorAll('[data-app-title]').forEach((el) => { el.textContent = META.title; });
  document.title = `${META.title} — Dou Shou Qi`;
  ($('foot-repo') as HTMLAnchorElement).href = META.githubUrl;
  $('foot-meta').textContent =
    `${META.title} ${META.gameVersion} · ${META.model}` +
    (META.modelPlatform ? ` · ${META.modelPlatform}` : '') +
    ` · rules ${META.rulesId}`;
}

// ---------- boot ----------

async function boot() {
  show('loading');
  const fill = $('load-fill'), msg = $('load-msg');
  const step = async (pct: number, text: string) => {
    msg.textContent = text;
    fill.style.width = `${pct}%`;
    await new Promise((r) => requestAnimationFrame(r));
  };
  await step(12, 'Loading engine…');
  const okWasm = await loadWasm((m) => { msg.textContent = m; });
  await step(55, okWasm ? 'Engine ready.' : 'Engine failed to load.');
  if (!okWasm) {
    msg.textContent = 'The engine failed to load. Please use a modern Chromium, Firefox or Safari.';
    return;
  }
  await step(75, 'Preparing Arena component…');
  try {
    const bytes = b64ToBytes(wasmB64);
    try {
      const h = await sha256Hex(bytes);
      if (h !== META.sha256) console.warn('embedded wasm hash differs', h, META.sha256);
    } catch { /* crypto unavailable; download still works */ }
  } catch (e) { console.error('embedded component missing', e); }
  await step(92, 'Painting the jungle…');
  fillMeta();
  const badge = $('engine-badge');
  // Probe worker support honestly: the driver reports readiness after first use.
  badge.textContent = 'Engine: Web Worker + main-thread fallback';
  document.addEventListener('pointerdown', () => audio.unlock(), { once: true });
  await step(100, 'Ready.');
  show('menu');
}

void boot();
