#!/usr/bin/env bash
# Fully autonomous Option B Demo Video Pipeline (clean rebuild from scratch):
# 1. Starts live aevum-web on 127.0.0.1:18088
# 2. Captures 5 distinct, focused Retina UI views via Playwright
# 3. Synthesizes conversational voiceover + frame timeline via edge-tts + ffprobe
# 4. Renders animated 1080p H.264 + MP3 MP4 via Remotion
set -euo pipefail

DEMO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$DEMO_DIR/.." && pwd)"
PORT="${DEMO_PORT:-18088}"
WALLET="${DEMO_WALLET_ADDRESS:-0x354CfCA9319C3E79B0860E53532e3522c1AAEf82}"
WEB_PID=""

cleanup() {
  [ -n "$WEB_PID" ] && kill "$WEB_PID" 2>/dev/null || true
}
trap cleanup EXIT

rm -rf "${DEMO_DIR}/out" "${DEMO_DIR}/public/shots" "${DEMO_DIR}/public/audio"
mkdir -p "${DEMO_DIR}/out"

echo "1. Starting aevum-web on 127.0.0.1:${PORT}..."
cd "$ROOT"
BIND_ADDR="127.0.0.1:${PORT}" WEB_DIR="$ROOT/web" \
  AEVUM_VAULT_ADDRESS="${AEVUM_VAULT_ADDRESS:-0x0000000000000000000000000000000000000001}" \
  cargo run --release --quiet -p aevum-web &
WEB_PID=$!

for _ in $(seq 1 30); do
  curl -fsS "http://127.0.0.1:${PORT}/api/health" >/dev/null 2>&1 && break
  sleep 0.5
done

cd "$DEMO_DIR"
echo "2. Capturing 5 distinct focused UI views with Playwright (wallet=${WALLET})..."
DEMO_BASE_URL="http://127.0.0.1:${PORT}" DEMO_WALLET_ADDRESS="$WALLET" node scripts/capture.mjs

echo "3. Generating natural conversational voiceover + timeline with edge-tts..."
.venv/bin/python scripts/tts.py

echo "4. Rendering animated 1080p H.264 + MP3 MP4 with Remotion..."
npm run render

echo "=== STREAM CODECS ==="
ffprobe -v error -show_entries stream=codec_type,codec_name,width,height -of default=noprint_wrappers=1 "${DEMO_DIR}/out/aevum-cop-demo.mp4"
echo "=== DEMO VIDEO READY: ${DEMO_DIR}/out/aevum-cop-demo.mp4 ==="
ls -lh "${DEMO_DIR}/out/aevum-cop-demo.mp4"
