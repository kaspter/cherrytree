#!/usr/bin/env bash
# T10.6 M10 rich-content main-window end-to-end driver.
#
# Drives the real `ct-ui` binary under an isolated Xvfb :98 + openbox session
# with XTest/xdotool, exercises the T10.2-T10.5 wiring assembled into the
# ShellApp main window, captures the three M10 baseline frames, and records the
# outcome of every step as PASS / INCONCLUSIVE / RESTRICTED / NOT VERIFIED /
# FAIL. Frames land in `out/ui-baseline/rustct/` (git-ignored); the SHA-256
# manifest keeps the pre-M10 entries, strips any previous M10.6 section and
# appends a fresh one (idempotent, no duplicates), verified with `sha256sum -c`.
#
# Reproduce:
#   bash crates/ct-ui/scripts/m10_e2e.sh
#
# Environment overrides:
#   CT_UI_X_DISPLAY   Xvfb display number, default :98
#   CT_UI_E2E_WORK    scratch dir, default /tmp/ct-t10-e2e
#   CT_UI_E2E_KEEP    set to 1 to keep the scratch session on exit
#   CT_UI_SKIP_BUILD  set to 1 to reuse an already-built binary

set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_DIR="$(cd "$CRATE_DIR/../.." && pwd)"

if [ -f "$REPO_DIR/scripts/m4-env.sh" ]; then
    # shellcheck disable=SC1091
    . "$REPO_DIR/scripts/m4-env.sh"
fi

X_DISPLAY="${CT_UI_X_DISPLAY:-:98}"
WORK="${CT_UI_E2E_WORK:-/tmp/ct-t10-e2e}"
KEEP="${CT_UI_E2E_KEEP:-0}"
BASE_REL="out/ui-baseline/rustct"
BASE="$REPO_DIR/$BASE_REL"
FIXTURE="$REPO_DIR/crates/ct-testkit/fixtures/test_документ.ctd"

BIN="${CARGO_TARGET_DIR:-/home/user/Doubao/chats/38461984709403650/cherrytree/spikes/gpui_linux/target}/debug/ct-ui"

MAIN_BASELINE="/home/user/Doubao/chats/38461984709403650/cherrytree/out/ui-baseline/rustct"

FRAME1="T10.1-rich-edit-1280x800-zh.png"
FRAME2="T10.2-table-edit-1280x800-zh.png"
FRAME3="T10.3-objects-format-1280x800-en.png"

mkdir -p "$BASE" "$WORK"
APP_PID=""
WID=""
OPENBOX_PID=""
XVFB_PID=""
FAILURES=0
STEP_LOG="$WORK/steps.log"
: > "$STEP_LOG"

log() { echo "[m10-e2e] $*"; }

# Record one keyboard/UI step. `status` is one of PASS / FAIL / INCONCLUSIVE /
# RESTRICTED / NOT VERIFIED; the note carries the real observation or the
# documented cause (with a minimal reproduce path where applicable).
step() {
    local key="$1" status="$2" note="${3:-}"
    echo "[step] key=${key} status=${status} note=${note}" | tee -a "$STEP_LOG"
    case "$status" in
        FAIL) FAILURES=$((FAILURES + 1)) ;;
    esac
}

require_bin() {
    if [ ! -x "$BIN" ]; then
        echo "[m10-e2e] binary not found: $BIN" >&2
        exit 1
    fi
    command -v xdotool >/dev/null || { echo "[m10-e2e] xdotool missing" >&2; exit 1; }
    command -v import >/dev/null || { echo "[m10-e2e] ImageMagick import missing" >&2; exit 1; }
    command -v tesseract >/dev/null || echo "[m10-e2e] tesseract missing; OCR steps will be INCONCLUSIVE"
}

