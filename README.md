# AevumCoP — Confirmation of Payee, Guarded Escrow & Streaming Payroll

Hardware-adaptive, zero-`unsafe`, zero-panic **Rust + Foundry Solidity** stablecoin payment platform built for the **QDay Aevum Builder Challenge #1** (`tUSD8` on QDay Aevum Testnet, Chain ID `44005`).

## 1. Problem Solved
Stablecoin transfers are irreversible: a single mistyped address, vanity address-poisoning lookalike (`0x1234...abcd`), or corrupted payroll CSV causes permanent loss of funds. **AevumCoP** brings UK/EU banking-grade **Confirmation of Payee (CoP)** together with **programmable streaming & atomic batch payroll** on QDay Aevum:
1. **Confirmation of Payee & Address-Poisoning Guard:** On-chain cryptographic identity commitments (`Keccak256(normalized_name:salt)`), constant-time verification, L1-cache-dense packed `u64` edge-key lookalike scanning, and two-step guarded `tUSD8` escrow (`AevumCoPVault.sol`).
2. **Deterministic Streaming & Parallel Batch Payroll:** Branchless fixed-point cliff + linear `tUSD8` vesting with strict conservation (`vested + refunded == total`), plus hardware-adaptive Structure-of-Arrays (SoA) batch verification before atomic on-chain settlement.

## 2. System Architecture

```mermaid
flowchart LR
    UI["XSS-Proof HTML/JS UI\n(Safe DOM APIs + MetaMask EIP-1193)"]
    API["aevum-web (Axum BFF)\nCSP/DENY/nosniff + Live RPC Status"]
    CORE["aevum-core (Zero-Unsafe Rust)\nHardwareProfile + SoA + Branchless SWAR + Witness Pipeline"]
    EVM["aevum-evm (ABI + JSON-RPC)\nPre-Sized Calldata + eth_chainId/eth_blockNumber"]
    CHAIN["QDay Aevum Testnet (Chain ID 44005)\nAevumCoPVault.sol + tUSD8 ERC-20"]

    UI <-->|"Validated JSON REST"| API
    API --> CORE
    API --> EVM
    EVM <-->|"https://rpc-test.qday.info"| CHAIN
    UI -->|"Signed Tx (MetaMask 0xABE5)"| CHAIN
```

## 3. Core Workflows
- **Confirmation of Payee & Guarded Escrow:** Payee commits `Keccak256(name:salt)` on-chain → Payer verifies via `/api/cop/verify` (detecting spoofed lookalikes in sub-microsecond latency) → `Approve tUSD8` → `createGuardedPayment` (reverts on-chain if commitment mismatches) → `confirmAndClaim` or `cancelExpired`.
- **Linear-Cliff Streaming Payroll:** Employer locks `tUSD8` via `createStream(start, cliff, end)` → Payee claims accrued balance via `claimStream` → Employer may `revokeStream` while preserving all already-vested funds for the payee.
- **Atomic Batch Payroll:** Upload manifest → Rust SoA verifier checks CoP + caps across cache-padded slices → atomic `batchGuardedPay` reverts the entire batch if any single row fails CoP.

## 4. Quick Start (Docker & Local)

### Option A — Packaged Docker Image (One Command)
```bash
docker compose up --build
# Open http://127.0.0.1:8080
```

### Option B — Local Rust + Full-Stack Anvil E2E
```bash
# 1. Deterministic quality & security gate (fmt, clippy, test, doc, machete, deny, audit)
./scripts/check-all.sh --full

# 2. Full-stack local Anvil (Chain ID 44005) + Solidity + Axum E2E test
./scripts/demo-local-e2e.sh

# 3. Inspect host hardware profile & run empirical parameter-sweep benchmarks
cargo run --release -p aevum-cli -- hw
cargo run --release -p aevum-cli -- bench --sweep

# 4. Run the interactive Axum Web App on http://127.0.0.1:8080
cargo run --release -p aevum-web
```

### Option C — Deploy & Verify `AevumCoPVault.sol` on QDay Aevum Testnet (`44005`)
```bash
export AEVUM_PRIVATE_KEY="0x<BURNER_WALLET_PRIVATE_KEY>"
./scripts/deploy-aevum.sh
```
Runs `forge test`, deploys `contracts/src/AevumCoPVault.sol` wired to canonical `tUSD8` (`0x456569838f1d43009A91ebA4263147Afd7233483`), and verifies on Blockscout (`https://explorer-test.qday.info/api`).

## 5. Technology Stack & Benchmarks
- **Backend & Core:** Rust (Edition 2024, `unsafe_code = "forbid"`, `unwrap_used = "deny"`), Axum, Tokio, Tower-HTTP, Hashbrown + AHash, Tiny-Keccak, Reqwest (`rustls-tls`).
- **Smart Contracts:** Solidity `0.8.28`, Foundry (`forge`, `cast`, `anvil`), Blockscout verification.
- **Frontend & Container:** Zero-framework XSS-proof HTML/CSS/JS (strict CSP, zero `innerHTML`), 4-stage `cargo-chef` + BuildKit cache + static `musl` + `gcr.io/distroless/static-debian12:nonroot` (**13 MB**, zero shell/`curl`/`apt`, CIS-hardened `read_only` + `cap_drop: ALL` + `no-new-privileges`, built-in `--healthcheck`).
- **Empirical Throughput (x86_64, 10 CPUs, 32 KiB L1d):**
  - `10,000` branchless SoA vesting streams: **156 µs** (~15.6 ns/stream)
  - `10,000` SoA CoP + policy batch rows: **372 µs** (~37.2 ns/row)

## 6. Documentation & License
- [HACKATHON_CONTEXT.md](docs/HACKATHON_CONTEXT.md) | [ARCHITECTURE.md](docs/ARCHITECTURE.md) | [CARGO_TOOLING.md](docs/CARGO_TOOLING.md) | [DEMO_SCRIPT.md](docs/DEMO_SCRIPT.md) | [DESIGN.md](DESIGN.md)
- Licensed under **Apache-2.0** (see [LICENSE](LICENSE)).
