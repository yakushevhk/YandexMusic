#!/usr/bin/env python3
"""Corrected Blood-only search latency benchmark.

The first benchmark pass captured the instant suggestion popup as its template, so it
measured suggestion appearance rather than the debounced result page. This pass waits
beyond the 550 ms debounce before capturing the reference template and verifies that it
contains non-empty result content.
"""
from __future__ import annotations
import argparse, csv, json, sys, time
from pathlib import Path
from PIL import Image, ImageChops, ImageStat
sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
import bench_opt1555 as base  # noqa: E402

APPS = ["baseline", "opt"]


def crop_body(im: Image.Image) -> Image.Image:
    return im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))


def mae(a: Image.Image, b: Image.Image) -> float:
    if a.size != b.size:
        b = b.resize(a.size)
    return sum(ImageStat.Stat(ImageChops.difference(a, b)).mean) / 3.0


def bright_fraction(im: Image.Image) -> float:
    small = im.convert("L").resize((max(1, im.width // 4), max(1, im.height // 4)))
    data = list(small.getdata())
    return sum(1 for px in data if px > 100) / max(1, len(data))


def type_query(bench: base.Bench, app: str) -> float:
    label = "blood"
    bench.sb.key("ctrl+f", 0.45, label)
    time.sleep(0.2)
    env = bench.sb.app_env(label)
    bench.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
    bench.sb.x("key", "--clearmodifiers", "BackSpace", env=env)
    time.sleep(0.35)
    bench.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
    bench.sb.x("type", "--clearmodifiers", "--delay", "2", "tone", env=env)
    return time.monotonic()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":131")
    ap.add_argument("--baseline-binary", required=True)
    ap.add_argument("--opt-binary", required=True)
    ap.add_argument("--baseline-wgpu-lib", required=True)
    ap.add_argument("--opt-wgpu-lib", required=True)
    ap.add_argument("--rust-binary", default="")
    ap.add_argument("--rust-package", default="")
    ap.add_argument("--blood-package", default="")
    ap.add_argument("--baseline-package", default="")
    args = ap.parse_args()
    args.wgpu_lib = args.opt_wgpu_lib
    bench = base.Bench(args)
    bench.sb = ev.Sandbox(args)
    bench.sb.cover_server = ev.CoverServer(bench.shared["covers"])
    bench.sb.cover_server.__enter__()
    bench.base_ld = ""
    rows = []
    summary = {"method": "timer starts immediately after xdotool type dispatch; target is final debounced result body, not instant suggestions; 5 interleaved trials per app and fixture size"}
    try:
        bench.sb.start()
        bench.sb.metadata.start()
        rust_fixture = None
        for n in (100, 1000, 10000):
            templates: dict[str, Image.Image] = {}
            for app in APPS:
                bench.launch_bulk(app, n, rust_fixture)
                type_query(bench, app)
                # Let the 550 ms debounce expire and the result page render before accepting stability.
                time.sleep(0.9)
                probe = bench.bench_dir / "_search_corrected_warm.png"
                prev = None
                crop = None
                deadline = time.monotonic() + 6.0
                while time.monotonic() < deadline:
                    bench.sb.shot(probe)
                    c = crop_body(Image.open(probe).convert("RGB"))
                    if prev is not None and c.size == prev.size and mae(prev, c) < 0.2:
                        crop = c
                        break
                    prev = c
                    time.sleep(0.12)
                if crop is None:
                    raise RuntimeError(f"{app}/{n}: result crop never stabilized")
                bright = bright_fraction(crop)
                if bright < 0.0005:
                    raise RuntimeError(f"{app}/{n}: reference result crop is empty (bright fraction {bright:.6f})")
                crop_path = bench.bench_dir / f"search-{n}-{app}-reference-crop.png"
                crop.save(crop_path)
                templates[app] = crop
                bench.sb.stop_app()
            lat = {app: [] for app in APPS}
            for trial in range(5):
                for app in base.rotate(APPS, trial):
                    bench.launch_bulk(app, n, rust_fixture)
                    t0 = type_query(bench, app)
                    ref = templates[app]
                    probe = bench.bench_dir / "_search_corrected_probe.png"
                    latency = None
                    deadline = time.monotonic() + 15.0
                    while time.monotonic() < deadline:
                        bench.sb.shot(probe)
                        c = crop_body(Image.open(probe).convert("RGB"))
                        if mae(ref, c) < 3.0:
                            latency = (time.monotonic() - t0) * 1000.0
                            break
                        time.sleep(0.015)
                    if latency is None:
                        latency = 15000.0
                    lat[app].append(latency)
                    rows.append({"fixture_size": n, "app": app, "trial": trial + 1, "result_visible_ms_after_typing": round(latency, 4), "timeout": latency >= 15000.0})
                    bench.sb.stop_app()
                print(f"corrected search {n} trial {trial+1}/5 done", flush=True)
            for app in APPS:
                summary[f"{app}_search_{n}"] = {
                    **ev.summary_stats(lat[app]),
                    "query": "tone",
                    "debounce_ms": 550,
                    "timeouts": sum(1 for r in rows if r["fixture_size"] == n and r["app"] == app and r["timeout"]),
                }
        out = Path(args.out).resolve()
        out.mkdir(parents=True, exist_ok=True)
        (out / "corrected-search-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
        with (out / "corrected-search-raw.csv").open("w", newline="") as fh:
            wr = csv.DictWriter(fh, fieldnames=["fixture_size", "app", "trial", "result_visible_ms_after_typing", "timeout"])
            wr.writeheader(); wr.writerows(rows)
        print(json.dumps(summary, indent=2))
        return 0
    finally:
        bench.sb.metadata.bulk_n = 0
        bench.sb.stop()
        bench.sb.cover_server.__exit__(None, None, None)


if __name__ == "__main__":
    raise SystemExit(main())
