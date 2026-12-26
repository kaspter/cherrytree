#!/usr/bin/env bash
# Local quality gate for the RustCT workspace: bash scripts/check.sh
# Runs fmt, dependency-boundary guards, unsafe-code guards, clippy and tests.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
export PATH="$HOME/.cargo/bin:$PATH"

echo "[check] dependency guard (gpui only in ct-editor/ct-ui; ct-core stays IO/GUI/time free)"
python3 - <<'PY'
import pathlib, re, sys, tomllib

root = pathlib.Path(".")
ws = tomllib.load(open("Cargo.toml", "rb"))
members = ws.get("workspace", {}).get("members", [])
allowed_gpui = {"crates/ct-editor", "crates/ct-ui"}
forbidden_core = {"rusqlite", "quick-xml", "gpui", "gpui-kit", "gpui-rich"}
errors = []

def all_deps(ct):
    out = {}
    for key in ("dependencies", "dev-dependencies", "build-dependencies"):
        out.update(ct.get(key, {}) or {})
    for tgt in (ct.get("target") or {}).values():
        for key in ("dependencies", "dev-dependencies", "build-dependencies"):
            out.update((tgt or {}).get(key, {}) or {})
    return out

for m in members:
    manifest = root / m / "Cargo.toml"
    if not manifest.is_file():
        errors.append(f"missing member manifest {manifest}")
        continue
    ct = tomllib.load(open(manifest, "rb"))
    for name in all_deps(ct):
        if name == "gpui" or name.startswith("gpui-"):
            if m not in allowed_gpui:
                errors.append(f"gpui dependency '{name}' is not allowed in {m} (only ct-editor/ct-ui)")
        if m == "crates/ct-core" and name in forbidden_core:
            errors.append(f"ct-core must stay free of IO/GUI crates, found dependency '{name}'")

def strip_rust(text: str) -> str:
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth += 1; i += 2
                elif text.startswith("*/", i):
                    depth -= 1; i += 2
                else:
                    i += 1
            continue
        if c == "r" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            j = i + 1
            hashes = 0
            while j < n and text[j] == "#":
                hashes += 1; j += 1
            if j < n and text[j] == '"':
                j += 1
                end = '"' + "#" * hashes
                k = text.find(end, j)
                i = n if k == -1 else k + len(end)
                continue
        if c == '"':
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                elif text[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
            continue
        if c == "'":
            # char literal only when it looks like one; lifetimes start with an identifier
            m = re.match(r"'(?:\\.|[^'\\])'", text[i:])
            if m:
                i += m.end()
                continue
        out.append(c)
        i += 1
    return "".join(out)

core_dirs = [root / "crates/ct-core"]
for d in core_dirs:
    for f in sorted(d.rglob("*.rs")):
        code = strip_rust(f.read_text(encoding="utf-8", errors="replace"))
        for pat, label in [
            (r"\bstd::fs\b", "filesystem IO"),
            (r"\bstd::time\b|\bSystemTime\b|\bInstant\b", "system time"),
            (r"\bstd::process\b|\bCommand::new\b", "process spawn"),
            (r"\bstd::net\b", "network"),
            (r"\bFile::", "filesystem IO"),
        ]:
            if re.search(pat, code):
                errors.append(f"ct-core must stay free of {label}: {f}")

if errors:
    print("\n".join("ERROR: " + e for e in errors))
    sys.exit(1)
print("dependency guard OK")
PY

echo "[check] unsafe guard (forbid(unsafe_code) at every crate root; no unsafe anywhere)"
python3 - <<'PY'
import pathlib, re, sys, tomllib

root = pathlib.Path(".")
ws = tomllib.load(open("Cargo.toml", "rb"))
members = ws.get("workspace", {}).get("members", [])
forbid_re = re.compile(r"#!\s*\[\s*forbid\s*\(\s*unsafe_code\s*\)\s*\]")
errors = []

def strip_rust(text: str) -> str:
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth += 1; i += 2
                elif text.startswith("*/", i):
                    depth -= 1; i += 2
                else:
                    i += 1
            continue
        if c == "r" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            j = i + 1
            hashes = 0
            while j < n and text[j] == "#":
                hashes += 1; j += 1
            if j < n and text[j] == '"':
                j += 1
                end = '"' + "#" * hashes
                k = text.find(end, j)
                i = n if k == -1 else k + len(end)
                continue
        if c == '"':
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                elif text[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
            continue
        if c == "'":
            m = re.match(r"'(?:\\.|[^'\\])'", text[i:])
            if m:
                i += m.end()
                continue
        out.append(c)
        i += 1
    return "".join(out)

# crate root files (src/lib.rs, src/main.rs) and integration-style roots
for m in members:
    for rel in ("src/lib.rs", "src/main.rs"):
        p = root / m / rel
        if p.is_file() and not forbid_re.search(p.read_text(encoding="utf-8")):
            errors.append(f"missing #![forbid(unsafe_code)] in {p}")
    for sub in ("tests", "benches", "examples"):
        d = root / m / sub
        if d.is_dir():
            for p in sorted(d.glob("*.rs")):
                if not forbid_re.search(p.read_text(encoding="utf-8")):
                    errors.append(f"missing #![forbid(unsafe_code)] in {p}")

# scan every Rust file we own (including tests/benches/examples and xtask)
scan_roots = [root / m for m in members]
for r in scan_roots:
    for p in sorted(r.rglob("*.rs")):
        raw = p.read_text(encoding="utf-8", errors="replace")
        code = strip_rust(raw)
        if re.search(r"\bunsafe\b", code):
            errors.append(f"unsafe keyword is forbidden: {p}")
        if re.search(r"#\s*\[\s*no_mangle", raw):
            errors.append(f"#[no_mangle] is forbidden: {p}")

if errors:
    print("\n".join("ERROR: " + e for e in errors))
    sys.exit(1)
print("unsafe guard OK")
PY

echo "[check] cargo fmt --check"
cargo fmt --all --check

echo "[check] cargo clippy -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "[check] cargo test --workspace"
cargo test --workspace

echo "[check] all checks passed"
