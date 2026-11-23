// Emerald Jungle engine worker. Built from inlined source; the engine wasm
// bytes arrive in the init message (no fetch, works from file://).
/*__ENGINE_CLIENT__*/
let engine = null;
self.onmessage = async (e) => {
  const msg = e.data;
  try {
    if (msg.type === "init") {
      const { instance } = await WebAssembly.instantiate(msg.buffer, {
        env: { now_ms: () => performance.now() },
      });
      engine = makeEngine(instance.exports);
      self.postMessage({ type: "ready" });
      return;
    }
    if (!engine) throw new Error("engine not initialised");
    const st = { board: msg.board, toPlay: msg.toPlay, first: msg.first, quiet: msg.quiet, history: msg.history };
    if (msg.type === "legal") self.postMessage({ type: "result", id: msg.id, ok: true, value: engine.legal(st) });
    else if (msg.type === "apply") {
      const r = engine.apply(st, msg.src, msg.dst);
      self.postMessage({ type: "result", id: msg.id, ok: true, value: { ...r, board: Array.from(r.board) } });
    } else if (msg.type === "choose") {
      const idx = engine.choose(st, { seed: msg.seed, budget: msg.budget, deadlineMs: msg.deadlineMs, level: msg.level });
      self.postMessage({ type: "result", id: msg.id, ok: true, value: idx });
    }
  } catch (err) {
    self.postMessage({ type: "result", id: msg?.id, ok: false, error: String(err) });
  }
};
