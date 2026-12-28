#!/usr/bin/env python3
"""Localized/theme/viewport visual matrix using only deterministic synthetic fixtures."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402

LABELS = {
    "ru": {"search": "Поиск", "wave": "Моя волна", "books": "Книги и подкасты", "library": "Коллекция", "search_placeholder": "Трек, альбом, исполнитель", "overview": "Обзор"},
    "en": {"search": "Search", "wave": "My Vibe", "books": "Books & Podcasts", "library": "My Collection", "search_placeholder": "Track, album, artist", "overview": "Overview"},
    "kk": {"search": "Іздеу", "wave": "Менің толқыным", "books": "Кітаптар мен подкасттар", "library": "Топтама", "search_placeholder": "Трек, альбом, орындаушы", "overview": "Шолу"},
    "uz": {"search": "Qidiruv", "wave": "Mening to‘lqinim", "books": "Kitoblar va podkastlar", "library": "Terma", "search_placeholder": "Trek, albom, ijrochi", "overview": "Umumiy"},
}


def has_name(harness: AppHarness, name: str, timeout: float = 0.5) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if name in harness.a11y.names():
            return True
        time.sleep(0.12)
    return name in harness.a11y.names()


def luminance(path: Path) -> float:
    from PIL import Image, ImageStat
    image = Image.open(path).convert("L")
    return round(float(ImageStat.Stat(image).mean[0]), 1)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/yandexfast")
    parser.add_argument("--out", required=True)
    parser.add_argument("--widths", default="900,1120,1440")
    args = parser.parse_args()
    root = Path(args.out).resolve()
    root.mkdir(parents=True, exist_ok=True)
    widths = [int(part) for part in args.widths.split(",") if part.strip()]
    rows: list[dict[str, object]] = []

    def check(lang: str, theme: str, width: int, name: str, passed: bool, detail: str, capture: Path | None = None) -> None:
        rows.append({
            "locale": lang,
            "theme": theme,
            "width": width,
            "check": name,
            "status": "PASS" if passed else "FAIL",
            "detail": detail,
            "capture": str(capture.relative_to(root)) if capture else "",
        })
        print(("PASS" if passed else "FAIL"), lang, theme, width, name, detail)

    for theme in ("dark", "light"):
        for lang in ("ru", "en", "kk", "uz"):
            out = root / f"{theme}-{lang}"
            metadata = FakeMetadataServer()
            harness = AppHarness(
                Path(args.binary).resolve(), out, 900, 800, theme, lang, True,
                metadata_server=metadata, progressive_audio=True,
            )
            try:
                harness.launch()
                labels = LABELS[lang]
                missing = [key for key in ("search", "wave", "books", "library") if not has_name(harness, labels[key], 1.0)]
                first = harness.capture(f"00-home-900-{theme}-{lang}")
                mean = luminance(first)
                theme_ok = mean < 110.0 if theme == "dark" else mean > 145.0
                check(lang, theme, 900, "localized sidebar labels visible", not missing, f"missing={missing}", first)
                check(lang, theme, 900, "theme luminance matches selected mode", theme_ok, f"mean={mean}", first)

                for width in widths:
                    harness.resize_to(width, 800)
                    home = harness.capture(f"{width}-home")
                    check(lang, theme, width, "home renders at viewport", has_name(harness, labels["wave"], 0.6), f"width={width}", home)
                    clicked_search = harness.mouse_click_object(labels["search"], settle=0.5)
                    search = harness.capture(f"{width}-search")
                    check(lang, theme, width, "search route opens by physical click", clicked_search and has_name(harness, labels["search_placeholder"], 0.5), f"clicked={clicked_search} placeholder={labels['search_placeholder']}", search)
                    clicked_library = harness.mouse_click_object(labels["library"], settle=0.5)
                    library = harness.capture(f"{width}-library")
                    check(lang, theme, width, "library route opens by physical click", clicked_library and has_name(harness, labels["overview"], 0.5), f"clicked={clicked_library} overview={labels['overview']}", library)
            finally:
                harness.finish()

    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    matrix = {
        "method": "real X11 GPUI app, AT-SPI labels, physical mouse clicks, synthetic loopback metadata/audio fixtures; no external account/API/media",
        "counts": counts,
        "rows": rows,
    }
    (root / "locale-visual-matrix.json").write_text(json.dumps(matrix, ensure_ascii=False, indent=2))
    lines = [
        "# Locale/theme/viewport visual matrix",
        "",
        "Real X11 GPUI app evidence; synthetic loopback fixtures only.",
        "",
        "| locale | theme | width | check | status | detail | capture |",
        "|---|---|---:|---|---|---|---|",
    ]
    for row in rows:
        lines.append(f"| {row['locale']} | {row['theme']} | {row['width']} | {row['check']} | {row['status']} | {str(row['detail']).replace('|','/')} | {row['capture']} |")
    lines.append("")
    lines.append(f"Counts: `{json.dumps(counts, sort_keys=True)}`")
    (root / "locale-visual-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts, "total", len(rows))
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
