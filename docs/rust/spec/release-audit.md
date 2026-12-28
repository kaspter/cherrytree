# Release Audit and Archiving Specification (T7.1)

- Version: 1.0 (frozen A phase, 2026-12-28)
- Scope: M7 release audit, acceptance-matrix cross-check, license/compliance audit,
  release-notes and plan archiving for the Linux v1 GA candidate.
- Baseline: `reimpl @ 990d0ddc` (M6 released; gates M0–M6 `passed/approved_by: AH`;
  gate M7 `pending`).
- Related plan: `docs/rust/REIMPLEMENTATION_PLAN.md` §9 (wave plan), §10.8 (M6),
  §11 (plan), §12 (acceptance), §15 (audit phase); `docs/rust/spec/acceptance.md`;
  `docs/rust/spec/known-diffs.md` §4.1–§4.11.

## 1. Purpose and non-goals

T7.1 is the final pre-release audit. It does **not** implement product features,
modify build scripts, regenerate fixtures, or adjust `status.json`/`known-diffs.md`.
The audit assembles an evidence-backed release statement: which acceptance rows are
covered by direct automation, which by equivalent automated tests, which are accepted
known-diff deviations, and which are NOT VERIFIED because of the sandbox environment
or an unimplemented capability.

Non-goals:

- No claim of a created `m7` tag, no claim that M7 is released/approved before AH
  sign-off; the `RustCT` branch merge, tag creation and push are A0/AH actions after
  this audit.
- No relaxation of acceptance thresholds (D1/D2 decisions stand).
- No new third-party dependency; no unsafe code; no gate bypass.
- The audit does not fabricate oracle comparisons, performance ratios, soak results
  or container-install results where the environment cannot execute them.

## 2. Audit protocol and roles

### 2.1 Roles

| Role | Owner | Responsibility |
| --- | --- | --- |
| B (auditor writer) | W worker under A0 | Execute the commands listed in §5, record commands + exit codes + summaries, fill the acceptance matrix, license table, release notes and archive index; write `reports/T7.1.md` / `verify-T7.1.md` / `handoff/T7.1.md` |
| C1 (correctness/security reviewer) | Independent reviewer | Re-check the B report against source: correctness of verdicts, boundary/write-domain compliance, unsafe/security scan, tests not watered down, evidence not overstated |
| C2 (independence/compliance reviewer) | Independent reviewer, separate from C1 | Re-run acceptance commands from a clean checkout/worktree, verify evidence level, dependency license audit (GPL-3.0-or-later compatibility), absence of new third-party dependencies, absence of gate bypass |
| A0 | Integration/owner | Merge, run the final complete `check.sh` once, own the final AV/Gate, escalate open blockers to AH; produces `gate-M7.md` |
| AH / 北仑 | Release approver | Signs off on NOT-VERIFIED environment items and accepted known diffs; authorizes merge/tag/push |

### 2.2 Evidence rules (hard requirements)

1. Every matrix verdict must cite the exact command executed, its exit code, and the
   report/log it appears in (or the produced artifact hash). A command that was not
   executed must be marked NOT VERIFIED, never PASS.
2. Verdicts use exactly four levels:
   - **PASS (direct)**: the acceptance command was executed in this audit environment,
     exit 0, output recorded.
   - **PASS (equivalent coverage)**: the named command/channel does not exist yet, but
     an automated crate test suite or recorded fixture evidence covers the same
     capability; the substitute evidence is listed with its command/exit/report.
   - **ACCEPTED DEV**: accepted known-diff deviation; cite the KD id and the gate that
     accepted it.
   - **NOT VERIFIED**: environment missing or capability not implemented; record the
     blocking fact (missing binary/library/subcommand/script) and the follow-up owner.
3. Numbers (test counts, sizes, hashes, ratios) must be copied from actual command
   output; estimated or remembered numbers are forbidden.
4. C1 and C2 must independently re-run the commands they rely on; a B-only recorded
   exit code is not sufficient for C2 sign-off.
5. Any disagreement between evidence and an earlier report is recorded as a finding
   rather than smoothed over; no code change is made inside the T7.1 write domain to
   "fix" it.

## 3. Acceptance matrix (cross-check against `acceptance.md`)

The matrix below freezes the rows to audit. The current-repository facts listed are
the A-phase baseline to be re-verified by B/C2; a stale fact is corrected with the new
recorded evidence.

