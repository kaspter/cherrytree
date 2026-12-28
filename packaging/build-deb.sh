#!/usr/bin/env bash
# T6.7 manual .deb packaging for the ct-ui Rust reimplementation.
#
# Consumes an already built ct-ui binary (release preferred, debug accepted as a
# documented downgrade). This script never compiles Rust, never fetches anything
# from the network, and adds no third-party packaging tool.
#
# Usage:
#   CT_BIN=/path/to/ct-ui packaging/build-deb.sh [--bin /path/to/ct-ui] [--out out/cherrytree_0.1.0_amd64.deb]
#
# Environment:
#   CT_BIN       path to the built ct-ui binary (overrides --bin)
#   CT_VERSION   package version (default 0.1.0)
#   CT_STRIP=1   strip debug symbols before staging (debug downgrade leaves the
#                binary unstripped unless this is set)
#
# Output: prints deb path, size, sha256 and staged file tree on stdout.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

PACKAGE="cherrytree"
VERSION="${CT_VERSION:-0.1.0}"
ARCH="amd64"

BIN=""
OUT_DEB="$REPO_DIR/out/${PACKAGE}_${VERSION}_${ARCH}.deb"

while [ "$#" -gt 0 ]; do
    case "$1" in
        --bin) BIN="${2:-}"; shift 2 ;;
        --out) OUT_DEB="${2:-}"; shift 2 ;;
        *) echo "unknown argument: $1" >&2; exit 1 ;;
    esac
done

if [ -n "${CT_BIN:-}" ]; then
    BIN="$CT_BIN"
fi

# Resolve the binary when unset: prefer the shared release target, fall back to
# the shared debug target. The script itself never builds.
if [ -z "$BIN" ]; then
    DEFAULT_RELEASE="$CARGO_TARGET_DIR/release/ct-ui"
    DEFAULT_DEBUG="$CARGO_TARGET_DIR/debug/ct-ui"
    if [ -x "$DEFAULT_RELEASE" ]; then
        BIN="$DEFAULT_RELEASE"
    elif [ -x "$DEFAULT_DEBUG" ]; then
        BIN="$DEFAULT_DEBUG"
    else
        echo "no built ct-ui binary found; set CT_BIN or --bin" >&2
        exit 1
    fi
fi

if [ ! -x "$BIN" ]; then
    echo "binary not executable: $BIN" >&2
    exit 1
fi

