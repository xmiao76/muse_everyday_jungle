/* Emerald Jungle standalone app (inlined into release/index.html). */
/*__ENGINE_CLIENT__*/

const EM = window.__EMERALD__;
const ANIMALS = ["Rat", "Cat", "Dog", "Wolf", "Leopard", "Tiger", "Lion", "Elephant"];
const EMOJI = ["🐀", "🐈", "🐕", "🐺", "🐆", "🐅", "🦁", "🐘"];
const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
const TRAPS = new Set([52, 58, 60, 2, 4, 10]);
const REASONS = ["", "den", "elimination", "immobilization", "repetition", "no-capture"];
const REASON_TEXT = { den: "Den reached", elimination: "Elimination", immobilization: "No legal moves", repetition: "Draw — repetition", "no-capture": "Draw — 100 plies without a capture" };
const $ = (id) => document.getElementById(id);

function base64ToBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
const pieceAt = (v) => (v === 0 ? null : { side: v <= 8 ? 0 : 1, rank: v <= 8 ? v : v - 8 });
const openingBoard = () => {
  const b = new Uint8Array(63);
  const red = [48, 50, 54, 44, 46, 56, 62, 42], blue = [14, 12, 8, 18, 16, 6, 0, 20];
  red.forEach((sq, i) => (b[sq] = i + 1));
  blue.forEach((sq, i) => (b[sq] = 8 + i + 1));
  return b;
};

/* ---------------- audio (procedural, unlocked by first gesture) ---------------- */
let audioCtx = null, muted = false;
function ensureAudio() {
  if (!audioCtx) { try { audioCtx = new (window.AudioContext || window.webkitAudioContext)(); } catch { /* no audio */ } }
  if (audioCtx?.state === "suspended") audioCtx.resume();
}
function tone(freq, dur, type = "triangle", gain = 0.12, delay = 0, slideTo = null) {
  if (muted || !audioCtx) return;
  const t0 = audioCtx.currentTime + delay;
  const o = audioCtx.createOscillator(), g = audioCtx.createGain();
  o.type = type; o.frequency.setValueAtTime(freq, t0);
  if (slideTo) o.frequency.exponentialRampToValueAtTime(slideTo, t0 + dur);
  g.gain.setValueAtTime(gain, t0);
  g.gain.exponentialRampToValueAtTime(0.001, t0 + dur);
  o.connect(g).connect(audioCtx.destination);
  o.start(t0); o.stop(t0 + dur + 0.02);
}
const sounds = {
  select: () => tone(760, 0.05, "sine", 0.06),
  move: () => { tone(420, 0.08, "triangle", 0.1); tone(640, 0.06, "sine", 0.05, 0.04); },
  capture: () => { tone(220, 0.16, "sawtooth", 0.12, 0, 90); tone(120, 0.2, "square", 0.07, 0.02, 60); },
  win: () => [523, 659, 784, 1046].forEach((f, i) => tone(f, 0.18, "triangle", 0.1, i * 0.12)),
  lose: () => [392, 330, 262].forEach((f, i) => tone(f, 0.2, "triangle", 0.09, i * 0.13)),
  draw: () => [440, 440].forEach((f, i) => tone(f, 0.16, "sine", 0.08, i * 0.16)),
};
addEventListener("pointerdown", ensureAudio, { passive: true });

/* ---------------- engine channel: Worker preferred, main-thread fallback ---------------- */
let engineMode = "worker";
let worker = null, localEngine = null, workerReady = null;
let callSeq = 0;
const pending = new Map();