### 3.1 L0 — Workspace quality gate

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| L0-a | `bash scripts/check.sh`: dependency guard, unsafe guard, fmt, clippy `-D warnings`, `cargo test --workspace` | M6 final AV: 964 passed / 0 failed / 0 ignored (65 targets), exit 0 (`gate-M6.md` §3, log `/tmp/ct-m6-check.log`); final full run is A0's one-time action | PASS (equivalent coverage) pending A0 final run | `scripts/check.sh`; M6 AV log; final A0 run recorded in `verify-T7.1.md` |
| L0-b | No `unsafe` / `#[no_mangle]` in owned source; `forbid(unsafe_code)` at every crate root | Guard is part of `check.sh`; M6 report records unsafe guard OK | PASS (equivalent coverage) | `scripts/check.sh` unsafe guard; C1 re-scan |

### 3.2 L1 — Load / roundtrip / oracle interop

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| L1-a | `ct-testkit compare` canonical dump vs independent truth source | `compare` subcommand exists; baseline recorded exit 0 | PASS (direct, re-run by B/C2) | `cargo run -p ct-testkit -- compare`; `crates/ct-testkit` fixtures |
| L1-b | `ct-testkit roundtrip --all` property loop + fixtures round-trip | `roundtrip --all` subcommand exists; baseline recorded exit 0 | PASS (direct, re-run by B/C2) | `cargo run -p ct-testkit -- roundtrip --all`; T2.4 report |
| L1-c | Oracle (original CherryTree) mutual read: open `.ctb`/`.ctd`, compare dump | Oracle binary lacks 13 GTK3/gtkmm shared libraries, exit 127 (`perf-report.md` §3, KD-ENV-03/04); no headless oracle CLI path | NOT VERIFIED | Blocking fact: missing runtime stack; oracle source `out/oracle-src/`; follow-up: GTK stack / clean container (AH) |

### 3.3 L2 — Import / export / CLI

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| L2-a | Export-diff against oracle output | `ct-testkit` has no `export-diff` subcommand; `scripts/oracle/export_check.sh` does not exist (only `build.sh`, `cherrytree.sh`) | NOT VERIFIED | Equivalent: `ct-export` 69 passed incl. PDF 14 cases (`gate-M3.md` §3); oracle diff blocked by KD-ENV-03/04 |
| L2-b | 12 importers covered (`cargo test -p ct-import`) | 49 importer tests (`gate-M3.md` T3.5); HTML/TXT/MD/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase | PASS (equivalent coverage; re-run by C2) | `cargo test -p ct-import --offline --locked`; `verify-T3.5.md`; KD-IM-01..10 |
| L2-c | CLI selftest vectors | `ct-cli selftest` baseline recorded 8/8 checks, exit 0 | PASS (direct, re-run by B/C2) | `cargo run -p ct-cli -- selftest`; `crates/ct-cli/src/selftest.rs`; KD-CLI-01..04 |
| L2-d | Export formats: TXT / HTML / PDF / 3-object | `ct-export` 69 passed; TXT/HTML oracle-listed comparisons recorded in M3; PDF printpdf backend | PASS (equivalent coverage) | `cargo test -p ct-export --offline --locked`; KD-TXT/HTML/PDF ids |

### 3.4 L3 — Replay

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| L3-a | `ct-testkit replay --all` document replay harness | `ct-testkit` has no `replay` subcommand | NOT VERIFIED | Substitute: roundtrip property loop (L1-b) + storage tests; no replay channel exists yet; follow-up owner A0 |

### 3.5 L4 — Read-only rendering and interaction smoke / walkthrough

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| L4-a | Headless shell boots and stays alive | `smoke.sh` boots `ct-ui` under Xvfb, alive-time clamped 1–60 s, process-group cleanup; M4/M6 smoke exit 0, zero residual processes | PASS (equivalent coverage; re-run by C2 with ≤60 s smoke) | `crates/ct-ui/scripts/smoke.sh`; `gate-M4.md` §3; KD-ED-10 |
| L4-b | Read-only rendering walkthrough (visual) | M4 AH-approved read-only walkthrough with screenshot (`gate-M4.md` §3, sha256 `62ed0327…4855d6`); M5/M6 no new GUI walkthrough recorded | ACCEPTED DEV (M4 walkthrough on record); current-session visual walkthrough NOT VERIFIED in this audit | Screenshot evidence `gate-M4.md`; AH acceptance recorded in M4 gate; follow-up: pre-release visual pass in a working X session |
| L4-c | Interactive edit smoke | M5 editor logic covered by unit/integration tests; GUI interaction walkthrough deferred (KD-ED-10/OBS) | NOT VERIFIED | Substitute: ct-editor/ct-ui integration tests; follow-up: pre-release interactive pass (AH) |

