#!/usr/bin/env python3
"""Private production line-of-code and disk-budget auditor for Striker Slate."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
PROD_DIRS = [ROOT / "crates", ROOT / "web" / "src", ROOT / "web" / "styles", ROOT / "web" / "index.html"]
VALID_EXTS = {".rs", ".ts", ".css", ".html"}


def count_file(path: Path) -> tuple[int, int]:
    total = 0
    substantive = 0
    in_test_mod = False
    in_block_comment = False
    for raw in path.read_text(encoding="utf-8", errors="ignore").splitlines():
        total += 1
        stripped = raw.strip()
        if path.suffix == ".rs" and stripped.startswith("#[cfg(test)]"):
            in_test_mod = True
        if in_test_mod:
            continue
        if in_block_comment:
            if "*/" in stripped:
                in_block_comment = False
            continue
        if stripped.startswith("/*"):
            if "*/" not in stripped:
                in_block_comment = True
            continue
        if not stripped:
            continue
        if stripped.startswith("//") or stripped.startswith("<!--"):
            continue
        substantive += 1
    return total, substantive


def main() -> int:
    total_raw = 0
    total_sub = 0
    by_group: dict[str, int] = {}
    files: list[Path] = []
    for base in PROD_DIRS:
        if base.is_file():
            files.append(base)
        elif base.exists():
            for p in sorted(base.rglob("*")):
                if p.is_file() and p.suffix in VALID_EXTS:
                    if "tests" in p.parts or "dist" in p.parts or "node_modules" in p.parts:
                        continue
                    files.append(p)
    for p in files:
        raw, sub = count_file(p)
        total_raw += raw
        total_sub += sub
        rel = p.relative_to(ROOT)
        group = "/".join(rel.parts[:2]) if len(rel.parts) >= 2 else rel.parts[0]
        by_group[group] = by_group.get(group, 0) + sub
    print("Production LOC breakdown (excluding tests/comments/blanks/docs/generated):")
    for k, v in sorted(by_group.items()):
        print(f"  {k:24s}: {v:6d}")
    print(f"  TOTAL SUBSTANTIVE PROD  : {total_sub:6d} (raw non-test lines: {total_raw})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