async function initLocalEngine() {
  const bytes = base64ToBytes(EM.engineBase64);
  const { instance } = await WebAssembly.instantiate(bytes, { env: { now_ms: () => performance.now() } });
  localEngine = makeEngine(instance.exports);
}
function initWorker() {
  return new Promise((resolve, reject) => {
    const blob = new Blob([EM.workerSource], { type: "text/javascript" });
    worker = new Worker(URL.createObjectURL(blob));
    const timer = setTimeout(() => reject(new Error("worker timeout")), 4000);
    worker.onmessage = (e) => {
      const m = e.data;
      if (m.type === "ready") { clearTimeout(timer); resolve(); return; }
      if (m.type === "result" && pending.has(m.id)) {
        const p = pending.get(m.id); pending.delete(m.id);
        m.ok ? p.resolve(m.value) : p.reject(new Error(m.error));
      }
    };
    worker.onerror = (err) => { clearTimeout(timer); reject(err); };
    const bytes = base64ToBytes(EM.engineBase64);
    worker.postMessage({ type: "init", buffer: bytes.buffer }, [bytes.buffer]);
  });
}
function statePayload() {
  return { board: Array.from(G.board), toPlay: G.toPlay, first: G.first, quiet: G.quiet, history: G.history };
}
async function engineCall(type, extra = {}, timeoutMs = 6000) {
  if (engineMode === "worker" && worker) {
    try {
      return await new Promise((resolve, reject) => {
        const id = ++callSeq;
        const timer = setTimeout(() => { pending.delete(id); reject(new Error("engine timeout")); }, timeoutMs);
        pending.set(id, { resolve: (v) => { clearTimeout(timer); resolve(v); }, reject: (e) => { clearTimeout(timer); reject(e); } });
        worker.postMessage({ type, id, ...statePayload(), ...extra });
      });
    } catch (err) {
      // Fall back to the main thread and retry once.
      engineMode = "main-thread";
      if (!localEngine) await initLocalEngine();
      updateEngineBadge();
      return engineCall(type, extra, timeoutMs);
    }
  }
  const st = { board: G.board, toPlay: G.toPlay, first: G.first, quiet: G.quiet, history: G.history };
  if (type === "legal") return localEngine.legal(st);
  if (type === "apply") { const r = localEngine.apply(st, extra.src, extra.dst); return { ...r, board: Array.from(r.board) }; }
  if (type === "choose") return localEngine.choose(st, extra);
  throw new Error("unknown engine call " + type);
}

/* ---------------- game state ---------------- */
let G = null;
let settings = { mode: "hvai", level: 1 };
const HUMAN = 0; // Red
let seed = 1;
let snapshots = [];      // state before each committed move (for undo)
let entries = [];        // history text per move
let currentLegal = [];
let selected = null;
let flipped = false;
let paused = false;
let aiSeq = 0;           // invalidates stale AI replies
let anim = null;         // {src,dst,piece,captured,t0}
let aiTimer = null;

const cloneState = (s) => ({ board: Uint8Array.from(s.board), toPlay: s.toPlay, first: s.first, quiet: s.quiet, history: s.history.map((m) => [...m]), status: s.status, winner: s.winner, reason: s.reason });
function freshGame(first) {
  return { board: openingBoard(), toPlay: first, first, quiet: 0, history: [], status: 0, winner: 0, reason: 0 };
}
async function refreshLegal() {
  currentLegal = G.status === 0 ? await engineCall("legal") : [];
}

async function startGame() {
  aiSeq++;
  clearTimeout(aiTimer);
  const first = Number($("sel-first").value);
  settings = { mode: $("sel-mode").value, level: Number($("sel-level").value) };
  seed = (Math.random() * 0xffffffff) >>> 0;
  G = freshGame(first);
  snapshots = []; entries = []; selected = null; paused = false;
  $("btn-pause").classList.toggle("hidden", settings.mode !== "aivai");
  $("btn-pause").textContent = "⏸ Pause";
  $("result").classList.add("hidden");
  show("game");
  await refreshLegal();
  draw(); renderHistory(); updateStatus();
  maybeAI();
}

async function applyMove([src, dst]) {
  const moverPiece = pieceAt(G.board[src]);
  const captured = G.board[dst] !== 0;
  snapshots.push(cloneState(G));
  const r = await engineCall("apply", { src, dst });
  G.board = Uint8Array.from(r.board); G.toPlay = r.toPlay; G.quiet = r.quiet;
  G.status = r.status; G.winner = r.winner; G.reason = r.reason;
  G.history.push([src, dst]);
  entries.push({ side: moverPiece.side, text: `${ANIMALS[moverPiece.rank - 1]} ${src}→${dst}`, captured });
  selected = null;
  await refreshLegal();
  animateMove(src, dst, moverPiece, captured);
  captured ? sounds.capture() : sounds.move();
  renderHistory(); updateStatus();
  if (G.status !== 0) {
    if (G.status === 2) sounds.draw();
    else if (settings.mode === "aivai" || G.winner - 1 === HUMAN) sounds.win(); else sounds.lose();
    return;
  }
  if (settings.mode === "aivai") {
    if (!paused) aiTimer = setTimeout(maybeAI, 420);
  } else if (G.toPlay !== HUMAN) {
    maybeAI();
  }
}

