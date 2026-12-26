#!/usr/bin/env bash
# Fault-injection self-test for scripts/check.sh:
#   1) gpui dependency in ct-core must fail
#   2) an unsafe block must fail
#   3) a missing #![forbid(unsafe_code)] must fail
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
TMP="$(mktemp -d)"
BK="$TMP/backup"
mkdir -p "$BK"
cp crates/ct-core/Cargo.toml "$BK/ct-core.Cargo.toml"
cp crates/ct-core/src/lib.rs "$BK/ct-core.lib.rs"
trap 'cp "$BK/ct-core.Cargo.toml" crates/ct-core/Cargo.toml; cp "$BK/ct-core.lib.rs" crates/ct-core/src/lib.rs; rm -f crates/ct-core/src/unsafe_probe.rs; rm -rf "$TMP"' EXIT

expect_fail() {
  local name="$1" pattern="$2"
  set +e
  out="$(bash scripts/check.sh 2>&1)"
  rc=$?
  set -e
  if [ "$rc" -eq 0 ]; then
    echo "FAULT-INJECTION FAIL ($name): check.sh unexpectedly passed"
    exit 1
  fi
  if ! printf '%s\n' "$out" | grep -q "$pattern"; then
    echo "FAULT-INJECTION FAIL ($name): failure reason did not match '$pattern'"
    printf '%s\n' "$out" | tail -20
    exit 1
  fi
  echo "fault-injection OK ($name): check.sh failed as expected"
}

# 1) gpui dependency in ct-core
printf '\ngpui = "0.3.0"\n' >> crates/ct-core/Cargo.toml
expect_fail "gpui-in-ct-core" "gpui dependency"
cp "$BK/ct-core.Cargo.toml" crates/ct-core/Cargo.toml

# 2) unsafe block
cat > crates/ct-core/src/unsafe_probe.rs <<'RS'
pub fn probe() {
    unsafe {}
}
RS
expect_fail "unsafe-block" "unsafe keyword is forbidden"
rm -f crates/ct-core/src/unsafe_probe.rs

# 3) missing forbids
grep -v '^#!\[forbid(unsafe_code)\]' "$BK/ct-core.lib.rs" > crates/ct-core/src/lib.rs
expect_fail "missing-forbid" "missing #!\[forbid(unsafe_code)\]"
cp "$BK/ct-core.lib.rs" crates/ct-core/src/lib.rs

echo "all fault-injection checks passed"
