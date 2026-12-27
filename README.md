# AevumCoP: Confirmation of Payee, Guarded Escrow, and Streaming Payroll

Rust (Edition 2024, `unsafe_code = "forbid"`) and Foundry Solidity (`0.8.28`) payment platform for QDay Aevum Testnet (`tUSD8`, Chain ID `44005`).

## Scope

Stablecoin transfers are irreversible: mistyped addresses, vanity lookalike poisoning (`0x1234...abcd`), or malformed payroll batches lead to permanent loss of funds. AevumCoP pairs Confirmation of Payee (CoP) checks with guarded escrow, linear-cliff vesting, and atomic batch payroll:

1. **Confirmation of Payee and lookalike detection:** On-chain `Keccak256(normalized_name:salt)` commitments, constant-time `ct_eq_32` checks, packed `u64` edge-key scanning (`addr[0..4] || addr[16..20]`), and two-step `tUSD8` escrow in `AevumCoPVault.sol`.
2. **Streaming and batch payroll:** Branchless fixed-point cliff + linear `tUSD8` vesting (`vested + refunded == total`) and Structure-of-Arrays (SoA) batch verification prior to atomic on-chain settlement.

## Architecture

```mermaid
flowchart LR
    UI["HTML/CSS/JS UI\n(DOM APIs + MetaMask EIP-1193)"]
    API["aevum-web (Axum BFF)\nCSP / DENY / nosniff + RPC status"]
    CORE["aevum-core (Rust)\nHardwareProfile + SoA + SWAR + Witness Pipeline"]
    EVM["aevum-evm (ABI + JSON-RPC)\nCalldata + eth_chainId / eth_blockNumber"]
    CHAIN["QDay Aevum Testnet (44005)\nAevumCoPVault.sol + tUSD8"]

    UI <-->|"JSON REST"| API
    API --> CORE
    API --> EVM
    EVM <-->|"https://rpc-test.qday.info"| CHAIN
    UI -->|"Signed tx (MetaMask 0xABE5)"| CHAIN
```

## Workflows

- **CoP and guarded escrow:** Payee registers `Keccak256(name:salt)` on-chain; payer verifies via `/api/cop/verify`, approves `tUSD8`, calls `createGuardedPayment` (reverts on commitment mismatch), and settles via `confirmAndClaim` or `cancelExpired`.
- **Streaming payroll:** Employer locks `tUSD8` via `createStream(start, cliff, end)`; payee claims accrued funds via `claimStream`; employer may `revokeStream` while preserving already-vested funds.
- **Atomic batch payroll:** Upload manifest; `aevum-core` verifies CoP and caps across cache-padded SoA slices before `batchGuardedPay` settles atomically (reverts if any row fails).

## Quick start

### Docker

```bash
docker compose up --build
# http://127.0.0.1:8080
```

### Local build and tests

```bash
# Quality checks (fmt, clippy, test, doc, machete, deny, audit)
./scripts/check-all.sh --full

# Local Anvil (Chain ID 44005) + Solidity + Axum E2E
./scripts/demo-local-e2e.sh

# Host hardware profile and parameter-sweep benchmarks
cargo run --release -p aevum-cli -- hw
cargo run --release -p aevum-cli -- bench --sweep

# Web server on http://127.0.0.1:8080
cargo run --release -p aevum-web
```

### Testnet deployment (`44005`)

```bash
export AEVUM_PRIVATE_KEY="0x<BURNER_WALLET_PRIVATE_KEY>"
./scripts/deploy-aevum.sh
```

Runs `forge test`, deploys `contracts/src/AevumCoPVault.sol` wired to `tUSD8` (`0x456569838f1d43009A91ebA4263147Afd7233483`), and verifies on Blockscout (`https://explorer-test.qday.info/api`).

## Stack and benchmarks

- **Core and BFF:** Rust Edition 2024 (`unsafe_code = "forbid"`, `unwrap_used = "deny"`), Axum, Tokio, Tower-HTTP, Hashbrown + AHash, Tiny-Keccak, Reqwest (`rustls-tls`).
- **Contracts:** Solidity `0.8.28`, Foundry (`forge`, `cast`, `anvil`).
- **UI and container:** Plain HTML/CSS/JS (strict CSP, no `innerHTML`), 4-stage `cargo-chef` + static `musl` + `gcr.io/distroless/static-debian12:nonroot` (13 MB, `read_only`, `cap_drop: ALL`, `no-new-privileges`, built-in `--healthcheck`).
- **Throughput (x86_64, 10 CPUs, 32 KiB L1d):**
  - 10,000 branchless SoA vesting streams: 156 µs (~15.6 ns/stream)
  - 10,000 SoA CoP + policy batch rows: 372 µs (~37.2 ns/row)

## Docs and license

- [HACKATHON_CONTEXT.md](docs/HACKATHON_CONTEXT.md) | [ARCHITECTURE.md](docs/ARCHITECTURE.md) | [CARGO_TOOLING.md](docs/CARGO_TOOLING.md) | [DEMO_SCRIPT.md](docs/DEMO_SCRIPT.md) | [DESIGN.md](DESIGN.md)
- Licensed under [Apache-2.0](LICENSE).
