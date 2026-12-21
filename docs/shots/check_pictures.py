#!/usr/bin/env python3
"""Fail when a component or form page has no picture: a drawing in
img/components/, or a screenshot of its examples in img/examples/."""
import re
import sys
from pathlib import Path

DOCS = Path(__file__).resolve().parent.parent
bad = []
for d in ("components", "forms"):
    for page in sorted((DOCS / d).glob("*.md")):
        if page.name == "index.md":
            continue
        refs = re.findall(r"!\[[^\]]*\]\(([^)]+\.(?:svg|png))\)", page.read_text())
        ok = any(
            ("img/components/" in r or "img/examples/" in r) and (page.parent / r).resolve().is_file() for r in refs
        )
        if not ok:
            bad.append(str(page.relative_to(DOCS)))
if bad:
    print("pages without a picture:")
    for b in bad:
        print("  docs/" + b)
    sys.exit(1)
print("every page has a picture")
