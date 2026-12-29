#!/usr/bin/env python3
"""Subset Inter static TTFs to the UI's Latin/Cyrillic/punctuation/symbol ranges.

Keeps hinting and OpenType layout features so rendered pixels match the full faces;
preserves the OFL license file alongside the fonts. Requires fontTools (pyftsubset).
Usage: python3 scripts/subset_fonts.py <input-dir> <output-dir>
"""
from __future__ import annotations
import subprocess, sys
from pathlib import Path

UNICODES = (
    "U+0020-007E,U+00A0-00FF,U+0400-04FF,U+2000-206F,U+20A0-20BF,"
    "U+2100-214F,U+2190-21FF,U+2200-22FF,U+2300-23FF,U+25A0-25FF,"
    "U+2600-26FF,U+2700-27BF"
)
FACES = ["Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf", "Inter-Bold.ttf"]

def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    dst.mkdir(parents=True, exist_ok=True)
    for face in FACES:
        subprocess.run([
            "pyftsubset", str(src / face),
            f"--unicodes={UNICODES}",
            "--layout-features=*",
            f"--output-file={dst / face}",
        ], check=True)
    for extra in ["Inter-LICENSE.txt", "fonts.conf"]:
        if (src / extra).exists():
            (dst / extra).write_bytes((src / extra).read_bytes())
    print(f"subset {len(FACES)} faces -> {dst}")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
