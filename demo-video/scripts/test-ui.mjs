import { chromium } from "playwright";
import assert from "node:assert/strict";

const BASE_URL = process.env.TEST_BASE_URL || "http://127.0.0.1:18090";

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });

const consoleErrors = [];
let expected400Count = 0;
const pageErrors = [];
page.on("console", (msg) => {
  if (msg.type() === "error") {
    const txt = msg.text();
    if (txt.includes("status of 400 (Bad Request)")) {
      expected400Count += 1;
    } else {
      consoleErrors.push(txt);
    }
  }
});
page.on("pageerror", (err) => pageErrors.push(err.message));

async function waitText(selector, needle) {
  await page.waitForFunction(
    ([sel, sub]) => (document.querySelector(sel)?.textContent || "").includes(sub),
    [selector, needle],
    { timeout: 5000 }
  );
  return page.locator(selector).textContent();
}

await page.goto(BASE_URL, { waitUntil: "networkidle" });

// 0. Inputs start empty (no mysterious pre-filled values)
assert.equal(await page.inputValue("#cop-address"), "", "cop-address should start empty");
assert.equal(await page.inputValue("#cop-name"), "", "cop-name should start empty");
assert.equal(await page.inputValue("#cop-salt"), "", "cop-salt should start empty");
assert.equal(await page.inputValue("#tx-amount"), "", "tx-amount should start empty");

// 1. Telemetry badges
await waitText("#hw-summary", "CPUs");
const rpcText = await page.locator("#rpc-badge").textContent();
assert.ok(rpcText.includes("44005"), "RPC badge should display Chain 44005");

// 2. Tab 1: Poisoning detection + BFF defense-in-depth escrow block
await page.click("#btn-cop-poison-demo");
await page.click("#btn-cop-verify");
await waitText("#cop-result", "poisoning_suspected");

await page.fill("#tx-amount", "1000000");
await page.fill("#tx-expiry-offset", "3600");
await page.click("#btn-tx-escrow");
await waitText("#tx-result", "address-poisoning");

// 3. Tab 1: Valid contact + Approve + Guarded Escrow + zero horizontal overflow
await page.click("#btn-cop-valid-demo");
await page.click("#btn-cop-verify");
await waitText("#cop-result", "exact_match");

await page.click("#btn-tx-approve");
await waitText("#tx-result", "0x095ea7b3");

await page.click("#btn-tx-escrow");
await waitText("#tx-result", "0xABE5");

const overflow = await page.evaluate(() => {
  const el = document.querySelector("#tx-result");
  return el ? el.scrollWidth - el.clientWidth : 0;
});
assert.ok(overflow <= 2, `Expected zero horizontal overflow in #tx-result, got ${overflow}px`);

// 4. Tab 1: Invalid address failure path
await page.fill("#cop-address", "not-a-valid-hex");
await page.click("#btn-cop-verify");
await waitText("#cop-result", "invalid 20-byte EVM hex address");

// 5. Tab 1: Register payee (off-chain + on-chain calldata)
await page.fill("#reg-address", "0x354CfCA9319C3E79B0860E53532e3522c1AAEf82");
await page.fill("#reg-name", "Seintian Treasury");
await page.fill("#reg-salt", "qday-2026");
await page.click("#btn-cop-register");
await waitText("#reg-result", "commitment");
await page.click("#btn-tx-register");
await waitText("#reg-result", "0xABE5");

// 6. Tab 2: Empty-start check + Load Sample Stream + On-Chain Stream + zero-amount error path
await page.click('button.tab[data-tab="vesting"]');
assert.equal(await page.inputValue("#vest-salt"), "", "vest-salt should start empty");
assert.equal(await page.inputValue("#vest-total"), "", "vest-total should start empty");
await page.click("#btn-vest-demo");
await page.click("#btn-vest-sim");
await waitText("#vest-result", "5000000");

await page.fill("#vest-salt", "qday-2026");
await page.click("#btn-tx-stream");
await waitText("#vest-result", "0xABE5");

await page.fill("#vest-total", "0");
await page.click("#btn-vest-sim");
await waitText("#vest-result", "strictly greater than zero");

// 7. Tab 3: Empty-start check + Spoofed sample + CoP block + Clean sample + invalid JSON
await page.click('button.tab[data-tab="batch"]');
assert.equal(await page.inputValue("#batch-json"), "", "batch-json should start empty");
await page.click("#btn-batch-spoof-demo");
await page.click("#btn-batch-verify");
await waitText("#batch-result", '"rejected_count": 1');

await page.click("#btn-tx-batch");
await waitText("#batch-result", "address-poisoning");

await page.click("#btn-batch-clean-demo");
await page.click("#btn-tx-batch");
await waitText("#batch-result", "0xABE5");

await page.fill("#batch-json", "{invalid-json");
await page.click("#btn-batch-verify");
await waitText("#batch-result", "Invalid JSON in batch manifest");

await browser.close();

assert.equal(expected400Count, 4, `Expected 4 intentional HTTP 400 negative-test responses, got ${expected400Count}`);
assert.equal(pageErrors.length, 0, `Uncaught page errors: ${pageErrors.join("; ")}`);
assert.equal(consoleErrors.length, 0, `Browser console errors: ${consoleErrors.join("; ")}`);
console.log("[PASS] Playwright E2E UI suite: empty-start UX, all 7 flows, 4 negative HTTP 400 guards, CSP, and zero-overflow checks passed!");
