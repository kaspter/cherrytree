#!/usr/bin/env python3
"""校验 docs/rust/plan/decisions.md 中 D1-D6 决策记录是否齐备。

用法: python3 scripts/check_decisions.py --require D1,D2,D3,D4,D5,D6
规则（计划 §14）: 未获 AH 明确修改前按默认值执行并记录；每条须有 状态 与 结论。
"""
import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DECISIONS = ROOT / "docs/rust/plan/decisions.md"
VALID_STATUS = {"default-adopted", "approved", "confirmed", "adopted", "modified"}


def parse(text: str) -> dict:
    blocks = {}
    cur = None
    for line in text.splitlines():
        m = re.match(r"^##\s+(D\d+)\b", line)
        if m:
            cur = m.group(1)
            blocks[cur] = {"status": None, "conclusion": None}
            continue
        if cur is None:
            continue
        m = re.match(r"^\s*-\s*状态\s*[:：]\s*(.+?)\s*$", line)
        if m:
            blocks[cur]["status"] = m.group(1).strip()
        m = re.match(r"^\s*-\s*结论\s*[:：]\s*(.+?)\s*$", line)
        if m:
            blocks[cur]["conclusion"] = m.group(1).strip()
    return blocks


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--require", default="D1,D2,D3,D4,D5,D6")
    ap.add_argument("--file", default=str(DECISIONS))
    args = ap.parse_args()
    path = Path(args.file)
    if not path.is_file():
        print(f"FAIL: 决策文件不存在 {path}")
        return 1
    blocks = parse(path.read_text(encoding="utf-8"))
    bad = 0
    for d in [x.strip() for x in args.require.split(",") if x.strip()]:
        b = blocks.get(d)
        if not b:
            print(f"FAIL {d}: 缺少记录")
            bad += 1
            continue
        if b["status"] not in VALID_STATUS:
            print(f"FAIL {d}: 状态无效 {b['status']!r}")
            bad += 1
        if not b["conclusion"]:
            print(f"FAIL {d}: 缺少结论")
            bad += 1
    if bad:
        print(f"FAIL: {bad} 项决策记录不满足")
        return 1
    print(f"PASS: {len([d for d in args.require.split(',') if d.strip()])} 项决策记录齐备")
    return 0


if __name__ == "__main__":
    sys.exit(main())