# Detect the build profile from the path for the report (debug binaries are an
# explicit downgrade, not a disguised release product).
case "$BIN" in
    */release/*) BUILD_PROFILE="release" ;;
    *) BUILD_PROFILE="debug" ;;
esac

# Map an ELF NEEDED soname to the Debian package that provides it. Unknown
# sonames are kept verbatim; package-name mapping is reviewed in a real deb
# environment (OBS-04).
dep_for_soname() {
    case "$1" in
        libc.so.6|libm.so.6|libmvec.so.1) echo "libc6" ;;
        libgcc_s.so.1) echo "libgcc-s1" ;;
        libxcb.so.1) echo "libxcb1" ;;
        libxkbcommon.so.0) echo "libxkbcommon0" ;;
        libxkbcommon-x11.so.0) echo "libxkbcommon-x11-0" ;;
        libbsd.so.0) echo "libbsd0" ;;
        libmd.so.0) echo "libmd0" ;;
        libXau.so.6) echo "libxau6" ;;
        libxcb-xkb.so.1) echo "libxcb-xkb1" ;;
        libXdmcp.so.6) echo "libxdmcp6" ;;
        ld-linux-x86-64.so.2|"") ;;
        *) echo "$1" ;;
    esac
}

# Collect runtime shared libraries from NEEDED and ldd, then map to packages.
mapfile -t NEEDED < <(readelf -d "$BIN" 2>/dev/null \
    | awk '/NEEDED/ { gsub(/[\[\]]/, "", $NF); print $NF }' | sort -u)

MISSING_LIBS="$(ldd "$BIN" 2>/dev/null | grep "not found" || true)"
if [ -n "$MISSING_LIBS" ]; then
    echo "warning: unresolved shared libraries: $MISSING_LIBS" >&2
fi

DEP_SET="$( {
    for soname in "${NEEDED[@]}"; do
        dep_for_soname "$soname"
    done
    ldd "$BIN" 2>/dev/null | awk '/=>/ {print $1}' | while read -r soname; do
        dep_for_soname "$soname"
    done
} | grep -v '^$' | sort -u )"
DEPENDS="$(echo "$DEP_SET" | awk '{printf "%s%s", (NR == 1 ? "" : ", "), $0} END {print ""}')"
[ -n "$DEPENDS" ] || { echo "failed to derive Depends" >&2; exit 1; }

STAGE="$(mktemp -d -t "cherrytree-deb-XXXXXX")"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT

mkdir -p "$STAGE/usr/bin"
mkdir -p "$STAGE/usr/share/applications"
mkdir -p "$STAGE/usr/share/icons/hicolor/48x48/apps"
mkdir -p "$STAGE/usr/share/doc/$PACKAGE"
mkdir -p "$STAGE/DEBIAN"
# mktemp creates a 0700 stage; package directories must be 0755 (owner is
# normalized to root by --root-owner-group; fakeroot absence is OBS-03).
find "$STAGE" -type d -exec chmod 0755 {} +

# Stage the binary. Debug stays unstripped unless CT_STRIP=1; release is stripped
# only on explicit request (strip is optional, per spec §3.3).
STAGE_BIN="$STAGE/usr/bin/$PACKAGE"
cp "$BIN" "$STAGE_BIN"
chmod 0755 "$STAGE_BIN"
if [ "${CT_STRIP:-0}" = "1" ]; then
    strip --strip-unneeded "$STAGE_BIN" || echo "warning: strip failed" >&2
fi

cp "$SCRIPT_DIR/desktop/cherrytree.desktop" "$STAGE/usr/share/applications/$PACKAGE.desktop"
chmod 0644 "$STAGE/usr/share/applications/$PACKAGE.desktop"

cp "$SCRIPT_DIR/icons/cherrytree.svg" "$STAGE/usr/share/icons/hicolor/48x48/apps/$PACKAGE.svg"
chmod 0644 "$STAGE/usr/share/icons/hicolor/48x48/apps/$PACKAGE.svg"

cp "$SCRIPT_DIR/deb/copyright" "$STAGE/usr/share/doc/$PACKAGE/copyright"
chmod 0644 "$STAGE/usr/share/doc/$PACKAGE/copyright"
cp "$SCRIPT_DIR/README.md" "$STAGE/usr/share/doc/$PACKAGE/README.md"
chmod 0644 "$STAGE/usr/share/doc/$PACKAGE/README.md"

cp "$SCRIPT_DIR/deb/postinst" "$STAGE/DEBIAN/postinst"
chmod 0755 "$STAGE/DEBIAN/postinst"

# Render control from the template.
sed -e "s/@VERSION@/$VERSION/" -e "s/@ARCH@/$ARCH/" -e "s/@DEPENDS@/$DEPENDS/" \
    "$SCRIPT_DIR/deb/control.tmpl" > "$STAGE/DEBIAN/control"

mkdir -p "$(dirname "$OUT_DEB")"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT_DEB" >/dev/null

# A binary .deb must declare a concrete architecture (e.g. amd64), not "any";
# dpkg -i refuses packages whose architecture does not match the host.
DEB_ARCH="$(dpkg-deb --field "$OUT_DEB" Architecture)"
if [ "$DEB_ARCH" != "$ARCH" ]; then
    echo "error: built package Architecture '$DEB_ARCH' does not match '$ARCH'" >&2
    exit 1
fi

DEB_SIZE="$(stat -c '%s' "$OUT_DEB")"
DEB_SHA="$(sha256sum "$OUT_DEB" | awk '{print $1}')"

echo "deb: $OUT_DEB"
echo "binary: $BIN (profile: $BUILD_PROFILE)"
echo "size: $DEB_SIZE bytes"
echo "sha256: $DEB_SHA"
echo "depends: $DEPENDS"
echo "--- staged file tree ---"
( cd "$STAGE" && find . -type f -o -type l | sort )
