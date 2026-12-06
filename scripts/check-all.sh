#!/usr/bin/env bash
# Deterministic, token-efficient local quality gate for qday-aevum.
set -euo pipefail

mode="${1:---fast}"
root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$root"

run_step() {
  local label="$1"
  shift
  local log
  log="$(mktemp)"
  if "$@" >"$log" 2>&1; then
    printf '[PASS] %s\n' "$label"
    rm -f "$log"
  else
    local rc=$?
    printf '[FAIL] %s (exit %d)\n' "$label" "$rc" >&2
    tail -n 40 "$log" >&2
    rm -f "$log"
    exit "$rc"
  fi
}

has_cargo_subcmd() {
  cargo --list 2>/dev/null | awk '{print $1}' | grep -Fxq "$1"
}

run_step "cargo fmt" cargo fmt --all -- --check
run_step "cargo clippy" cargo clippy --workspace --all-targets -- -D warnings

if has_cargo_subcmd nextest; then
  run_step "cargo nextest" cargo nextest run --workspace --no-fail-fast
else
  run_step "cargo test" cargo test --workspace --quiet
fi
run_step "cargo doctest" cargo test --workspace --doc --quiet
run_step "cargo doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet

if has_cargo_subcmd machete; then
  run_step "cargo machete" cargo machete
fi

if [[ "$mode" == "--full" ]]; then
  if has_cargo_subcmd deny; then
    run_step "cargo deny" cargo deny check --offline || echo "[WARN] cargo deny offline check skipped (no cached DB)"
  fi
  if has_cargo_subcmd audit; then
    run_step "cargo audit" cargo audit --no-fetch || echo "[WARN] cargo audit offline check skipped (no cached DB)"
  fi
fi
