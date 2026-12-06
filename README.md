# qday-aevum

Idiomatic, zero-`unsafe`, zero-panic Rust workspace for the **QDay Aevum Builder Challenge #1** (`tUSD8` stablecoin payments and agentic guardrails on the QDay Aevum Testnet, Chain ID `44005`).

## Quick Start

```bash
# 1. Run the deterministic local quality gate (fmt, clippy, test, doc, machete)
./scripts/check-all.sh

# 2. Run the CLI smoke binary
cargo run -p aevum-cli

# 3. (Optional) Bootstrap the full modern Cargo toolbelt via cargo-binstall
./scripts/bootstrap-tools.sh
```

## Workspace Structure

```text
qday-aevum/
├── AGENTS.md                 # Always-on workspace engineering rules
├── .agents/                  # Antigravity skills & lifecycle hooks
│   ├── hooks.json
│   ├── hooks/                # PreToolUse, PostToolUse, Stop guards
│   └── skills/               # Atomic commit, remodularize, root-cause, research, docs, SLURM, cargo gate
├── .githooks/                # Local Git hooks (commit-msg, pre-commit, pre-push)
├── .github/workflows/ci.yml  # GitHub Actions CI quality & security pipeline
├── crates/
│   ├── aevum-core/           # Domain primitives, Type-State pipeline, Strategy traits
│   └── aevum-cli/            # Thin CLI entrypoint
├── docs/
│   ├── HACKATHON_CONTEXT.md  # Full QDay Aevum Builder Challenge #1 dossier & eligibility
│   ├── ARCHITECTURE.md       # SE patterns, invariants, and module design
│   └── CARGO_TOOLING.md      # Cargo ecosystem tooling reference
└── scripts/
    ├── check-all.sh          # Deterministic token-efficient local gate
    └── bootstrap-tools.sh    # One-shot cargo-binstall setup
```

## Engineering Invariants

- **Strict Safe Rust:** `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `indexing_slicing = "deny"`.
- **Advanced SE Patterns:** Type-State pipelines (`Draft -> Authorized -> Settled`), Strategy traits (`GuardrailPolicy`, `SettlementStrategy`), Farm task parallelism, and platform-agnostic hardware-accelerated abstractions.
- **Documentation Parity:** `missing_docs = "deny"` and `RUSTDOCFLAGS="-D warnings"` enforced on every commit.
- **License Compliance:** Licensed under **Apache-2.0** (meeting the hackathon's permissive open-source requirement while preserving attribution and patent grants), enforced across all dependencies via `deny.toml`.
