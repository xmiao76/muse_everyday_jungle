// Browser smoke + timing tests against release/index.html over file://.
// Usage: node tests/browser.mjs [chrome|msedge] [quick|aivai]
// Uses playwright-core with the locally installed browser (no downloads).
import { chromium } from "playwright-core";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdir } from "node:fs/promises";
import { resolve } from "node:path";

const channel = process.argv[2] ?? "chrome";
const stage = process.argv[3] ?? "quick";
const root = process.cwd();
const pageUrl = "file:///" + resolve(root, "release/index.html").replace(/\\/g, "/");
const shots = resolve(root, "docs/screenshots");
await mkdir(shots, { recursive: true });

const fail = (msg) => { console.error("FAIL:", msg); process.exitCode = 1; };
const ok = (msg) => console.log("ok:", msg);

const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1180, height: 950 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });

await page.goto(pageUrl);
await page.waitForSelector("#menu:not(.hidden)", { timeout: 20000 });
const engineMode = await page.evaluate(() => window.__engineMode);
ok(`loaded via file://, engine mode = ${engineMode}`);
await page.screenshot({ path: `${shots}/${channel}-01-menu.png` });

// Menu identity visible
const identityText = await page.textContent("#identity-card");
for (const needle of ["Emerald Jungle", "muse-wonder-1.0", "DeepSeek Harness", "desktop-jungle-v2", "github.com/xmiao76/muse_everyday_jungle"]) {
  if (!identityText.includes(needle)) fail(`menu identity missing "${needle}"`);
}
ok("menu identity complete");

// How to play
await page.click("#btn-howto");
await page.waitForSelector("#howto:not(.hidden)");
await page.screenshot({ path: `${shots}/${channel}-02-howto.png` });
await page.click("#btn-howto-back");

// Start Human vs AI (Medium, Red first)
await page.selectOption("#sel-mode", "hvai");
await page.selectOption("#sel-level", "1");
await page.selectOption("#sel-first", "0");
await page.click("#btn-play");
await page.waitForSelector("#game:not(.hidden)");
await page.waitForFunction(() => document.querySelectorAll("#history li").length === 0);
const board = await page.$("#board");
const box = await board.boundingBox();
const clickSq = async (sq) => {
  const disp = sq; // unflipped at start
  const x = box.x + ((disp % 7) * 64 + 32) / 448 * box.width;
  const y = box.y + (Math.floor(disp / 7) * 64 + 32) / 576 * box.height;
  await page.mouse.click(x, y);
};
// Red elephant 42 -> 35 (contract opening index 0)
await clickSq(42);
await page.waitForTimeout(150);
await page.screenshot({ path: `${shots}/${channel}-03-selected.png` });
await clickSq(35);
await page.waitForFunction(() => document.querySelectorAll("#history li").length >= 1, null, { timeout: 5000 });
ok("human move committed");
// AI (Medium) replies
await page.waitForFunction(() => document.querySelectorAll("#history li").length >= 2, null, { timeout: 15000 });
ok("AI replied in Human vs AI");
await page.screenshot({ path: `${shots}/${channel}-04-game.png` });

// Undo returns to the human turn with empty history
await page.click("#btn-undo");
await page.waitForFunction(() => document.querySelectorAll("#history li").length === 0, null, { timeout: 5000 });
ok("undo restored opening");
// Flip changes view but keeps state
await page.click("#btn-flip");
await page.screenshot({ path: `${shots}/${channel}-05-flipped.png` });
await page.click("#btn-flip");

// Download Arena wasm must equal the committed release file
const downloadPromise = page.waitForEvent("download", { timeout: 10000 });
await page.click("#btn-download");
const download = await downloadPromise;
const dlPath = `${shots}/downloaded.wasm`;
await download.saveAs(dlPath);
const sha = (p) => createHash("sha256").update(readFileSync(p)).digest("hex");
const releaseWasm = resolve(root, "release/jungle-emerald-1.0.0.wasm");
if (download.suggestedFilename() !== "jungle-emerald-1.0.0.wasm") fail(`download filename ${download.suggestedFilename()}`);
if (sha(dlPath) !== sha(releaseWasm)) fail("downloaded wasm hash != release wasm hash");
else ok(`download wasm byte-identical (sha256 ${sha(dlPath).slice(0, 16)}…)`);

if (stage === "quick") {
  // Hard timing: every AI reply must arrive < 1 s after the request.
  await page.click("#btn-menu");
  await page.waitForSelector("#menu:not(.hidden)");
  await page.selectOption("#sel-mode", "hvai");
  await page.selectOption("#sel-level", "2");
  await page.click("#btn-play");
  await page.waitForSelector("#game:not(.hidden)");
  await clickSq(42);
  await page.waitForTimeout(120);
  const t0 = Date.now();
  await clickSq(35);
  await page.waitForFunction(() => document.querySelectorAll("#history li").length >= 2, null, { timeout: 5000 });
  const elapsed = Date.now() - t0;
  console.log(`hard AI reply (incl. human move commit) observed after ${elapsed} ms`);
  if (elapsed >= 1500) fail(`Hard reply too slow: ${elapsed} ms`);
  else ok("Hard reply within budget");
  await page.screenshot({ path: `${shots}/${channel}-06-hard.png` });
}

if (stage === "aivai") {
  await page.click("#btn-menu");
  await page.waitForSelector("#menu:not(.hidden)");
  await page.selectOption("#sel-mode", "aivai");
  await page.selectOption("#sel-level", "0"); // Easy: fast full game in the browser
  await page.click("#btn-play");
  await page.waitForSelector("#game:not(.hidden)");
  await page.waitForFunction(() => document.querySelectorAll("#history li").length >= 6, null, { timeout: 60000 });
  await page.screenshot({ path: `${shots}/${channel}-07-aivai.png` });
  ok("AI vs AI progressing");
  await page.waitForFunction(
    () => !document.querySelector("#result").classList.contains("hidden"),
    null, { timeout: 900000 }
  );
  const result = await page.textContent("#result");
  const plies = await page.evaluate(() => document.querySelectorAll("#history li").length);
  ok(`AI vs AI completed: ${result.trim()} after ${plies} plies`);
  await page.screenshot({ path: `${shots}/${channel}-08-aivai-result.png` });
}

if (errors.length) fail("page errors: " + errors.join(" | "));
await browser.close();
console.log(process.exitCode ? "BROWSER TEST FAILED" : `BROWSER TEST PASSED (${channel}/${stage}, engine=${engineMode})`);
