#!/usr/bin/env bash
# Fully autonomous Option B Demo Video Pipeline:
# 1. Starts live aevum-web on 127.0.0.1:18088
# 2. Captures 1080p Retina screenshots via Playwright
# 3. Synthesizes neural voiceover + exact frame timeline via edge-tts + ffprobe
# 4. Renders animated 1080p H.264 MP4 via Remotion
set -euo pipefail

DEMO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$DEMO_DIR/.." && pwd)"
PORT="${DEMO_PORT:-18088}"
WEB_PID=""

cleanup() {
  [ -n "$WEB_PID" ] && kill "$WEB_PID" 2>/dev/null || true
}
trap cleanup EXIT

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
echo "2. Capturing live UI screenshots with Playwright..."
DEMO_BASE_URL="http://127.0.0.1:${PORT}" node scripts/capture.mjs

echo "3. Generating neural voiceover + timeline with edge-tts..."
.venv/bin/python scripts/tts.py

echo "4. Rendering animated 1080p MP4 with Remotion..."
mkdir -p out
npm run render

echo "=== DEMO VIDEO READY: ${DEMO_DIR}/out/aevum-cop-demo.mp4 ==="
ls -lh "${DEMO_DIR}/out/aevum-cop-demo.mp4"
