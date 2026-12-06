"use strict";

function setResult(el, text, statusClass) {
  el.classList.remove("status-ok", "status-danger", "status-warn");
  if (statusClass) {
    el.classList.add(statusClass);
  }
  el.replaceChildren();
  const pre = document.createElement("pre");
  pre.textContent = text;
  el.appendChild(pre);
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
    setResult(out, JSON.stringify(res.data, null, 2), "status-danger");
    return;
  }
  if (!window.ethereum || !connectedAccount) {
    setResult(
      out,
      "Prepared verified calldata (connect MetaMask to broadcast on Aevum Testnet 44005):\n" +
        JSON.stringify(res.data, null, 2),
      "status-warn"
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
    setResult(out, "Transaction rejected or failed: " + String(err && err.message ? err.message : err), "status-danger");
  }
}

function initTabs() {
  const tabs = document.querySelectorAll(".tab");
  tabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const targetName = tab.getAttribute("data-tab");
      tabs.forEach((t) => t.classList.remove("active"));
      document.querySelectorAll(".panel").forEach((p) => p.classList.remove("active"));
      tab.classList.add("active");
      const panel = document.getElementById("panel-" + targetName);
      if (panel) {
        panel.classList.add("active");
      }
    });
  });
}

function initHandlers() {
  document.getElementById("connect-wallet-btn").addEventListener("click", connectWallet);

  document.getElementById("btn-cop-valid-demo").addEventListener("click", () => {
    document.getElementById("cop-address").value = "0x12345678000000000000000000000000abcdef12";
    document.getElementById("cop-name").value = "Alice Treasury Ltd";
  });

  document.getElementById("btn-cop-poison-demo").addEventListener("click", () => {
    document.getElementById("cop-address").value = "0x12345678ffffffffffffffffffffffffabcdef12";
    document.getElementById("cop-name").value = "Alice Treasury Ltd";
  });

  document.getElementById("btn-cop-verify").addEventListener("click", async () => {
    const out = document.getElementById("cop-result");
    const res = await postJson("/api/cop/verify", {
      address: document.getElementById("cop-address").value,
      payee_name: document.getElementById("cop-name").value,
      salt: document.getElementById("cop-salt").value,
    });
    if (!res.ok) {
      setResult(out, JSON.stringify(res.data, null, 2), "status-danger");
      return;
    }
    const st = res.data.outcome && res.data.outcome.status;
    const cls = st === "exact_match" ? "status-ok" : st === "poisoning_suspected" ? "status-danger" : "status-warn";
    setResult(out, JSON.stringify(res.data, null, 2), cls);
  });

  document.getElementById("btn-cop-register").addEventListener("click", async () => {
    const out = document.getElementById("reg-result");
    const res = await postJson("/api/cop/register", {
      address: document.getElementById("reg-address").value,
      payee_name: document.getElementById("reg-name").value,
      salt: document.getElementById("reg-salt").value,
    });
    setResult(out, JSON.stringify(res.data, null, 2), res.ok ? "status-ok" : "status-danger");
  });

  document.getElementById("btn-vest-sim").addEventListener("click", async () => {
    const out = document.getElementById("vest-result");
    const res = await postJson("/api/payroll/simulate", {
      total_micro_units: Number(document.getElementById("vest-total").value),
      start_ts: Number(document.getElementById("vest-start").value),
      cliff_ts: Number(document.getElementById("vest-cliff").value),
      end_ts: Number(document.getElementById("vest-end").value),
      now_ts: Number(document.getElementById("vest-now").value),
      already_claimed: Number(document.getElementById("vest-claimed").value),
    });
    setResult(out, JSON.stringify(res.data, null, 2), res.ok ? "status-ok" : "status-danger");
  });

  document.getElementById("btn-batch-verify").addEventListener("click", async () => {
    const out = document.getElementById("batch-result");
    let rows;
    try {
      rows = JSON.parse(document.getElementById("batch-json").value);
    } catch (_err) {
      setResult(out, "Invalid JSON in batch manifest", "status-danger");
      return;
    }
    const res = await postJson("/api/batch/verify", {
      max_per_tx_micro_units: Number(document.getElementById("batch-cap").value),
      rows,
    });
    const cls = res.ok && res.data.report.rejected_count === 0 ? "status-ok" : "status-warn";
    setResult(out, JSON.stringify(res.data, null, 2), res.ok ? cls : "status-danger");
  });
  document.getElementById("btn-tx-register").addEventListener("click", async () => {
    await sendPreparedTx(
      {
        action: "register_payee",
        payee_name: document.getElementById("reg-name").value,
        salt: document.getElementById("reg-salt").value,
      },
      "reg-result"
    );
  });

  document.getElementById("btn-tx-stream").addEventListener("click", async () => {
    await sendPreparedTx(
      {
        action: "create_stream",
        recipient: document.getElementById("vest-recipient").value,
        payee_name: document.getElementById("vest-payee-name").value,
        salt: document.getElementById("cop-salt").value,
        micro_units: Number(document.getElementById("vest-total").value),
        start_ts: Number(document.getElementById("vest-start").value),
        cliff_ts: Number(document.getElementById("vest-cliff").value),
        end_ts: Number(document.getElementById("vest-end").value),
      },
      "vest-result"
    );
  });

  document.getElementById("btn-batch-clean-demo").addEventListener("click", () => {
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

  document.getElementById("btn-tx-batch").addEventListener("click", async () => {
    const out = document.getElementById("batch-result");
    let rows;
    try {
      rows = JSON.parse(document.getElementById("batch-json").value);
    } catch (_err) {
      setResult(out, "Invalid JSON in batch manifest", "status-danger");
      return;
    }
    await sendPreparedTx({ action: "batch_guarded_pay", rows }, "batch-result");
  });

  document.getElementById("btn-tx-approve").addEventListener("click", async () => {
    await sendPreparedTx(
      {
        action: "approve_tusd8",
        micro_units: Number(document.getElementById("tx-amount").value),
      },
      "tx-result"
    );
  });

  document.getElementById("btn-tx-escrow").addEventListener("click", async () => {
    const offset = Number(document.getElementById("tx-expiry-offset").value) || 3600;
    const expiryTs = Math.floor(Date.now() / 1000) + offset;
    await sendPreparedTx(
      {
        action: "create_guarded_payment",
        recipient: document.getElementById("cop-address").value,
        payee_name: document.getElementById("cop-name").value,
        salt: document.getElementById("cop-salt").value,
        micro_units: Number(document.getElementById("tx-amount").value),
        expiry_ts: expiryTs,
      },
      "tx-result"
    );
  });
}

document.addEventListener("DOMContentLoaded", () => {
  initTabs();
  initHandlers();
  loadHardwareSummary();
  loadRpcStatus();
});
