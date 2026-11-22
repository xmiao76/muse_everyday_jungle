// Engine worker: initializes the same Rust core (classic-Wasm build) and
// answers clock-bounded search requests. One request at a time; stale
// requests are dropped by id on the main thread.
import initWasm, { search_timed } from '../src/wasm/engine.js';

let ready = false;
let cancelled = false;

async function boot() {
  try {
    await initWasm();
    ready = true;
  } catch (e) {
    console.error('worker wasm init failed', e);
  }
  postMessage({ kind: 'ready', ok: ready });
}

const readyP = boot();

onmessage = async (ev: MessageEvent) => {
  const m = ev.data;
  if (!m) return;
  if (m.kind === 'cancel') { cancelled = true; return; }
  if (m.kind !== 'search') return;
  await readyP;
  if (!ready) {
    postMessage({ kind: 'done', id: m.id, result: null });
    return;
  }
  cancelled = false;
  let result = null;
  try {
    const raw = search_timed(
      JSON.stringify(m.board), m.toPlay,
      JSON.stringify(m.history), m.first,
      m.quiet, m.difficulty, m.seed, m.timeMs,
    );
    result = JSON.parse(raw);
  } catch (e) {
    console.error('worker search failed', e);
  }
  if (!cancelled || result) {
    // Always reply unless cancelled before completion; the main thread
    // ignores stale ids.
    postMessage({ kind: 'done', id: m.id, result });
  }
};
