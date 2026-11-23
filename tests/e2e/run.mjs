// Browser E2E against the committed single-file release (file://, no server).
// Uses playwright-core with system Chrome/Edge (no browser download).
import { chromium } from 'playwright-core';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { arenaFilename, gameTitle } from '../../scripts/identity.mjs';

const ARENA_FILE = arenaFilename();
const GAME_TITLE = gameTitle();

const CANDIDATES = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
];
const exe = process.env.BROWSER_EXE || CANDIDATES.find((p) => existsSync(p));
if (!exe) { console.error('No Chrome/Edge found for E2E'); process.exit(2); }
const browserName = exe.includes('Chrome') ? 'Chrome' : 'Edge';
mkdirSync('docs/evidence', { recursive: true });
mkdirSync('build', { recursive: true });

const url = pathToFileURL(join(process.cwd(), 'release/index.html')).href;
const browser = await chromium.launch({ executablePath: exe, headless: true });
const page = await browser.newPage({ viewport: { width: 1220, height: 900 }, acceptDownloads: true });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });

console.log(`browser: ${browserName} (${exe})`);
await page.goto(url);
await page.screenshot({ path: 'docs/evidence/00-loading.png', fullPage: true }).catch(() => {});
await page.waitForSelector('#menu.active', { timeout: 20000 });
await page.waitForFunction(() => window.__MUSE_JUNGLE__ && window.__MUSE_JUNGLE__.state.engineMode);
const mode1 = await page.evaluate(() => window.__MUSE_JUNGLE__.state.engineMode);
console.log(`engine mode: ${mode1}`);
const pageTitle = await page.title();
if (pageTitle !== GAME_TITLE) throw new Error(`page title "${pageTitle}" != composed title "${GAME_TITLE}"`);
console.log('composed game title OK:', pageTitle);
const menuText = await page.evaluate(() => document.getElementById('metaBlock').textContent + '|' + document.querySelector('footer').textContent);
if (!menuText.includes('official')) throw new Error('model platform (official) not shown in menu/footer');
console.log('model platform shown in menu/footer OK');
await page.screenshot({ path: 'docs/evidence/01-menu.png', fullPage: true });

// How to play
await page.click('#howBtn');
await page.waitForSelector('#howto.active');
await page.screenshot({ path: 'docs/evidence/02-how-to-play.png', fullPage: true });
await page.click('#howBackBtn');
await page.waitForSelector('#menu.active');

// Human vs AI (Hard, human first): scripted elephant move 42->35, AI replies.
await page.click('#playBtn');
await page.waitForSelector('#game.active');
await page.waitForFunction(() => window.__MUSE_JUNGLE__.state.history.length === 0);
await page.screenshot({ path: 'docs/evidence/03-game-opening.png', fullPage: true });
const t0 = Date.now();
await page.evaluate(() => window.__MUSE_JUNGLE__.humanMove(42, 35));
const roundMs = Date.now() - t0;
let st = await page.evaluate(() => window.__MUSE_JUNGLE__.state);
console.log('after human+AI round:', st.history, 'status', st.status, 'lastAiMs', st.lastAiMs, 'roundMs', roundMs);
if (st.positionsTracked !== st.history.length + 1) throw new Error(`repetition tracking broken: ${st.positionsTracked} positions for ${st.history.length} plies`);
if (st.status === 'playing' && st.history.length < 2) throw new Error('AI did not reply');
if (st.lastAiMs >= 1000) throw new Error(`Hard AI exceeded 1s: ${st.lastAiMs} ms`);
await page.screenshot({ path: 'docs/evidence/04-game-after-move.png', fullPage: true });

// Flip
await page.click('#flipBtn');
st = await page.evaluate(() => window.__MUSE_JUNGLE__.state);
if (!st.flipped) throw new Error('flip failed');
await page.screenshot({ path: 'docs/evidence/05-game-flipped.png', fullPage: true });
await page.click('#flipBtn');

// Undo restores opening
await page.evaluate(() => window.__MUSE_JUNGLE__.undo());
st = await page.evaluate(() => window.__MUSE_JUNGLE__.state);
console.log('after undo:', st.history, st.toPlay);
if (st.history.length !== 0) throw new Error('undo did not restore opening');
if (st.positionsTracked !== 1) throw new Error('undo did not truncate seen positions');

// Download Arena wasm: must be byte-identical to committed release file
const [download] = await Promise.all([
  page.waitForEvent('download', { timeout: 10000 }),
  page.click('#downloadBtn2'),
]);
const dlPath = join(process.cwd(), 'build/downloaded.wasm');
await download.saveAs(dlPath);
const dlHash = createHash('sha256').update(readFileSync(dlPath)).digest('hex');
const relHash = createHash('sha256').update(readFileSync(`release/${ARENA_FILE}`)).digest('hex');
console.log(`downloaded sha256=${dlHash}\nrelease    sha256=${relHash}`);
if (dlHash !== relHash) throw new Error('downloaded wasm differs from release file');
if (download.suggestedFilename() !== ARENA_FILE) throw new Error('bad download filename: ' + download.suggestedFilename());

// AI vs AI full game (Medium) to a terminal result
await page.evaluate(() => {
  window.__MUSE_JUNGLE__.setOptions({ mode: 'ai', difficulty: 'medium', firstMover: 'human' });
  return window.__MUSE_JUNGLE__.startGame();
});
await page.waitForSelector('#game.active');
console.log('AI-vs-AI started, waiting for terminal…');
await page.waitForFunction(() => window.__MUSE_JUNGLE__.state.status !== 'playing', null, { timeout: 300000 });
st = await page.evaluate(() => window.__MUSE_JUNGLE__.state);
console.log('AI-vs-AI result:', st.status, st.winner, st.reason, 'plies', st.history.length);
if (!['won', 'drawn'].includes(st.status)) throw new Error('AI-vs-AI did not terminate properly');
await page.screenshot({ path: 'docs/evidence/06-ai-vs-ai-result.png', fullPage: true });

if (errors.length) { console.error('page errors:', errors); throw new Error('page errors present'); }
await browser.close();
console.log(`E2E PASS in ${browserName}; engineMode=${mode1}; hard lastAiMs recorded above; screenshots in docs/evidence/`);
