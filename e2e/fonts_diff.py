"""Pixel-diffs two e2e/fonts.sh runs and compares their font bytes.

    uvx --with pillow python e2e/fonts_diff.py <before-dir> <after-dir>

Prints, per screenshot, how many pixels changed and writes a red-on-grey diff
image next to the "after" run (diff-<name>.png) for every screenshot that
changed. Then prints the average font bytes per page for each language.
"""

import csv
import sys
from collections import defaultdict
from pathlib import Path

from PIL import Image, ImageChops

before, after = Path(sys.argv[1]), Path(sys.argv[2])

changed = 0
for shot in sorted(before.glob("*.png")):
    a, b = Image.open(shot).convert("RGB"), Image.open(after / shot.name).convert("RGB")
    if a.size != b.size:
        print(f"{shot.name}: size {a.size} -> {b.size}")
        changed += 1
        continue
    mask = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v else 0)
    pixels = sum(1 for v in mask.getdata() if v)
    print(f"{shot.name}: {pixels} pixels changed")
    if pixels:
        changed += 1
        grey = b.convert("L").convert("RGB").point(lambda v: 128 + v // 2)
        grey.paste((220, 0, 0), mask=mask)
        grey.save(after / f"diff-{shot.name}")


def per_page(run: Path) -> dict[str, float]:
    bytes_, pages = defaultdict(int), defaultdict(set)
    with open(run / "fonts.tsv") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            bytes_[row["lang"]] += int(row["bytes"])
            pages[row["lang"]].add(row["page"])
    return {lang: bytes_[lang] / len(pages[lang]) for lang in bytes_}


print(f"\n{changed} screenshots changed\n\nlang  before  after  saved")
b, a = per_page(before), per_page(after)
for lang in b:
    print(f"{lang:4}  {b[lang] / 1000:5.1f}k  {a[lang] / 1000:5.1f}k  {1 - a[lang] / b[lang]:5.0%}")
