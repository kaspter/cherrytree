#!/usr/bin/env bash
# T4.1 headless shell smoke test.
#
# Builds the `ct-ui` binary, starts the main window under Xvfb (or the current
# DISPLAY), keeps the process alive for CT_UI_SMOKE_SECONDS, verifies it did
# not exit early, then terminates it. Exit code 0 means the shell booted and
# stayed alive; any early exit or build failure is non-zero.
#
# Environment:
#   CARGO_TARGET_DIR      reused shared GPUI build cache (T0.3 target).
#   CT_UI_SMOKE_SECONDS   alive time, default 3.
#   CT_UI_X_DISPLAY       Xvfb display, default :99.
#   CT_CONFIG_PATH        optional config.cfg passed to the binary.

set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$CRATE_DIR/../.." && pwd)"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/home/user/Doubao/chats/38461984709403650/cherrytree/spikes/gpui_linux/target}"
SMOKE_SECONDS="${CT_UI_SMOKE_SECONDS:-3}"
X_DISPLAY="${CT_UI_X_DISPLAY:-:99}"

echo "[smoke] repo: $REPO_DIR"
echo "[smoke] target: $CARGO_TARGET_DIR"

cd "$REPO_DIR" || exit 1

cargo build --offline --locked -p ct-ui || {
    echo "[smoke] build failed" >&2
    exit 1
}

BIN="$CARGO_TARGET_DIR/debug/ct-ui"
if [ ! -x "$BIN" ]; then
    echo "[smoke] binary not found at $BIN" >&2
    exit 1
fi

XVFB_PID=""
if [ -z "${DISPLAY:-}" ]; then
    Xvfb "$X_DISPLAY" -screen 0 1280x900x24 -ac >/tmp/ct-ui-xvfb.log 2>&1 &
    XVFB_PID=$!
    export DISPLAY="$X_DISPLAY"
    echo "[smoke] started Xvfb $X_DISPLAY (pid $XVFB_PID)"
fi

cleanup() {
    if [ -n "${APP_PID:-}" ] && kill -0 "$APP_PID" 2>/dev/null; then
        kill "$APP_PID" 2>/dev/null
        wait "$APP_PID" 2>/dev/null
    fi
    if [ -n "$XVFB_PID" ]; then
        kill "$XVFB_PID" 2>/dev/null
    fi
}
trap cleanup EXIT

echo "[smoke] launching $BIN (alive ${SMOKE_SECONDS}s)"
CT_CONFIG_PATH="${CT_CONFIG_PATH:-}" "$BIN" &
APP_PID=$!

sleep "$SMOKE_SECONDS"

if kill -0 "$APP_PID" 2>/dev/null; then
    echo "[smoke] process alive after ${SMOKE_SECONDS}s: OK"
    exit 0
fi

wait "$APP_PID"
CODE=$?
echo "[smoke] process exited early with code $CODE" >&2
exit 1
