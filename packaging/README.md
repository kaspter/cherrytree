# T6.7 Linux packaging

Manual `.deb` packaging for the ct-ui Rust reimplementation. v1 ships only the
Debian `.deb`; AppImage / snap / Flatpak are out of scope (OBS-02).

## Layout

```
packaging/
  build-deb.sh              # stage tree, render control, dpkg-deb --build
  deb/control.tmpl          # control metadata template (@VERSION@/@DEPENDS@)
  deb/postinst              # refresh desktop database after install
  deb/copyright             # GPL-3.0-or-later copyright
  desktop/cherrytree.desktop
  icons/cherrytree.svg      # app icon, copied from crates/ct-ui/assets/icons
```

## Staged package tree

```
/usr/bin/cherrytree                                  # ct-ui binary, 0755
/usr/share/applications/cherrytree.desktop
/usr/share/icons/hicolor/48x48/apps/cherrytree.svg
/usr/share/doc/cherrytree/{copyright,README.md}
DEBIAN/control
DEBIAN/postinst
```

The crate internal name stays `ct-ui`; the installed binary and package use the
upstream-aligned name `cherrytree`.

## Reproduce

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh

# 1. Build the product binary (release preferred; done outside this script)
flock /tmp/ct-cargo.lock timeout 2400s cargo build --release -p ct-ui --offline --locked

# 2. Package (CT_BIN overrides the binary; release is auto-detected from path)
CT_BIN="$CARGO_TARGET_DIR/release/ct-ui" packaging/build-deb.sh \
    --out out/cherrytree_0.1.0_amd64.deb

# 3. Inspect the package
dpkg-deb -c out/cherrytree_0.1.0_amd64.deb
dpkg-deb -f out/cherrytree_0.1.0_amd64.deb
```

## Sources and provenance

| Item | Source | SHA-256 |
| --- | --- | --- |
| App icon | `crates/ct-ui/assets/icons/cherrytree.svg` (matches upstream `out/oracle-src/icons/48px/cherrytree.svg`) | `fd1a09fb54575178314c416332d3fef7aa34bc65eef365a7451cf1833bf85eb9` |
| Desktop fields | upstream `data/cherrytree.desktop` (Name/Comment/Icon/MimeType/Categories) | — |
| Copyright | upstream `debian/copyright` license header, GPL-3.0-or-later | — |

## Binary reuse and downgrade

- Release binaries are preferred. If only a debug build is available, the script
  packages it; the report records that the product is unstripped, larger and not
  performance-representative (spec §3.3). Set `CT_STRIP=1` to strip on demand.
- The packaging script does not compile, does not call `apt` or download anything,
  and does not add a third-party crate.

## Dependencies

`Depends` is derived from the binary's ELF NEEDED entries and `ldd` output, not
copied from the upstream GTK3/gspell/vte dependency list (OBS-04). Soname →
Debian package mapping lives in `build-deb.sh` and must be verified in a real
Debian environment.

## Known gaps

- OBS-01: desktop `Exec` uses a positional document argument; upstream
  `--new_window` waits for the ct-ui CLI.
- OBS-03: `fakeroot` is absent in this sandbox; package owner/ permissions are
  staged as the current user and must be rechecked in a real deb environment.
- OBS-05: localization (po / 40 languages) is not bundled; follows T6.5 i18n.