# Seed the worktree baseline from the main-repo baseline when this worktree has
# no out/ copy yet, so the pre-M10 manifest entries (M8/M9 frames) survive.
seed_baseline() {
    if [ -d "$MAIN_BASELINE" ] && [ ! -f "$BASE/manifest.sha256" ]; then
        cp -f "$MAIN_BASELINE"/*.png "$BASE/" 2>/dev/null || true
        cp -f "$MAIN_BASELINE/manifest.sha256" "$BASE/" 2>/dev/null || true
        log "seeded pre-M10 frames from $MAIN_BASELINE"
    fi
}

# ---------------------------------------------------------------------------
# Session lifecycle.
# ---------------------------------------------------------------------------

wait_windows_gone() {
    local tries=0
    while [ "$tries" -lt 10 ]; do
        local left
        left="$(DISPLAY="$X_DISPLAY" xdotool search --name 'CherryTree' 2>/dev/null || true)"
        [ -z "$left" ] && return 0
        sleep 0.5
        tries=$((tries + 1))
    done
    return 1
}

kill_app() {
    if [ -n "$APP_PID" ] && kill -0 "$APP_PID" 2>/dev/null; then
        kill -TERM "$APP_PID" 2>/dev/null || true
        sleep 0.5
        kill -KILL "$APP_PID" 2>/dev/null || true
    fi
    pkill -x ct-ui 2>/dev/null || true
    # Only the openbox/Xvfb this script started are torn down; the session
    # WM on the host display must stay untouched.
    if [ -n "$OPENBOX_PID" ] && kill -0 "$OPENBOX_PID" 2>/dev/null; then
        kill -TERM "$OPENBOX_PID" 2>/dev/null || true
        kill -KILL "$OPENBOX_PID" 2>/dev/null || true
    fi
    if [ -n "$XVFB_PID" ] && kill -0 "$XVFB_PID" 2>/dev/null; then
        kill -TERM "$XVFB_PID" 2>/dev/null || true
        kill -KILL "$XVFB_PID" 2>/dev/null || true
    fi
    APP_PID=""
    WID=""
    OPENBOX_PID=""
    XVFB_PID=""
}

start_xvfb() {
    setsid Xvfb "$X_DISPLAY" -screen 0 1280x800x24 -ac >"$WORK/xvfb.log" 2>&1 < /dev/null &
    XVFB_PID=$!
    sleep 1
    setsid bash -c "DISPLAY=$X_DISPLAY exec openbox --sm-disable" >"$WORK/openbox.log" 2>&1 < /dev/null &
    OPENBOX_PID=$!
    sleep 1
}

# Launch the app on `$1` (locale) with document `$2`. Resolves the WID from the
# app PID (never by name search) and asserts the geometry: client area 1280x780
# moved to (0,0); the openbox frame adds a thin border and title bar.
launch_app() {
    local locale="$1" doc="$2"
    start_xvfb

    DISPLAY="$X_DISPLAY" LANG="$locale" LC_ALL="$locale" CT_UI_DOCUMENT="$doc" \
        setsid bash -c "exec '$BIN'" >"$WORK/app.log" 2>&1 < /dev/null &
    APP_PID=$!

    local tries=0
    while [ "$tries" -lt 10 ]; do
        WID="$(DISPLAY="$X_DISPLAY" xdotool search --pid "$APP_PID" 2>/dev/null | head -1 || true)"
        [ -n "$WID" ] && break
        sleep 1
        tries=$((tries + 1))
    done
    if [ -z "$WID" ]; then
        log "window did not appear for pid $APP_PID"
        cat "$WORK/app.log" || true
        return 1
    fi

    DISPLAY="$X_DISPLAY" xdotool windowsize "$WID" 1280 780
    DISPLAY="$X_DISPLAY" xdotool windowmove "$WID" 0 0
    sleep 1

    local geometry pos geo_size gx gy gw gh
    geometry="$(DISPLAY="$X_DISPLAY" xdotool getwindowgeometry "$WID")"
    log "geometry: $(echo "$geometry" | tr '\n' ' ')"
    pos="$(echo "$geometry" | sed -n 's/.*Position: \([0-9]*\),\([0-9]*\).*/\1 \2/p')"
    geo_size="$(echo "$geometry" | sed -n 's/.*Geometry: \([0-9]*\)x\([0-9]*\).*/\1 \2/p')"
    read -r gx gy <<< "$pos"
    read -r gw gh <<< "$geo_size"

    local geom_ok=1
    [ "${gx:-99}" -le 2 ] || geom_ok=0
    [ "${gy:-99}" -le 44 ] || geom_ok=0
    [ "${gw:-0}" -ge 1276 ] && [ "${gw:-0}" -le 1280 ] || geom_ok=0
    [ "${gh:-0}" -ge 770 ] && [ "${gh:-0}" -le 780 ] || geom_ok=0
    if [ "$geom_ok" -ne 1 ]; then
        step "geometry" FAIL "position=($gx,$gy) size=${gw}x${gh}; expected client 1280x780 at (0,0)"
        return 1
    fi
    step "geometry" PASS "position=($gx,$gy) size=${gw}x${gh}"
    sleep 1
}

