// One-off live verification against the Cloudflare Pages preview deployment.
import { chromium } from 'playwright';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';

const BASE = process.env.LIVE_BASE || 'https://d93b1d45.muse-everyday-jungle.pages.dev';
const SHOT = process.env.LIVE_SHOT || '';
const ARENA_FILE = 'muse-spark-1-3-contributor-deepseek-harness-1.0.0.wasm';
const results = [];
const check = (name, cond, extra = '') => {
  results.push(`${cond ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`);
  if (!cond) process.exitCode = 1;
};

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 940 }, acceptDownloads: true });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });

await page.goto(BASE, { waitUntil: 'domcontentloaded', timeout: 60000 });
await page.waitForSelector('#screen-menu.visible', { timeout: 30000 });
check('live: menu ready (runtime startup)', true);
await page.waitForTimeout(1000);
await page.screenshot({ path: `screenshots/menu${SHOT}.png` });

// Asset loading + MIME types via direct requests in the same context.
const idxRes = await page.request.get(BASE + '/');
check('live: index.html 200', idxRes.status() === 200, `status ${idxRes.status()}`);
check('live: index.html content-type', (idxRes.headers()['content-type'] || '').includes('text/html'), idxRes.headers()['content-type']);
const wasmRes = await page.request.get(`${BASE}/${ARENA_FILE}`);
check('live: .wasm 200', wasmRes.status() === 200, `status ${wasmRes.status()}`);
const wasmCT = wasmRes.headers()['content-type'] || '';
check('live: .wasm MIME application/wasm', wasmCT.includes('application/wasm'), wasmCT);
const liveWasm = Buffer.from(await wasmRes.body());
const expected = readFileSync('release/' + ARENA_FILE);
check('live: served .wasm byte-identical to release', liveWasm.equals(expected), `${liveWasm.length} bytes`);

// Scripted game: human vs AI, verify AI replies.
await page.selectOption('#opt-mode', 'human');
await page.selectOption('#opt-diff', 'easy');
await page.selectOption('#opt-first', 'red');
await page.selectOption('#opt-side', 'red');
await page.click('#btn-start');
await page.waitForSelector('#screen-game.visible', { timeout: 10000 });
const clickSquare = async (sq) => {
  const box = await page.locator('#board').boundingBox();
  const c = sq % 7, r = Math.floor(sq / 7);
  await page.mouse.click(box.x + ((c * 64 + 32) / 448) * box.width, box.y + ((r * 64 + 32) / 576) * box.height);
};
await page.waitForTimeout(800);
await clickSquare(42);
await page.waitForTimeout(300);
await clickSquare(35);
await page.waitForFunction(() => document.querySelectorAll('#history li').length >= 1, null, { timeout: 10000 });
const t0 = Date.now();
await page.waitForFunction(() => document.querySelectorAll('#history li').length >= 2, null, { timeout: 20000 });
check('live: full move cycle (human + AI reply)', true, `${Date.now() - t0} ms AI`);
await page.screenshot({ path: `screenshots/game${SHOT}.png` });

// Download action produces the exact release bytes.
await page.click('#btn-menu');
await page.waitForSelector('#screen-menu.visible', { timeout: 5000 });
const [download] = await Promise.all([
  page.waitForEvent('download', { timeout: 15000 }),
  page.click('#btn-download'),
]);
const dlPath = await download.path();
const got = readFileSync(dlPath);
check('live: download filename', download.suggestedFilename() === ARENA_FILE, download.suggestedFilename());
check('live: download bytes identical', Buffer.from(got).equals(expected), `${got.length} bytes`);

console.log(results.join('\n'));
console.log(errors.length ? `ERRORS:\n${errors.join('\n')}` : 'NO PAGE ERRORS');
await browser.close();
if (errors.length) process.exitCode = 1;