### 3.6 Performance D2

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| D2-a | Rust median ≤ oracle baseline ×1.20 across S1–S4 | Oracle baseline unavailable (13 missing libs, no headless oracle); all four scenarios N/A; Rust medians/RSS recorded but no ratio computed (`perf-report.md` §4, KD-PERF-01/02) | NOT VERIFIED (ratio); recorded measurements only | `cargo run -p ct-bench -- --all`; dev-profile numbers; follow-up: GTK stack/clean container to measure oracle baseline |

### 3.7 Stability soak

| Row | Acceptance expectation | Current baseline fact | Baseline verdict | Substitute / follow-up evidence |
| --- | --- | --- | --- | --- |
| S-a | 30-minute continuous-run soak (no crash / memory runaway) | No 30-minute soak script exists; `smoke.sh` alive-time capped at 60 s; only single-shot RSS high-water marks recorded (`perf-report.md` §5) | NOT VERIFIED | Follow-up: pre-release soak in a working session or dedicated harness; owner A0/AH |

## 4. License and compliance audit

### 4.1 Scope and method

1. Enumerate every direct dependency from the workspace manifests (`crates/*`, `bench`,
   `xtask`), separating first-party `path` dependencies from third-party crates; record
   name, pinned version, crate location, declared license.
2. Enumerate the transitive closure from `Cargo.lock` (baseline: 767 packages, 755
   registry sources, 0 git sources); record version and any license metadata available
   offline. `Cargo.lock` v4 carries no license field; any license not resolvable from
   offline vendor cache / workspace baseline table is marked **metadata gap**, not
   assumed permissive.
3. GPL-3.0-or-later compatibility classification: permissive licenses (MIT,
   Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib, 0BSD, Unlicense, CC0) are
   compatible; copyleft/network-copyleft licenses (LGPL, MPL-2.0, AGPL, SSPL, etc.)
   and any unknown license are flagged for A0/AH review.
4. Confirm M6 introduced no new third-party crate: workspace members are first-party
   crates; the only added workspace member in M6 was `bench` (`ct-bench`, zero
   third-party deps per its manifest); path dependencies stay internal.
5. Upstream reference check: CherryTree upstream C++ is used only as spec/oracle
   reference; spot-check that any quoted upstream fragment in our docs names file and
   line number (D5); no upstream code is translated line-by-line into the tree.
6. Root license consistency: workspace `package.license = GPL-3.0-or-later`; check the
   repository for a root `LICENSE`/`COPYING` and reconcile with `packaging/deb/copyright`
   (upstream copyright holders); any missing license file is recorded as a finding,
   not silently filled.

### 4.2 Direct third-party baseline (A-phase enumeration; B re-verifies against manifests)

| Crate | Pinned version | Used by | Declared license (to be filled by C2 from offline metadata) |
| --- | --- | --- | --- |
| base64 | 0.23.1 | ct-editor, ct-export, ct-format, ct-import, ct-storage, ct-testkit | TBD |
| bitflags | 2.13.2 | ct-core | TBD |
| clap | 4.6.10 | ct-cli, ct-testkit | TBD |
| gpui-kit | 0.10.0 | ct-ui | Apache-2.0 (plan §3.1 note; C2 verify) |
| gpui-rich | 0.1.0-pre.3 | ct-editor | Apache-2.0 (plan §3.1 note; C2 verify) |
| printpdf | 0.14.0 | ct-export | MIT AND BSD-3-Clause (D7; C2 verify closure) |
| png | 0.18.1 | ct-editor | TBD |
| quick-xml | 0.43.0 | ct-export, ct-format, ct-import, ct-storage, ct-testkit, ct-ui | TBD |
| rusqlite | 0.44.0 (bundled) | ct-import, ct-storage, ct-testkit | TBD |
| serde / serde_json | 1.0.230 / 1.0.157 | ct-testkit, bench | TBD |
| sevenz-rust2 | 0.30.0 | ct-storage | TBD |
| sha2 | 0.11.3 | ct-export, ct-import, ct-storage, ct-testkit | TBD |
| tempfile | 3.27.0 | ct-cli, ct-export, ct-import, ct-search, ct-storage, ct-testkit | TBD |
| thiserror | 2.0.24 | ct-cli, ct-core, ct-export, ct-format, ct-import, ct-search, ct-storage, ct-ui | TBD |
| tracing | 0.1.45 | ct-editor | TBD |
| chrono | 0.4.46 | (baseline only; not adopted) | n/a — unused entry in baseline metadata |

