#!/usr/bin/env python3
"""Targeted next-stage Blood benchmark: exact committed search results, cache/memory/CPU traces.

Compares the checkpoint binary with the latest binary using synthetic non-musical bulk
fixtures. The query is designed to have exactly one committed result at every fixture size;
the verifier structurally asserts count text + first row present + second row absent instead
of accepting suggestions or a generic non-empty crop.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import shutil
import statistics
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402

APPS = ["checkpoint", "latest"]
SIZES = [100, 1000, 10000, 50000]
TRIALS = 6


def make_fixture(src_fixture: Path, dst: Path, n: int) -> Path:
    dst.mkdir(parents=True, exist_ok=True)
    wav = dst / "tone-alpha.wav"
    if not wav.exists():
        shutil.copyfile(src_fixture / "tone-alpha.wav", wav)
    tracks = []
    for i in range(n):
        title = "Needle Synthetic Tone 00000" if i == 0 else f"Synthetic Tone {i:05d}"
        tracks.append({
            "id": f"bulk-{i:05d}", "title": title, "artist": "Synthetic Fixture",
            "album": "Synthetic Fixture Album", "path": "tone-alpha.wav",
            "duration_ms": 45000, "tone_hz": 440, "kind": "tone",
        })
    (dst / "library.json").write_text(json.dumps({
        "schema": 2,
        "provenance": "Targeted synthetic benchmark fixture; generated non-musical tone path only; exactly one title contains Needle.",
        "tracks": tracks, "playlists": [],
    }, ensure_ascii=False))
    return dst



def crop_mae_file(a: Path, b: Path, box: tuple[int, int, int, int]) -> float:
    ia = Image.open(a).convert("RGB").crop(box)
    ib = Image.open(b).convert("RGB").crop(box)
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0

def stat_rgb(im: Image.Image, box: tuple[int, int, int, int]) -> tuple[float, float]:
    st = ImageStat.Stat(im.crop(box))
    return sum(st.mean) / 3.0, sum(st.stddev) / 3.0


def exact_one_result(im: Image.Image) -> tuple[bool, dict]:
    count_mean, count_std = stat_rgb(im, (270, 170, 520, 210))
    row1_mean, row1_std = stat_rgb(im, (270, 200, 900, 260))
    row2_mean, row2_std = stat_rgb(im, (300, 280, 850, 330))
    ok = count_std > 8.0 and row1_std > 8.0 and row2_std < 0.5
    return ok, {
        "count_mean": round(count_mean, 3), "count_std": round(count_std, 3),
        "row1_mean": round(row1_mean, 3), "row1_std": round(row1_std, 3),
        "row2_mean": round(row2_mean, 3), "row2_std": round(row2_std, 3),
        "expected_count": 1,
    }


def mae_file(a: Path, b: Path) -> float:
    ia = Image.open(a).convert("RGB")
    ib = Image.open(b).convert("RGB")
    if ia.size != ib.size:
        return 255.0
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0


def trace_usage(pid: int, seconds: float, interval: float = 0.1) -> list[dict]:
    rows = []
    start_ticks = ev.proc_usage(pid)["cpu_ticks"]
    t0 = time.monotonic()
    hz = 100.0
    while time.monotonic() - t0 < seconds:
        before = ev.proc_usage(pid)
        time.sleep(interval)
        after = ev.proc_usage(pid)
        elapsed = time.monotonic() - t0
        hz = 100.0
        inst_cpu = (after["cpu_ticks"] - before["cpu_ticks"]) * 100.0 / (hz * max(0.001, interval))
        rows.append({
            "elapsed_s": round(elapsed, 3), **after,
            "cpu_percent_one_core_interval": round(inst_cpu, 3),
            "cpu_ticks_delta_from_start": after["cpu_ticks"] - start_ticks,
        })
    return rows


class TargetedBench:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.out = Path(args.out).resolve()
        self.work = Path(args.work).resolve()
        self.bench = self.out / "targeted-benchmark"
        self.bench.mkdir(parents=True, exist_ok=True)
        self.raw: list[dict] = []
        self.summary: dict[str, object] = {}
        src_fixture = Path("fixtures").resolve()
        self.fixtures = {
            n: make_fixture(src_fixture, self.work / f"targeted-fixture-{n}", n)
            for n in SIZES
        }

    def binary_for(self, app: str) -> str:
        return self.args.checkpoint_binary if app == "checkpoint" else self.args.latest_binary

    def launch(self, app: str, fixture: Path) -> float:
        self.sb.args.blood_binary = self.binary_for(app)
        self.sb.blood_fixture = fixture
        self.sb.theme = "dark"
        t0 = time.monotonic()
        self.sb.launch_blood("dark", 1280, 800, fixture)
        return time.monotonic() - t0

    def add(self, metric: str, app: str, trial: int, value: float, n: int | None = None) -> None:
        self.raw.append({"metric": metric, "app": app, "trial": trial + 1, "fixture_size": n, "value": round(value, 4)})

    def wait_exact_result(self, timeout: float = 15.0) -> tuple[float | None, dict, Path]:
        probe = self.bench / "_probe_exact.png"
        t0 = time.monotonic()
        details = {}
        while time.monotonic() - t0 < timeout:
            self.sb.shot(probe)
            im = Image.open(probe).convert("RGB")
            ok, details = exact_one_result(im)
            if ok:
                return (time.monotonic() - t0, details, probe)
            time.sleep(0.025)
        return None, details, probe

    def search_trial(self, app: str, n: int, trial: int) -> dict:
        fixture = self.fixtures[n]
        launch_s = self.launch(app, fixture)
        before = self.bench / "_search_before.png"
        self.sb.shot(before)
        self.sb.key("ctrl+f", 0.25, "blood")
        env = self.sb.app_env("blood")
        self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        self.sb.x("key", "--clearmodifiers", "BackSpace", env=env)
        time.sleep(0.3)
        self.sb.shot(before)
        self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        self.sb.x("type", "--clearmodifiers", "--delay", "2", "needle", env=env)
        t0 = time.monotonic()

        # Instant suggestions must appear before the committed debounce boundary.
        suggest_probe = self.bench / "_probe_suggest.png"
        suggest_latency = None
        while time.monotonic() - t0 < 0.55:
            self.sb.shot(suggest_probe)
            if crop_mae_file(before, suggest_probe, (260, 120, 1000, 165)) > 0.05:
                suggest_latency = (time.monotonic() - t0) * 1000.0
                break
            time.sleep(0.012)

        # Committed results are accepted only when the structural exact-one-result verifier passes.
        result_latency = None
        details = {}
        deadline = t0 + 15.0
        probe = self.bench / "_probe_exact.png"
        while time.monotonic() < deadline:
            self.sb.shot(probe)
            im = Image.open(probe).convert("RGB")
            ok, details = exact_one_result(im)
            if ok:
                result_latency = (time.monotonic() - t0) * 1000.0
                break
            time.sleep(0.025)
        if result_latency is not None and trial == 0:
            final_shot = self.bench / f"exact-one-{app}-{n}.png"
            shutil.copyfile(probe, final_shot)
            (self.bench / f"exact-one-{app}-{n}.json").write_text(json.dumps(details, indent=2) + "\n")
        usage = ev.measure_usage(self.sb.app_pid, 1.5)
        self.sb.stop_app()
        return {
            "launch_s": launch_s,
            "suggest_ms": suggest_latency,
            "result_ms": result_latency,
            "exact_details": details,
            "usage_after_results": usage,
        }

    def stale_cancel_check(self, app: str) -> dict:
        fixture = self.fixtures[10000]
        self.launch(app, fixture)
        env = self.sb.app_env("blood")
        self.sb.key("ctrl+f", 0.25, "blood")
        self.sb.x("type", "--clearmodifiers", "--delay", "2", "needle", env=env)
        time.sleep(0.15)
        self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        self.sb.x("type", "--clearmodifiers", "--delay", "2", "zzzzzz", env=env)
        time.sleep(0.9)
        shot = self.bench / f"stale-cancel-{app}.png"
        self.sb.shot(shot)
        im = Image.open(shot).convert("RGB")
        # Inspect only the row-leading cover/title area. The centered empty-state
        # explanation intentionally occupies the wider row crop and must not be
        # mistaken for a stale result row.
        _, row1_std = stat_rgb(im, (270, 200, 420, 260))
        _, row2_std = stat_rgb(im, (300, 280, 850, 330))
        passed = row1_std < 4.0 and row2_std < 0.5
        result = {"passed": passed, "row1_std": round(row1_std, 3), "row2_std": round(row2_std, 3),
                  "sequence": "type needle; after 150 ms replace with zzzzzz before the 550 ms debounce; verify no stale needle row appears",
                  "screenshot": shot.name}
        self.sb.stop_app()
        return result

    def startup_interactive(self, app: str, trial: int) -> dict:
        fixture = self.fixtures[1000]
        self.sb.args.blood_binary = self.binary_for(app)
        self.sb.blood_fixture = fixture
        self.sb.theme = "dark"
        # fresh_window_visible_time supplies a mapped/first-visible upper bound and leaves the app running.
        mapped, visible = ev.fresh_window_visible_time(self.sb, "blood", "dark", {"dir": fixture}, None)
        before = self.bench / "_interactive_before.png"
        after = self.bench / "_interactive_after.png"
        self.sb.shot(before)
        t0 = time.monotonic()
        self.sb.key("ctrl+f", 0.15, "blood")
        self.sb.type_text("n", 0.15, "blood")
        interactive_delta = None
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline:
            self.sb.shot(after)
            if mae_file(before, after) > 0.02:
                interactive_delta = time.monotonic() - t0
                break
            time.sleep(0.015)
        if interactive_delta is None:
            interactive_delta = 3.0
        interactive = visible + interactive_delta
        self.sb.stop_app()
        return {"mapped_s": mapped, "visible_s": visible, "input_response_s": interactive_delta, "interactive_s": interactive}

    def trace_scenario(self, app: str, scenario: str) -> dict:
        fixture = self.fixtures[50000]
        self.launch(app, fixture)
        if scenario == "idle":
            time.sleep(0.5)
        elif scenario == "search_committed":
            env = self.sb.app_env("blood")
            self.sb.key("ctrl+f", 0.25, "blood")
            self.sb.x("type", "--clearmodifiers", "--delay", "2", "needle", env=env)
            time.sleep(1.0)
        elif scenario == "playing":
            ev.start_playing(self.sb, "blood", required=False)
        rows = trace_usage(self.sb.app_pid, 3.0, 0.1)
        cpus = [r["cpu_percent_one_core_interval"] for r in rows]
        out = {
            "samples": rows,
            "n": len(rows),
            "process_tree_note": "RSS/PSS/ticks are summed over the process tree by proc_usage; this app normally has no child processes in fixture mode",
            "rss_start": rows[0]["rss_mib"] if rows else None,
            "rss_end": rows[-1]["rss_mib"] if rows else None,
            "pss_end": rows[-1]["pss_mib"] if rows else None,
            "threads_end": rows[-1]["threads"] if rows else None,
            "cpu_median": round(statistics.median(cpus), 3) if cpus else None,
            "cpu_p95": round(ev.percentile(sorted(cpus), 0.95), 3) if cpus else None,
        }
        (self.bench / f"trace-{scenario}-{app}.json").write_text(json.dumps(out, indent=2) + "\n")
        self.sb.stop_app()
        return {k: v for k, v in out.items() if k != "samples"}

    def run(self) -> int:
        self.sb = ev.Sandbox(self.args)
        try:
            self.sb.start()
            platform = {
                "host": ev.platform_uname(),
                "checkpoint_binary_sha256": hashlib.sha256(Path(self.args.checkpoint_binary).read_bytes()).hexdigest(),
                "latest_binary_sha256": hashlib.sha256(Path(self.args.latest_binary).read_bytes()).hexdigest(),
                "display": self.sb.display,
                "renderer": "Mesa lavapipe software Vulkan (software rasterizer; no GPU acceleration)",
                "checkpoint_binary": str(Path(self.args.checkpoint_binary).resolve()),
                "latest_binary": str(Path(self.args.latest_binary).resolve()),
                "query": "needle",
                "expected_committed_result_count": 1,
                "fixture_sizes": SIZES,
            }

            # Startup first visible vs input-responsive interactive point on 1k fixture.
            startup = {a: [] for a in APPS}
            for trial in range(TRIALS):
                for app in rotate_apps(trial):
                    r = self.startup_interactive(app, trial)
                    startup[app].append(r)
                    for k in ("mapped_s", "visible_s", "interactive_s"):
                        self.add(f"startup_{k}", app, trial, r[k], 1000)
                print(f"targeted: startup trial {trial+1}/{TRIALS}", flush=True)
            for app in APPS:
                for k in ("mapped_s", "visible_s", "interactive_s"):
                    self.summary[f"{app}_startup_{k}"] = ev.summary_stats([r[k] for r in startup[app]])

            # Exact-one-result search, suggestions and committed results.
            for n in SIZES:
                lat_suggest = {a: [] for a in APPS}
                lat_result = {a: [] for a in APPS}
                exact_failures = []
                rss_after = {a: [] for a in APPS}
                for trial in range(TRIALS):
                    for app in rotate_apps(trial):
                        r = self.search_trial(app, n, trial)
                        if r["suggest_ms"] is not None:
                            lat_suggest[app].append(r["suggest_ms"])
                            self.add("search_instant_suggestions_ms", app, trial, r["suggest_ms"], n)
                        if r["result_ms"] is None:
                            lat_result[app].append(15000.0)
                            exact_failures.append({"app": app, "n": n, "trial": trial + 1, "details": r["exact_details"]})
                        else:
                            lat_result[app].append(r["result_ms"])
                        rss_after[app].append(r["usage_after_results"]["rss_mib_end"])
                        self.add("search_committed_exact_one_ms", app, trial, lat_result[app][-1], n)
                        self.add("search_result_rss_mib", app, trial, r["usage_after_results"]["rss_mib_end"], n)
                    print(f"targeted: search {n} trial {trial+1}/{TRIALS}", flush=True)
                for app in APPS:
                    self.summary[f"{app}_search_{n}_instant_suggestions_ms"] = {
                        **ev.summary_stats(lat_suggest[app]),
                        "note": "instant suggestion surface; must remain below the 550 ms debounce boundary",
                    }
                    self.summary[f"{app}_search_{n}_committed_exact_one_ms"] = {
                        **ev.summary_stats(lat_result[app]),
                        "expected_count": 1,
                        "assertion": "count text present + first result row present + second row area exactly blank; 15000 ms means failed/timeout",
                    }
                    self.summary[f"{app}_search_{n}_rss_after_results_mib"] = ev.summary_stats(rss_after[app])
                self.summary[f"search_{n}_exact_assertion_failures"] = exact_failures

            # Stale cancellation and high-frequency process-tree traces.
            stale = {app: self.stale_cancel_check(app) for app in APPS}
            self.summary["stale_response_cancellation"] = stale
            traces = {}
            for app in APPS:
                traces[app] = {}
                for scenario in ("idle", "search_committed", "playing"):
                    traces[app][scenario] = self.trace_scenario(app, scenario)
                    print(f"targeted: trace {app}/{scenario}", flush=True)
            self.summary["process_tree_traces_50k"] = traces

            generated = {
                "generated_at": ev.now_iso(),
                "platform": platform,
                "samples": self.raw,
                "summaries": self.summary,
                "methodology": "6 interleaved trials rotating checkpoint/latest order; timer starts after xdotool type dispatch; screenshots/assertions use exact structural committed-result criteria, not suggestion regexes",
            }
            (self.bench / "targeted-summary.json").write_text(json.dumps(self.summary, indent=2) + "\n")
            (self.bench / "targeted-raw.json").write_text(json.dumps(generated, indent=2) + "\n")
            with (self.bench / "targeted-raw.csv").open("w", newline="") as fh:
                wr = csv.writer(fh)
                wr.writerow(["metric", "app", "trial", "fixture_size", "value"])
                for r in self.raw:
                    wr.writerow([r["metric"], r["app"], r["trial"], r["fixture_size"] or "", r["value"]])
            print("targeted benchmark complete", flush=True)
            failed = any(self.summary.get(f"search_{n}_exact_assertion_failures") for n in SIZES)
            failed = failed or not all(x["passed"] for x in stale.values())
            return 1 if failed else 0
        finally:
            self.sb.stop()


def rotate_apps(trial: int) -> list[str]:
    return APPS if trial % 2 == 0 else list(reversed(APPS))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":140")
    ap.add_argument("--checkpoint-binary", required=True)
    ap.add_argument("--latest-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    args.blood_binary = args.latest_binary
    args.rust_binary = ""
    return TargetedBench(args).run()


if __name__ == "__main__":
    raise SystemExit(main())
