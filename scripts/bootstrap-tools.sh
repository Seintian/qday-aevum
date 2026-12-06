#!/usr/bin/env bash
# Bootstrap modern Cargo tooling via cargo-binstall (fast prebuilt binaries).
set -euo pipefail

if ! command -v cargo-binstall >/dev/null 2>&1; then
  echo "Installing cargo-binstall..."
  curl -L --proto '=https' --tlsv1.2 -sSf \
    https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
fi

tools=(
  cargo-nextest
  cargo-audit
  cargo-deny
  cargo-machete
  cargo-llvm-cov
  cargo-mutants
  cargo-semver-checks
  cargo-expand
  bacon
)

echo "Installing Cargo toolbelt via cargo-binstall..."
cargo binstall --no-confirm "${tools[@]}"
echo "Done."