> Unused baseline entries in `[workspace.metadata.ct-dependency-baseline]` must be listed
> as not-adopted, not counted as dependencies.

### 4.3 Findings to record if present

- Missing root license file; nonstandard/unknown license metadata; any transitive crate
  under a copyleft/network-copyleft license; any git-source or patched crate; upstream
  copyright holder inconsistency between tree and deb copyright.

## 5. B-phase execution, commands and record format

### 5.1 Environment

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
# Shared target, RUSTFLAGS="-L /tmp/ct-ui-lib", CARGO_BUILD_JOBS=1, CARGO_NET_OFFLINE=true
# Every cargo invocation goes through the shared lock to avoid cold rebuilds:
flock /tmp/ct-cargo.lock timeout 2400s <cargo command> --offline --locked
```

- Avoid repeated cold compilation: reuse the shared target; run focused crate tests
  before any workspace-wide run.
- The final complete `bash scripts/check.sh` is run once by A0 after B/C review; B does
  not run it inside its own iteration unless reproducing a recorded failure.

### 5.2 Commands to record

| # | Command | Matrix row | Record |
| --- | --- | --- | --- |
| 1 | `cargo run -p ct-testkit -- compare` | L1-a | exit code, JSON summary, `exact`/difference count |
| 2 | `cargo run -p ct-testkit -- roundtrip --all` | L1-b | exit code, JSON summary, `exact` flag |
| 3 | `cargo run -p ct-cli -- selftest` | L2-c | exit code, `all N checks passed` line |
| 4 | `cargo test -p ct-import --offline --locked` | L2-b | exit code, passed/failed count |
| 5 | `cargo test -p ct-export --offline --locked` | L2-d | exit code, passed/failed count |
| 6 | `cargo test -p ct-bench --offline --locked` | D2-a | exit code, harness self-test result |
| 7 | `cargo run -p ct-bench -- --smoke` | D2-a | exit code, smoke scenario result |
| 8 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | L4-a | exit code, alive-time, residual-process check |
| 9 | `cargo metadata --no-deps --format-version 1` + manifest walk | §4.1 | direct/transitive dep inventory |
| 10 | `git ls-files` / `git ls-files out` / large-file check | §2.2 | hygiene, matches gate.sh checks |

### 5.3 Record format

Each entry in `verify-T7.1.md` must contain: command line, exit code, date/time,
machine/profile fingerprint (reuse `perf-report.md` §1 format), one-line output
summary, and the matrix row / finding it supports. Missing or blocked commands are
listed with the blocking fact; exit codes are never invented.

## 6. Release audit report (`docs/rust/reports/release-audit.md`)

B assembles this report with the following sections; it is the final release statement
candidate, not yet a release approval:

1. **Version and scope**: workspace `version = 0.1.0`; Linux x86_64 GA candidate;
   Windows/macOS/Android out of scope (D3); upstream GTK3 app behavior reference only.
2. **Delivered capabilities**: per milestone M0–M6, one-line summary with gate report
   link (core model, storage, import/export, search, editor, UI shell, preferences,
   import/export dialogs, palette/state machine, terminal-panel placeholder, i18n,
   bench, packaging).
3. **M6 leftovers and open follow-ups**: KD-PERF-01/02 (oracle baseline N/A),
   KD-PKG-01/02 (debug downgrade, clean-container blocked), KD-I18N-03, KD-IMPEXP-01,
   terminal placeholder KD-TERM-01, plus all §3 NOT VERIFIED rows.
4. **Known-diff index**: cite `known-diffs.md` §4.1–§4.11 by KD id; do not duplicate
   the full list; note which gate accepted each.
5. **Packaging caveats**: deb artifact path from T6.7 (`out/cherrytree_0.1.0_amd64.deb`,
   not tracked; sha256 `4d4d7541…c73` per `delivery.md` §5), debug-unstripped downgrade,
   clean-container install NOT VERIFIED, Depends mapping pending real Debian/Ubuntu
   host; no AppImage/snap/Flatpak.
6. **Verification commands**: the §5.2 list with recorded exit codes.
7. **Automatic evidence state vs AH sign-off items**: two explicit lists —
   (a) rows supported by recorded automatic evidence; (b) items requiring AH/北仑
   signature before release (performance baseline re-measure, real Debian/re-release
   repackaging, GUI/soak pass in a working session).
8. **Archive declaration**: M0–M7 status table, commit index (per-milestone merge/tag
   commits from gate reports), artifact index (reports, specs, fixtures, packaging
   assets); the archive statement may state audit completion only, not M7 approval.

## 7. Write domain and prohibitions

### 7.1 B write domain (only these files may be created/edited)

- `docs/rust/reports/release-audit.md`
- `docs/rust/reports/T7.1.md`
- `docs/rust/reports/verify-T7.1.md`
- `docs/rust/plan/handoff/T7.1.md`
- This spec may receive OBS backfill in §8 only.

### 7.2 Prohibited

- Any product source under `crates/**`, `bench/**`, `xtask/**`; `Cargo.toml` /
  `Cargo.lock`; new third-party dependency; `unsafe` / `#[no_mangle]`.
- `scripts/**` changes; `fixtures/**` / `tests/data_*/**`; `status.json`;
  `known-diffs.md`; `decisions.md`; `blockers.md`.
- Editing `out/**` artifacts; tracking binaries/screenshots >1 MB; pushing branches or
  tags; merging to `RustCT`.
- Marking NOT VERIFIED rows as PASS; recording exit codes or counts not obtained from
  actual output.

## 8. Open observations (OBS, B/C2 may backfill)

- OBS-01: Whether a root `LICENSE`/`COPYING` exists and whether it matches
  `packaging/deb/copyright` holders; record the finding and proposed remedy.
- OBS-02: License metadata resolution for transitive crates where offline vendor cache
  lacks the license field; list metadata gaps explicitly rather than guessing.
- OBS-03: Whether any adopted direct dependency pulls a copyleft/network-copyleft
  transitive; flag for A0/AH.
- OBS-04: Current `ct-testkit` subcommand gap (`export-diff`, `replay`) recorded as
  NOT VERIFIED; decide in a later wave whether to add these channels (not T7.1 code).

### 8.1 B-phase conclusions (T7.1, 2026-12-28; C1/C2 re-verified, round 1 closed)

- OBS-01: **Resolved.** Root `LICENSE` GPL-3.0 full text added by A0 commit `9faf8683`
  (674 lines), matching `workspace.package.license = GPL-3.0-or-later`.
  `packaging/deb/copyright` still registers only upstream holders (`2009-2025 Giuseppe
  Penone`, `Evgenii Gurianov`); the Rust reimplementation author line is a minor follow-up
  for AH confirmation (C2 m-2), non-blocking for GPL-3.0-or-later compatibility.
- OBS-02: All 16 adopted direct crates and all 755 registry transitive crates carry a
  license field in `cargo metadata`; 0 license metadata gaps (C2 independent metadata run).
- OBS-03: No AGPL/SSPL. Seven flagged transitive crates judged against the actual Linux
  link path (C2 §2.3, archived in `review-T7.1-C2.md`): `cbindgen` (macOS/iOS gated) and
  `dwrote` (Windows gated) and `r-efi` 5.3.0/7.2.0 (UEFI gated) are **not** on the Linux
  graph; `option-ext` (MPL-2.0, file-level weak copyleft, combinable with GPL-3.0-or-later)
  is on the Linux runtime graph; `ryu` 1.0.23 (Apache-2.0 OR BSL-1.0, where BSL-1.0 is
  Boost Software License 1.0, OSI-approved) and `self_cell` 1.3.0 (Apache-2.0 OR
  GPL-2.0-only) ship on the permissive Apache/Boost option; the GPL-2.0-only and LGPL
  options must not be selected. Details in `docs/rust/reports/verify-T7.1.md` §3.2.
- OBS-04: Confirmed `ct-testkit` has only `Compare`/`Roundtrip`; `export-diff` and
  `replay` are absent and recorded NOT VERIFIED. Adding these channels is a later wave.
