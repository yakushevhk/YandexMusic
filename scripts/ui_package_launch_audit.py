#!/usr/bin/env python3
"""Launch validation for an extracted local Linux package binary."""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness  # noqa: E402
from ui_polish_audit import has_name  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve()
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    rows: list[dict[str, object]] = []

    def check(name: str, passed: bool, detail: str, capture: Path | None = None) -> None:
        rows.append({"name": name, "status": "PASS" if passed else "FAIL", "detail": detail, "capture": capture.name if capture else ""})
        print(("PASS" if passed else "FAIL"), name, detail)

    h = AppHarness(binary, out, 1024, 800, "dark", "ru", True)
    try:
        h.launch()
        cap = h.capture("package-launch-fixture-home")
        startup = h.window_mapped_seconds or 0.0
        check("extracted package binary maps a real X11 window", 0 < startup < 5.0, f"startup={round(startup, 3)}s sha256={digest}", cap)
        shell_ok = all(has_name(h, name, 0.5) for name in ("Поиск", "Моя волна", "Коллекция")) and has_name(h, "Настроить", 0.5)
        check("packaged binary reaches synthetic fixture shell", shell_ok, f"shell={shell_ok}", cap)
    finally:
        h.finish()

    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    payload = {"binary_sha256": digest, "counts": counts, "rows": rows, "method": "extracted local validation tar binary launched with isolated generated fixture; no external service/account"}
    (out / "package-launch-matrix.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# Package launch validation", "", "| check | status | detail | capture |", "|---|---|---|---|"]
    for row in rows:
        lines.append(f"| {row['name']} | {row['status']} | {str(row['detail']).replace('|','/')} | {row['capture']} |")
    lines.append(f"\nCounts: `{json.dumps(counts, sort_keys=True)}`")
    (out / "package-launch-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts)
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