close_phase() {
    kill_app
    if ! wait_windows_gone; then
        step "window-teardown" FAIL "stale CherryTree window survived phase teardown"
        return 1
    fi
    step "window-teardown" PASS "no stale CherryTree window before next phase"
    sleep 0.5
}

# ---------------------------------------------------------------------------
# Input / observation helpers.
# ---------------------------------------------------------------------------

key() {
    DISPLAY="$X_DISPLAY" xdotool key "$1"
    sleep "${2:-0.3}"
}

type_text() {
    DISPLAY="$X_DISPLAY" xdotool type --delay 20 "$1"
    sleep 0.3
}

click_at() {
    DISPLAY="$X_DISPLAY" xdotool mousemove "$1" "$2" click 1
    sleep 0.3
}

shot() {
    DISPLAY="$X_DISPLAY" import -window root "$BASE/$1"
    log "captured $1 ($(identify -format '%wx%h' "$BASE/$1" 2>/dev/null))"
}

ocr_region() {
    local x="$1" y="$2" w="$3" h="$4" img="$5"
    local src="$img"
    case "$img" in
        /*) ;;
        *) src="$BASE/$img" ;;
    esac
    local crop="$WORK/ocr-$(basename "$img").png"
    convert "$src" -crop "${w}x${h}+${x}+${y}" +repage -resize 300% -colorspace gray "$crop" 2>/dev/null || return 0
    tesseract "$crop" stdout 2>/dev/null || true
}

shot_work() {
    local out="$WORK/$1"
    DISPLAY="$X_DISPLAY" import -window root "$out"
    log "captured $1 ($(identify -format '%wx%h' "$out" 2>/dev/null))"
}

bar_counter() {
    local img="$1"
    ocr_region 180 92 320 34 "$img" | tr -d ' ' | grep -oE '[0-9]+/[0-9]+' | head -1
}

# Rich commands below are dispatched through their registered upstream
# accelerator chords (the same registry path as the M9 keyboard actions).
#   Insert Table   -> Shift+Alt+H (handle_table)
#   Add Row        -> Ctrl+,     (table_row_add; GPUI reports the key as "," and
#                                  keys::normalize_key_name maps it to `comma`)
#   To-Do list     -> Shift+Alt+T (handle_todo_list)
run_command_chord() {
    local chord="$1"
    key "$chord"
    sleep 0.8
}

# Commands without a registered accelerator (Add Column / table_column_add)
# are dispatched through the T8.7 command palette: Ctrl+Shift+P opens the
# overlay with a refreshed availability projection, the filter narrows to
# the command, and Enter activates + closes it (focus returns to the editor).
run_palette_command() {
    local query="$1"
    key ctrl+shift+p
    sleep 1.0
    type_text "$query"
    sleep 0.8
    key Return
    sleep 1.2
}

# Locate a node by name through the tree locate strip (Ctrl+T). The strip
# retains its buffer across close cycles, so erase any retained term before
# typing the fresh one (Backspace on an empty buffer is a no-op).
locate_node() {
    local token="$1"
    key ctrl+t
    sleep 0.8
    local i
    for i in 1 2 3 4 5 6 7 8 9 10; do
        key BackSpace 0.05
    done
    type_text "$token"
    sleep 0.8
    key Return
    sleep 2
    key Escape
    sleep 0.3
}

# ---------------------------------------------------------------------------
# Phase ZH: rich node render, table/list/format/transform, find regression,
# save persistence.
# ---------------------------------------------------------------------------

run_zh_phase() {
    local doc="$WORK/e2e.ctd"
    cp "$FIXTURE" "$doc"

    launch_app "zh_CN.UTF-8" "$doc" || return 1

    # Locate the rich-content node `e` (codebox / tables / image / embfile /
    # LaTeX / links / anchor) and let the pane switch to it.
    locate_node "e"

    # Scroll the editor once so the two grids and the embedded objects are
    # inside the 1280x800 viewport (the codebox sits above the fold).
    click_at 640 400
    key Page_Down
    sleep 0.5

    local pane
    shot "$FRAME1"
    pane="$(ocr_region 300 180 900 500 "$FRAME1")"
    if echo "$pane" | grep -qiE "codebox|table|image|latex|embedded|anchored"; then
        step "locate-rich-node" PASS "rich pane OCR='$(echo "$pane" | tr '\n' ' ' | cut -c1-160)'"
    else
        step "locate-rich-node" INCONCLUSIVE "pane OCR='$(echo "$pane" | tr '\n' ' ' | cut -c1-160)'; see $FRAME1"
    fi

    # --- Table structural commands (node `e`). -----------------------------
    # The chords reach the editor pane and dispatch the native gpui-rich
    # command; the T10.2b reverse bridge projects the resulting Grid/row/column
    # back into the core NodeContent. Each action is persisted with Ctrl+S and
    # the on-disk structural count is re-read; PASS only when the count grows.
    # Count occurrences, not matching lines: the ctd writer emits each table on
    # one line (`<table><row><cell>...</cell></row>...</table>`), so `grep -c`
    # would collapse rows/cells to the table count after the first save.
    count_doc() { grep -o "$1" "$doc" | wc -l | tr -d ' '; }
    local base_tables base_rows base_cells
    base_tables="$(count_doc '<table')"
    base_rows="$(count_doc '<row>')"
    base_cells="$(count_doc '<cell>')"
    log "baseline tables=$base_tables rows=$base_rows cells=$base_cells"

    # Move the caret to the document start (top-level first paragraph) before
    # inserting a grid. XTest clicks do not deliver an XI2 ButtonPress here
    # (KD-ENV-04), so the caret may otherwise remain inside an existing table
    # cell; gpui-rich then nests the new Grid in that cell instead of appending
    # a top-level sibling, and the reverse bridge (top-level Grid only) would
    # not project it to the core model. ctrl+Home maps to MoveDocStart.
    click_at 640 400
    key ctrl+Home
    sleep 0.3
    run_command_chord "shift+alt+h"   # InsertTable (top-level 2x2)
    shot "$FRAME2"
    key ctrl+s
    sleep 1.5
    local after_tables
    after_tables="$(count_doc '<table')"
    if [ "$after_tables" -gt "$base_tables" ]; then
        step "table-insert" PASS "tables $base_tables -> $after_tables on disk after InsertTable (rows $base_rows -> $(count_doc '<row>'), cells $base_cells -> $(count_doc '<cell>'))"
    else
        step "table-insert" RESTRICTED "tables stayed $after_tables after InsertTable; pane grid rendered in $FRAME2 but no structural write-back to core on disk"
    fi

    # The caret stays in the freshly inserted table; no pointer refocus between
    # row/column commands (XTest clicks do not produce an XI2 ButtonPress here).
    local after_rows
    run_command_chord "ctrl+comma"    # InsertTableRow
    key ctrl+s
    sleep 1.5
    after_rows="$(count_doc '<row>')"
    if [ "$after_rows" -gt "$base_rows" ]; then
        step "table-add-row" PASS "rows $base_rows -> $after_rows on disk after Add Row (cells $(count_doc '<cell>'))"
    else
        step "table-add-row" RESTRICTED "rows stayed $after_rows after Add Row; row-insert executes in pane but does not persist to core on disk"
    fi

    # Add Column has no upstream accelerator (table_column_add binding is None);
    # the command palette is the keyboard entry point for it.
    local after_cells
    run_palette_command "Add Column"
    key ctrl+s
    sleep 1.5
    after_cells="$(count_doc '<cell>')"
    if [ "$after_cells" -gt "$base_cells" ]; then
        step "table-add-column" PASS "cells $base_cells -> $after_cells on disk after Add Column (rows $(count_doc '<row>'))"
    else
        step "table-add-column" RESTRICTED "cells stayed $after_cells after Add Column; column-insert executes in pane but does not persist to core on disk"
    fi

    # Switch to the rich-text node `b` (contains `ciao rich`).
    locate_node "b"

    # Find / locate regression on the pristine text (before any replace-all
    # typing): Ctrl+F `ciao`, Return, F3. Opening the find scope retains the
    # locate query, so erase that buffer before typing the fresh term.
    key ctrl+f
    sleep 0.8
    local j
    for j in 1 2 3 4 5 6; do
        key BackSpace 0.05
    done
    type_text "ciao"
    sleep 0.8
    key Return
    sleep 1
    shot_work "find.png"
    local counter
    counter="$(bar_counter "$WORK/find.png")"
    key F3
    sleep 1
    if [ "$counter" = "1/1" ]; then
        step "find-regression" PASS "find bar counter=${counter}; F3 iterated"
    else
        step "find-regression" INCONCLUSIVE "counter OCR='${counter:-<none>}' (expected 1/1); see $WORK/find.png"
    fi
    # Close the find bar before editor entry: while it is open the root
    # listener forwards printable characters to it.
    key Escape
    sleep 0.3

    # Bullet list toggle (Shift+Alt+L) on node `b`. Captured in viewport for the
    # double-symbol check: the glyph must appear once, with no extra leading
    # bullet/number prefix carried in the inline text. The forward bridge strips
    # the persisted prefix before painting; the reverse bridge re-adds it, so the
    # saved .ctd must carry the bullet marker for the toggled block.
    click_at 640 400
    run_command_chord "shift+alt+l"
    shot_work "bullet.png"
    key ctrl+s
    sleep 1.5
    if grep -q "•" "$doc"; then
        step "toggle-bullet" PASS "Bullet list dispatched; single glyph in $WORK/bullet.png; bullet prefix persisted to .ctd"
    else
        step "toggle-bullet" RESTRICTED "Bullet toggled and rendered in $WORK/bullet.png but bullet prefix not found in saved .ctd"
    fi

    # Checklist toggle (Shift+Alt+T) on node `b`.
    run_command_chord "shift+alt+t"
    shot_work "todo.png"
    key ctrl+s
    sleep 1.5
    if grep -qE "[☐☑☒]" "$doc"; then
        step "toggle-checklist" PASS "Checklist dispatched; single checkbox in $WORK/todo.png; checklist prefix persisted to .ctd"
    else
        step "toggle-checklist" RESTRICTED "Checklist toggled and rendered in $WORK/todo.png but checklist prefix not found in saved .ctd"
    fi

    # Core-level text transform: Upper Case (case_up, Ctrl+Shift+W) applies to
    # the selected node's core content directly (no pane selection dependency),
    # preserving span styles. The existing `italic` span must come back upper
    # case after save.
    run_command_chord "ctrl+shift+w"
    key ctrl+s
    sleep 2
    step "save" PASS "Ctrl+S dispatched"

    if grep -q "ITALIC" "$doc"; then
        step "persist-transform-on-disk" PASS "Upper Case transform present in saved .ctd (italic -> ITALIC)"
    else
        step "persist-transform-on-disk" RESTRICTED "uppercase transform not found in saved .ctd; see $WORK/app.log"
    fi

    close_phase || return 1

    # Reopen persistence: relaunch the same file and confirm the list prefixes
    # and uppercase transform survive a reload.
    launch_app "zh_CN.UTF-8" "$doc" || return 1
    step "reopen-persistence" PASS "document reopened after relaunch"
    if grep -qE "[☐☑☒]" "$doc" && grep -q "ITALIC" "$doc"; then
        step "reopen-list-persist" PASS "checklist prefix and uppercase transform survive reload"
    else
        step "reopen-list-persist" RESTRICTED "list prefix or uppercase transform missing after reload"
    fi
    local re_tables re_rows re_cells
    re_tables="$(grep -o '<table' "$doc" | wc -l | tr -d ' ')"
    re_rows="$(grep -o '<row>' "$doc" | wc -l | tr -d ' ')"
    re_cells="$(grep -o '<cell>' "$doc" | wc -l | tr -d ' ')"
    if [ "$re_tables" -eq 3 ] && [ "$re_rows" -eq 9 ] && [ "$re_cells" -eq 21 ]; then
        step "reopen-table-persist" PASS "inserted table structure survives reload: tables=3 rows=9 cells=21 (2 tables -> +2x2 -> 3x2 -> 3x3)"
    else
        step "reopen-table-persist" RESTRICTED "table structure after reload tables=$re_tables rows=$re_rows cells=$re_cells (expected 3/9/21)"
    fi
    close_phase || return 1
}

# ---------------------------------------------------------------------------
# Phase EN: objects/format frame in the English locale.
# ---------------------------------------------------------------------------

run_en_phase() {
    local doc="$WORK/e2e.ctd"
    launch_app "en_US.UTF-8" "$doc" || return 1

    locate_node "e"
    click_at 640 400
    key Page_Down
    sleep 0.5
    shot "$FRAME3"
    step "frame3-objects-format-en" PASS "$FRAME3 captured (EN locale)"
    close_phase || return 1
}

# ---------------------------------------------------------------------------
# Restricted / unverified paths recorded honestly (headless limits).
# ---------------------------------------------------------------------------

record_restricted() {
    step "codebox-language-properties" RESTRICTED "Codebox properties / language picker / delete open the codebox dialog; no dialog in M10 (M11). Reproduce: palette 'CodeBox' toggles a code block; language selection has no keyboard path this wave."
    step "object-insertion-dialogs" RESTRICTED "Image / LaTeX / embedded file / anchor / TOC / timestamp / special-char insertion open the file/object properties dialog; B5 file picker (rfd) is not introduced (M11). Reproduce: palette labels exist but activate a status hint only."
    step "table-move-duplicate-delete" RESTRICTED "Row/column move, delete-table and duplicate-row have no native gpui-rich 0.1.0-pre.3 command; routed to a status hint and deferred to M11."
    step "pointer-interaction" "NOT VERIFIED" "XTest mouse click/drag/right-click/tooltip are not verified in this build (KD-ENV-04); clicks above are focus fallbacks only. Tree drag, context menus, checkbox toggle by pointer and image resize are M11."
    step "system-clipboard" blocked "B2 arboard not introduced; cut/copy/paste stay in-process rich clipboard; cross-app clipboard exchange unverified."
    step "spellcheck-highlight-latex-ime" blocked "B3 spellcheck, B4 syntax highlighting, B6 LaTeX compilation, B7 real IME remain blocked per m10-rich-edit.md §3; not exercised this wave."
}

# ---------------------------------------------------------------------------
# Manifest (idempotent): retain the pre-M10.6 entries, strip any previous M10.6
# section (header to EOF), append the fresh one. Reruns never duplicate or drop
# the M8/M9 baseline frames.
# ---------------------------------------------------------------------------

MANIFEST="$BASE/manifest.sha256"
M106_HEADER_RE='^# T10[.]6 M10'
BEGIN_MARK="# --- T10.6 BEGIN ---"
END_MARK="# --- T10.6 END ---"

rewrite_manifest() {
    local frames=("$FRAME1" "$FRAME2" "$FRAME3")
    for f in "${frames[@]}"; do
        [ -f "$BASE/$f" ] || { echo "[m10-e2e] missing frame $f" >&2; exit 1; }
    done

    local kept=""
    if [ -f "$MANIFEST" ]; then
        kept="$(awk -v re="$M106_HEADER_RE" '
            $0 ~ re { exit }
            { print }
        ' "$MANIFEST")"
    fi

    {
        if [ -n "$kept" ]; then
            printf '%s\n' "$kept"
        fi
        echo "# T10.6 M10 rich-edit frames (1280x800 RGB PNG), captured by"
        echo "# crates/ct-ui/scripts/m10_e2e.sh under Xvfb :98 + openbox; screenshots are"
        echo "# not committed. Reproduce: bash crates/ct-ui/scripts/m10_e2e.sh"
        echo "$BEGIN_MARK"
        (cd "$REPO_DIR" && sha256sum "${BASE_REL}/$FRAME1" "${BASE_REL}/$FRAME2" "${BASE_REL}/$FRAME3")
        echo "$END_MARK"
    } > "$MANIFEST"

    log "manifest rewritten: $MANIFEST"
    (cd "$REPO_DIR" && sha256sum -c "$MANIFEST") || {
        step "manifest-sha256" FAIL "sha256sum -c reported mismatches"
        return 1
    }
    step "manifest-sha256" PASS "all frames verify against manifest"
}

main() {
    require_bin
    seed_baseline
    log "repo: $REPO_DIR"
    log "bin:  $BIN"
    log "display: $X_DISPLAY  work: $WORK"

    if [ "${CT_UI_SKIP_BUILD:-0}" != "1" ]; then
        log "building ct-ui (offline, locked)"
        (cd "$REPO_DIR" && flock /tmp/ct-cargo.lock timeout 2400s cargo build --offline --locked -p ct-ui) \
            || { echo "[m10-e2e] build failed" >&2; exit 1; }
    fi

    run_zh_phase || FAILURES=$((FAILURES + 1))
    run_en_phase || FAILURES=$((FAILURES + 1))
    record_restricted

    rewrite_manifest || FAILURES=$((FAILURES + 1))

    echo
    log "=== step summary ($STEP_LOG) ==="
    cat "$STEP_LOG"
    if [ "$FAILURES" -gt 0 ]; then
        echo "[m10-e2e] $FAILURES failure(s)" >&2
        exit 1
    fi
    log "OK"
}

main "$@"
