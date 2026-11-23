// Shared engine ABI client (inlined into both the page and the Worker).
// State encoding (little-endian):
// [0]=toPlay [1]=first [2..6]=quiet [6..10]=seed [10..14]=nodeBudget
// [14..18]=deadlineMs [18]=level(0 easy,1 medium,2 hard) [20..22]=historyLen
// [22..85]=board (0 empty, 1..8 red rank, 9..16 blue rank) [85..]=history pairs
function encodeState(st, opts = {}) {
  const hist = st.history;
  const buf = new Uint8Array(85 + hist.length * 2);
  const dv = new DataView(buf.buffer);
  buf[0] = st.toPlay; buf[1] = st.first;
  dv.setUint32(2, st.quiet, true);
  dv.setUint32(6, opts.seed ?? 1, true);
  dv.setUint32(10, opts.budget ?? 500000, true);
  dv.setUint32(14, opts.deadlineMs ?? 0, true);
  buf[18] = opts.level ?? 1;
  dv.setUint16(20, hist.length, true);
  buf.set(st.board, 22);
  hist.forEach(([s, d], i) => { buf[85 + i * 2] = s; buf[85 + i * 2 + 1] = d; });
  return buf;
}

function makeEngine(exports) {
  const mem = () => new Uint8Array(exports.memory.buffer);
  function write(bytes) {
    const ptr = exports.jungle_alloc(bytes.length);
    mem().set(bytes, ptr);
    return ptr;
  }
  function readPacked(packed) {
    const ptr = Number(packed >> 32n), len = Number(packed & 0xffffffffn);
    const out = mem().slice(ptr, ptr + len);
    exports.jungle_dealloc(ptr, len);
    return out;
  }
  return {
    // [[src,dst],...] sorted by (src,dst)
    legal(st) {
      const bytes = encodeState(st);
      const ptr = write(bytes);
      const out = readPacked(exports.jungle_legal(ptr, bytes.length));
      exports.jungle_dealloc(ptr, bytes.length);
      const moves = [];
      for (let i = 0; i + 1 < out.length; i += 2) moves.push([out[i], out[i + 1]]);
      return moves;
    },
    // {board,toPlay,quiet,status,winner,reason}
    apply(st, src, dst) {
      const bytes = encodeState(st);
      const ptr = write(bytes);
      const out = readPacked(exports.jungle_apply(ptr, bytes.length, src, dst));
      exports.jungle_dealloc(ptr, bytes.length);
      const dv = new DataView(out.buffer, out.byteOffset);
      return {
        board: out.slice(0, 63), toPlay: out[63], quiet: dv.getUint32(64, true),
        status: out[68], winner: out[69], reason: out[70],
      };
    },
    // index into the sorted legal list
    choose(st, opts) {
      const bytes = encodeState(st, opts);
      const ptr = write(bytes);
      const idx = exports.jungle_choose(ptr, bytes.length);
      exports.jungle_dealloc(ptr, bytes.length);
      return idx;
    },
  };
}
