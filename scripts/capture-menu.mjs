// Capture the main menu (identity card) as release evidence.
import { chromium } from 'playwright';

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 940 } });
const page = await ctx.newPage();
page.on('pageerror', (e) => { console.error('pageerror:', e.message); process.exitCode = 1; });
await page.goto(`file:///C:/GitHub/muse_everyday_jungle/release/index.html`);
await page.waitForSelector('#screen-menu.visible', { timeout: 30000 });
await page.waitForTimeout(800);
await page.screenshot({ path: 'screenshots/menu.png' });
console.log('menu title:', await page.locator('#meta-list').textContent());
await browser.close();