async function maybeAI() {
  if (!G || G.status !== 0) return;
  const isAI = settings.mode === "aivai" || G.toPlay !== HUMAN;
  if (!isAI) return;
  const req = ++aiSeq;
  $("thinking").classList.add("on");
  try {
    const legal = currentLegal.length ? currentLegal : await engineCall("legal");
    if (req !== aiSeq || G.status !== 0) return;
    const idx = await engineCall("choose", {
      seed, level: settings.level,
      budget: 500000,
      deadlineMs: settings.level === 2 ? 900 : 0,
    }, 8000);
    if (req !== aiSeq || G.status !== 0) return; // stale reply after undo/restart
    const move = legal[idx] ?? legal[0];
    if (!move) return;
    await applyMove(move);
  } finally {
    if (req === aiSeq) $("thinking").classList.remove("on");
  }
}

/* ---------------- canvas rendering ---------------- */
const canvas = $("board");
const ctx = canvas.getContext("2d");
const CELL = 64, W = 448, H = 576;
function setupCanvas() {
  canvas.width = W * 2; canvas.height = H * 2;
  ctx.setTransform(2, 0, 0, 2, 0, 0);
}
const dispOf = (sq) => (flipped ? 62 - sq : sq);
const centerOf = (sq) => { const d = dispOf(sq); return [(d % 7) * CELL + 32, Math.floor(d / 7) * CELL + 32]; };

function drawCell(d, sq) {
  const x = (d % 7) * CELL, y = Math.floor(d / 7) * CELL;
  const even = (Math.floor(d / 7) + (d % 7)) % 2 === 0;
  if (WATER.has(sq)) {
    ctx.fillStyle = even ? "#2f7fa8" : "#29729a";
    ctx.fillRect(x, y, CELL, CELL);
    ctx.strokeStyle = "rgba(168,216,240,0.65)"; ctx.lineWidth = 1.6;
    for (let wv = 0; wv < 3; wv++) {
      ctx.beginPath();
      for (let xx = 6; xx <= 58; xx += 4) {
        const yy = y + 14 + wv * 18 + Math.sin((xx + wv * 9) / 18 * Math.PI) * 2;
        xx === 6 ? ctx.moveTo(x + xx, yy) : ctx.lineTo(x + xx, yy);
      }
      ctx.stroke();
    }
  } else {
    ctx.fillStyle = even ? "#e7d29a" : "#dec884";
    ctx.fillRect(x, y, CELL, CELL);
    ctx.fillStyle = "rgba(140,120,60,0.25)";
    for (let k = 0; k < 3; k++) {
      const hsh = ((sq * 2654435761) ^ (k * 40503)) >>> 0;
      ctx.beginPath(); ctx.ellipse(x + 8 + (hsh % 46), y + 8 + ((hsh >> 6) % 46), 3, 2, 0, 0, 7); ctx.fill();
    }
    if (TRAPS.has(sq)) {
      ctx.strokeStyle = "#b05c3a"; ctx.lineWidth = 3;
      ctx.beginPath(); ctx.arc(x + 32, y + 32, 16, 0, 7); ctx.stroke();
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x + 21, y + 21); ctx.lineTo(x + 43, y + 43);
      ctx.moveTo(x + 43, y + 21); ctx.lineTo(x + 21, y + 43);
      ctx.stroke();
    }
    if (sq === 59 || sq === 3) {
      const owner = sq === 59 ? "#d64541" : "#4a86d8";
      ctx.fillStyle = "#34422e";
      ctx.beginPath(); ctx.ellipse(x + 32, y + 34, 24, 21, 0, 0, 7); ctx.fill();
      ctx.strokeStyle = owner; ctx.lineWidth = 3;
      ctx.beginPath(); ctx.ellipse(x + 32, y + 34, 23, 20, 0, 0, 7); ctx.stroke();
      ctx.fillStyle = "#182018";
      ctx.beginPath(); ctx.ellipse(x + 32, y + 38, 14, 12, 0, 0, 7); ctx.fill();
      ctx.fillStyle = owner; ctx.font = "bold 8px Arial"; ctx.textAlign = "center";
      ctx.fillText("DEN", x + 32, y + 10);
    }
  }
  ctx.strokeStyle = "rgba(120,96,52,0.5)"; ctx.lineWidth = 1;
  ctx.strokeRect(x + 0.5, y + 0.5, CELL - 1, CELL - 1);
}

