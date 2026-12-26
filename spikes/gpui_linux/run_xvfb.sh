#!/usr/bin/env bash
# Build the GPUI Linux spike, run it under an isolated Xvfb display, and
# optionally capture a screenshot: spikes/gpui_linux/run_xvfb.sh <screenshot.png>
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
SHOT="${1:-}"
WAIT="${GPUI_SPIKE_WAIT:-6}"
DISP_NUM="${GPUI_SPIKE_DISPLAY:-98}"
cargo build --locked --manifest-path "$HERE/Cargo.toml"
LOG="$(mktemp)"
Xvfb ":$DISP_NUM" -screen 0 1280x800x24 >"$LOG" 2>&1 &
XVFB_PID=$!
APP_PID=""
cleanup() {
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
  kill "$XVFB_PID" 2>/dev/null || true
  rm -f "$LOG"
}
trap cleanup EXIT
sleep 1
if ! kill -0 "$XVFB_PID" 2>/dev/null; then cat "$LOG" >&2; exit 1; fi
DISPLAY=":$DISP_NUM" "$HERE/target/debug/gpui-linux-spike" &
APP_PID=$!
sleep "$WAIT"
if ! kill -0 "$APP_PID" 2>/dev/null; then
  echo "gpui-linux-spike exited before ${WAIT}s" >&2
  wait "$APP_PID" || true
  exit 1
fi
if [ -n "$SHOT" ]; then
  import -display ":$DISP_NUM" -window root "$SHOT"
fi
echo "OK: gpui-linux-spike alive under Xvfb :$DISP_NUM${SHOT:+; screenshot saved to $SHOT}"
