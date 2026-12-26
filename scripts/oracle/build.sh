#!/usr/bin/env bash
# Reproducibly build the upstream CherryTree C++ oracle on Ubuntu 22.04.
# Output: out/oracle-src/build/cherrytree, build log: out/oracle-build.log
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
UPSTREAM_COMMIT="1d4923ea0997987979b201077e1e514940441ac6" # giuspen/cherrytree master 2026-12-24, v1.7.4
SRC="out/oracle-src"
LOG="out/oracle-build.log"
mkdir -p out

DEPS=(
  build-essential cmake ninja-build libgtkmm-3.0-dev libgtksourceview-4-dev
  libxml++2.6-dev libsqlite3-dev gettext libgspell-1-dev libcurl4-openssl-dev
  libuchardet-dev libfribidi-dev libvte-2.91-dev libfmt-dev libspdlog-dev
  file libxml2-utils webp-pixbuf-loader xvfb
)
MISSING=()
for p in gtkmm-3.0 gtksourceview-4 libxml++-2.6 gspell-1 vte-2.91 fmt spdlog; do
  pkg-config --exists "$p" || MISSING+=("$p")
done
if [ "${#MISSING[@]}" -gt 0 ]; then
  echo "missing pkg-config modules: ${MISSING[*]}" >&2
  echo "install on Ubuntu 22.04: sudo apt-get install -y ${DEPS[*]}" >&2
  exit 1
fi

if [ ! -d "$SRC/src/ct" ]; then
  rm -rf "$SRC"
  mkdir -p "$SRC"
  git archive "$UPSTREAM_COMMIT" | tar -x -C "$SRC"
fi
cd "$SRC"
./build.sh release notest > "../oracle-build.log" 2>&1
cd "$ROOT"
test -x "$SRC/build/cherrytree"
"$SRC/build/cherrytree" --version 2>&1 | grep -q "CherryTree 1.7.4"
echo "oracle built: $SRC/build/cherrytree (log: $LOG)"
