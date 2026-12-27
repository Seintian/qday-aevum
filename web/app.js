"use strict";

const THEME_STORAGE_KEY = "aevum-theme";

function getSystemTheme() {
  if (window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches) {
    return "dark";
  }
  return "light";
}

function getStoredTheme() {
  try {
    const val = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (val === "light" || val === "dark" || val === "system") {
      return val;
    }
  } catch (_err) {
    // Storage unavailable
  }
  return "system";
}

function applyTheme(mode) {
  const root = document.documentElement;
  if (mode === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", mode);
  }
  const btn = document.getElementById("theme-toggle-btn");
  if (btn) {
    const label = mode === "system" ? "System" : mode === "light" ? "Light" : "Dark";
    btn.textContent = "Theme: " + label;
    btn.setAttribute("aria-label", "Color mode: " + mode + ". Click to cycle theme.");
  }
}

function getNextTheme(current) {
  const sys = getSystemTheme();
  const opposite = sys === "dark" ? "light" : "dark";
  if (current === "system") return opposite;
  if (current === opposite) return sys;
  return "system";
}

function initThemeToggle() {
  let current = getStoredTheme();
  applyTheme(current);
  const btn = document.getElementById("theme-toggle-btn");
  if (!btn) return;
  btn.addEventListener("click", () => {
    current = getNextTheme(current);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, current);
    } catch (_err) {
      // Storage unavailable
    }
    applyTheme(current);
  });
}

function setResult(el, text, statusClass, statusLabel) {
  el.classList.remove("status-ok", "status-danger", "status-warn");
  if (statusClass) {
    el.classList.add(statusClass);
  }
  el.replaceChildren();
  if (statusLabel) {
    const heading = document.createElement("div");
    heading.className = "result-label";
    heading.textContent = statusLabel;
    el.appendChild(heading);
  }
  const pre = document.createElement("pre");
  pre.textContent = text;
  el.appendChild(pre);
}

async function withLoading(button, loadingText, fn) {
  const original = button.textContent;
  button.disabled = true;
  button.textContent = loadingText;
  try {
    await fn();
  } finally {
    button.disabled = false;
    button.textContent = original;
  }
}

async function postJson(url, payload) {
  const resp = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const data = await resp.json();
  return { ok: resp.ok, status: resp.status, data };
}

async function loadHardwareSummary() {
  const target = document.getElementById("hw-summary");
  try {
    const resp = await fetch("/api/hardware");
    const json = await resp.json();
    const hw = json.hardware;
    const t = json.tuning;
    target.textContent =
      hw.arch +
      " | " +
      hw.logical_cpus +
      " CPUs | L1d " +
      Math.round(hw.l1d_bytes / 1024) +
      " KiB | line " +
      hw.cache_line_bytes +
      "B | chunk " +
      t.chunk_elems;
  } catch (_err) {
    target.textContent = "Hardware telemetry unavailable";
  }
}

let connectedAccount = null;
let explorerBaseUrl = "https://explorer-test.qday.info";

async function loadRpcStatus() {
  const badge = document.getElementById("rpc-badge");
  try {
    const resp = await fetch("/api/rpc/status");
    const json = await resp.json();
    if (json.connected && json.block_number !== null) {
      badge.textContent =
        "QDay Aevum Testnet | Chain " + json.chain_id + " | Block #" + json.block_number + " | tUSD8";
    }
  } catch (_err) {
    // Keep default badge text cleanly
  }
}

