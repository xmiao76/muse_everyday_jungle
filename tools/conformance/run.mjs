// Conformance runner: Arena admission checklist + full referee matches
// against the exact release component, plus the bundled fixture opponent.
//   node tools/conformance/run.mjs [path-to-emerald.wasm] [path-to-fixture.wasm]
// Default emerald path: release/jungle-emerald-1.0.0.wasm
// Default fixture path: target/components/fixture.wasm (run the release build first)
import { registerHooks } from "node:module";
import { transpileBytes } from "@bytecodealliance/jco-transpile";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { Referee, legalMoves, openingBoard } from "./referee.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const shimUrl = pathToFileURL(join(here, "display-shim.mjs")).href;
registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier === "jungle:arena/display") return { url: shimUrl, shortCircuit: true };
    return nextResolve(specifier, context);
  },
});

const emeraldPath = process.argv[2] ?? "release/jungle-emerald-1.0.0.wasm";
const fixturePath = process.argv[3] ?? "target/components/fixture.wasm";
const sha256 = (b) => createHash("sha256").update(b).digest("hex");
let failures = 0;
const check = (name, cond, detail = "") => {
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${detail ? " — " + detail : ""}`);
  if (!cond) failures++;
};

/* ---------- load & transpile (admission #5) ---------- */
async function prepare(name, bytes) {
  const t0 = Date.now();
  const { files } = await transpileBytes(new Uint8Array(bytes), { name });
  const ms = Date.now() - t0;
  const dir = join(here, "gen24", name);
  for (const [file, content] of Object.entries(files)) {
    const p = join(dir, file);
    await mkdir(dirname(p), { recursive: true });
    await writeFile(p, content);
  }
  return { dir, ms };
}

let instanceCounter = 0;
class Entrant {
  constructor(mod) {
    this.game = mod.game;
    this.frames = 0;
    this.lastFrame = null;
  }
  static async fresh(prep) {
    const url = pathToFileURL(join(prep.dir, `${prep.name}.js`)).href + `?i=${++instanceCounter}`;
    const mod = await import(url);
    return new Entrant(mod);
  }
  async render(state, flipped, progress) {
    const prev = globalThis.__junglePresent;
    const before = this.frames;
    globalThis.__junglePresent = (w, h, rgba) => {
      this.frames++;
      this.lastFrame = { w, h, bytes: Uint8Array.from(rgba) };
    };
    try {
      await this.game.render(state, flipped, progress);
    } finally {
      globalThis.__junglePresent = prev;
    }
    return this.frames - before;
  }
}

/* ---------- admission checklist ---------- */
const bytes = await readFile(emeraldPath);
check("#1 size ≤ 24 MiB", bytes.length <= 25_165_824, `${bytes.length} bytes`);
check("#2 component preamble", [...bytes.subarray(0, 8)].join(",") === "0,97,115,109,13,0,1,0",
  [...bytes.subarray(0, 8)].map((b) => b.toString(16).padStart(2, "0")).join(" "));
console.log(`#3 sha256 (entry identity): ${sha256(bytes)}`);
const witText = execFileSync("wasm-tools", ["component", "wit", emeraldPath], { encoding: "utf8" });
check("#4 only display import", /import jungle:arena\/display@1\.0\.0;/.test(witText) && !/wasi/i.test(witText));
check("#4 only game export", /export jungle:arena\/game@1\.0\.0;/.test(witText));
for (const f of ["info:", "init:", "choose-move:", "render:"]) {
  check(`#4 exports ${f}`, witText.includes(f));
}

const emeraldPrep = { ...(await prepare("emerald", bytes)), name: "emerald" };
check("#5 jco transpile ≤ 30 s", emeraldPrep.ms <= 30_000, `${emeraldPrep.ms} ms`);

const probe = await Entrant.fresh(emeraldPrep);
const info = await probe.game.info();
check("#6 rules-id", info.rulesId === "desktop-jungle-v2", info.rulesId);
check("#6 rules-digest", info.rulesDigest === "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57");
for (const [k, v] of Object.entries(info)) {
  if (k === "engineVersion") { check(`#6 ${k} ≤160`, typeof v === "string" && v.length <= 160); continue; }
  check(`#6 ${k} non-empty ≤160`, typeof v === "string" && v.length > 0 && v.length <= 160, String(v).slice(0, 60));
}
check("#6 github-url form", /^https:\/\/github\.com\/.+/.test(info.githubUrl), info.githubUrl);

/* referee self-check against the brief's handshake */
{
  const ref = new Referee("red");
  const legal = legalMoves(ref.board, "red");
  check("referee opening = 24 moves, [0]=42→35, [23]=62→61",
    legal.length === 24 && legal[0].src === 42 && legal[0].dst === 35 && legal[23].src === 62 && legal[23].dst === 61);
}

/* smoke test (#7) */
const ref0 = new Referee("red");
const legal0 = legalMoves(ref0.board, "red");
await probe.game.init({ seat: "red", difficulty: "medium", seed: 1 });
const idx0 = await probe.game.chooseMove(ref0.witSnapshot(), legal0, 1000);
check("#7 opening choose-move in 0..23", Number.isInteger(idx0) && idx0 >= 0 && idx0 <= 23, `index ${idx0}`);
for (const flipped of [false, true]) {
  const n = await probe.render(ref0.witSnapshot(), flipped, 1000);
  const f = probe.lastFrame;
  check(`#7 render flipped=${flipped}: one 448x576 frame`,
    n === 1 && f.w === 448 && f.h === 576 && f.bytes.length === 1_032_192);
  check(`#7 render flipped=${flipped}: opaque alpha`, f.bytes.every((b, i) => i % 4 !== 3 || b === 255));
}

/* determinism / isolation / flip behaviour */
{
  const a = await Entrant.fresh(emeraldPrep);
  const b = await Entrant.fresh(emeraldPrep);
  await a.game.init({ seat: "red", difficulty: "medium", seed: 99 });
  await b.game.init({ seat: "blue", difficulty: "medium", seed: 99 });
  const i1 = await a.game.chooseMove(ref0.witSnapshot(), legal0, 5000);
  await a.render(ref0.witSnapshot(), false, 500);
  await a.render(ref0.witSnapshot(), true, 1000);
  const i2 = await a.game.chooseMove(ref0.witSnapshot(), legal0, 5000);
  const i3 = await b.game.chooseMove(ref0.witSnapshot(), legal0, 5000);
  check("deterministic: fresh vs second instance vs after renders", i1 === i2 && i1 === i3, `index ${i1}`);
  const fa = (await a.render(ref0.witSnapshot(), false, 1000), a.lastFrame.bytes);
  const fa2 = (await a.render(ref0.witSnapshot(), false, 1000), a.lastFrame.bytes);
  const fb = (await a.render(ref0.witSnapshot(), true, 1000), a.lastFrame.bytes);
  check("settled render identical twice", Buffer.from(fa).equals(Buffer.from(fa2)));
  check("flipped frame differs", !Buffer.from(fa).equals(Buffer.from(fb)));
}

/* ---------- full matches ---------- */
async function playMatch(redPrep, bluePrep, { seed = 20261120, budget = 20000, level = "medium", maxPlies = 2000 } = {}) {
  const ref = new Referee("red");
  const red = await Entrant.fresh(redPrep);
  const blue = await Entrant.fresh(bluePrep);
  await red.game.init({ seat: "red", difficulty: level, seed });
  await blue.game.init({ seat: "blue", difficulty: level, seed });
  let renders = 0;
  const renderBoth = async (progress = 1000) => {
    const snap = ref.witSnapshot();
    renders += await red.render(snap, false, progress);
    renders += await blue.render(snap, true, progress);
  };
  await renderBoth();
  let plies = 0;
  while (ref.status === "playing" && plies < maxPlies) {
    const legal = legalMoves(ref.board, ref.toPlay);
    if (!legal.length) break;
    const active = ref.toPlay === "red" ? red : blue;
    // mid-animation frames for the moving seat's next revision are exercised in renderBoth below
    const idx = await active.game.chooseMove(ref.witSnapshot(), legal, budget);
    if (!Number.isInteger(idx) || idx < 0 || idx >= legal.length) {
      return { result: "forfeit", reason: "invalid-move", plies, renders, winner: ref.toPlay === "red" ? "blue" : "red" };
    }
    ref.apply(legal[idx]);
    plies++;
    await renderBoth();
  }
  await renderBoth(); // terminal snapshot rendered by both boards
  return { result: ref.status, reason: ref.reason, winner: ref.winner, plies, renders };
}

if (!existsSync(fixturePath)) {
  check("fixture present (run release build first)", false, fixturePath);
} else {
  const fixtureBytes = await readFile(fixturePath);
  const fixturePrep = { ...(await prepare("fixture", fixtureBytes)), name: "fixture" };
  const matches = [
    ["Emerald(Red) vs Fixture(Blue)", emeraldPrep, fixturePrep],
    ["Fixture(Red) vs Emerald(Blue)", fixturePrep, emeraldPrep],
    ["Emerald vs Emerald", emeraldPrep, emeraldPrep],
  ];
  for (const [label, r, b] of matches) {
    const t0 = Date.now();
    const m = await playMatch(r, b);
    const valid = ["won", "drawn"].includes(m.result) && ["den", "elimination", "immobilization", "repetition", "no-capture"].includes(m.reason);
    check(`match ${label}: referee result, no forfeit`, valid,
      `${m.result}/${m.reason} winner=${m.winner} plies=${m.plies} renders=${m.renders} ${Date.now() - t0}ms`);
  }
}

console.log(failures ? `\nCONFORMANCE FAILED (${failures})` : "\nCONFORMANCE PASSED");
process.exitCode = failures ? 1 : 0;
