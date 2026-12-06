#!/usr/bin/env bash
# End-to-end full-stack verification on a local Foundry Anvil node (Chain ID 44005)
# paired with the AevumCoP Axum web server. Runs strictly on 127.0.0.1 and cleans up on exit.
set -euo pipefail

export PATH="$HOME/.foundry/bin:$PATH"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANVIL_PORT="${ANVIL_PORT:-18545}"
WEB_PORT="${WEB_PORT:-18080}"
RPC="http://127.0.0.1:${ANVIL_PORT}"
WEB="http://127.0.0.1:${WEB_PORT}"

# Standard deterministic Anvil test accounts (NEVER used on mainnet)
EMPLOYER_PK="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"
EMPLOYER_ADDR="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"
ALICE_PK="0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d"
ALICE_ADDR="0x70997970C51812dc3A010C7d01b50e0d17dc79C8"
SPOOF_ADDR="0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC"

ANVIL_PID=""
WEB_PID=""
cleanup() {
  [ -n "$WEB_PID" ] && kill "$WEB_PID" 2>/dev/null || true
  [ -n "$ANVIL_PID" ] && kill "$ANVIL_PID" 2>/dev/null || true
}
trap cleanup EXIT

echo "1. Starting local Anvil (Chain ID 44005) on ${RPC}..."
anvil --host 127.0.0.1 --port "$ANVIL_PORT" --chain-id 44005 --silent &
ANVIL_PID=$!
sleep 1

CHAIN_ID="$(cast chain-id --rpc-url "$RPC")"
echo "   Connected to Anvil chain_id=${CHAIN_ID}"

cd "$ROOT/contracts"
echo "2. Deploying MockTUsd8 & AevumCoPVault..."
TUSD8_ADDR="$(forge create --rpc-url "$RPC" --private-key "$EMPLOYER_PK" --broadcast test/AevumCoPVault.t.sol:MockTUsd8 --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["deployedTo"])')"
VAULT_ADDR="$(forge create --rpc-url "$RPC" --private-key "$EMPLOYER_PK" --broadcast --json src/AevumCoPVault.sol:AevumCoPVault --constructor-args "$TUSD8_ADDR" | python3 -c 'import json,sys; print(json.load(sys.stdin)["deployedTo"])')"
echo "   MockTUsd8    = ${TUSD8_ADDR}"
echo "   AevumCoPVault= ${VAULT_ADDR}"

echo "3. Minting 50 tUSD8 to Employer and registering Alice CoP commitment..."
ALICE_COMMIT="$(cast keccak "alice treasury ltd:qday-2026")"
ALICE_HANDLE="$(cast keccak "alice")"
cast send --rpc-url "$RPC" --private-key "$EMPLOYER_PK" "$TUSD8_ADDR" "mint(address,uint256)" "$EMPLOYER_ADDR" 50000000 >/dev/null
cast send --rpc-url "$RPC" --private-key "$ALICE_PK" "$VAULT_ADDR" "registerPayee(bytes32,bytes32)" "$ALICE_COMMIT" "$ALICE_HANDLE" >/dev/null
cast send --rpc-url "$RPC" --private-key "$EMPLOYER_PK" "$TUSD8_ADDR" "approve(address,uint256)" "$VAULT_ADDR" 50000000 >/dev/null

echo "4. Executing CoP-guarded escrow payment (1.5 tUSD8) -> claim..."
NOW_TS="$(cast block latest --rpc-url "$RPC" --field timestamp)"
EXPIRY_TS="$((NOW_TS + 3600))"
cast send --rpc-url "$RPC" --private-key "$EMPLOYER_PK" "$VAULT_ADDR" \
  "createGuardedPayment(address,uint256,bytes32,uint64)" "$ALICE_ADDR" 1500000 "$ALICE_COMMIT" "$EXPIRY_TS" >/dev/null
