/* Engine worker. Build tokens are replaced by scripts/build-release.mjs. */
/*__ENGINE_GLUE__*/
const ENGINE_WASM_B64 = "__ENGINE_WASM_B64__";
function b64ToBytes(b64) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}
let ready = false;
async function initEngine() {
  await wasm_bindgen(b64ToBytes(ENGINE_WASM_B64));
  ready = true;
}
const initPromise = initEngine();
self.onmessage = async (ev) => {
  const msg = ev.data;
  const t0 = Date.now();
  try {
    await initPromise;
    let result;
    if (msg.type === 'init') result = JSON.parse(wasm_bindgen.engine_info());
    else if (msg.type === 'legal') result = wasm_bindgen.legal_moves_str(msg.board, msg.side);
    else if (msg.type === 'apply') result = JSON.parse(wasm_bindgen.apply_move_str(msg.board, msg.side, msg.src, msg.dst, msg.quiet, msg.seen || ''));
    else if (msg.type === 'choose') result = wasm_bindgen.choose_move_str(msg.board, msg.side, msg.budget, msg.level, msg.seed >>> 0, msg.quiet, msg.seen || '');
    else if (msg.type === 'opening') result = wasm_bindgen.opening_board_str();
    else throw new Error('unknown message ' + msg.type);
    self.postMessage({ id: msg.id, ok: true, result, elapsed: Date.now() - t0, engineMode: 'worker' });
  } catch (err) {
    self.postMessage({ id: msg.id, ok: false, error: String(err && err.message || err), elapsed: Date.now() - t0, engineMode: 'worker' });
  }
};
