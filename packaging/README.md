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

## GitHub Actions release workflow

`.github/workflows/release-linux.yml` builds the Linux x86_64 release binary on
`ubuntu-22.04` (glibc 2.35 baseline, compatible with Debian 12+ / Ubuntu 22.04+)
and publishes release assets through the GitHub Release API using the
repository-scoped `GITHUB_TOKEN` (`permissions: contents: write`). The checkout
action is pinned to a commit SHA with `persist-credentials: false`; no PAT, no
third-party release action and no tag creation/movement are involved.

Triggers:
- `push` of an annotated tag matching `m*` (e.g. `m7-release`): builds the tagged
  tree and publishes assets on that tag.
- `workflow_dispatch` with input `release_tag` (an existing `m*` tag):
  builds the selected ref and publishes/updates the GitHub Release for that
  existing tag; optional `draft: true` creates a draft release. The workflow
  validates that the tag exists and refuses to create or move tags.
  Note: GitHub only registers `workflow_dispatch` once the workflow file exists
  on the repository's default branch (`master`); until then, trigger via an
  annotated `m*` tag push.

The release workflow also runs a post-publish install verification job on a
clean `ubuntu-22.04` runner via the reusable `.github/workflows/verify-release.yml`
workflow: download the Release assets, verify `SHA256SUMS`, install declared
runtime deps plus Xvfb/Mesa prerequisites, run `sudo dpkg -i`, check `dpkg -s`
and `dpkg -L`, smoke-test `/usr/bin/cherrytree` for 15s under Xvfb, then
`dpkg -r` (and `dpkg -P` when config files remain) and verify removal. The full
log is uploaded as an Actions artifact. `verify-release.yml` can also be
dispatched manually with an existing `release_tag` (e.g. `m7-release`).

The built `.deb` declares a concrete `Architecture: amd64` (rendered from
`packaging/deb/control.tmpl` via `@ARCH@`; `build-deb.sh` fails if the field
does not match `ARCH`). `packaging/deb/copyright` includes the Rust
reimplementation attribution line.

Final rebuild/verification runs:
- Release rebuild: <https://github.com/kaspter/cherrytree/actions/runs/52317584045>
  (workflow_dispatch, `release_tag=m7-release`, successful build/publish)
- Clean Ubuntu install verification: <https://github.com/kaspter/cherrytree/actions/runs/52320301989>
  (success, 53s; full log `docs/rust/reports/ci-install-verify-m7-release.log`)

Current Release: <https://github.com/kaspter/cherrytree/releases/tag/m7-release>.
Details and asset checksums are recorded in
`docs/rust/reports/github-actions-release.md` §6.

Artifacts (all attached to the GitHub Release):
- `cherrytree_<version>_amd64.deb`: staged by `packaging/build-deb.sh` with
  `CT_STRIP=1` (stripped release binary; `Depends` derived by ldd/readelf).
- `cherrytree-<version>-linux-x86_64.tar.gz`: stripped `cherrytree` binary plus
  `LICENSE` and `README.md`.
- `SHA256SUMS`: SHA-256 checksums for the `.deb` and `.tar.gz`.

Before packaging, the workflow runs a 15s Xvfb liveness smoke test on the release
binary (exit 124 from `timeout` = process stayed alive). The build uses
`cargo build --release --locked -p ct-ui` with the repository
`rust-toolchain.toml` (Rust 1.101.0); the local `scripts/m4-env.sh` sandbox
workaround is not used on GitHub runners.
