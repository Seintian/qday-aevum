import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";

const BASE_URL = process.env.DEMO_BASE_URL || "http://127.0.0.1:18088";
const OUT_DIR = path.resolve("public/shots");
fs.mkdirSync(OUT_DIR, { recursive: true });

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({
  viewport: { width: 1920, height: 1080 },
  deviceScaleFactor: 2,
});
const page = await context.newPage();

await page.goto(BASE_URL, { waitUntil: "networkidle" });
// Allow live RPC block badge & hardware telemetry fetches to settle
await page.waitForTimeout(1200);

// 1. Spoofed address-poisoning lookalike blocked
await page.click("#btn-cop-poison-demo");
await page.click("#btn-cop-verify");
await page.waitForFunction(() =>
  document.querySelector("#cop-result")?.textContent?.includes("poisoning_suspected")
);
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(OUT_DIR, "01-cop-poison.png") });

// 2. Valid contact exact match (constant-time commitment)
await page.click("#btn-cop-valid-demo");
await page.click("#btn-cop-verify");
await page.waitForFunction(() =>
  document.querySelector("#cop-result")?.textContent?.includes("exact_match")
);
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(OUT_DIR, "02-cop-valid.png") });

// 3. On-chain tUSD8 Approve calldata preparation
await page.click("#btn-tx-approve");
await page.waitForFunction(() =>
  document.querySelector("#tx-result")?.textContent?.includes("0x095ea7b3")
);
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(OUT_DIR, "03-escrow-prepare.png") });

// 4. Deterministic cliff + linear vesting payroll simulator
await page.click('button.tab[data-tab="vesting"]');
await page.click("#btn-vest-sim");
await page.waitForFunction(() =>
  document.querySelector("#vest-result")?.textContent?.includes("vested_micro_units")
);
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(OUT_DIR, "04-vesting.png") });

// 5. Hardware-adaptive parallel SoA batch payroll verification
await page.click('button.tab[data-tab="batch"]');
await page.click("#btn-batch-verify");
await page.waitForFunction(() =>
  document.querySelector("#batch-result")?.textContent?.includes("approved_count")
);
await page.waitForTimeout(250);
await page.screenshot({ path: path.join(OUT_DIR, "05-batch.png") });

await browser.close();
console.log("Captured 5 crisp 1080p screenshots into public/shots/");
