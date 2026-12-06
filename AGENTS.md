---
description: Core engineering rules and invariants for the QDay Aevum Rust workspace.
---

# QDay Aevum Workspace Rules

## 1. Hackathon & Domain Context
- **Event:** QDay Aevum Builder Challenge #1 (`dorahacks.io/hackathon/qday/detail`), deadline **Dec 11, 2026 08:00 UTC**.
- **Target Chain:** QDay Aevum Testnet (`Chain ID 44005` / `0xABE5`, RPC `https://rpc-test.qday.info`, Explorer `https://explorer-test.qday.info`).
- **Asset:** `tUSD8` (`0x456569838f1d43009A91ebA4263147Afd7233483`, 6 decimals) + `tQDAY` gas.
- **License Mandate:** Apache-2.0 (permissive open-source required by challenge rules). All dependencies must pass `cargo deny check licenses`.
- **Full Dossier:** See `docs/HACKATHON_CONTEXT.md`.

## 2. Execution Style & Token Efficiency
- **Single-Agent Synchronous Flow:** Work synchronously from a single agent perspective. Do **not** spawn subagents unless explicitly requested by the user.
- **Token Efficiency:** Prefer syscalls, compact scripts (`scripts/check-all.sh`), and targeted file reads. Suppress verbose command output (`--quiet`, `tail`, exit codes) and inspect only the minimal diagnostic lines required.

## 3. Idiomatic Rust, Hardware Adaptivity & Architecture Invariants
- **Zero Unsafe / Zero Panics:** `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `indexing_slicing = "deny"`.
- **Root-Cause Error Handling:** Never apply workarounds or swallow errors. Trace every failure point to its root cause, model it with explicit typed errors, and re-verify multiple times per iteration (see `.agents/skills/root-cause-audit/SKILL.md`).
- **Platform-Agnostic Hardware Adaptivity:** All modules must adapt to whatever hardware they run on using compile-time target traits (`CachePadded<T>`), runtime topology/cache discovery (`HardwareProfile::detect()`), adaptive chunk sizing/break-even dispatch (`TuningConfig`), Data-Oriented SoA layouts, branchless SWAR kernels, and empirical parameter-sweep benchmarking (see `docs/ARCHITECTURE.md`).
- **Witness-Carrying Types (No Dead Fields):** Prefer distinct per-stage witness structs over generic `PhantomData` structs carrying dead `Option` fields.
- **Post-Iteration Re-Modularization:** After every iteration of changes, refactor into atomic symbols and cohesive modules respecting `clippy.toml` complexity thresholds (see `.agents/skills/rust-remodularize/SKILL.md`).

## 4. Research, Third-Party Vetting & Documentation
- **Research First:** When designing non-trivial algorithms, cryptography, EVM/x402/ERC-8004 flows, or concurrency patterns, consult papers, standards/RFCs/EIPs, and reputable technical discussions first.
- **Third-Party Vetting:** Exhaustively test every third-party crate/integration in isolation and run `cargo audit` + `cargo deny` before merging it into workspace manifests (see `.agents/skills/research-and-vet/SKILL.md`).
- **Mandatory Documentation Sync:** Documentation is never optional. Update `README.md`, `docs/`, and Rustdoc (`///` / `//!`) alongside every code iteration (see `.agents/skills/docs-sync/SKILL.md`).

## 5. Verification, SLURM Offloading & Atomic Commits
- **Local Gate Before Push:** Run `./scripts/check-all.sh` before every commit/push and before verifying CI/CD.
- **SLURM Offloading:** For compute-heavy builds, fuzzing, or benchmarks, offload to `ssh $SLURM_HOST` ONLY after checking `quota -v` (strict **21k soft inode limit** under `$HOME` — always place `CARGO_TARGET_DIR` and temp artifacts off `$HOME` and clean up; see `.agents/skills/slurm-offload/SKILL.md`).
- **Atomic Commits:** One logical concern per commit using Conventional Commits (`type(scope): concise summary <= 72 chars`). Never bypass `.githooks/` with `--no-verify`.
