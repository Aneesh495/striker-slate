#!/usr/bin/env python3
"""Verify Striker Slate public documentation formatting, links, and prose rules."""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

DOC_PATHS: list[pathlib.Path] = [ROOT / "README.md"]
DOCS_DIR = ROOT / "docs"
if DOCS_DIR.exists():
    DOC_PATHS.extend(sorted(DOCS_DIR.rglob("*.md")))

BANNED_PHRASES = [
    r"\u2014",  # em dash
    r"\u2013(?=\s)",  # standalone en dash
    r"\bprincipal engineer\b",
    r"\bstaff engineer\b",
    r"\bportfolio\b",
    r"\bworld-class\b",
    r"\bstate-of-the-art\b",
    r"\bcutting-edge\b",
    r"\bunmatched\b",
    r"\bproduction loc\b",
    r"\bsubstantive loc\b",
    r"\b30,172\b",
    r"\b30,000\+\s*loc\b",
]

LINK_RE = re.compile(r"!\[[^\]]*\]\(([^)]+)\)|\[[^\]]+\]\(([^)]+)\)")


def check_file(path: pathlib.Path) -> list[str]:
    errors: list[str] = []
    text = path.read_text(encoding="utf-8")
    rel = path.relative_to(ROOT)

    for line_no, line in enumerate(text.splitlines(), start=1):
        for pat in BANNED_PHRASES:
            if re.search(pat, line, flags=re.IGNORECASE):
                errors.append(f"{rel}:{line_no}: matches disallowed pattern `{pat}`")

    for match in LINK_RE.finditer(text):
        target = (match.group(1) or match.group(2) or "").strip()
        if not target or target.startswith(("http://", "https://", "#", "mailto:")):
            continue
        target_no_anchor = target.split("#", 1)[0]
        if not target_no_anchor:
            continue
        resolved = (path.parent / target_no_anchor).resolve()
        if not resolved.exists():
            errors.append(f"{rel}: broken relative link `{target}`")

    return errors


def main() -> int:
    if not (ROOT / "README.md").exists():
        print("lint_docs: README.md missing", file=sys.stderr)
        return 1

    all_errors: list[str] = []
    for doc in DOC_PATHS:
        if doc.exists():
            all_errors.extend(check_file(doc))

    if all_errors:
        for err in all_errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    print(f"lint_docs: checked {len(DOC_PATHS)} markdown files, 0 issues.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
