---
name: research-and-vet
description: >-
  Use this skill before implementing non-trivial designs or integrating any third-party
  crate/API to consult authoritative Web sources and exhaustively test integrations first.
---

# Research & Third-Party Vetting Protocol

## 1. Authoritative Web Research
Before finalizing non-trivial architecture, cryptography, EVM/EIP (`ERC-4337`, `ERC-8004`, `x402`), or concurrency decisions:
1. Search for primary specifications (EIPs, NIST FIPS like ML-DSA-65 / FIPS 204, RFCs), peer-reviewed papers, and reputable engineering discussions (Rust internals, Alloy/Foundry docs, security audits).
2. Record key citations and architectural trade-offs in `docs/ARCHITECTURE.md`.

## 2. Exhaustive Third-Party Crate Vetting
Never add a third-party crate directly into production code without completing all steps:
1. **License & Security Check:** Confirm license is compatible with `Apache-2.0` (see `deny.toml`) and check maintenance health & RustSec advisories.
2. **Isolated Verification:** Write a minimal integration test exercising exact API contracts, error cases, and edge inputs of the crate.
3. **Gate Verification:** Run:
   - `cargo deny check`
   - `cargo audit`
   - `cargo machete`
   - `cargo test --workspace`
4. Only after all checks pass cleanly, integrate the crate behind an internal Strategy/adapter boundary so the core domain remains decoupled.
