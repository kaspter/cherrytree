#!/usr/bin/env bash
# T4.1/T4.4 headless shell smoke test.
#
# Builds the `ct-ui` binary, starts the main window under Xvfb (or the current
# DISPLAY), keeps the process alive for CT_UI_SMOKE_SECONDS, verifies it did
# not exit early, then terminates the whole process group. Exit code 0 means
# the shell booted and stayed alive; any early exit or build failure is non-zero.
#
# Environment:
#   CT_UI_SMOKE_SECONDS   alive time, default 3 (clamped to 1..60).
#   CT_UI_X_DISPLAY       Xvfb display, default :99.
#   CT_UI_DOCUMENT        optional document path passed to the binary.
#   CT_CONFIG_PATH        optional config.cfg passed to the binary.
#   CT_UI_SMOKE_SCREENSHOT optional path for an Xvfb screenshot (best effort).
#
# Shared build settings come from scripts/m4-env.sh when present so every M4
# worker uses the same target dir / RUSTFLAGS / job count.

set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$CRATE_DIR/../.." && pwd)"

if [ -f "$REPO_DIR/scripts/m4-env.sh" ]; then
    # shellcheck disable=SC1091
    . "$REPO_DIR/scripts/m4-env.sh"
fi

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/home/user/Doubao/chats/38461984709403650/cherrytree/spikes/gpui_linux/target}"
SMOKE_SECONDS="${CT_UI_SMOKE_SECONDS:-3}"
case "$SMOKE_SECONDS" in (*[!0-9]*|'') SMOKE_SECONDS=3 ;; esac
if [ "$SMOKE_SECONDS" -lt 1 ]; then SMOKE_SECONDS=1; fi
if [ "$SMOKE_SECONDS" -gt 60 ]; then SMOKE_SECONDS=60; fi
DEADLINE_SECONDS=$((SMOKE_SECONDS + 15))
X_DISPLAY="${CT_UI_X_DISPLAY:-:99}"
SMOKE_DOCUMENT="${1:-${CT_UI_DOCUMENT:-}}"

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

APP_PID=""
XVFB_PID=""

kill_group() {
    local pid="$1"
    if [ -n "$pid" ]; then
        kill -TERM "-$pid" 2>/dev/null || true
        sleep 0.5
        kill -KILL "-$pid" 2>/dev/null || true
    fi
}

cleanup() {
    kill_group "$APP_PID"
    kill_group "$XVFB_PID"
}
trap cleanup EXIT INT TERM

if [ -z "${DISPLAY:-}" ]; then
    # Own process group per child so cleanup can kill the whole group.
    set -m
    Xvfb "$X_DISPLAY" -screen 0 1280x900x24 -ac >/tmp/ct-ui-xvfb.log 2>&1 &
    XVFB_PID=$!
    set +m
    export DISPLAY="$X_DISPLAY"
    echo "[smoke] started Xvfb $X_DISPLAY (pgid $XVFB_PID)"
fi

echo "[smoke] launching $BIN ${SMOKE_DOCUMENT:-<empty>} (alive ${SMOKE_SECONDS}s, deadline ${DEADLINE_SECONDS}s)"
set -m
if [ -n "$SMOKE_DOCUMENT" ]; then
    timeout --kill-after=3s "${DEADLINE_SECONDS}s" "$BIN" "$SMOKE_DOCUMENT" >/tmp/ct-ui-smoke.log 2>&1 &
else
    timeout --kill-after=3s "${DEADLINE_SECONDS}s" "$BIN" >/tmp/ct-ui-smoke.log 2>&1 &
fi
APP_PID=$!
set +m

if [ -n "${CT_UI_SMOKE_SCREENSHOT:-}" ]; then
    sleep "$SMOKE_SECONDS"
    if command -v import >/dev/null 2>&1; then
        import -display "$DISPLAY" -window root "$CT_UI_SMOKE_SCREENSHOT" 2>/dev/null || true
    elif command -v xwd >/dev/null 2>&1 && command -v convert >/dev/null 2>&1; then
        xwd -display "$DISPLAY" -root -out /tmp/ct-ui-smoke.xwd 2>/dev/null &&
            convert /tmp/ct-ui-smoke.xwd "$CT_UI_SMOKE_SCREENSHOT" 2>/dev/null || true
    fi
else
    sleep "$SMOKE_SECONDS"
fi

if kill -0 "$APP_PID" 2>/dev/null; then
    echo "[smoke] process alive after ${SMOKE_SECONDS}s: OK"
    exit 0
fi

wait "$APP_PID"
CODE=$?
echo "[smoke] process exited early with code $CODE" >&2
exit 1
