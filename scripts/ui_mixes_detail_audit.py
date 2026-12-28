#!/usr/bin/env python3
"""Deterministic synthetic Mixes/BlockEntities route audit."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402


def has_name(h: AppHarness, name: str, timeout: float = 0.5) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if name in h.a11y.names():  # type: ignore[union-attr]
            return True
        time.sleep(0.12)
    return name in h.a11y.names()  # type: ignore[union-attr]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    server = FakeMetadataServer()
    h = AppHarness(args.binary.resolve(), out, 1120, 800, "dark", "ru", True, metadata_server=server)
    rows: list[dict[str, object]] = []

    def check(name: str, passed: bool, detail: str, capture: Path | None = None) -> None:
        rows.append({"name": name, "status": "PASS" if passed else "FAIL", "detail": detail, "capture": capture.name if capture else ""})
        print(("PASS" if passed else "FAIL"), name, detail)

    try:
        h.launch()
        h.key("ctrl+f", settle=0.45)
        h.type_text("https://music.yandex.ru/mixes", settle=0.08)
        h.key("enter", settle=1.4)
        cap = h.capture("mixes-01-synthetic-page")
        first = has_name(h, "Synthetic Activities", 1.0)
        second = has_name(h, "Synthetic Focus Mix", 0.5)
        check("synthetic mixes deep-link renders deterministic cards", first and second, f"first={first} second={second}", cap)
        endpoint_seen = any(row["path"] == "/landing/block/mixes" for row in server.requests_snapshot())
        check("mixes route uses loopback fixture endpoint only", endpoint_seen, f"endpoint={endpoint_seen} requests={len(server.requests_snapshot())}", cap)

        before_open = h.open_log.read_text() if h.open_log.exists() else ""
        clicked = h.mouse_click_object("Synthetic Activities", settle=0.7)
        after_open = h.open_log.read_text() if h.open_log.exists() else ""
        expected = f"http://127.0.0.1:{server.port}/mix-activity"
        opened_loopback = expected in after_open and expected not in before_open
        cap = h.capture("mixes-02-activity-click")
        check("physical mix card click opens harmless loopback fixture link", clicked and opened_loopback, f"clicked={clicked} opened={opened_loopback}", cap)

        clicked_second = h.mouse_click_object("Synthetic Focus Mix", settle=0.7)
        after_second = h.open_log.read_text() if h.open_log.exists() else ""
        expected_second = f"http://127.0.0.1:{server.port}/mix-focus"
        opened_second = expected_second in after_second
        cap = h.capture("mixes-03-focus-click")
        check("second synthetic mix card remains independently clickable", clicked_second and opened_second, f"clicked={clicked_second} opened={opened_second}", cap)
    finally:
        h.finish()

    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    payload = {"method": "real X11 GPUI app, physical mouse/keyboard, loopback-only synthetic mixes metadata and harmless loopback open targets", "counts": counts, "rows": rows}
    (out / "mixes-detail-matrix.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# Synthetic Mixes/BlockEntities audit", "", "| check | status | detail | capture |", "|---|---|---|---|"]
    for row in rows:
        lines.append(f"| {row['name']} | {row['status']} | {str(row['detail']).replace('|','/')} | {row['capture']} |")
    lines.append(f"\nCounts: `{json.dumps(counts, sort_keys=True)}`")
    (out / "mixes-detail-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts)
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