cast send --rpc-url "$RPC" --private-key "$ALICE_PK" "$VAULT_ADDR" "confirmAndClaim(uint256)" 0 >/dev/null
ALICE_BAL="$(cast call --rpc-url "$RPC" "$TUSD8_ADDR" "balanceOf(address)(uint256)" "$ALICE_ADDR")"
echo "   [PASS] Escrow claimed on-chain | Alice tUSD8 balance = ${ALICE_BAL} micro-units"

echo "5. Verifying poisoned/unregistered payee reverts on-chain..."
if cast call --rpc-url "$RPC" --from "$EMPLOYER_ADDR" "$VAULT_ADDR" \
  "createGuardedPayment(address,uint256,bytes32,uint64)" "$SPOOF_ADDR" 1000000 "$ALICE_COMMIT" "$EXPIRY_TS" >/dev/null 2>&1; then
  echo "   [FAIL] Expected revert for spoof address!" >&2
  exit 1
fi
echo "   [PASS] Spoof/unregistered payee reverted on-chain (PayeeNotVerified)"

echo "6. Executing atomic batchGuardedPay (2.0 tUSD8)..."
cast send --rpc-url "$RPC" --private-key "$EMPLOYER_PK" "$VAULT_ADDR" \
  "batchGuardedPay(address[],uint256[],bytes32[])" "[$ALICE_ADDR]" "[2000000]" "[$ALICE_COMMIT]" >/dev/null
ALICE_BAL="$(cast call --rpc-url "$RPC" "$TUSD8_ADDR" "balanceOf(address)(uint256)" "$ALICE_ADDR")"
echo "   [PASS] Batch settled on-chain  | Alice tUSD8 balance = ${ALICE_BAL} micro-units"

echo "7. Creating & claiming linear-cliff vesting stream (10.0 tUSD8)..."
START_TS="$((NOW_TS + 1))"
CLIFF_TS="$((NOW_TS + 51))"
END_TS="$((NOW_TS + 101))"
cast send --rpc-url "$RPC" --private-key "$EMPLOYER_PK" "$VAULT_ADDR" \
  "createStream(address,uint256,bytes32,uint64,uint64,uint64)" "$ALICE_ADDR" 10000000 "$ALICE_COMMIT" "$START_TS" "$CLIFF_TS" "$END_TS" >/dev/null
cast rpc --rpc-url "$RPC" evm_increaseTime 60 >/dev/null
cast rpc --rpc-url "$RPC" evm_mine >/dev/null
cast send --rpc-url "$RPC" --private-key "$ALICE_PK" "$VAULT_ADDR" "claimStream(uint256)" 0 >/dev/null
ALICE_BAL="$(cast call --rpc-url "$RPC" "$TUSD8_ADDR" "balanceOf(address)(uint256)" "$ALICE_ADDR")"
echo "   [PASS] Stream claimed on-chain | Alice tUSD8 balance = ${ALICE_BAL} micro-units"

echo "8. Starting Axum BFF (${WEB}) with AEVUM_VAULT_ADDRESS=${VAULT_ADDR}..."
cd "$ROOT"
BIND_ADDR="127.0.0.1:${WEB_PORT}" WEB_DIR="$ROOT/web" AEVUM_VAULT_ADDRESS="$VAULT_ADDR" \
  cargo run --release --quiet -p aevum-web &
WEB_PID=$!

for _ in $(seq 1 30); do
  if curl -fsS "${WEB}/api/health" >/dev/null 2>&1; then
    break
  fi
  sleep 0.5
done

HEALTH_RES="$(curl -fsS "${WEB}/api/health")"
COP_RES="$(curl -fsS -X POST "${WEB}/api/cop/verify" -H 'Content-Type: application/json' -d '{"address":"0x12345678ffffffffffffffffffffffffabcdef12","payee_name":"Alice Treasury Ltd"}')"
TX_RES="$(curl -fsS -X POST "${WEB}/api/tx/prepare" -H 'Content-Type: application/json' -d '{"action":"approve_tusd8","micro_units":1500000}')"

echo "   /api/health       -> ${HEALTH_RES}"
echo "   /api/cop/verify   -> ${COP_RES}"
echo "   /api/tx/prepare   -> ${TX_RES}"
echo "=== FULL-STACK LOCAL E2E PASSED ==="
