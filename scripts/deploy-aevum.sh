#!/usr/bin/env bash
# Deploy & verify AevumCoPVault on QDay Aevum Testnet (Chain ID 44005) via Foundry + Blockscout.
# Requires a dedicated BURNER wallet private key in AEVUM_PRIVATE_KEY (never use a mainnet wallet!).
set -euo pipefail

: "${AEVUM_PRIVATE_KEY:?Set AEVUM_PRIVATE_KEY to a burner wallet funded with tQDAY from https://faucet.qday.info/en}"

RPC_URL="${AEVUM_RPC_URL:-https://rpc-test.qday.info}"
VERIFIER_URL="${AEVUM_VERIFIER_URL:-https://explorer-test.qday.info/api}"
TUSD8_ADDR="0x456569838f1d43009A91ebA4263147Afd7233483"

if ! command -v forge >/dev/null 2>&1; then
  echo "ERROR: Foundry (forge) not found. Install via https://getfoundry.sh" >&2
  exit 1
fi

cd "$(git rev-parse --show-toplevel)/contracts"

echo "Running Foundry test suite before broadcast..."
forge test -vv

echo "Deploying and verifying AevumCoPVault on QDay Aevum Testnet (Chain ID 44005)..."
forge create \
  --rpc-url "$RPC_URL" \
  --private-key "$AEVUM_PRIVATE_KEY" \
  --broadcast \
  --verify \
  --verifier blockscout \
  --verifier-url "$VERIFIER_URL" \
  src/AevumCoPVault.sol:AevumCoPVault \
  --constructor-args "$TUSD8_ADDR"
