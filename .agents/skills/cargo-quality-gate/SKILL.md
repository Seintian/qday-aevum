---
name: cargo-quality-gate
description: >-
  Use this skill to run the full Cargo quality, security, license, and test gate
  locally or bootstrap missing Cargo extensions via cargo-binstall.
---

# Cargo Quality Gate

## One-Command Deterministic Gate
Run `./scripts/check-all.sh` (token-efficient, concise summary output).

## Underlying Checks
1. **Formatting:** `cargo fmt --all -- --check`
2. **Strict Lints:** `cargo clippy --workspace --all-targets -- -D warnings`
3. **Tests:** `cargo nextest run --workspace` (falls back to `cargo test --workspace`) + `cargo test --workspace --doc`
4. **Rustdoc:** `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet`
5. **Unused Dependencies:** `cargo machete`
6. **Security & License Compliance:** `cargo deny check` and `cargo audit` (when online / advisory DB cached)
7. **Undefined Behavior Check (when applicable):** `cargo +nightly miri test`

## Bootstrapping Missing Tools
See `docs/CARGO_TOOLING.md` or run `./scripts/bootstrap-tools.sh` to install `cargo-binstall`, `cargo-nextest`, `cargo-llvm-cov`, `cargo-mutants`, `cargo-semver-checks`, and `bacon`.
