// Browser conformance host check: plays one full match in Chrome through
// tools/conformance/host.html (serve tools/conformance over HTTP first).
import { chromium } from "playwright-core";

const url = process.argv[2] ?? "http://127.0.0.1:8123/host.html";
const browser = await chromium.launch({ channel: "chrome", headless: true });
const page = await browser.newPage({ viewport: { width: 900, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(url);
await page.click("#play-emerald-red");
await page.waitForFunction(
  () => document.querySelector("#log").textContent.includes("RESULT:"),
  null, { timeout: 240000 }
);
const log = await page.textContent("#log");
const lastLine = log.trim().split("\n").at(-1);
console.log(lastLine);
await page.screenshot({ path: "docs/screenshots/host-match.png" });
if (errors.length) { console.error("page errors:", errors.join(" | ")); process.exitCode = 1; }
if (!/RESULT: (won|drawn) \/ (den|elimination|immobilization|repetition|no-capture)/.test(lastLine)) {
  console.error("host match did not end in a referee result");
  process.exitCode = 1;
}
await browser.close();
console.log(process.exitCode ? "HOST CHECK FAILED" : "HOST CHECK PASSED");
