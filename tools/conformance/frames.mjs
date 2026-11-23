// Capture Arena frames (opening both orientations, mid-game, terminal)
// from the exact release component to docs/screenshots as PNGs.
//   node tools/conformance/frames.mjs [path-to-emerald.wasm]
import { registerHooks } from "node:module";
import { transpileBytes } from "@bytecodealliance/jco-transpile";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { join, dirname } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { Referee, legalMoves } from "./referee.mjs";

const here = dirname(fileURLToPath(import.meta.url));
registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier === "jungle:arena/display") {
      return { url: pathToFileURL(join(here, "display-shim.mjs")).href, shortCircuit: true };
    }
    return nextResolve(specifier, context);
  },
});

function crc32(buf) {
  let table = crc32.table;
  if (!table) {
    table = crc32.table = Array.from({ length: 256 }, (_, n) => {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      return c >>> 0;
    });
  }
  let c = 0xffffffff;
  for (const b of buf) c = table[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function png(rgba, w, h) {
  const chunk = (type, data) => {
    const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 6; // 8-bit RGBA
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 6 })), chunk("IEND", Buffer.alloc(0)),
  ]);
}

const wasmPath = process.argv[2] ?? "release/jungle-emerald-1.0.0.wasm";
const bytes = new Uint8Array(await readFile(wasmPath));
const { files } = await transpileBytes(bytes, { name: "emerald" });
const dir = join(here, "gen24", "emerald");
for (const [file, content] of Object.entries(files)) {
  const p = join(dir, file);
  await mkdir(dirname(p), { recursive: true });
  await writeFile(p, content);
}
const mod = await import(pathToFileURL(join(dir, "emerald.js")).href + "?frames=1");
const game = mod.game;
await game.init({ seat: "red", difficulty: "medium", seed: 1 });

const outDir = join(here, "..", "..", "docs", "screenshots");
await mkdir(outDir, { recursive: true });
let frame = null;
globalThis.__junglePresent = (w, h, rgba) => { frame = { w, h, bytes: Uint8Array.from(rgba) }; };
const save = async (state, flipped, progress, name) => {
  await game.render(state, flipped, progress);
  await writeFile(join(outDir, name), png(frame.bytes, frame.w, frame.h));
  console.log("saved", name);
};

const ref = new Referee("red");
await save(ref.witSnapshot(), false, 1000, "arena-01-opening-unflipped.png");
await save(ref.witSnapshot(), true, 1000, "arena-02-opening-flipped.png");
// Play 24 plies at 20k nodes for a mid-game frame, then to a terminal frame.
for (let i = 0; i < 24 && ref.status === "playing"; i++) {
  const legal = legalMoves(ref.board, ref.toPlay);
  const idx = await game.chooseMove(ref.witSnapshot(), legal, 20000);
  ref.apply(legal[idx]);
}
await save(ref.witSnapshot(), false, 1000, "arena-03-midgame.png");
await save(ref.witSnapshot(), false, 500, "arena-04-mid-animation.png");
while (ref.status === "playing") {
  const legal = legalMoves(ref.board, ref.toPlay);
  const idx = await game.chooseMove(ref.witSnapshot(), legal, 20000);
  ref.apply(legal[idx]);
}
await save(ref.witSnapshot(), false, 1000, "arena-05-terminal.png");
console.log(`terminal: ${ref.status}/${ref.reason} winner=${ref.winner} plies=${ref.rev}`);
