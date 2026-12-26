#!/usr/bin/env bash
# Run the upstream CherryTree oracle CLI.
# Usage: scripts/oracle/cherrytree.sh <cherrytree CLI args...>
# The binary is built by scripts/oracle/build.sh into out/oracle-src/build/cherrytree.
# Override the binary path with CT_ORACLE_BIN=/path/to/cherrytree.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${CT_ORACLE_BIN:-$ROOT/out/oracle-src/build/cherrytree}"
if [ ! -x "$BIN" ]; then
  echo "oracle binary not found: $BIN" >&2
  echo "build it first with: bash scripts/oracle/build.sh" >&2
  exit 127
fi
if [ -z "${DISPLAY:-}" ] && command -v xvfb-run >/dev/null 2>&1; then
  exec xvfb-run -a "$BIN" "$@"
fi
exec "$BIN" "$@"
