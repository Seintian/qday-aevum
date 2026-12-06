# AevumCoP — Confirmation of Payee, Guarded Escrow & Streaming Payroll

Hardware-adaptive, zero-`unsafe`, zero-panic Rust + Foundry Solidity application built for the **QDay Aevum Builder Challenge #1** (`tUSD8` on QDay Aevum Testnet, Chain ID `44005`).

## Problem & Solution
Stablecoin transfers are irreversible: a single address typo, vanity address-poisoning lookalike, or corrupted payroll CSV causes permanent loss of funds. **AevumCoP** combines:
1. **Confirmation of Payee (CoP) & Address-Poisoning Guard:** Cryptographic on-chain identity commitments (`Keccak256(name:salt)`), constant-time verification, L1-cache-dense packed `u64` edge-key lookalike scanning, and two-step guarded `tUSD8` escrow (`AevumCoPVault.sol`).
2. **Deterministic Streaming & Parallel Batch Payroll:** Branchless fixed-point cliff + linear `tUSD8` vesting with emergency revocation conservation (`vested + refunded == total`), plus hardware-adaptive multi-threaded Structure-of-Arrays (SoA) batch verification before atomic on-chain settlement.

## Quick Start

```bash
# 1. Run the deterministic quality & security gate
./scripts/check-all.sh --full

# 2. Inspect detected host hardware & adaptive tuning parameters
cargo run --release -p aevum-cli -- hw

# 3. Run empirical parameter-sweep benchmarks
cargo run --release -p aevum-cli -- bench --sweep

# 4. Launch the Axum Web App (binds 127.0.0.1:8080 by default)
cargo run --release -p aevum-web

# 5. Or run via Docker (non-root multi-stage container)
docker compose up --build
```

## Deploy & Verify Smart Contract on QDay Aevum Testnet (`44005`)

```bash
export AEVUM_PRIVATE_KEY="0x<BURNER_WALLET_PRIVATE_KEY>"
./scripts/deploy-aevum.sh
```
This runs `forge test`, deploys `contracts/src/AevumCoPVault.sol` wired to `tUSD8` (`0x456569838f1d43009A91ebA4263147Afd7233483`), and verifies source code on Blockscout (`https://explorer-test.qday.info/api`).

## Workspace Layout
- `crates/aevum-core/` — Hardware-adaptive `HardwareProfile` & `TuningConfig`, architecture-adaptive `CachePadded<T>`, branchless SWAR kernels, SoA `PayeeDirectorySoa` & `CacheLineBloom`, `VestingBatchSoa`, `PayrollBatchSoa`, and zero-`PhantomData` witness pipeline (`DraftPayment -> VerifiedPayment -> AuthorizedPayment -> SettledPayment`).
- `crates/aevum-evm/` — Pre-sized pure-Rust EVM ABI calldata encoder and async Aevum JSON-RPC client.
- `crates/aevum-web/` — Secure Axum BFF with strict CSP/`DENY`/`nosniff` headers and validated JSON API.
- `crates/aevum-cli/` — CLI info, hardware introspection (`hw`), and sweep benchmarker (`bench --sweep`).
- `web/` — Clean, XSS-proof HTML/CSS/JS frontend (strictly safe DOM APIs, MetaMask EIP-1193 auto-switch to `0xABE5`).
- `contracts/` — Foundry Solidity `AevumCoPVault.sol`, tests, and deployment script.
- `docs/` — [HACKATHON_CONTEXT.md](docs/HACKATHON_CONTEXT.md), [ARCHITECTURE.md](docs/ARCHITECTURE.md), [CARGO_TOOLING.md](docs/CARGO_TOOLING.md), and [DEMO_SCRIPT.md](docs/DEMO_SCRIPT.md).

## License
Licensed under **Apache-2.0** (see [LICENSE](LICENSE)).
