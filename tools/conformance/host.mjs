// Browser conformance host: two transpiled entrants, one JS referee,
// display.present routed (synchronously) to the board being rendered.
import { Referee, legalMoves } from "./referee.mjs";

const logEl = document.getElementById("log");
const log = (m) => { logEl.textContent += m + "\n"; logEl.scrollTop = logEl.scrollHeight; };
let instanceCounter = 0;

async function freshEntrant(name) {
  const mod = await import(`./gen24/${name}/${name}.js?i=${++instanceCounter}`);
  return { name, game: mod.game, canvas: null, ctx: null };
}
function bindBoard(entrant, canvasId, captionId, caption) {
  entrant.canvas = document.getElementById(canvasId);
  entrant.ctx = entrant.canvas.getContext("2d");
  document.getElementById(captionId).textContent = caption;
}
async function render(entrant, snap, flipped, progress) {
  const prev = globalThis.__junglePresent;
  globalThis.__junglePresent = (w, h, rgba) => {
    const img = new ImageData(new Uint8ClampedArray(rgba), w, h);
    entrant.ctx.putImageData(img, 0, 0);
  };
  try { await entrant.game.render(snap, flipped, progress); }
  finally { globalThis.__junglePresent = prev; }
}

async function playMatch(redName, blueName) {
  for (const b of document.querySelectorAll("button")) b.disabled = true;
  try {
    log(`--- ${redName} (Red) vs ${blueName} (Blue), medium, seed 20261120, 20000 nodes ---`);
    const red = await freshEntrant(redName);
    const blue = await freshEntrant(blueName);
    bindBoard(red, "board-left", "cap-left", `${redName} — Red's board`);
    bindBoard(blue, "board-right", "cap-right", `${blueName} — Blue's board (flipped)`);
    await red.game.init({ seat: "red", difficulty: "medium", seed: 20261120 });
    await blue.game.init({ seat: "blue", difficulty: "medium", seed: 20261120 });
    log(`Red info: ${JSON.stringify(await red.game.info())}`);
    log(`Blue info: ${JSON.stringify(await blue.game.info())}`);
    const ref = new Referee("red");
    const drawBoth = async () => {
      const snap = ref.witSnapshot();
      await render(red, snap, false, 1000);
      await render(blue, snap, true, 1000);
    };
    await drawBoth();
    while (ref.status === "playing") {
      const legal = legalMoves(ref.board, ref.toPlay);
      const active = ref.toPlay === "red" ? red : blue;
      const idx = await active.game.chooseMove(ref.witSnapshot(), legal, 20000);
      if (!Number.isInteger(idx) || idx < 0 || idx >= legal.length) {
        log(`FORFEIT: ${active.name} returned invalid index ${idx}`);
        return;
      }
      ref.apply(legal[idx]);
      // animated revision: intermediate progress frames, then settled
      const snap = ref.witSnapshot();
      await render(red, snap, false, 400);
      await render(blue, snap, true, 400);
      await drawBoth();
      if (ref.rev % 20 === 0) log(`rev ${ref.rev}: ${ref.history.at(-1).src}→${ref.history.at(-1).dst}`);
      await new Promise((r) => setTimeout(r, 30));
    }
    await drawBoth();
    log(`RESULT: ${ref.status} / ${ref.reason} / winner=${ref.winner} after ${ref.rev} plies`);
  } catch (err) {
    log("ERROR: " + (err?.stack ?? err));
  } finally {
    for (const b of document.querySelectorAll("button")) b.disabled = false;
  }
}

document.getElementById("play-emerald-red").onclick = () => playMatch("emerald", "fixture");
document.getElementById("play-emerald-blue").onclick = () => playMatch("fixture", "emerald");
document.getElementById("play-mirror").onclick = () => playMatch("emerald", "emerald");
log("Ready. Run `node tools/conformance/run.mjs` first if gen24/ is missing.");
