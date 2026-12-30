#!/usr/bin/env python3
"""15-minute playback soak for the optimised Blood prototype (synthetic tone fixture).

Samples RSS/PSS, process CPU, thread count and optional audio RMS every interval while the
7-track synthetic queue loops (repeat All). Detects leaks via RSS slope/peak and alive checks.
Writes JSON + CSV under <out>/perf/.
"""
from __future__ import annotations
import argparse, csv, hashlib, json, statistics, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", default="/var/tmp/opencode-blood-work/opt1555")
    ap.add_argument("--display", default=":96")
    ap.add_argument("--wgpu-lib", default="/var/tmp/opencode-blood-work/opt1555/wgpu-native-hint/lib")
    ap.add_argument("--blood-binary", default="/var/tmp/opencode-blood-work/out-opt/yandexmusic-blood")
    ap.add_argument("--rust-binary", default="/var/tmp/opencode/rust-ref-3d1bf99-target/release/yandexfast")
    ap.add_argument("--seconds", type=float, default=900.0)
    ap.add_argument("--interval", type=float, default=15.0)
    args = ap.parse_args()
    out = Path(args.out).resolve(); (out / "perf").mkdir(parents=True, exist_ok=True)
    shared = ev.prepare_shared_fixture(Path(args.work))
    sb = ev.Sandbox(args); sb.cover_server = ev.CoverServer(shared["covers"]); sb.cover_server.__enter__()
    samples = []
    try:
        sb.start(); sb.metadata.start(); sb.blood_fixture = shared["dir"]; sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        ev.start_playing(sb, "blood")
        sb.key("r", 0.45, "blood")  # Off -> All so the 7-track synthetic queue loops
        pid = sb.app_pid
        t0 = time.monotonic()
        n = int(round(args.seconds / args.interval))
        audio_start = None
        for i in range(n):
            m = ev.measure_usage(pid, args.interval)
            threads = len(list(Path(f"/proc/{pid}/task").iterdir())) if Path(f"/proc/{pid}").exists() else 0
            rec = {"elapsed_s": round(time.monotonic() - t0, 2), **m, "threads": threads}
            if i == 0:
                raw = out / "perf" / "_soak_audio_start.raw"
                el, _ = ev.capture_monitor(sb, raw, 0.5)
                st = ev.analyze_pcm(raw, el)
                audio_start = {"rms": st["rms"], "frequency_hz": st["estimated_frequency_hz"]}
                rec["audio"] = audio_start
            samples.append(rec)
            print(json.dumps({"i": i + 1, "n": n, "elapsed_s": rec["elapsed_s"], "rss_mib": rec["rss_mib_end"],
                              "pss_mib": rec["pss_mib_end"], "cpu": rec["cpu_percent_one_core"],
                              "threads": threads}), flush=True)
        alive = sb.app_proc is not None and sb.app_proc.poll() is None
        raw = out / "perf" / "_soak_audio_end.raw"
        el, _ = ev.capture_monitor(sb, raw, 0.6)
        st_end = ev.analyze_pcm(raw, el)
        xs = [s["elapsed_s"] / 60.0 for s in samples]
        ys = [s["rss_mib_end"] for s in samples]
        xm, ym = statistics.mean(xs), statistics.mean(ys)
        denom = sum((x - xm) ** 2 for x in xs) or 1.0
        slope = sum((x - xm) * (y - ym) for x, y in zip(xs, ys)) / denom
        # The seven unique 45 s synthetic tracks warm decoder/allocator/cache paths on their
        # first playback. Measure leak slope after that first full rotation instead of treating
        # one-time warm-up steps as a continuing leak; retain raw samples either way.
        warmup_cutoff_s = 330.0
        post = [samp for samp in samples if samp["elapsed_s"] >= warmup_cutoff_s]
        post_slope = 0.0
        post_delta = 0.0
        post_span = 0.0
        if len(post) >= 2:
            pxs = [samp["elapsed_s"] / 60.0 for samp in post]
            pys = [samp["rss_mib_end"] for samp in post]
            pxm, pym = statistics.mean(pxs), statistics.mean(pys)
            pden = sum((x - pxm) ** 2 for x in pxs) or 1.0
            post_slope = sum((x - pxm) * (y - pym) for x, y in zip(pxs, pys)) / pden
            post_delta = post[-1]["rss_mib_end"] - post[0]["rss_mib_end"]
            post_span = max(pys) - min(pys)
        res = {
            "binary_sha256": hashlib.sha256(Path(args.blood_binary).read_bytes()).hexdigest(),
            "renderer": "Mesa lavapipe software Vulkan",
            "seconds_requested": args.seconds,
            "interval_s": args.interval,
            "samples": samples,
            "n": len(samples),
            "alive": alive,
            "rss_mib_start": samples[0]["rss_mib_end"],
            "rss_mib_end": samples[-1]["rss_mib_end"],
            "rss_mib_peak": max(ys),
            "rss_slope_mib_per_min": round(slope, 4),
            "pss_mib_start": samples[0]["pss_mib_end"],
            "pss_mib_end": samples[-1]["pss_mib_end"],
            "pss_mib_peak": max(s["pss_mib_end"] for s in samples),
            "cpu_median": round(statistics.median(s["cpu_percent_one_core"] for s in samples), 3),
            "cpu_p95": ev.percentile(sorted(s["cpu_percent_one_core"] for s in samples), 0.95),
            "threads_start": samples[0]["threads"],
            "threads_end": samples[-1]["threads"],
            "audio_start": audio_start,
            "audio_end": {"rms": st_end["rms"], "frequency_hz": st_end["estimated_frequency_hz"]},
            "warmup_cutoff_s": warmup_cutoff_s,
            "post_warmup_samples": len(post),
            "post_warmup_rss_start": post[0]["rss_mib_end"] if post else None,
            "post_warmup_rss_end": post[-1]["rss_mib_end"] if post else None,
            "post_warmup_rss_delta": round(post_delta, 4),
            "post_warmup_rss_span": round(post_span, 4),
            "post_warmup_rss_slope_mib_per_min": round(post_slope, 4),
            "raw_overall_note": "raw overall slope includes one-time first-playback warm-up steps for the seven unique synthetic tracks; post-warmup slope is the leak criterion",
            "passed": bool(alive and st_end["rms"] > 0.002 and len(post) >= 2 and abs(post_slope) < 0.1 and abs(post_delta) < 1.0 and post_span < 1.0),
        }
        (out / "perf" / "soak-15min.json").write_text(json.dumps(res, indent=2) + "\n")
        with (out / "perf" / "soak-15min.csv").open("w", newline="") as fh:
            wr = csv.writer(fh)
            wr.writerow(["elapsed_s", "rss_mib", "pss_mib", "cpu_percent_one_core", "threads"])
            for s in samples:
                wr.writerow([s["elapsed_s"], s["rss_mib_end"], s["pss_mib_end"], s["cpu_percent_one_core"], s["threads"]])
        print(json.dumps({k: res[k] for k in ("n", "alive", "rss_mib_start", "rss_mib_end", "rss_mib_peak",
                                               "rss_slope_mib_per_min", "pss_mib_start", "pss_mib_end",
                                               "cpu_median", "cpu_p95", "threads_start", "threads_end",
                                               "audio_start", "audio_end", "post_warmup_rss_slope_mib_per_min", "post_warmup_rss_delta", "passed")}, indent=2))
        return 0 if res["passed"] else 1
    finally:
        try:
            sb.stop()
        except Exception:
            pass
        if sb.cover_server:
            sb.cover_server.__exit__(None, None, None)


if __name__ == "__main__":
    raise SystemExit(main())
