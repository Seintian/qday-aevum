#!/usr/bin/env bash
# Fast, zero-token local secret and PII scanner.
# Uses gitleaks when installed and always enforces built-in high-signal regex checks.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if command -v betterleaks >/dev/null 2>&1; then
  betterleaks git --staged --no-banner --redact
  printf '[PASS] betterleaks (staged)\n'
elif [ -x "$HOME/.local/bin/betterleaks" ]; then
  "$HOME/.local/bin/betterleaks" git --staged --no-banner --redact
  printf '[PASS] betterleaks (staged)\n'
elif command -v gitleaks >/dev/null 2>&1; then
  gitleaks protect --staged --no-banner --redact
  printf '[PASS] gitleaks (staged)\n'
fi

# Built-in offline check across all tracked + staged files (excludes this scanner itself)
pattern='(BEGIN [A-Z ]*PRIVATE KEY|gho_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|sk-[A-Za-z0-9]{24,}|/home/[a-zA-Z0-9._-]+/|/Users/[a-zA-Z0-9._-]+/|C:\\\\Users\\\\)'

matches="$(git grep -n -I -E "$pattern" -- . ':!scripts/secret-scan.sh' || true)"
if [ -n "$matches" ]; then
  printf '[FAIL] secret-scan detected potential secret or local PII:\n%s\n' "$matches" >&2
  exit 1
fi

printf '[PASS] secret-scan (built-in)\n'