function drawPiece(cx, cy, v) {
  const p = pieceAt(v);
  const col = p.side === 0 ? "#c6342d" : "#265eb2";
  ctx.fillStyle = "rgba(60,44,20,0.45)";
  ctx.beginPath(); ctx.ellipse(cx + 2, cy + 3, 26, 26, 0, 0, 7); ctx.fill();
  ctx.fillStyle = col;
  ctx.beginPath(); ctx.arc(cx, cy, 26, 0, 7); ctx.fill();
  ctx.fillStyle = "#faf4de";
  ctx.beginPath(); ctx.arc(cx, cy, 22.5, 0, 7); ctx.fill();
  ctx.font = "25px serif"; ctx.textAlign = "center"; ctx.textBaseline = "middle";
  ctx.fillText(EMOJI[p.rank - 1], cx, cy - 5);
  const name = ANIMALS[p.rank - 1].toUpperCase();
  ctx.font = "bold 7.5px Arial";
  const tw = ctx.measureText(name).width + 6;
  ctx.fillStyle = col;
  ctx.beginPath(); ctx.roundRect(cx - tw / 2, cy + 13, tw, 10.5, 3); ctx.fill();
  ctx.fillStyle = "#fff"; ctx.textBaseline = "middle";
  ctx.fillText(name, cx, cy + 18.5);
  ctx.textBaseline = "alphabetic";
}

function draw() {
  ctx.clearRect(0, 0, W, H);
  for (let sq = 0; sq < 63; sq++) drawCell(dispOf(sq), sq);
  const last = G?.history[G.history.length - 1];
  if (last) {
    for (const [sq, col] of [[last[0], "rgba(255,240,170,0.95)"], [last[1], "#ffc940"]]) {
      const d = dispOf(sq), x = (d % 7) * CELL, y = Math.floor(d / 7) * CELL;
      ctx.strokeStyle = col; ctx.lineWidth = 3.5; ctx.strokeRect(x + 2, y + 2, CELL - 4, CELL - 4);
    }
  }
  if (selected !== null && G?.status === 0) {
    const [cx, cy] = centerOf(selected);
    ctx.strokeStyle = "#ffd964"; ctx.lineWidth = 4;
    ctx.beginPath(); ctx.arc(cx, cy, 28, 0, 7); ctx.stroke();
  }
  const animatingSq = anim ? anim.dst : -1;
  for (let sq = 0; sq < 63; sq++) {
    const v = G.board[sq];
    if (!v || sq === animatingSq) continue;
    if (anim && sq === anim.src) continue;
    const [cx, cy] = centerOf(sq);
    drawPiece(cx, cy, v);
  }
  if (selected !== null && G?.status === 0) {
    for (const [s, d] of currentLegal) {
      if (s !== selected) continue;
      const [cx, cy] = centerOf(d);
      if (G.board[d]) {
        ctx.strokeStyle = "#e23b32"; ctx.lineWidth = 4;
        ctx.beginPath(); ctx.arc(cx, cy, 28, 0, 7); ctx.stroke();
      } else {
        ctx.fillStyle = "rgba(46,160,80,0.85)";
        ctx.beginPath(); ctx.arc(cx, cy, 8, 0, 7); ctx.fill();
        ctx.fillStyle = "rgba(255,255,255,0.85)";
        ctx.beginPath(); ctx.arc(cx, cy, 3.5, 0, 7); ctx.fill();
      }
    }
  }
  if (anim) {
    const t = Math.min(1, (performance.now() - anim.t0) / 330);
    const e = t * t * (3 - 2 * t);
    const [sx, sy] = centerOf(anim.src), [dx, dy] = centerOf(anim.dst);
    if (anim.captured && t < 0.7) {
      const [cx, cy] = centerOf(anim.dst);
      ctx.save(); ctx.globalAlpha = 1 - t / 0.7; drawPiece(cx, cy, anim.captured); ctx.restore();
    }
    drawPiece(sx + (dx - sx) * e, sy + (dy - sy) * e - Math.sin(Math.PI * t) * 10, anim.piece);
  }
  // turn frame
  ctx.strokeStyle = G && G.toPlay === 1 ? "#4a86d8" : "#d64541";
  ctx.lineWidth = 5; ctx.strokeRect(2, 2, W - 4, H - 4);
  if (G?.status !== 0 && G) {
    ctx.fillStyle = "rgba(8,20,14,0.55)"; ctx.fillRect(0, 0, W, H);
    ctx.fillStyle = "#122b1e"; ctx.fillRect(0, 252, W, 72);
    ctx.fillStyle = "#ffd964"; ctx.font = "bold 30px Georgia"; ctx.textAlign = "center";
    const msg = G.status === 2 ? "DRAW" : G.winner === 1 ? "RED WINS" : "BLUE WINS";
    ctx.fillText(msg, W / 2, 296);
    ctx.fillStyle = "#dcebdc"; ctx.font = "15px Arial";
    ctx.fillText(REASON_TEXT[REASONS[G.reason]] ?? "", W / 2, 318);
  }
}