async function connectWallet() {
  const btn = document.getElementById("connect-wallet-btn");
  if (!window.ethereum) {
    btn.textContent = "No EIP-1193 Wallet";
    return;
  }
  try {
    const netResp = await fetch("/api/network");
    const net = await netResp.json();
    if (typeof net.explorer_url === "string" && net.explorer_url.startsWith("https://")) {
      explorerBaseUrl = net.explorer_url;
    }
    const accounts = await window.ethereum.request({ method: "eth_requestAccounts" });
    try {
      await window.ethereum.request({
        method: "wallet_switchEthereumChain",
        params: [{ chainId: net.chain_id_hex }],
      });
    } catch (_switchErr) {
      await window.ethereum.request({
        method: "wallet_addEthereumChain",
        params: [
          {
            chainId: net.chain_id_hex,
            chainName: "QDay Aevum Testnet",
            nativeCurrency: { name: "tQDAY", symbol: "tQDAY", decimals: 18 },
            rpcUrls: [net.rpc_url],
            blockExplorerUrls: [net.explorer_url],
          },
        ],
      });
    }
    if (accounts && accounts.length > 0) {
      connectedAccount = String(accounts[0]);
      btn.textContent = connectedAccount.slice(0, 6) + "..." + connectedAccount.slice(-4);
    }
  } catch (_err) {
    btn.textContent = "Wallet Rejected";
  }
}

async function sendPreparedTx(payload, targetId) {
  const out = document.getElementById(targetId || "tx-result");
  const res = await postJson("/api/tx/prepare", payload);
  if (!res.ok) {
    setResult(out, JSON.stringify(res.data, null, 2), "status-danger", "BLOCKED / ERROR");
    return;
  }
  if (!window.ethereum || !connectedAccount) {
    setResult(
      out,
      "Prepared verified calldata (connect MetaMask to broadcast on Aevum Testnet 44005):\n" +
        JSON.stringify(res.data, null, 2),
      "status-warn",
      "READY (CONNECT WALLET TO BROADCAST)"
    );
    return;
  }
  try {
    const txHash = await window.ethereum.request({
      method: "eth_sendTransaction",
      params: [{ from: connectedAccount, to: res.data.to, data: res.data.data }],
    });
    const hashStr = String(txHash);
    out.classList.remove("status-danger", "status-warn");
    out.classList.add("status-ok");
    out.replaceChildren();
    const heading = document.createElement("div");
    heading.className = "result-label";
    heading.textContent = "BROADCASTED";
    out.appendChild(heading);
    const label = document.createElement("div");
    label.textContent = "Broadcasted on QDay Aevum Testnet: ";
    if (/^0x[0-9a-fA-F]{64}$/.test(hashStr)) {
      const link = document.createElement("a");
      link.setAttribute("href", explorerBaseUrl + "/tx/" + hashStr);
      link.setAttribute("target", "_blank");
      link.setAttribute("rel", "noopener noreferrer");
      link.textContent = hashStr;
      label.appendChild(link);
    } else {
      label.textContent += hashStr;
    }
    out.appendChild(label);
  } catch (err) {
    setResult(
      out,
      "Transaction rejected or failed: " + String(err && err.message ? err.message : err),
      "status-danger",
      "TX FAILED"
    );
  }
}

function activateTab(tabs, tabToActivate, focusTab) {
  const targetName = tabToActivate.getAttribute("data-tab");
  tabs.forEach((t) => {
    const selected = t === tabToActivate;
    t.classList.toggle("active", selected);
    t.setAttribute("aria-selected", selected ? "true" : "false");
    t.setAttribute("tabindex", selected ? "0" : "-1");
  });
  document.querySelectorAll(".panel").forEach((p) => {
    const active = p.id === "panel-" + targetName;
    p.classList.toggle("active", active);
    if (active) {
      p.removeAttribute("hidden");
    } else {
      p.setAttribute("hidden", "");
    }
  });
  if (focusTab) {
    tabToActivate.focus();
  }
}

