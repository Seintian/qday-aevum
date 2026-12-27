# Architecture & Hardware-Adaptive Systems Blueprint

## 1. Core Engineering Principles
- **Platform-Agnostic Hardware Adaptivity (`aevum-core::hw`):**
  - `CachePadded<T>` uses compile-time target-arch alignment (`128B` on `x86_64`/`aarch64`/`powerpc64`, `64B` on `riscv64`/`s390x`, `32B` on 32-bit targets) to defeat both single-line false sharing and L2 adjacent-line spatial prefetchers.
  - `HardwareProfile::detect()` probes logical CPUs (`std::thread::available_parallelism()`), Linux sysfs L1d/L2/coherency line sizes (zero `unsafe`, portable fallbacks elsewhere), and runtime ISA features (`popcnt`, `avx2`, `neon`).
  - `TuningConfig::from_hardware(&hw)` derives L1d-resident chunk sizes, Bloom block widths, and single-thread break-even thresholds; `aevum-cli bench --sweep` empirically benchmarks combinations on the host.
- **Data-Oriented Design (SoA):**
  - `PayeeDirectorySoa` stores `addresses: Vec<[u8; 20]>`, `edge_keys: Vec<u64>`, and `commitments: Vec<[u8; 32]>` contiguously.
  - Packing `addr[0..4] || addr[16..20]` into one `u64` fits 8-16 known contacts per cache line for auto-vectorizable lookalike address-poisoning scans.
  - `VestingBatchSoa` and `PayrollBatchSoa` stream flat primitive columns with zero inner-loop heap allocations.
- **Branchless SWAR & Constant-Time Primitives (`aevum-core::branchless`):**
  - `ascii_to_nibble` & `decode_hex_fixed` decode hex with zero data-dependent branches.
  - `matching_edge_nibbles` collapses 16 edge nibbles in parallel via SWAR bitmasks + hardware `count_ones()`.
  - `ct_eq_32` compares 32-byte CoP commitments in constant time (`core::hint::black_box`).
  - `vested_micro_units_branchless` computes cliff-gated linear vesting with overflow-safe `u128` mul-div.
- **Zero-`PhantomData` Witness Pipeline (`aevum-core::pipeline`):**
  ```text
  DraftPayment --[verify(&impl PayeeVerifier)]--> VerifiedPayment
                                                        |
                                   [authorize(&impl GuardrailPolicy)]
                                                        v
                                                AuthorizedPayment
                                                        |
                                   [settle(&impl SettlementStrategy)]
                                                        v
                                                  SettledPayment (non-optional [u8; 32] tx_hash)
  ```
  Each stage carries only fields that exist in that stage (zero `PhantomData`, zero dead `Option` fields).

## 2. Web & Smart Contract Security Boundaries
- **Axum BFF (`aevum-web`):** Enforces `Content-Security-Policy`, `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, 512 KiB body limits, and strict allow-list validation; binds `127.0.0.1:8080` by default.
- **Frontend (`web/`):** Strictly uses `document.createElement`, `textContent`, `setAttribute`, `appendChild`, and `replaceChildren()` (zero `innerHTML`, `eval`, or client-side secret storage).
- **On-Chain (`AevumCoPVault.sol`):** CEI pattern, reentrancy guard, exact CoP commitment enforcement on escrow, batch payroll, and vesting streams.
