// Harness smoke: serve harness/, run an entrant-vs-fixture match headlessly,
// screenshot both panes.
import { chromium } from 'playwright';

// Assumes `vite serve harness --port 8903` is already running.
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1100, height: 1000 } });
const errors = [];
page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
page.on('console', (m) => { if (m.type() === 'error') errors.push('console: ' + m.text()); });
try {
  await page.goto('http://localhost:8903/', { timeout: 30000 });
  await page.waitForTimeout(2000);
  await page.click('#btn-start');
  await page.waitForFunction(
    () => document.querySelector('#status').textContent.startsWith('done'), null, { timeout: 240000 });
  console.log('status:', await page.locator('#status').textContent());
  console.log('moves:', await page.locator('#log li').count());
  await page.screenshot({ path: 'screenshots/harness-match.png' });
} finally {
  await browser.close();
}
console.log(errors.length ? `ERRORS:\n${errors.join('\n')}` : 'NO PAGE ERRORS');
if (errors.length) process.exitCode = 1;