function initTabs() {
  const tabs = Array.from(document.querySelectorAll(".tab"));
  tabs.forEach((tab, idx) => {
    tab.addEventListener("click", () => activateTab(tabs, tab, false));
    tab.addEventListener("keydown", (e) => {
      if (e.key === "ArrowRight") {
        e.preventDefault();
        activateTab(tabs, tabs[(idx + 1) % tabs.length], true);
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        activateTab(tabs, tabs[(idx - 1 + tabs.length) % tabs.length], true);
      } else if (e.key === "Home") {
        e.preventDefault();
        activateTab(tabs, tabs[0], true);
      } else if (e.key === "End") {
        e.preventDefault();
        activateTab(tabs, tabs[tabs.length - 1], true);
      }
    });
  });
}

function initHandlers() {
  document.getElementById("connect-wallet-btn").addEventListener("click", connectWallet);

  document.getElementById("btn-cop-valid-demo").addEventListener("click", () => {
    document.getElementById("cop-address").value = "0x12345678000000000000000000000000abcdef12";
    document.getElementById("cop-name").value = "Alice Treasury Ltd";
    document.getElementById("cop-salt").value = "qday-2026";
  });

  document.getElementById("btn-cop-poison-demo").addEventListener("click", () => {
    document.getElementById("cop-address").value = "0x12345678ffffffffffffffffffffffffabcdef12";
    document.getElementById("cop-name").value = "Alice Treasury Ltd";
    document.getElementById("cop-salt").value = "qday-2026";
  });

  const btnCopVerify = document.getElementById("btn-cop-verify");
  btnCopVerify.addEventListener("click", () =>
    withLoading(btnCopVerify, "Verifying...", async () => {
      const out = document.getElementById("cop-result");
      const res = await postJson("/api/cop/verify", {
        address: document.getElementById("cop-address").value,
        payee_name: document.getElementById("cop-name").value,
        salt: document.getElementById("cop-salt").value,
      });
      if (!res.ok) {
        setResult(out, JSON.stringify(res.data, null, 2), "status-danger", "INVALID INPUT");
        return;
      }
      const st = res.data.outcome && res.data.outcome.status;
      const cls = st === "exact_match" ? "status-ok" : st === "poisoning_suspected" ? "status-danger" : "status-warn";
      const lbl = st === "exact_match" ? "EXACT MATCH" : st === "poisoning_suspected" ? "POISONING SUSPECTED" : "MISMATCH / NOT FOUND";
      setResult(out, JSON.stringify(res.data, null, 2), cls, lbl);
    })
  );

  const btnCopRegister = document.getElementById("btn-cop-register");
  btnCopRegister.addEventListener("click", () =>
    withLoading(btnCopRegister, "Registering...", async () => {
      const out = document.getElementById("reg-result");
      const res = await postJson("/api/cop/register", {
        address: document.getElementById("reg-address").value,
        payee_name: document.getElementById("reg-name").value,
        salt: document.getElementById("reg-salt").value,
      });
      setResult(
        out,
        JSON.stringify(res.data, null, 2),
        res.ok ? "status-ok" : "status-danger",
        res.ok ? "REGISTERED" : "REGISTRATION ERROR"
      );
    })
  );

  document.getElementById("btn-vest-demo").addEventListener("click", () => {
    document.getElementById("vest-recipient").value = "0x12345678000000000000000000000000abcdef12";
    document.getElementById("vest-payee-name").value = "Alice Treasury Ltd";
    document.getElementById("vest-salt").value = "qday-2026";
    document.getElementById("vest-total").value = "10000000";
    document.getElementById("vest-start").value = "1000";
    document.getElementById("vest-cliff").value = "1250";
    document.getElementById("vest-end").value = "2000";
    document.getElementById("vest-now").value = "1500";
    document.getElementById("vest-claimed").value = "0";
  });

  const btnVestSim = document.getElementById("btn-vest-sim");
  btnVestSim.addEventListener("click", () =>
    withLoading(btnVestSim, "Simulating...", async () => {
      const out = document.getElementById("vest-result");
      const rawTotal = document.getElementById("vest-total").value.trim();
      const rawStart = document.getElementById("vest-start").value.trim();
      const rawCliff = document.getElementById("vest-cliff").value.trim();
      const rawEnd = document.getElementById("vest-end").value.trim();
      const rawNow = document.getElementById("vest-now").value.trim();
      const rawClaimed = document.getElementById("vest-claimed").value.trim();
      if (!rawTotal || !rawStart || !rawCliff || !rawEnd || !rawNow) {
        setResult(out, "Fill in all schedule fields or click Load Sample Stream first.", "status-warn", "MISSING INPUT");
        return;
      }
      const res = await postJson("/api/payroll/simulate", {
        total_micro_units: Number(rawTotal),
        start_ts: Number(rawStart),
        cliff_ts: Number(rawCliff),
        end_ts: Number(rawEnd),
        now_ts: Number(rawNow),
        already_claimed: Number(rawClaimed || "0"),
      });
      setResult(
        out,
        JSON.stringify(res.data, null, 2),
        res.ok ? "status-ok" : "status-danger",
        res.ok ? "SIMULATION RESULT" : "SIMULATION ERROR"
      );
    })
  );

  const btnBatchVerify = document.getElementById("btn-batch-verify");
  btnBatchVerify.addEventListener("click", () =>
    withLoading(btnBatchVerify, "Verifying...", async () => {
      const out = document.getElementById("batch-result");
      const rawCap = document.getElementById("batch-cap").value.trim();
      const rawJson = document.getElementById("batch-json").value.trim();
      if (!rawCap || !rawJson) {
        setResult(out, "Enter a per-transaction cap and JSON manifest, or load a sample above.", "status-warn", "MISSING INPUT");
        return;
      }
      let rows;
      try {
        rows = JSON.parse(rawJson);
      } catch (_err) {
        setResult(out, "Invalid JSON in batch manifest", "status-danger", "PARSE ERROR");
        return;
      }
      const res = await postJson("/api/batch/verify", {
        max_per_tx_micro_units: Number(rawCap),
        rows,
      });
      const allOk = res.ok && res.data.report.rejected_count === 0;
      const cls = allOk ? "status-ok" : "status-warn";
      const lbl = !res.ok ? "VALIDATION ERROR" : allOk ? "BATCH APPROVED" : "ROWS REJECTED";
      setResult(out, JSON.stringify(res.data, null, 2), res.ok ? cls : "status-danger", lbl);
    })
  );

  const btnTxRegister = document.getElementById("btn-tx-register");
  btnTxRegister.addEventListener("click", () =>
    withLoading(btnTxRegister, "Preparing...", async () => {
      await sendPreparedTx(
        {
          action: "register_payee",
          payee_name: document.getElementById("reg-name").value,
          salt: document.getElementById("reg-salt").value,
        },
        "reg-result"
      );
    })
  );

  const btnTxStream = document.getElementById("btn-tx-stream");
  btnTxStream.addEventListener("click", () =>
    withLoading(btnTxStream, "Preparing...", async () => {
      const out = document.getElementById("vest-result");
      const recipient = document.getElementById("vest-recipient").value.trim();
      const payeeName = document.getElementById("vest-payee-name").value.trim();
      const salt = document.getElementById("vest-salt").value.trim();
      const rawTotal = document.getElementById("vest-total").value.trim();
      const rawStart = document.getElementById("vest-start").value.trim();
      const rawCliff = document.getElementById("vest-cliff").value.trim();
      const rawEnd = document.getElementById("vest-end").value.trim();
      if (!recipient || !payeeName || !salt || !rawTotal || !rawStart || !rawCliff || !rawEnd) {
        setResult(
          out,
          "Fill in recipient, payee name, commitment salt, and schedule fields, or click Load Sample Stream first.",
          "status-warn",
          "MISSING INPUT"
        );
        return;
      }
      await sendPreparedTx(
        {
          action: "create_stream",
          recipient,
          payee_name: payeeName,
          salt,
          micro_units: Number(rawTotal),
          start_ts: Number(rawStart),
          cliff_ts: Number(rawCliff),
          end_ts: Number(rawEnd),
        },
        "vest-result"
      );
    })
  );

  document.getElementById("btn-batch-spoof-demo").addEventListener("click", () => {
    document.getElementById("batch-cap").value = "2000000";
    document.getElementById("batch-json").value = JSON.stringify(
      [
        {
          address: "0x12345678000000000000000000000000abcdef12",
          payee_name: "Alice Treasury Ltd",
          micro_units: 500000,
        },
        {
          address: "0x22223333000000000000000000000000deadbeef",
          payee_name: "Bob Engineering Payroll",
          micro_units: 1200000,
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
  });

  document.getElementById("btn-batch-clean-demo").addEventListener("click", () => {
    document.getElementById("batch-cap").value = "2000000";
    document.getElementById("batch-json").value = JSON.stringify(
      [
        {
          address: "0x12345678000000000000000000000000abcdef12",
          payee_name: "Alice Treasury Ltd",
          micro_units: 500000,
        },
        {
          address: "0x22223333000000000000000000000000deadbeef",
          payee_name: "Bob Engineering Payroll",
          micro_units: 1200000,
        },
      ],
      null,
      2
    );
  });

  const btnTxBatch = document.getElementById("btn-tx-batch");
  btnTxBatch.addEventListener("click", () =>
    withLoading(btnTxBatch, "Preparing...", async () => {
      const out = document.getElementById("batch-result");
      let rows;
      try {
        rows = JSON.parse(document.getElementById("batch-json").value);
      } catch (_err) {
        setResult(out, "Invalid JSON in batch manifest", "status-danger", "PARSE ERROR");
        return;
      }
      await sendPreparedTx({ action: "batch_guarded_pay", rows }, "batch-result");
    })
  );

  const btnTxApprove = document.getElementById("btn-tx-approve");
  btnTxApprove.addEventListener("click", () =>
    withLoading(btnTxApprove, "Preparing...", async () => {
      const out = document.getElementById("tx-result");
      const rawAmount = document.getElementById("tx-amount").value.trim();
      if (!rawAmount) {
        setResult(out, "Enter an amount in micro-units (1,000,000 = 1 tUSD8) first.", "status-warn", "MISSING INPUT");
        return;
      }
      await sendPreparedTx(
        {
          action: "approve_tusd8",
          micro_units: Number(rawAmount),
        },
        "tx-result"
      );
    })
  );

  const btnTxEscrow = document.getElementById("btn-tx-escrow");
  btnTxEscrow.addEventListener("click", () =>
    withLoading(btnTxEscrow, "Preparing...", async () => {
      const out = document.getElementById("tx-result");
      const rawAmount = document.getElementById("tx-amount").value.trim();
      const rawAddr = document.getElementById("cop-address").value.trim();
      const rawName = document.getElementById("cop-name").value.trim();
      const rawSalt = document.getElementById("cop-salt").value.trim();
      if (!rawAmount || !rawAddr || !rawName || !rawSalt) {
        setResult(out, "Fill in recipient, payee name, salt (above), and amount first.", "status-warn", "MISSING INPUT");
        return;
      }
      const offset = Number(document.getElementById("tx-expiry-offset").value.trim()) || 3600;
      const expiryTs = Math.floor(Date.now() / 1000) + offset;
      await sendPreparedTx(
        {
          action: "create_guarded_payment",
          recipient: rawAddr,
          payee_name: rawName,
          salt: rawSalt,
          micro_units: Number(rawAmount),
          expiry_ts: expiryTs,
        },
        "tx-result"
      );
    })
  );
}

document.addEventListener("DOMContentLoaded", () => {
  initThemeToggle();
  initTabs();
  initHandlers();
  loadHardwareSummary();
  loadRpcStatus();
});
