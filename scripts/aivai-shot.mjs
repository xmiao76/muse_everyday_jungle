// AI-vs-AI full game in the standalone shell + result/how-to screenshots.
import { chromium } from 'playwright';

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 940 }, acceptDownloads: true });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
await page.goto(`file:///C:/GitHub/muse_everyday_jungle/release/index.html`);
await page.waitForSelector('#screen-menu.visible', { timeout: 20000 });
await page.click('#btn-how');
await page.waitForTimeout(600);
await page.screenshot({ path: 'screenshots/howto.png' });
await page.click('#modal-how [data-close]');
await page.selectOption('#opt-mode', 'aivai');
await page.selectOption('#opt-diff', 'easy');
await page.selectOption('#opt-first', 'red');
await page.click('#btn-start');
await page.waitForSelector('#screen-game.visible', { timeout: 5000 });
// Full game to terminal.
await page.waitForSelector('#modal-result:not(.hidden)', { timeout: 480000 });
await page.waitForTimeout(800);
console.log('result:', await page.locator('#res-title').textContent(), '-', await page.locator('#res-sub').textContent());
console.log('plies:', await page.locator('#mv-count').textContent());
await page.screenshot({ path: 'screenshots/aivai-result.png' });
await page.click('#btn-review');
await page.waitForTimeout(400);
await page.screenshot({ path: 'screenshots/aivai-final-board.png' });
console.log(errors.length ? `ERRORS:\n${errors.join('\n')}` : 'NO PAGE ERRORS');
await browser.close();
if (errors.length) process.exitCode = 1;
