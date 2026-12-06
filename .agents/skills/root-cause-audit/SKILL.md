---
name: root-cause-audit
description: >-
  Use this skill multiple times during every iteration of changes to audit all failure
  points, eliminate workarounds, and fix errors directly at their root cause.
---

# Root-Cause Error Audit

## Rules
- **No Workarounds:** Never suppress lints, retry blindly, default away invalid states, or coerce errors into strings to "make it pass."
- **Exhaustive Failure Modeling:** Every fallible boundary (arithmetic, parsing, RPC, signing, policy checks, IO) must map to a dedicated typed error variant with clear context.

## Multi-Pass Verification Loop (Run at Least Twice per Iteration)
1. **Pass 1 — Static & Boundary Scan:**
   - Inspect all newly written or modified functions for: integer overflow/underflow, truncation/casts (`as`), empty inputs, partial state mutations on error, and ignored `Result`/`Option` values.
   - Run `cargo clippy --workspace --all-targets -- -D warnings`.
2. **Pass 2 — Edge-Case & Failure-Path Tests:**
   - Write targeted unit tests for every error variant and boundary value (`0`, `u128::MAX`, malformed hex/address, policy rejection, transport failure).
   - Run `cargo nextest run --workspace` (or `cargo test --workspace`).
3. **Pass 3 — Root-Cause Confirmation:**
   - For any test failure or warning, trace the full call chain to the originating invariant violation, fix the invariant itself, and re-run the full gate.