function animateMove(src, dst, moverPiece, captured) {
  const capturedByte = captured ? G.history && (snapshots[snapshots.length - 1].board[dst]) : 0;
  const pieceByte = moverPiece.side === 0 ? moverPiece.rank : 8 + moverPiece.rank;
  const a = { src, dst, piece: pieceByte, captured: capturedByte, t0: performance.now() };
  anim = a;
  const step = () => {
    if (anim !== a) return; // superseded by a newer animation / undo
    draw();
    if (performance.now() - a.t0 < 330) requestAnimationFrame(step);
    else { anim = null; draw(); }
  };
  requestAnimationFrame(step);
}

/* ---------------- UI wiring ---------------- */
function show(id) {
  for (const s of ["loading", "menu", "howto", "game"]) $(s).classList.toggle("hidden", s !== id);
}
function updateStatus() {
  const dot = $("turn-dot"), txt = $("status-text");
  if (G.status !== 0) {
    dot.className = "dot";
    if (G.status === 2) txt.textContent = REASON_TEXT[REASONS[G.reason]];
    else {
      const winnerName = G.winner === 1 ? "Red" : "Blue";
      const who = settings.mode === "aivai" ? winnerName : (G.winner - 1 === HUMAN ? "You win" : "AI wins");
      txt.textContent = `${who}! (${REASON_TEXT[REASONS[G.reason]]})`;
    }
    const r = $("result");
    r.classList.remove("hidden");
    r.textContent = G.status === 2 ? "🤝 Drawn game" : G.winner === 1 ? "🔴 Red wins the jungle!" : "🔵 Blue wins the jungle!";
    return;
  }
  $("result").classList.add("hidden");
  dot.className = "dot " + (G.toPlay === 0 ? "red" : "blue");
  const sideName = G.toPlay === 0 ? "Red" : "Blue";
  txt.textContent = settings.mode === "aivai"
    ? `${sideName} to move${paused ? " (paused)" : ""}`
    : G.toPlay === HUMAN ? "Your turn — select an animal" : "AI is moving…";
  $("btn-undo").disabled = snapshots.length === 0;
}
function renderHistory() {
  const ol = $("history");
  ol.innerHTML = "";
  entries.forEach((e, i) => {
    const li = document.createElement("li");
    li.textContent = `${e.side === 0 ? "🔴" : "🔵"} ${e.text}`;
    if (e.captured) { const s = document.createElement("span"); s.className = "cap"; s.textContent = " — capture!"; li.appendChild(s); }
    if (i === entries.length - 1) li.className = "latest";
    ol.appendChild(li);
  });
  ol.scrollTop = ol.scrollHeight;
}

canvas.addEventListener("pointerdown", async (e) => {
  ensureAudio();
  if (!G || G.status !== 0 || settings.mode !== "hvai" || G.toPlay !== HUMAN) return;
  const rect = canvas.getBoundingClientRect();
  const x = (e.clientX - rect.left) / rect.width * W;
  const y = (e.clientY - rect.top) / rect.height * H;
  const disp = Math.floor(y / CELL) * 7 + Math.floor(x / CELL);
  if (disp < 0 || disp > 62) return;
  const sq = flipped ? 62 - disp : disp;
  const p = pieceAt(G.board[sq]);
  if (selected !== null && currentLegal.some(([s, d]) => s === selected && d === sq)) {
    const mv = [selected, sq];
    selected = null;
    await applyMove(mv);
    return;
  }
  if (p && p.side === HUMAN) { selected = sq; sounds.select(); }
  else selected = null;
  draw();
});

