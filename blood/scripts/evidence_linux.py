#!/usr/bin/env python3
"""Reproducible Linux evidence capture for the synthetic Blood prototype.

Subcommands:
  screenshots  drive the real X11 window through required UI states and capture PNGs
  audio        play the synthetic WAV through the real ALSA/PulseAudio path and analyze capture
  bench        cold-start, idle, playing and paused RSS/PSS/CPU raw samples

The script starts its own private Xvfb + PulseAudio null-sink server in XDG_RUNTIME_DIR
(no system/global installs, no protected music, no network). Run it unprivileged with
writable --out and --runtime directories.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import time
import wave
from pathlib import Path

APP_NAME = "YandexMusic"


def now_iso() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def png_size(path: Path) -> tuple[int, int]:
    with path.open("rb") as f:
        head = f.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        return (0, 0)
    return struct.unpack(">II", head[16:24])


class Sandbox:
    def __init__(self, args: argparse.Namespace):
        self.args = args
        self.display = args.display
        self.runtime = Path(args.runtime).resolve()
        self.out = Path(args.out).resolve()
        self.log_dir = self.out / "logs"
        self.out.mkdir(parents=True, exist_ok=True)
        self.log_dir.mkdir(parents=True, exist_ok=True)
        self.runtime.mkdir(parents=True, exist_ok=True)
        try:
            os.chmod(self.runtime, 0o700)
        except OSError:
            pass
        self.procs: list[subprocess.Popen[bytes]] = []
        self.env = os.environ.copy()
        self.env["DISPLAY"] = self.display
        self.env["XDG_RUNTIME_DIR"] = str(self.runtime)
        if "HOME" not in self.env or not os.access(self.env["HOME"], os.W_OK):
            self.env["HOME"] = str(self.runtime / "home")
            Path(self.env["HOME"]).mkdir(parents=True, exist_ok=True)
        self.pulse_socket = self.runtime / "native"
        self.env["PULSE_SERVER"] = f"unix:{self.pulse_socket}"
        self.env["LD_LIBRARY_PATH"] = str(Path(args.wgpu_lib).resolve()) + (
            ":" + self.env["LD_LIBRARY_PATH"] if self.env.get("LD_LIBRARY_PATH") else ""
        )
        self.env["BLOOD_MUSIC_FIXTURE_DIR"] = str(Path(args.fixtures).resolve())
        self.env["VK_ICD_FILENAMES"] = "/usr/share/vulkan/icd.d/lvp_icd.json"
        self.window = None

    def start(self) -> None:
        display_num = self.display.lstrip(":")
        if not self.display.startswith(":"):
            raise SystemExit("--display must be a local X display such as :97")
        sock = Path(f"/tmp/.X11-unix/X{display_num}")
        if sock.exists():
            raise SystemExit(f"display {self.display} already has a socket; choose another --display")
        xlog = (self.log_dir / "xvfb.log").open("wb")
        self.procs.append(
            subprocess.Popen(
                ["Xvfb", self.display, "-screen", "0", "1280x820x24", "-nolisten", "tcp", "-ac"],
                stdout=xlog,
                stderr=subprocess.STDOUT,
                env=self.env,
            )
        )
        for _ in range(100):
            if sock.exists():
                break
            time.sleep(0.05)
        else:
            raise RuntimeError("Xvfb did not create its socket")
        plog = (self.log_dir / "pulseaudio.log").open("wb")
        self.procs.append(
            subprocess.Popen(
                [
                    "pulseaudio",
                    "--daemonize=no",
                    "--exit-idle-time=-1",
                    "--log-target=stderr",
                    "-n",
                    "--load=module-native-protocol-unix socket=%s auth-anonymous=1" % self.pulse_socket,
                    "--load=module-null-sink sink_name=blood_test sink_properties=device.description=BloodTest",
                    "--load=module-always-sink",
                ],
                stdout=plog,
                stderr=subprocess.STDOUT,
                env=self.env,
            )
        )
        for _ in range(100):
            if self.pulse_socket.exists():
                break
            time.sleep(0.05)
        else:
            raise RuntimeError("PulseAudio did not create its native socket")
        self.check(["pactl", "info"])
        # Keep a monitor reader attached so PulseAudio's virtual null sink consumes
        # samples in real time (like a virtual cable with a recorder attached).
        self.procs.append(
            subprocess.Popen(
                ["parec", "--device=blood_test.monitor", "--format=s16le", "--rate=48000", "--channels=2"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                env=self.env,
            )
        )
        time.sleep(0.15)

    def check(self, argv: list[str], timeout: float = 10.0) -> str:
        p = subprocess.run(argv, env=self.env, text=True, capture_output=True, timeout=timeout)
        if p.returncode != 0:
            raise RuntimeError(f"command failed {argv}: {p.stderr.strip()}")
        return p.stdout

    def stop(self) -> None:
        if self.window is not None:
            self.stop_app()
        for proc in reversed(self.procs):
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    proc.kill()
        self.procs.clear()

    def launch_app(self) -> subprocess.Popen[bytes]:
        self.window = None
        app_log = (self.log_dir / "app-runtime.log").open("ab")
        proc = subprocess.Popen(
            [str(Path(self.args.binary).resolve())],
            cwd=str(Path(self.args.fixtures).resolve().parent),
            env=self.env,
            stdout=app_log,
            stderr=subprocess.STDOUT,
        )
        deadline = time.time() + 12.0
        wid = None
        while time.time() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"app exited early with code {proc.returncode}")
            out = subprocess.run(["xdotool", "search", "--name", APP_NAME], env=self.env, text=True, capture_output=True)
            ids = [x.strip() for x in out.stdout.splitlines() if x.strip().isdigit()]
            if ids:
                wid = ids[-1]
                break
            time.sleep(0.01)
        if wid is None:
            proc.kill()
            raise RuntimeError("app window was not mapped")
        self.window = wid
        self.proc = proc
        return proc

    def stop_app(self) -> None:
        p = getattr(self, "proc", None)
        self.window = None
        if p is not None and p.poll() is None:
            p.terminate()
            try:
                p.wait(timeout=4)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait(timeout=2)
        self.proc = None
        time.sleep(0.25)

    def x(self, *args: str, timeout: float = 6.0) -> str:
        return self.check(["xdotool", *args], timeout=timeout)

    def click(self, x: int, y: int, settle: float = 0.25) -> None:
        self.x("mousemove", str(x), str(y), "click", "1")
        time.sleep(settle)

    def key(self, key: str, settle: float = 0.25) -> None:
        self.x("key", "--clearmodifiers", key)
        time.sleep(settle)

    def type_text(self, text: str, settle: float = 0.15) -> None:
        self.x("type", "--clearmodifiers", "--delay", "22", text)
        time.sleep(settle)

    def shot(self, path: Path) -> None:
        self.check(["import", "-window", self.window, str(path)], timeout=10.0)

    def crop(self, path: Path, geometry: str) -> None:
        self.check(["import", "-window", self.window, "-crop", geometry, str(path)], timeout=10.0)

    def window_geometry(self) -> dict[str, int]:
        txt = self.x("getwindowgeometry", "--shell", self.window)
        vals: dict[str, int] = {}
        for line in txt.splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                if k in {"X", "Y", "WIDTH", "HEIGHT", "SCREEN"} and v.strip().isdigit():
                    vals[k] = int(v.strip())
        return vals


def manage_app(sb: Sandbox):
    captured: list[dict[str, object]] = []

    def capture(name: str, action: str) -> None:
        p = sb.out / "screenshots" / f"{name}.png"
        p.parent.mkdir(parents=True, exist_ok=True)
        sb.shot(p)
        w, h = png_size(p)
        if (w, h) != (1280, 820):
            raise RuntimeError(f"unexpected screenshot size {w}x{h} for {name}")
        captured.append(
            {
                "name": name,
                "file": f"screenshots/{p.name}",
                "action": action,
                "width": w,
                "height": h,
                "bytes": p.stat().st_size,
                "sha256": sha256_file(p),
            }
        )

    return capture, captured


def cmd_screenshots(args: argparse.Namespace) -> int:
    sb = Sandbox(args)
    capture, captured = manage_app(sb)
    try:
        sb.start()
        sb.launch_app()
        time.sleep(0.8)
        geometry = sb.window_geometry()
        capture("01-library-dark", "initial window; Library page dark theme")
        sb.key("t")
        capture("02-library-light", "keyboard t; light theme")
        sb.key("t")
        sb.click(80, 169)  # Playlist nav
        capture("03-playlist-dark", "sidebar Playlist; Test Signals playlist dark")
        sb.key("t")
        capture("04-playlist-light", "keyboard t; light theme playlist")
        sb.key("t")
        sb.click(80, 78)  # Search nav
        capture("05-search-idle-dark", "sidebar Search; idle phase")
        sb.key("slash", settle=0.2)
        sb.type_text("tone", settle=0.22)
        capture("06-search-loading-dark", "typed query tone; loading skeleton before 600ms timer")
        time.sleep(0.55)
        capture("07-search-results-dark", "local search completed; 4 synthetic results")
        sb.x("key", "--clearmodifiers", "ctrl+a")
        sb.type_text("zzz", settle=0.65)
        capture("08-search-empty-dark", "query zzz; empty state")
        sb.x("key", "--clearmodifiers", "ctrl+a")
        sb.type_text("error", settle=0.65)
        capture("09-search-error-dark", "query error; synthetic error-state hook")
        sb.click(1122, 50)  # theme toggle
        capture("10-search-error-light", "theme toggle button; light error state")
        sb.click(1122, 50)
        sb.click(80, 125)  # Library nav to move focus away from field
        sb.key("question")
        capture("11-help-dark", "keyboard ?; keyboard-shortcuts overlay")
        sb.key("Escape")
        sb.click(80, 212)  # Queue nav
        capture("12-queue-dark", "sidebar Queue; 5 synthetic items")
        sb.click(1207, 104)  # Clear queue
        sb.click(1122, 50)
        capture("13-queue-empty-light", "Clear queue + light theme; empty queue state")
        sb.click(1122, 50)
        sb.click(80, 372)  # Empty Playlist sidebar entry
        sb.click(1122, 50)
        capture("14-playlist-empty-light", "Empty Playlist sidebar entry; light empty playlist state")
        sb.click(1122, 50)
        sb.click(80, 280)  # Test Signals sidebar entry
        sb.click(1178, 136)  # Play all
        time.sleep(1.9)
        capture("15-playing-dark", "Play all on Test Signals; local WAV playing")
        sb.key("space", settle=0.35)
        capture("16-paused-dark", "Space; paused state")
        manifest = {
            "generated_at": now_iso(),
            "platform": "Linux x86_64 X11 Xvfb 1280x820x24, Mesa lavapipe software Vulkan, PulseAudio null sink blood_test with active monitor reader",
            "window_geometry": geometry,
            "fixture": "blood/fixtures/library.json + generated synthetic tones/silence only",
            "screenshots": captured,
        }
        (sb.out / "screenshots-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        print(f"captured {len(captured)} screenshots to {sb.out / 'screenshots'}")
        return 0
    finally:
        sb.stop()


def parse_sink_inputs(sb: Sandbox) -> tuple[str, list[str]]:
    txt = sb.check(["pactl", "list", "short", "sink-inputs"])
    lines = [line for line in txt.splitlines() if line.strip()]
    return txt, lines


def analyze_pcm(path: Path, seconds: float) -> dict[str, float]:
    raw = path.read_bytes()
    n = len(raw) // 4  # s16le stereo
    vals = []
    peak = 0.0
    sumsq = 0.0
    crossings = 0
    prev = 0.0
    for i in range(n):
        l = struct.unpack_from("<hh", raw, i * 4)[0] / 32768.0
        vals.append(l)
        if abs(l) > peak:
            peak = abs(l)
        sumsq += l * l
    rms = math.sqrt(sumsq / max(1, n))
    # Ignore 5% edges and estimate tone frequency by positive zero crossings.
    a = int(n * 0.05)
    b = int(n * 0.95)
    for i in range(a + 1, b):
        if vals[i - 1] <= 0.0 < vals[i]:
            crossings += 1
    span_s = max(1e-6, (b - a) / 48000.0)
    freq = crossings / span_s
    db = 20.0 * math.log10(rms) if rms > 0 else -120.0
    return {
        "bytes": len(raw),
        "frames": n,
        "seconds": round(seconds, 3),
        "rms": round(rms, 6),
        "peak": round(peak, 6),
        "rms_dbfs": round(db, 2),
        "estimated_frequency_hz": round(freq, 2),
    }


def capture_monitor(sb: Sandbox, out_path: Path, seconds: float) -> tuple[float, str]:
    t0 = time.monotonic()
    with out_path.open("wb") as f:
        p = subprocess.Popen(
            ["parec", "--device=blood_test.monitor", "--format=s16le", "--rate=48000", "--channels=2"],
            env=sb.env,
            stdout=f,
            stderr=subprocess.PIPE,
        )
        time.sleep(seconds)
        p.terminate()
        try:
            _, err = p.communicate(timeout=3)
        except subprocess.TimeoutExpired:
            p.kill()
            _, err = p.communicate()
    elapsed = time.monotonic() - t0
    return elapsed, (err or b"").decode(errors="replace")


def crop_diff(sb: Sandbox, a: Path, b: Path) -> int:
    p = subprocess.run(["compare", "-metric", "AE", str(a), str(b), "null:"], env=sb.env, text=True, capture_output=True)
    txt = (p.stderr or p.stdout or "").strip()
    m = re.search(r"\d+", txt)
    return int(m.group(0)) if m else (0 if p.returncode == 0 else -1)


def cmd_audio(args: argparse.Namespace) -> int:
    sb = Sandbox(args)
    raw_dir = sb.out / "audio"
    raw_dir.mkdir(parents=True, exist_ok=True)
    result: dict[str, object] = {}
    try:
        sb.start()
        sb.launch_app()
        time.sleep(0.8)
        sb.key("space", settle=0.45)  # global play: Tone Alpha
        txt_play, lines_play = parse_sink_inputs(sb)
        if not lines_play:
            raise RuntimeError("no PulseAudio sink-input while playing")
        sb.shot(sb.out / "screenshots" / "audio-playing.png")
        # Position region changes while playing.
        p1 = raw_dir / "pos-playing-1.png"
        p2 = raw_dir / "pos-playing-2.png"
        sb.crop(p1, "70x24+330+784")
        time.sleep(1.1)
        sb.crop(p2, "70x24+330+784")
        playing_pos_diff = crop_diff(sb, p1, p2)
        # Capture real monitor output for 1.4s.
        wav_play = raw_dir / "capture-playing-synthetic-tone-alpha.wav"
        pcm_play = raw_dir / "capture-playing.raw"
        elapsed_play, err_play = capture_monitor(sb, pcm_play, 1.4)
        raw = pcm_play.read_bytes()
        with wave.open(str(wav_play), "wb") as w:
            w.setnchannels(2)
            w.setsampwidth(2)
            w.setframerate(48000)
            w.writeframes(raw)
        play_stats = analyze_pcm(pcm_play, elapsed_play)
        # Pause and verify frozen position + silent monitor capture.
        sb.key("space", settle=0.4)
        txt_pause, lines_pause = parse_sink_inputs(sb)
        sb.shot(sb.out / "screenshots" / "audio-paused.png")
        p3 = raw_dir / "pos-paused-1.png"
        p4 = raw_dir / "pos-paused-2.png"
        sb.crop(p3, "70x24+330+784")
        time.sleep(1.1)
        sb.crop(p4, "70x24+330+784")
        paused_pos_diff = crop_diff(sb, p3, p4)
        pcm_pause = raw_dir / "capture-paused.raw"
        elapsed_pause, err_pause = capture_monitor(sb, pcm_pause, 1.0)
        pause_stats = analyze_pcm(pcm_pause, elapsed_pause)
        # Sanity checks: real 440 Hz synthetic tone, real silence when paused.
        passed = (
            play_stats["rms"] > 0.02
            and 425.0 <= play_stats["estimated_frequency_hz"] <= 455.0
            and pause_stats["rms"] < 0.002
            and playing_pos_diff > 0
            and paused_pos_diff == 0
        )
        result = {
            "generated_at": now_iso(),
            "platform": "Linux x86_64; ALSA default -> PulseAudio 17.0 module-null-sink blood_test with active monitor reader; synthetic Tone Alpha 440 Hz",
            "sink_inputs_playing": lines_play,
            "sink_inputs_paused_count": len(lines_pause),
            "playing_capture": play_stats,
            "paused_capture": pause_stats,
            "position_region_changed_while_playing_pixels": playing_pos_diff,
            "position_region_changed_while_paused_pixels": paused_pos_diff,
            "capture_stderr_playing": err_play,
            "capture_stderr_paused": err_pause,
            "capture_wav": "audio/capture-playing-synthetic-tone-alpha.wav",
            "passed": passed,
        }
        (sb.out / "audio-manifest.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result, indent=2))
        return 0 if passed else 1
    finally:
        sb.stop()


def proc_usage(pid: int) -> dict[str, float | int]:
    rss_kib = 0
    pss_kib = 0
    ticks = 0
    try:
        for line in open(f"/proc/{pid}/status", encoding="utf-8"):
            if line.startswith("VmRSS:"):
                rss_kib = int(line.split()[1])
        try:
            for line in open(f"/proc/{pid}/smaps_rollup", encoding="utf-8"):
                if line.startswith("Pss:"):
                    pss_kib = int(line.split()[1])
        except OSError:
            pass
        parts = open(f"/proc/{pid}/stat", encoding="utf-8").read().split()
        ticks = int(parts[13]) + int(parts[14])
    except OSError:
        pass
    return {"rss_mib": round(rss_kib / 1024.0, 2), "pss_mib": round(pss_kib / 1024.0, 2), "cpu_ticks": ticks}


def measure_window(pid: int, seconds: float) -> dict[str, float | int | list]:
    hz = os.sysconf("SC_CLK_TCK")
    samples = []
    before = proc_usage(pid)
    t0 = time.monotonic()
    for _ in range(max(1, int(round(seconds / 0.25)))):
        time.sleep(0.25)
        samples.append(proc_usage(pid))
    elapsed = max(0.001, time.monotonic() - t0)
    after = proc_usage(pid)
    cpu_percent = (after["cpu_ticks"] - before["cpu_ticks"]) * 100.0 / (hz * elapsed)
    rss_values = [before["rss_mib"]] + [float(s["rss_mib"]) for s in samples]
    pss_values = [before["pss_mib"]] + [float(s["pss_mib"]) for s in samples]
    return {
        "seconds": round(elapsed, 3),
        "rss_mib_end": after["rss_mib"],
        "pss_mib_end": after["pss_mib"],
        "rss_mib_peak": round(max(rss_values), 2),
        "pss_mib_peak": round(max(pss_values), 2),
        "cpu_percent_one_core": round(cpu_percent, 3),
        "samples_rss_mib": [round(float(v), 2) for v in rss_values],
        "samples_pss_mib": [round(float(v), 2) for v in pss_values],
    }


def cmd_bench(args: argparse.Namespace) -> int:
    sb = Sandbox(args)
    out: dict[str, object] = {
        "generated_at": now_iso(),
        "platform": "Linux x86_64, X11 Xvfb 1280x820x24, Mesa lavapipe software Vulkan, PulseAudio null sink blood_test with active monitor reader",
        "workload": "synthetic fixture blood/fixtures/library.json; 5 tones/silence; window 1280x820 dark Library",
        "method": "fresh process per trial; startup wall time from spawn to X11 window mapped; RSS/PSS from /proc/<pid> status/smaps_rollup sampled every 250 ms over 5 s; CPU percent of one logical core from /proc/<pid>/stat ticks",
        "binary": str(Path(args.binary).resolve()),
        "binary_sha256": sha256_file(Path(args.binary).resolve()),
        "binary_bytes": Path(args.binary).resolve().stat().st_size,
        "app_launches": [],
    }
    try:
        sb.start()
        # Cold start: 5 fresh launches, no interaction.
        startup_samples = []
        for i in range(5):
            t0 = time.monotonic()
            sb.launch_app()
            dt = time.monotonic() - t0
            startup_samples.append(round(dt, 3))
            sb.stop_app()
        out["cold_start_to_mapped_window_seconds"] = {
            "samples": startup_samples,
            "min": min(startup_samples),
            "median": round(statistics.median(startup_samples), 3),
            "max": max(startup_samples),
        }
        # Scenarios: 3 fresh trials each, 5 seconds sampling.
        scenarios = ["home_idle", "fixture_playing", "fixture_paused"]
        raw: dict[str, list[dict[str, object]]] = {s: [] for s in scenarios}
        for trial in range(1, 4):
            # idle
            sb.launch_app()
            time.sleep(1.0)
            raw["home_idle"].append({"trial": trial, **measure_window(sb.proc.pid, 5.0)})
            sb.stop_app()
            # playing
            sb.launch_app()
            time.sleep(0.8)
            sb.key("space", settle=0.45)
            _, lines = parse_sink_inputs(sb)
            if not lines:
                raise RuntimeError(f"no sink-input during playing trial {trial}")
            raw["fixture_playing"].append({"trial": trial, "sink_input_present": True, **measure_window(sb.proc.pid, 5.0)})
            sb.stop_app()
            # paused
            sb.launch_app()
            time.sleep(0.8)
            sb.key("space", settle=0.45)
            sb.key("space", settle=0.4)
            txt, lines = parse_sink_inputs(sb)
            corked = "corked: yes" in sb.check(["pactl", "list", "sink-inputs"]).lower()
            raw["fixture_paused"].append({"trial": trial, "sink_input_count": len(lines), "corked_seen": corked, **measure_window(sb.proc.pid, 5.0)})
            sb.stop_app()
        out["raw_samples"] = raw
        summary = {}
        for scenario, rows in raw.items():
            rss = [float(r["rss_mib_end"]) for r in rows]
            pss = [float(r["pss_mib_end"]) for r in rows]
            cpu = [float(r["cpu_percent_one_core"]) for r in rows]
            summary[scenario] = {
                "trials": len(rows),
                "rss_mib_end": {"min": min(rss), "median": round(statistics.median(rss), 2), "max": max(rss)},
                "pss_mib_end": {"min": min(pss), "median": round(statistics.median(pss), 2), "max": max(pss)},
                "cpu_percent_one_core": {"min": min(cpu), "median": round(statistics.median(cpu), 3), "max": max(cpu)},
            }
        out["summary"] = summary
        (sb.out / "benchmark-raw.json").write_text(json.dumps(out, indent=2) + "\n")
        print(json.dumps({"cold_start": out["cold_start_to_mapped_window_seconds"], "summary": summary}, indent=2))
        return 0
    finally:
        sb.stop()


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("screenshots", "audio", "bench"):
        p = sub.add_parser(name)
        p.add_argument("--binary", default="/var/tmp/opencode-blood-work/out/yandexmusic-blood")
        p.add_argument("--out", default="/var/tmp/opencode-owner-parity-20261229-0512/Blood-evidence")
        p.add_argument("--display", default=":97")
        p.add_argument("--runtime", default="/var/tmp/opencode-blood-work/evidence-runtime")
        p.add_argument("--fixtures", default="fixtures")
        p.add_argument("--wgpu-lib", default="/tmp/opencode/toolchains/wgpu-v29.0.1.1/lib")
    args = ap.parse_args()
    if args.cmd == "screenshots":
        return cmd_screenshots(args)
    if args.cmd == "audio":
        return cmd_audio(args)
    return cmd_bench(args)


if __name__ == "__main__":
    sys.exit(main())
