"""Paired n>=12 CPU-per-keystroke benchmark: baseline vs candidate on the same VM,
same display, same 10k fixture, interleaved ordering (ABAB) to cancel drift."""
import os, subprocess, time, json, sys
sys.path.insert(0,"/home/ubuntu/repos/YandexMusic/blood/scripts")
from bench_targeted_next import make_fixture
from pathlib import Path

DISP = ":176"
BINS = {
    "baseline": "/tmp/out-ux5/yandexmusic-blood",
    "candidate": "/tmp/out-dsp3/yandexmusic-blood",
}
N_PAIRS = 12
env = {**os.environ, "DISPLAY": DISP}
make_fixture(Path("/home/ubuntu/repos/YandexMusic/blood/fixtures"), Path("/tmp/fx10k"), 10000)
if not Path("/tmp/.X11-unix/X176").exists():
    subprocess.Popen(["Xvfb", DISP, "-screen", "0", "1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)

def measure_once(binpath):
    subprocess.run(["pkill", "-x", "yandexmusic-blo"], capture_output=True)
    time.sleep(0.5)
    p = subprocess.Popen(binpath, env={**env, "BLOOD_MUSIC_FIXTURE_DIR": "/tmp/fx10k"},
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd="/tmp/fx10k")
    time.sleep(6)
    pid = str(p.pid)
    def cpu():
        parts = open(f"/proc/{pid}/stat").read().split()
        return (int(parts[13]) + int(parts[14])) / 100.0
    def xd(*a):
        subprocess.run(["xdotool", *a], env=env, capture_output=True)
    try:
        c0 = cpu(); time.sleep(3); idle = (cpu() - c0) / 3 * 1000
        try:
            rss = int(open(f"/proc/{pid}/status").read().split("VmRSS:")[1].split()[0])
        except Exception:
            rss = -1
        xd("mousemove", "85", "160", "click", "1"); time.sleep(1.0)
        xd("mousemove", "600", "100", "click", "1"); time.sleep(0.5)
        subprocess.run(["xdotool", "type", "--delay", "40", "Needle"], env=env, capture_output=True)
        time.sleep(1.5)
        c0 = cpu()
        for i in range(12):
            xd("key", "e" if i % 2 == 0 else "BackSpace")
            time.sleep(0.35)
        per_key = (cpu() - c0) * 1000 / 12
        return {"cpu_per_key_ms": round(per_key, 1), "idle_ms_per_s": round(idle, 2), "rss_kb": rss}
    finally:
        p.terminate(); time.sleep(0.4)

results = {"baseline": [], "candidate": []}
for pair in range(N_PAIRS):
    for name in ("baseline", "candidate"):
        r = measure_once(BINS[name])
        results[name].append(r)
        print(f"pair{pair} {name}: {r['cpu_per_key_ms']}ms/key rss={r['rss_kb']}", flush=True)

def stats(vals):
    vals = sorted(vals)
    return {"p50": vals[len(vals)//2], "min": vals[0], "max": vals[-1], "n": len(vals)}

out = {
    "method": "paired ABAB n=12 per binary, same VM/display/fixture, cpu-per-keystroke ms across all threads",
    "baseline_sha256": subprocess.run(["sha256sum", BINS["baseline"]], capture_output=True, text=True).stdout[:16],
    "candidate_sha256": subprocess.run(["sha256sum", BINS["candidate"]], capture_output=True, text=True).stdout[:16],
    "baseline_cpu_per_key": stats([r["cpu_per_key_ms"] for r in results["baseline"]]),
    "candidate_cpu_per_key": stats([r["cpu_per_key_ms"] for r in results["candidate"]]),
    "baseline_idle": stats([r["idle_ms_per_s"] for r in results["baseline"]]),
    "candidate_idle": stats([r["idle_ms_per_s"] for r in results["candidate"]]),
    "baseline_rss_kb": stats([r["rss_kb"] for r in results["baseline"]]),
    "candidate_rss_kb": stats([r["rss_kb"] for r in results["candidate"]]),
    "raw": results,
}
print("RESULT " + json.dumps(out))
Path("/tmp/paired_cpu_key.json").write_text(json.dumps(out, indent=1))
