# Cargo Tooling Ecosystem

This repository integrates modern Cargo tooling for fast installation, strict linting, security/license governance, and deterministic testing.

| Tool | Purpose | Local Status / Usage |
| :--- | :--- | :--- |
| `cargo-fmt` | Canonical Rust formatting (`rustfmt.toml`) | Built-in (`cargo fmt --all -- --check`) |
| `cargo-clippy` | Strict workspace lints (`clippy.toml`, zero unsafe/unwrap/panic) | Built-in (`cargo xcheck`) |
| `cargo-machete` | Fast unused dependency detection | Installed (`cargo machete`) |
| `cargo-audit` | RustSec CVE vulnerability scanner against `Cargo.lock` | Installed (`cargo audit`) |
| `cargo-deny` | License (`Apache-2.0`/permissive), advisory, duplicate & source policy (`deny.toml`) | Installed (`cargo deny check`) |
| `cargo-miri` | Undefined behavior & memory-safety interpreter | Installed (`cargo +nightly miri test`) |
| `cargo-binstall` | Installs prebuilt release binaries for Cargo tools in seconds | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `cargo-nextest` | High-speed, process-isolated test runner (auto-detected by `scripts/check-all.sh`) | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `cargo-llvm-cov` | Source-based LLVM code coverage reports | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `cargo-mutants` | Mutation testing to verify tests actually catch logic bugs | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `cargo-semver-checks` | SemVer breakage detection for library crates | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `cargo-expand` | Macro expansion inspection | Bootstrap via `./scripts/bootstrap-tools.sh` |
| `bacon` | Background terminal code checker for tight dev loops | Bootstrap via `./scripts/bootstrap-tools.sh` |

## Local vs. SLURM Execution
- **Default (Local):** Run `./scripts/check-all.sh` (`--fast` for pre-commit, `--full` for pre-push).
- **Compute-Heavy (SLURM):** Follow `.agents/skills/slurm-offload/SKILL.md` for `ssh $SLURM_HOST`, always verifying `quota -v` (< 21k soft inodes under `$HOME`) and pointing `CARGO_TARGET_DIR` / `CARGO_HOME` to scratch/tmp.
