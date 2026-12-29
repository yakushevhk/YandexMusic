#!/usr/bin/env python3
"""Three-way interleaved same-run benchmark: baseline Blood, optimized Blood, Rust reference.

Same synthetic fixture, X11 Xvfb 1600x1000, openbox, Mesa lavapipe software Vulkan,
PulseAudio null sink. Each trial rotates app order so thermal/scheduler drift is shared.
No network service or protected media; all metadata/tones are synthetic.
"""
from __future__ import annotations

import argparse
import csv
import json
import shutil
import statistics
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402

APPS = ["baseline", "opt", "rust"]
ROTATE = [["baseline", "opt", "rust"], ["opt", "rust", "baseline"], ["rust", "baseline", "opt"]]


def is_blood(app: str) -> bool:
    return app in ("baseline", "opt")


def runtime_blocked(app: str, bench: "Bench") -> bool:
    return app == "rust" and bench.rust_render_blocked


def rotate(order: list[str], trial: int) -> list[str]:
    shift = trial % len(order)
    return order[shift:] + order[:shift]


def schema1_fixture_copy(src: Path, dst: Path) -> Path:
    """Convert the current schema-2 synthetic fixture for the exact schema-1 baseline binary.

    The baseline correctly rejects schema 2. Keeping an explicit converted copy prevents a
    subtle benchmark bug where the baseline silently renders its empty-fixture state.
    """
    dst.mkdir(parents=True, exist_ok=True)
    for wav in src.glob("*.wav"):
        target = dst / wav.name
        if not target.exists() or target.stat().st_size != wav.stat().st_size:
            shutil.copyfile(wav, target)
    data = json.loads((src / "library.json").read_text())
    data["schema"] = 1
    for playlist in data.get("playlists", []):
        playlist.pop("readonly", None)
    (dst / "library.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    return dst


class Bench:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.out = Path(args.out).resolve()
        self.work = Path(args.work).resolve()
        self.bench_dir = self.out / "benchmark"
        self.bench_dir.mkdir(parents=True, exist_ok=True)
        self.raw_rows: list[dict] = []
        self.rust_render_blocked = False
        self.rust_render_block_reason = ""
        self.summary: dict[str, object] = {}
        self.shared = ev.prepare_shared_fixture(self.work)
        self.bulk_dirs: dict[int, Path] = {}
        for n in (100, 1000, 10000):
            d = self.work / f"bulk-fixture-{n}"
            d.mkdir(parents=True, exist_ok=True)
            if not (d / "tone-alpha.wav").exists():
                shutil.copyfile(self.shared["dir"] / "tone-alpha.wav", d / "tone-alpha.wav")
            tracks = [
                {"id": f"bulk-{i:05d}", "title": f"Synthetic Tone {i:05d}", "artist": "Synthetic Fixture",
                 "album": "Synthetic Fixture Album", "path": "tone-alpha.wav", "duration_ms": 45000,
                 "tone_hz": 440, "kind": "tone"} for i in range(n)
            ]
            (d / "library.json").write_text(json.dumps(
                {"schema": 2, "provenance": "Synthetic bulk benchmark fixture; generated non-musical tones only.",
                 "tracks": tracks, "playlists": []}, ensure_ascii=False))
            self.bulk_dirs[n] = d
        self.shared_baseline_dir = schema1_fixture_copy(self.shared["dir"], self.work / "shared-fixture-schema1")
        self.bulk_dirs_baseline = {
            n: schema1_fixture_copy(self.bulk_dirs[n], self.work / f"bulk-fixture-schema1-{n}")
            for n in self.bulk_dirs
        }

    def select_app(self, app: str) -> None:
        if app == "baseline":
            self.sb.args.blood_binary = self.args.baseline_binary
            lib = self.args.baseline_wgpu_lib
        elif app == "opt":
            self.sb.args.blood_binary = self.args.opt_binary
            lib = self.args.opt_wgpu_lib
        else:
            lib = self.args.opt_wgpu_lib
        self.sb.env["LD_LIBRARY_PATH"] = str(Path(lib).resolve()) + (
            ":" + self.base_ld if self.base_ld else "")

    def launch(self, app: str, theme: str, fixture_dir: Path, rust_fixture: dict | None, bulk_n: int | None = None) -> None:
        self.select_app(app)
        self.sb.blood_fixture = fixture_dir
        self.sb.theme = theme
        if is_blood(app):
            self.sb.launch_blood(theme, 1280, 800, fixture_dir)
        else:
            self.sb.metadata.bulk_n = bulk_n or 0
            self.sb.rust_fixture = rust_fixture
            self.sb.launch_rust(theme, 1280, 800, rust_fixture, self.shared)

    def fixture_for(self, app: str) -> Path:
        return self.shared_baseline_dir if app == "baseline" else self.shared["dir"]

    def bulk_fixture_for(self, app: str, n: int) -> Path:
        return self.bulk_dirs_baseline[n] if app == "baseline" else self.bulk_dirs[n]

    def launch_bulk(self, app: str, n: int, rust_fixture: dict | None) -> None:
        if is_blood(app):
            self.launch(app, "dark", self.bulk_fixture_for(app, n), None)
        else:
            self.sb.metadata.bulk_n = n
            self.select_app(app)
            self.sb.blood_fixture = self.shared["dir"]
            self.sb.theme = "dark"
            self.sb.rust_fixture = rust_fixture
            self.sb.launch_rust("dark", 1280, 800, rust_fixture, self.shared)

    def add_raw(self, metric: str, app: str, trial: int, value: float) -> None:
        self.raw_rows.append({"metric": metric, "app": app, "trial": trial + 1, "value": round(value, 4)})

    def run(self) -> int:
        self.sb = ev.Sandbox(self.args)
        self.sb.cover_server = ev.CoverServer(self.shared["covers"])
        self.sb.cover_server.__enter__()
        self.rand = None
        try:
            self.sb.start()
            self.sb.metadata.start()
            self.base_ld = ""
            self.rust_shared = ev.prepare_rust_fixture(self.work, self.shared, self.sb.cover_server.port)
            platform = {
                "host": ev.platform_uname(),
                "display": self.sb.display,
                "resolution": "1600x1000 Xvfb X11 (app window 1280x800)",
                "backend": "Mesa lavapipe software Vulkan (VK_ICD_FILENAMES=lvp_icd.json)",
                "audio": "PulseAudio 17.0 private null sink blood_test with monitor reader",
                "baseline_binary": str(Path(self.args.baseline_binary).resolve()),
                "opt_binary": str(Path(self.args.opt_binary).resolve()),
                "rust_binary": str(Path(self.args.rust_binary).resolve()),
                "baseline_wgpu_lib": str(Path(self.args.baseline_wgpu_lib).resolve()),
                "opt_wgpu_lib": str(Path(self.args.opt_wgpu_lib).resolve()),
                "interleave": "rotating app order per trial: " + " -> ".join(ROTATE[0]),
                "baseline_fixture": "schema-1 conversion of the same synthetic metadata; exact baseline rejects schema 2",
            }

            # Rust release preflight: on this host its GPUI/Vulkan window can map yet
            # remain uniformly blank/transparent. Detect that before spending hours on
            # input-to-visible timings that would otherwise be invalid timeouts.
            try:
                self.launch("rust", "dark", self.shared["dir"], self.rust_shared)
                time.sleep(1.2)
                preflight_png = self.bench_dir / "rust-render-preflight.png"
                self.sb.shot(preflight_png)
                im = Image.open(preflight_png).convert("RGB")
                extrema = im.getextrema()
                uniform = all((hi - lo) <= 2 for lo, hi in extrema)
                if uniform:
                    self.rust_render_blocked = True
                    self.rust_render_block_reason = "release v1.0.3 mapped an X11 window but rendered a uniform blank frame in the same Xvfb/lavapipe harness; runtime comparison BLOCKED"
                    (self.bench_dir / "rust-render-preflight.json").write_text(json.dumps({
                        "blocked": True,
                        "reason": self.rust_render_block_reason,
                        "screenshot": preflight_png.name,
                        "rgb_extrema": extrema,
                        "binary": str(Path(self.args.rust_binary).resolve()),
                    }, indent=2) + "\n")
                self.sb.stop_app()
            except Exception as exc:
                self.rust_render_blocked = True
                self.rust_render_block_reason = f"release v1.0.3 render preflight failed: {exc}"
                self.sb.stop_app()
            if self.rust_render_blocked:
                self.summary["rust_runtime_comparison"] = {
                    "blocked": True,
                    "reason": self.rust_render_block_reason,
                    "effect": "startup/input-to-visible/interactive CPU comparisons are skipped rather than reported as fake parity; static binary/package sizes are still reported",
                }

            # --- startup: 5 fresh launches each, interleaved by trial
            mapped = {a: [] for a in APPS}
            visible = {a: [] for a in APPS}
            for trial in range(5):
                for app in rotate(APPS, trial):
                    if runtime_blocked(app, self):
                        continue
                    self.select_app(app)
                    if is_blood(app):
                        m, v = ev.fresh_window_visible_time(self.sb, "blood", "dark", self.shared, None)
                    else:
                        m, v = ev.fresh_window_visible_time(self.sb, "rust", "dark", self.shared, self.rust_shared)
                    mapped[app].append(m)
                    visible[app].append(v)
                    self.add_raw("startup_to_mapped_window_s", app, trial, m)
                    self.add_raw("time_to_visible_first_frame_s", app, trial, v)
                    self.sb.stop_app()
                print(f"bench: startup trial {trial+1}/5 done", flush=True)
            for app in APPS:
                self.summary[f"{app}_startup_to_mapped_window_s"] = ev.summary_stats(mapped[app])
                self.summary[f"{app}_time_to_visible_first_frame_s"] = ev.summary_stats(visible[app])

            # --- home idle / tracks playing / tracks paused
            for scenario in ("home_idle", "tracks_playing", "tracks_paused"):
                values = {a: [] for a in APPS}
                peak = {a: {"rss_mib_peak": 0.0, "pss_mib_peak": 0.0} for a in APPS}
                for trial in range(5):
                    for app in rotate(APPS, trial):
                        if runtime_blocked(app, self):
                            continue
                        self.launch(app, "dark", self.fixture_for(app), self.rust_shared)
                        label = "blood" if is_blood(app) else "rust"
                        playback_ready = True
                        if scenario != "home_idle":
                            playback_ready = ev.start_playing(self.sb, label, required=False)
                            if playback_ready and scenario == "tracks_paused":
                                self.sb.key("space", 0.6, label)
                            time.sleep(0.4)
                        if not playback_ready:
                            self.sb.stop_app()
                            continue
                        m = ev.measure_usage(self.sb.app_pid, 5.0)
                        values[app].append(m)
                        peak[app]["rss_mib_peak"] = max(peak[app]["rss_mib_peak"], m["rss_mib_peak"])
                        peak[app]["pss_mib_peak"] = max(peak[app]["pss_mib_peak"], m["pss_mib_peak"])
                        self.add_raw(f"{scenario}_rss_mib", app, trial, m["rss_mib_end"])
                        self.add_raw(f"{scenario}_pss_mib", app, trial, m["pss_mib_end"])
                        self.add_raw(f"{scenario}_cpu_percent_one_core", app, trial, m["cpu_percent_one_core"])
                        self.add_raw(f"{scenario}_threads_end", app, trial, float(m["threads_end"]))
                        self.add_raw(f"{scenario}_voluntary_ctxt_per_s", app, trial, m["voluntary_ctxt_per_s"])
                        self.add_raw(f"{scenario}_involuntary_ctxt_per_s", app, trial, m["involuntary_ctxt_per_s"])
                        self.sb.stop_app()
                    print(f"bench: {scenario} trial {trial+1}/5 done", flush=True)
                for app in APPS:
                    self.summary[f"{app}_{scenario}"] = {
                        "rss_mib": ev.summary_stats([m["rss_mib_end"] for m in values[app]]),
                        "pss_mib": ev.summary_stats([m["pss_mib_end"] for m in values[app]]),
                        "cpu_percent_one_core": ev.summary_stats([m["cpu_percent_one_core"] for m in values[app]]),
                        "threads_end": ev.summary_stats([float(m["threads_end"]) for m in values[app]]),
                        "voluntary_ctxt_per_s": ev.summary_stats([m["voluntary_ctxt_per_s"] for m in values[app]]),
                        "involuntary_ctxt_per_s": ev.summary_stats([m["involuntary_ctxt_per_s"] for m in values[app]]),
                        "peak_rss_mib": round(peak[app]["rss_mib_peak"], 3),
                        "peak_pss_mib": round(peak[app]["pss_mib_peak"], 3),
                        "note": "5 s window per trial, /proc RSS/PSS and CPU ticks; CPU percent of one logical core",
                    }

            for app in APPS:
                for scenario in ("tracks_playing", "tracks_paused"):
                    key = f"{app}_{scenario}"
                    if key in self.summary and self.summary[key]["cpu_percent_one_core"]["n"] == 0:
                        self.summary[key]["blocked"] = True
                        self.summary[key]["reason"] = "no reachable playback control produced a PulseAudio sink input in this build; not measured rather than fabricating a comparison"

            # --- repeated navigation input-to-visible latency: one full page cycle per launch,
            # five interleaved launches per app (30 page switches/app).
            nav = {a: [] for a in APPS}
            nav_probe = self.bench_dir / "_probe_nav.png"
            nav_before = self.bench_dir / "_nav_before.png"
            for trial in range(5):
                for app in rotate(APPS, trial):
                    if runtime_blocked(app, self):
                        continue
                    self.launch(app, "dark", self.fixture_for(app), self.rust_shared)
                    label = "blood" if is_blood(app) else "rust"
                    env = self.sb.app_env(label)
                    for key in ("ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6", "ctrl+1"):
                        try:
                            self.sb.shot(nav_before)
                            base = Image.open(nav_before).convert("RGB")
                            t0 = time.monotonic()
                            self.sb.x("key", "--clearmodifiers", key, env=env)
                            latency = None
                            deadline = time.monotonic() + 1.5
                            while time.monotonic() < deadline:
                                time.sleep(0.012)
                                self.sb.shot(nav_probe)
                                im = Image.open(nav_probe).convert("RGB")
                                if im.size != base.size:
                                    continue
                                if sum(ImageStat.Stat(ImageChops.difference(base, im)).mean) / 3.0 > 0.25:
                                    latency = (time.monotonic() - t0) * 1000.0
                                    break
                            if latency is None:
                                latency = 1500.0
                            nav[app].append(latency)
                            self.add_raw("navigation_page_switch_input_to_visible_ms", app, trial, latency)
                        except Exception:
                            nav[app].append(1500.0)
                            self.add_raw("navigation_page_switch_input_to_visible_ms", app, trial, 1500.0)
                    self.sb.stop_app()
                print(f"bench: repeated navigation trial {trial+1}/5 done", flush=True)
            for app in APPS:
                self.summary[f"{app}_navigation_page_cycle"] = {
                    **ev.summary_stats(nav[app]),
                    "note": "30 repeated ctrl+2..6,ctrl+1 page switches per app; input-to-first-visible-pixel upper bound including X11 import capture overhead",
                }

            # --- search 100/1k/10k: warm template then 5 interleaved trials per app
            for n in (100, 1000, 10000):
                rust_bulk = ev.prepare_rust_fixture(self.work, self.shared, self.sb.cover_server.port, bulk_n=n)
                templates: dict[str, Image.Image] = {}
                for app in APPS:
                    if runtime_blocked(app, self):
                        continue
                    self.launch_bulk(app, n, rust_bulk)
                    label = "blood" if is_blood(app) else "rust"
                    self.sb.key("ctrl+f", 0.45, label)
                    time.sleep(0.25)
                    env = self.sb.app_env(label)
                    self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
                    self.sb.x("type", "--clearmodifiers", "--delay", "2", "tone", env=env)
                    # Do not mistake the instant suggestion popup for the final result page:
                    # let the 550 ms debounce expire before accepting a stable crop.
                    time.sleep(0.9)
                    # Wait for settled result crop
                    deadline = time.monotonic() + 15.0
                    prev = None
                    crop = None
                    while time.monotonic() < deadline:
                        probe = self.bench_dir / "_warm.png"
                        self.sb.shot(probe)
                        im = Image.open(probe).convert("RGB")
                        c = im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))
                        if prev is not None and c.size == prev.size and sum(ImageStat.Stat(ImageChops.difference(prev, c)).mean) / 3.0 < 0.4:
                            crop = c
                            break
                        prev = c
                        time.sleep(0.08)
                    if crop is None:
                        im = Image.open(self.bench_dir / "_warm.png").convert("RGB")
                        crop = im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))
                    templates[app] = crop
                    self.sb.stop_app()
                lat = {a: [] for a in APPS}
                for trial in range(5):
                    for app in rotate(APPS, trial):
                        if runtime_blocked(app, self):
                            continue
                        self.launch_bulk(app, n, rust_bulk)
                        label = "blood" if is_blood(app) else "rust"
                        self.sb.key("ctrl+f", 0.45, label)
                        time.sleep(0.2)
                        env = self.sb.app_env(label)
                        # clear field to idle first
                        self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
                        self.sb.x("key", "--clearmodifiers", "BackSpace", env=env)
                        time.sleep(0.35)
                        self.sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
                        t0 = time.monotonic()
                        self.sb.x("type", "--clearmodifiers", "--delay", "2", "tone", env=env)
                        t0 = time.monotonic()
                        ref = templates[app]
                        probe = self.bench_dir / "_probe_search.png"
                        latency = None
                        deadline = time.monotonic() + 15.0
                        while time.monotonic() < deadline:
                            self.sb.shot(probe)
                            im = Image.open(probe).convert("RGB")
                            c = im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))
                            r2 = ref.resize(c.size) if ref.size != c.size else ref
                            if sum(ImageStat.Stat(ImageChops.difference(r2, c)).mean) / 3.0 < 3.0:
                                latency = (time.monotonic() - t0) * 1000.0
                                break
                            time.sleep(0.015)
                        timed_out = latency is None
                        if latency is None:
                            latency = 15000.0
                        lat[app].append(latency)
                        self.add_raw(f"search_{n}_result_visible_ms_after_typing", app, trial, latency)
                        if timed_out:
                            self.add_raw(f"search_{n}_timeout_flag", app, trial, 1.0)
                        self.sb.stop_app()
                    print(f"bench: search {n} trial {trial+1}/5 done", flush=True)
                self.sb.metadata.bulk_n = 0
                for app in APPS:
                    self.summary[f"{app}_search_{n}"] = {
                        **ev.summary_stats(lat[app]),
                        "query": "tone",
                        "debounce_ms": 550,
                        "note": "fresh launch per trial, clear field then type tone; timer starts after typing dispatch; includes 550ms debounce + X11 import capture overhead; 15000ms cap flagged",
                    }

            # --- scroll 100/1k/10k (Rust 10k blocked by fixture cap)
            for n in (100, 1000, 10000):
                rust_bulk = ev.prepare_rust_fixture(self.work, self.shared, self.sb.cover_server.port, bulk_n=n)
                lat = {a: [] for a in APPS}
                for trial in range(5):
                    for app in rotate(APPS, trial):
                        if runtime_blocked(app, self) or (app == "rust" and n > 1000):
                            continue
                        self.launch_bulk(app, n, rust_bulk)
                        label = "blood" if is_blood(app) else "rust"
                        self.sb.key("ctrl+3", 0.5, label)
                        tx, ty = ev.tracks_tab_xy(self.sb)
                        self.sb.click(tx, ty, 0.5, label)
                        time.sleep(0.4)
                        v = ev.scroll_sample(self.sb, label, 720, 420)
                        lat[app].append(v)
                        self.add_raw(f"scroll_{n}_first_pixel_change_ms", app, trial, v)
                        self.sb.stop_app()
                    print(f"bench: scroll {n} trial {trial+1}/5 done", flush=True)
                for app in APPS:
                    if runtime_blocked(app, self):
                        self.summary[f"{app}_scroll_{n}"] = {"blocked": True, "reason": self.rust_render_block_reason}
                    elif app == "rust" and n > 1000:
                        self.summary[f"{app}_scroll_{n}"] = {"blocked": True,
                            "reason": "Rust fixture_track_limit clamped to 1000 in src/app.rs; 10k local library scroll not configurable"}
                    else:
                        self.summary[f"{app}_scroll_{n}"] = {
                            **ev.summary_stats(lat[app]),
                            "note": "input-to-first-changed-pixel upper bound via X11 import capture; includes capture overhead; Blood bulk lists paginate 60 rows/page; Rust virtualizes with fixture cap 1000",
                        }

            # --- sizes
            def fsize(p: str) -> dict:
                path = Path(p)
                if not path.exists():
                    return {"missing": str(path)}
                return {"bytes": path.stat().st_size, "sha256": ev.sha256_file(path)}
            sizes = {
                "baseline_binary": fsize(self.args.baseline_binary),
                "opt_binary": fsize(self.args.opt_binary),
                "rust_binary": fsize(self.args.rust_binary),
                "baseline_wgpu_lib": fsize(str(Path(self.args.baseline_wgpu_lib) / "libwgpu_native.so")),
                "opt_wgpu_lib": fsize(str(Path(self.args.opt_wgpu_lib) / "libwgpu_native.so")),
            }
            if self.args.blood_package:
                sizes["opt_package_tar_gz"] = fsize(self.args.blood_package)
            if self.args.baseline_package:
                sizes["baseline_package_tar_gz"] = fsize(self.args.baseline_package)
            if self.args.rust_package:
                sizes["rust_package_tar_gz"] = fsize(self.args.rust_package)
            self.summary["sizes"] = sizes
            raw = {"generated_at": ev.now_iso(), "platform": platform, "samples": self.raw_rows, "summaries": self.summary}
            (self.bench_dir / "raw.json").write_text(json.dumps(raw, indent=2) + "\n")
            with (self.bench_dir / "raw.csv").open("w", newline="") as fh:
                wr = csv.writer(fh)
                wr.writerow(["metric", "app", "trial", "value"])
                for r in self.raw_rows:
                    wr.writerow([r["metric"], r["app"], r["trial"], r["value"]])
            (self.bench_dir / "summary.json").write_text(json.dumps(self.summary, indent=2) + "\n")
            print("bench complete", flush=True)
            return 0
        finally:
            self.sb.metadata.bulk_n = 0
            self.sb.stop()
            if self.sb.cover_server:
                self.sb.cover_server.__exit__(None, None, None)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", default="/var/tmp/opencode-blood-work/opt1555")
    ap.add_argument("--display", default=":93")
    ap.add_argument("--baseline-binary", default="/var/tmp/opencode-blood-work/out-followup/yandexmusic-blood")
    ap.add_argument("--opt-binary", default="/var/tmp/opencode-blood-work/out-opt/yandexmusic-blood")
    ap.add_argument("--rust-binary", default="/var/tmp/opencode/rust-ref-3d1bf99-target/release/yandexfast")
    ap.add_argument("--baseline-wgpu-lib", default="/tmp/opencode/toolchains/wgpu-v29.0.1.1/lib")
    ap.add_argument("--opt-wgpu-lib", default="/var/tmp/opencode-blood-work/opt1555/wgpu-native-hint/lib")
    ap.add_argument("--baseline-package", default="/var/tmp/opencode-blood-work/package-followup/yandexmusic-blood-0.2.0-linux-x86_64.tar.gz")
    ap.add_argument("--blood-package", default="")
    ap.add_argument("--rust-package", default="/var/tmp/opencode-blood-work/package-followup/yandexfast-3d1bf99-linux-x86_64.tar.gz")
    args = ap.parse_args()
    # Sandbox expects .wgpu_lib attr in __init__; set to opt default (per-app override happens after init)
    args.wgpu_lib = args.opt_wgpu_lib
    b = Bench(args)
    # remove the LD_LIBRARY_PATH suffix Sandbox appended so base_ld is clean
    return b.run()


if __name__ == "__main__":
    raise SystemExit(main())
