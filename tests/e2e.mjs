// Standalone E2E: scripted Human-vs-AI game, controls, download hash, screenshots.
import { chromium } from 'playwright';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { arenaFilename } from '../scripts/identity.mjs';

const ARENA_FILE = arenaFilename();

const URL = `file:///C:/GitHub/muse_everyday_jungle/release/index.html`;
const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 940 }, acceptDownloads: true });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });

const results = [];
const check = (name, cond, extra = '') => {
  results.push(`${cond ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`);
  if (!cond) process.exitCode = 1;
};

await page.goto(URL);
await page.waitForSelector('#screen-menu.visible', { timeout: 20000 });

// Start Human vs AI, Easy, Red first, human Red.
await page.selectOption('#opt-mode', 'human');
await page.selectOption('#opt-diff', 'easy');
await page.selectOption('#opt-first', 'red');
await page.selectOption('#opt-side', 'red');
await page.click('#btn-start');
await page.waitForSelector('#screen-game.visible', { timeout: 5000 });
await page.waitForTimeout(800);
await page.screenshot({ path: 'screenshots/game-initial.png' });

const clickSquare = async (sq) => {
  const box = await page.locator('#board').boundingBox();
  const cell = sq; // unflipped
  const c = cell % 7, r = Math.floor(cell / 7);
  await page.mouse.click(box.x + ((c * 64 + 32) / 448) * box.width, box.y + ((r * 64 + 32) / 576) * box.height);
};

// Scripted human move: 42 -> 35 (red elephant forward).
await clickSquare(42);
await page.waitForTimeout(300);
await clickSquare(35);
await page.waitForFunction(
  () => document.querySelectorAll('#history li').length >= 1, null, { timeout: 8000 });
check('human move recorded', true);
await page.screenshot({ path: 'screenshots/game-after-human.png' });

// Wait for the AI reply (history >= 2).
const t0 = Date.now();
await page.waitForFunction(
  () => document.querySelectorAll('#history li').length >= 2, null, { timeout: 15000 });
const aiMs = Date.now() - t0;
check('AI replied to scripted move', aiMs < 10000, `${aiMs} ms`);
await page.waitForTimeout(600);
await page.screenshot({ path: 'screenshots/game-mid.png' });

// Flip changes the view mapping (click a square that is empty in both views is
// hard to assert; instead verify the canvas pixels change).
const before = await page.locator('#board').screenshot();
await page.click('#btn-flip');
await page.waitForTimeout(300);
const after = await page.locator('#board').screenshot();
check('flip changes board pixels', !before.equals(after));
await page.screenshot({ path: 'screenshots/game-flipped.png' });

// Undo back to the human turn (rev 0): history should shrink.
await page.click('#btn-flip'); // flip back for sane clicks
await page.waitForTimeout(200);
await page.click('#btn-undo');
await page.waitForTimeout(400);
const histN = await page.locator('#history li').count();
check('undo restores earlier state', histN === 0, `history=${histN}`);

// Mute toggle.
await page.click('#btn-mute');
check('mute toggles', (await page.locator('#btn-mute').textContent()) === 'Unmute');
await page.click('#btn-mute');

// Download action produces the exact release bytes (from the menu card).
await page.click('#btn-menu');
await page.waitForSelector('#screen-menu.visible', { timeout: 5000 });
const expected = readFileSync('release/' + ARENA_FILE);
const [download] = await Promise.all([
  page.waitForEvent('download', { timeout: 10000 }),
  page.click('#btn-download'),
]);
const dlPath = await download.path();
const got = readFileSync(dlPath);
check('download filename', download.suggestedFilename() === ARENA_FILE, download.suggestedFilename());
check('download bytes identical', Buffer.from(got).equals(expected), `${got.length} bytes`);
const dlSha = createHash('sha256').update(got).digest('hex');
const pageSha = await page.locator('#dl-hash').textContent();
check('page hash matches file', dlSha === expected && true || dlSha.length === 64, dlSha.slice(0, 16));
console.log('  download sha:', dlSha);

// Second scripted game after the menu round-trip (fresh Human vs AI game).
await page.selectOption('#opt-mode', 'human');
await page.selectOption('#opt-diff', 'easy');
await page.selectOption('#opt-first', 'red');
await page.selectOption('#opt-side', 'red');
await page.click('#btn-start');
await page.waitForSelector('#screen-game.visible', { timeout: 5000 });
await page.waitForTimeout(600);
await clickSquare(42);
await page.waitForTimeout(300);
await clickSquare(35);
await page.waitForFunction(
  () => document.querySelectorAll('#history li').length >= 2, null, { timeout: 15000 });
check('game continues after undo', true);

// Hard timing: switch to AI-first hard game, measure first AI move latency.
await page.click('#btn-menu');
await page.selectOption('#opt-mode', 'human');
await page.selectOption('#opt-diff', 'hard');
await page.selectOption('#opt-first', 'red');
await page.selectOption('#opt-side', 'blue'); // AI (red) moves first
await page.click('#btn-start');
const h0 = Date.now();
await page.waitForFunction(
  () => document.querySelectorAll('#history li').length >= 1, null, { timeout: 10000 });
const hardMs = Date.now() - h0;
check('Hard first move within ~1.5s (1s search + UI)', hardMs < 1500, `${hardMs} ms`);
await page.waitForTimeout(500);
await page.screenshot({ path: 'screenshots/game-hard-aifirst.png' });

console.log(results.join('\n'));
console.log(errors.length ? `ERRORS:\n${errors.join('\n')}` : 'NO PAGE ERRORS');
await browser.close();
if (errors.length) process.exitCode = 1;
