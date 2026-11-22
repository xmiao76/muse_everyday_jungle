// Engine gateway: loads the classic-Wasm build (same Rust core as the Arena
// entrant) and runs searches either in a Web Worker or on the main thread.
// Time control lives here (wall clock); the component stays node-budgeted.
import initWasm, {
  Engine as WasmEngine,
  search_timed,
  render_frame_js,
} from './wasm/engine.js';
import EngineWorker from '../worker/engine-worker.ts?worker&inline';

export interface Snapshot {
  rev: number;
  board: (number | null)[];
  first_side: 'red' | 'blue';
  to_play: 'red' | 'blue';
  history: [number, number][];
  no_capture_plies: number;
  status: 'playing' | 'won' | 'drawn' | 'forfeited';
  winner: 'red' | 'blue' | null;
  reason: string;
}

export interface SearchResult {
  src: number; dst: number; score: number;
  depth: number; nodes: number; elapsedMs: number;
  single?: boolean; proven?: boolean;
}

interface Pending {
  resolve: (r: SearchResult) => void;
  snapshot: Snapshot;
  difficulty: 'easy' | 'medium' | 'hard';
  seed: number;
  timeMs: number;
}

let wasmReady = false;
let wasmLoadError: unknown = null;

export async function loadWasm(onStep?: (msg: string) => void): Promise<boolean> {
  if (wasmReady) return true;
  try {
    onStep?.('Loading engine…');
    await initWasm();
    wasmReady = true;
    return true;
  } catch (e) {
    wasmLoadError = e;
    console.error('wasm init failed', e);
    return false;
  }
}

export function wasmError(): unknown { return wasmLoadError; }

export function createEngine(first: 'red' | 'blue'): WasmEngine {
  return new WasmEngine(first);
}

export function parseSnapshot(json: string): Snapshot {
  return JSON.parse(json) as Snapshot;
}

export function legalFrom(engine: WasmEngine): [number, number][] {
  return JSON.parse(engine.legal()) as [number, number][];
}

export function renderFrame(snap: Snapshot, flipped: boolean, progress: number): Uint8ClampedArray {
  const bytes: Uint8Array = render_frame_js(
    JSON.stringify(snap.board.map((c) => c)),
    snap.to_play,
    JSON.stringify(snap.history),
    snap.status,
    snap.winner ?? '',
    snap.reason,
    flipped,
    progress,
  );
  return new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, bytes.length);
}

// ---- AI search driver (worker-first, main-thread fallback) ----

export type EngineMode = 'worker' | 'main';

export class SearchDriver {
  private worker: Worker | null = null;
  private workerReady = false;
  private failed = false;
  private reqId = 0;
  private pending = new Map<number, Pending>();
  readonly mode: EngineMode;

  constructor(forceMain = false) {
    this.mode = 'main';
    if (!forceMain) {
      try {
        const w: Worker = new EngineWorker();
        this.worker = w;
        w.onmessage = (ev: MessageEvent) => {
          const m = ev.data;
          if (m?.kind === 'ready') { this.workerReady = true; return; }
          if (m?.kind === 'done') {
            const p = this.pending.get(m.id);
            if (p) { this.pending.delete(m.id); p.resolve(m.result); }
          }
        };
        w.onerror = () => { this.failed = true; this.drain(); };
        // mode flips to worker once ready (checked in search()).
      } catch {
        this.worker = null;
      }
    }
  }

  private drain() {
    // Worker died mid-thought: finish pending requests on the main thread.
    for (const [id, p] of this.pending) {
      if (id !== this.reqId) continue;
      try {
        const r = this.mainSearch(p.snapshot, p.difficulty, p.seed, p.timeMs);
        p.resolve(r);
      } catch (e) {
        console.error('fallback search failed', e);
      }
    }
    this.pending.clear();
  }

  /** Cancel all in-flight requests (their results become stale). */
  cancelAll() {
    this.reqId++;
    // Ask the worker to drop what it can between depths; it also tags replies.
    try { this.worker?.postMessage({ kind: 'cancel' }); } catch { /* ignore */ }
    this.pending.clear();
  }

  workerActive(): boolean {
    return !!this.worker && !this.failed && this.workerReady;
  }

  async search(
    snapshot: Snapshot,
    difficulty: 'easy' | 'medium' | 'hard',
    seed: number,
    timeMs: number,
  ): Promise<SearchResult> {
    const id = ++this.reqId;
    if (this.worker && !this.failed) {
      // Wait briefly for worker readiness; fall back if it never comes.
      const t0 = performance.now();
      while (!this.workerReady && performance.now() - t0 < 1500) {
        await new Promise((r) => setTimeout(r, 25));
        if (this.failed) break;
      }
      if (this.workerReady && !this.failed) {
        return new Promise<SearchResult>((resolve, reject) => {
          this.pending.set(id, {
            resolve: (r) => {
              if (!r) {
                try {
                  resolve(this.mainSearch(snapshot, difficulty, seed, timeMs));
                } catch (e) { reject(e); }
              } else resolve(r);
            },
            snapshot, difficulty, seed, timeMs,
          });
          this.worker!.postMessage({
            kind: 'search', id,
            board: snapshot.board, toPlay: snapshot.to_play,
            history: snapshot.history, first: snapshot.first_side,
            quiet: snapshot.no_capture_plies,
            difficulty, seed, timeMs,
          });
        });
      }
    }
    // Main-thread fallback: yield once so the UI paints, then block ≤ timeMs.
    await new Promise((r) => setTimeout(r, 0));
    if (id !== this.reqId) throw new Error('stale');
    const raw = search_timed(
      JSON.stringify(snapshot.board), snapshot.to_play,
      JSON.stringify(snapshot.history), snapshot.first_side,
      snapshot.no_capture_plies, difficulty, seed, timeMs,
    );
    return JSON.parse(raw) as SearchResult;
  }

  private mainSearch(snapshot: Snapshot, difficulty: string, seed: number, timeMs: number): SearchResult {
    const raw = search_timed(
      JSON.stringify(snapshot.board), snapshot.to_play,
      JSON.stringify(snapshot.history), snapshot.first_side,
      snapshot.no_capture_plies, difficulty, seed, timeMs,
    );
    return JSON.parse(raw) as SearchResult;
  }

  terminate() {
    try { this.worker?.terminate(); } catch { /* ignore */ }
    this.worker = null;
    this.pending.clear();
  }
}
