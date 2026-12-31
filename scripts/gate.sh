#!/usr/bin/env bash
# 里程碑 Gate 自动判定：bash scripts/gate.sh M0
# 检查：status.json 任务全 done / 报告存在 / last_check exit=0 / 无 open blocker / known-diffs 与 acceptance 存在 / git 干净 / 无大文件或 out 入库
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
M="${1:-}"
case "$M" in
  M0) TASKS="T0.1 T0.2 T0.3 T0.4 T0.5" ;;
  M1) TASKS="T1.1 T1.2 T1.3 T1.4 T1.5 T1.6 T1.7" ;;
  M2) TASKS="T2.1 T2.2 T2.3 T2.4 T2.5 T2.6" ;;
  M3) TASKS="T3.1 T3.2 T3.3 T3.4 T3.5 T3.6" ;;
  M4) TASKS="T4.1 T4.2 T4.3 T4.4" ;;
  M5) TASKS="T5.1 T5.2 T5.3 T5.4 T5.5 T5.6 T5.7 T5.8 T5.9 T5.10 T5.11 T5.12" ;;
  M6) TASKS="T6.1 T6.2 T6.3 T6.4 T6.5 T6.6 T6.7" ;;
  M7) TASKS="T7.1" ;;
  P0) TASKS="P0.1 P0.2 P0.3 P0.4" ;;
  M8) TASKS="T8.1 T8.2 T8.3 T8.4 T8.5 T8.6 T8.7" ;;
  M9) TASKS="T9.1 T9.2 T9.3 T9.4 T9.5" ;;
  M10) TASKS="T10.1 T10.2 T10.3 T10.4 T10.5 T10.6" ;;
  M11) TASKS="T11.1 T11.2 T11.3 T11.4 T11.5 T11.6 T11.7" ;;
  *) echo "usage: gate.sh M0|M1|M2|M3|M4|M5|M6|M7|P0|M8|M9|M10|M11" >&2; exit 2 ;;
esac
FAIL=0
python3 - "$M" "$TASKS" <<'PY' || FAIL=1
import json, sys, subprocess
from pathlib import Path
m = sys.argv[1]; tasks = sys.argv[2].split()
st = json.loads(Path("docs/rust/plan/status.json").read_text(encoding="utf-8"))
bad = 0
for t in tasks:
    e = st.get("tasks", {}).get(t)
    if not e:
        print(f"FAIL {t}: status.json 无条目"); bad += 1; continue
    if e.get("state") != "done":
        print(f"FAIL {t}: state={e.get('state')}"); bad += 1
    if e.get("blocker"):
        print(f"FAIL {t}: blocker={e.get('blocker')}"); bad += 1
    rp = e.get("report") or f"docs/rust/reports/{t}.md"
    if not Path(rp).is_file():
        print(f"FAIL {t}: 缺少报告 {rp}"); bad += 1
    lc = e.get("last_check") or {}
    if lc.get("exit") != 0:
        print(f"FAIL {t}: last_check exit={lc.get('exit')}"); bad += 1
if bad == 0:
    print(f"PASS {m}: {len(tasks)} 个任务均 done 且检查通过")
else:
    print(f"FAIL {m}: {bad} 项不满足")
    sys.exit(1)
PY
if [ -f docs/rust/plan/blockers.md ] && grep -q '^\[BLOCKER\]' docs/rust/plan/blockers.md; then echo "FAIL: 存在 open blocker"; FAIL=1; fi
[ -f docs/rust/spec/known-diffs.md ] || { echo "FAIL: docs/rust/spec/known-diffs.md 缺失"; FAIL=1; }
[ -f docs/rust/spec/acceptance.md ] || { echo "FAIL: docs/rust/spec/acceptance.md 缺失"; FAIL=1; }
if [ -n "$(git status --porcelain)" ]; then echo "FAIL: git 工作区不干净"; FAIL=1; fi
if [ -n "$(git ls-files out | head -1)" ]; then echo "FAIL: out/ 被跟踪"; FAIL=1; fi
BIG=$(git ls-files -z | xargs -0 -I{} sh -c 'f="{}"; case "$f" in crates/ct-testkit/fixtures/*|tests/data_*/**|docs/rust/spikes/*) exit 0;; esac; s=$(stat -c %s "$f" 2>/dev/null || echo 0); [ "$s" -gt 1048576 ] && echo "$f $s"' | head -5)
if [ -n "$BIG" ]; then echo "FAIL: 存在 >1MB 入库文件: $BIG"; FAIL=1; fi
if [ "$FAIL" -eq 0 ]; then echo "GATE $M: PASS"; else echo "GATE $M: FAIL"; fi
exit $FAIL