$("btn-play").onclick = () => { ensureAudio(); startGame(); };
$("btn-howto").onclick = () => show("howto");
$("btn-howto-back").onclick = () => show("menu");
$("btn-howto-play").onclick = () => { ensureAudio(); startGame(); };
$("btn-menu").onclick = () => { aiSeq++; clearTimeout(aiTimer); $("thinking").classList.remove("on"); show(G ? "menu" : "menu"); };
$("btn-new").onclick = () => { aiSeq++; clearTimeout(aiTimer); show("menu"); };
$("btn-restart").onclick = () => startGameKeepSettings();
$("btn-flip").onclick = () => { flipped = !flipped; draw(); };
$("btn-pause").onclick = () => {
  paused = !paused;
  $("btn-pause").textContent = paused ? "▶ Resume" : "⏸ Pause";
  if (paused) { clearTimeout(aiTimer); aiSeq++; }
  else maybeAI();
  updateStatus();
};
$("btn-undo").onclick = async () => {
  if (!snapshots.length) return;
  aiSeq++; clearTimeout(aiTimer);
  $("thinking").classList.remove("on");
  if (settings.mode === "aivai") {
    restoreSnapshot(snapshots.pop());
    paused = true; $("btn-pause").textContent = "▶ Resume";
  } else {
    let target = null;
    while (snapshots.length) {
      target = snapshots.pop();
      if (target.toPlay === HUMAN || snapshots.length === 0) break;
    }
    restoreSnapshot(target);
  }
  selected = null;
  await refreshLegal();
  draw(); renderHistory(); updateStatus();
  if (settings.mode === "hvai" && G.status === 0 && G.toPlay !== HUMAN) maybeAI();
};
function restoreSnapshot(s) {
  G = cloneState(s);
  entries.length = G.history.length;
}
async function startGameKeepSettings() {
  // Reuse current menu selections (they mirror the running game).
  await startGame();
}
$("btn-mute").onclick = () => {
  muted = !muted;
  $("btn-mute").textContent = muted ? "🔇 Muted" : "🔊 Sound on";
  $("btn-mute").setAttribute("aria-pressed", String(muted));
};
function downloadWasm() {
  const bytes = base64ToBytes(EM.componentBase64);
  const blob = new Blob([bytes], { type: "application/wasm" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = EM.componentFilename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 4000);
}
$("btn-download").onclick = downloadWasm;
$("btn-download-menu").onclick = downloadWasm;

/* ---------------- boot ---------------- */
function updateEngineBadge() {
  const el = $("engine-mode");
  if (el) el.textContent = engineMode === "worker" ? "Web Worker" : "main thread (fallback)";
}
async function boot() {
  const bar = $("load-bar"), text = $("load-text");
  const identity = EM.identity;
  $("identity-card").innerHTML =
    `<b>${identity.title}</b> v${identity.version} · Model: <b>${identity.model}</b> · Code agent: <b>${identity.codeAgent}</b><br>` +
    `Engine: <b>${identity.engineVersion}</b> · Runtime: <b>${identity.runtime}</b> · Engine thread: <b id="engine-mode">…</b><br>` +
    `Rules: <b>${identity.rulesId}</b> · <span class="sha">${identity.rulesDigest}</span><br>` +
    `Source: <a href="${identity.githubUrl}" target="_blank" rel="noopener">${identity.githubUrl}</a>`;
  $("wasm-name").textContent = EM.componentFilename;
  $("wasm-sha").textContent = EM.componentSha256;
  bar.style.width = "25%"; text.textContent = "Compiling the jungle engine…";
  try {
    await initWorker();
    engineMode = "worker";
  } catch {
    engineMode = "main-thread";
    await initLocalEngine();
  }
  window.__engineMode = engineMode;
  updateEngineBadge();
  bar.style.width = "70%"; text.textContent = "Waking the animals…";
  G = freshGame(0);
  await refreshLegal();
  setupCanvas();
  draw();
  bar.style.width = "100%"; text.textContent = "Ready!";
  await new Promise((r) => setTimeout(r, 250));
  show("menu");
}
boot();
