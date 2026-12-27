import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";

const BASE_URL = process.env.DEMO_BASE_URL || "http://127.0.0.1:18088";
const USER_WALLET =
  process.env.DEMO_WALLET_ADDRESS || "0x354CfCA9319C3E79B0860E53532e3522c1AAEf82";
const OUT_DIR = path.resolve("public/shots");

fs.rmSync(OUT_DIR, { recursive: true, force: true });
fs.mkdirSync(OUT_DIR, { recursive: true });

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({
  viewport: { width: 1600, height: 1000 },
  deviceScaleFactor: 2,
});
const page = await context.newPage();

await page.goto(BASE_URL, { waitUntil: "networkidle" });
await page.waitForTimeout(1200);

// 1. Focused card crop: Verify Payee catching a spoofed address-poisoning lookalike
await page.click("#btn-cop-poison-demo");
await page.click("#btn-cop-verify");
await page.waitForFunction(() =>
  document.querySelector("#cop-result")?.textContent?.includes("poisoning_suspected")
);
await page.waitForTimeout(250);
await page
  .locator("#panel-cop .grid-2 .card")
  .nth(0)
  .screenshot({ path: path.join(OUT_DIR, "01-cop-poison.png") });

// 2. Focused card crop: Registering the user's real MetaMask address as a verified payee
await page.fill("#reg-address", USER_WALLET);
await page.fill("#reg-name", "Seintian Treasury");
await page.fill("#reg-salt", "qday-2026");
await page.click("#btn-cop-register");
await page.waitForFunction(() =>
  document.querySelector("#reg-result")?.textContent?.includes("commitment")
);
await page.waitForTimeout(250);
await page
  .locator("#panel-cop .grid-2 .card")
  .nth(1)
  .screenshot({ path: path.join(OUT_DIR, "02-cop-register.png") });

// 3. Focused card crop: Preparing an on-chain tUSD8 guarded escrow to the verified wallet
await page.fill("#cop-address", USER_WALLET);
await page.fill("#cop-name", "Seintian Treasury");
await page.fill("#tx-amount", "2500000");
await page.click("#btn-tx-escrow");
await page.waitForFunction(() =>
  document.querySelector("#tx-result")?.textContent?.includes("0xABE5")
);
await page.waitForTimeout(250);
await page
  .locator("#panel-cop .card.mt-1")
  .screenshot({ path: path.join(OUT_DIR, "03-escrow-prepare.png") });

// 4. Distinct Tab 2 view: Streaming Payroll & Vesting
await page.click('button.tab[data-tab="vesting"]');
await page.click("#btn-vest-demo");
await page.click("#btn-vest-sim");
await page.waitForFunction(() =>
  document.querySelector("#vest-result")?.textContent?.includes("vested_micro_units")
);
await page.waitForTimeout(250);
await page
  .locator("#panel-vesting .card")
  .screenshot({ path: path.join(OUT_DIR, "04-vesting.png") });

// 5. Distinct Tab 3 view: Batch Payroll with the user's verified wallet + spoofed row
await page.click('button.tab[data-tab="batch"]');
const customBatch = JSON.stringify(
  [
    { address: USER_WALLET, payee_name: "Seintian Treasury", micro_units: 750000 },
    {
      address: "0x12345678000000000000000000000000abcdef12",
      payee_name: "Alice Treasury Ltd",
      micro_units: 500000,
    },
    {
      address: "0x12345678ffffffffffffffffffffffffabcdef12",
      payee_name: "Alice Treasury Ltd",
      micro_units: 500000,
    },
  ],
  null,
  2
);
await page.fill("#batch-cap", "2000000");
await page.fill("#batch-json", customBatch);
await page.click("#btn-batch-verify");
await page.waitForFunction(() =>
  document.querySelector("#batch-result")?.textContent?.includes("approved_count")
);
await page.waitForTimeout(250);
await page
  .locator("#panel-batch .card")
  .screenshot({ path: path.join(OUT_DIR, "05-batch.png") });

await browser.close();
console.log(`Captured 5 distinct focused views using wallet ${USER_WALLET}`);
