# Demo Day Live Walkthrough Script (3–5 Minutes)

1. **Problem Statement (0:00–0:45):**
   - Stablecoin transfers are irreversible; address-poisoning attacks spoof the first/last 4 bytes of known contacts (`0x1234...abcd`).
   - Show the **Hardware Telemetry bar** in AevumCoP (`http://127.0.0.1:8080`) adapting live to the host CPU, L1d cache, and cache-line width.
2. **Confirmation of Payee & Address-Poisoning Block (0:45–2:00):**
   - Click **Load Spoofed Lookalike** → **Verify Payee**: Rust's SWAR `u64` edge-key scanner flags `poisoning_suspected (16/16 edge nibbles match Alice Treasury Ltd)` in microseconds.
   - Click **Load Valid Contact** → **Verify Payee**: constant-time commitment check returns `exact_match`.
   - Connect MetaMask on **QDay Aevum Testnet (`Chain ID 44005`)** and show verified `AevumCoPVault.sol` on `https://explorer-test.qday.info`.
3. **Deterministic Streaming Payroll & Vesting (2:00–3:15):**
   - Open Tab 2, simulate pre-cliff (`0`), mid-stream (`50%`), and post-end (`100%`) `tUSD8` accrual via branchless fixed-point math, demonstrating `vested + refundable == total`.
4. **Adaptive Parallel Batch Payroll (3:15–4:15):**
   - Open Tab 3, run **Verify Batch (Adaptive SoA)** over mixed valid + spoofed rows; show deterministic per-row decisions and microsecond latency before atomic `batchGuardedPay`.
5. **Engineering Rigor & Benchmarks (4:15–4:45):**
   - Highlight zero-`unsafe` / zero-`unwrap` Rust workspace, `cargo deny` / `cargo audit` / CI green badge, and `aevum-cli bench --sweep` throughput.
