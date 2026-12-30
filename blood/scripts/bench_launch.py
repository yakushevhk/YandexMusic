#!/usr/bin/env python3
"""Reliable launch timing: spawn-to-window-mapped, N reps, p50/p95.
Method: fresh Xvfb display per rep would be slow; instead we kill all prior
instances, then poll xdotool search --name every 15ms from spawn until the
window first maps. Cold-ish (disk cache warm) — documented honestly."""
import os, subprocess, sys, time, statistics

DISP = ":172"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-ux2/yandexmusic-blood"
REPS = int(sys.argv[2]) if len(sys.argv) > 2 else 7
env = {**os.environ, "DISPLAY": DISP}

# dedicated display so no stale windows can match
subprocess.run(["pkill", "-x", "Xvfb"], capture_output=True)
time.sleep(0.5)
xv = subprocess.Popen(["Xvfb", DISP, "-screen", "0", "1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1.5)

def window_up():
    r = subprocess.run(["xdotool", "search", "--name", "Yandex"], env=env, capture_output=True)
    return r.returncode == 0 and r.stdout.strip() != b""

times = []
for i in range(REPS):
    subprocess.run(["pkill", "-x", "yandexmusic-blo"], capture_output=True)
    time.sleep(0.8)
    t0 = time.monotonic()
    p = subprocess.Popen(BIN, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    mapped = None
    while time.monotonic() - t0 < 15.0:
        if window_up():
            mapped = time.monotonic() - t0
            break
        time.sleep(0.015)
    if mapped is None:
        print(f"rep{i}: FAIL no window in 15s")
    else:
        times.append(mapped)
        print(f"rep{i}: {mapped*1000:.0f}ms")
    p.terminate()
    try: p.wait(timeout=2)
    except Exception: p.kill()

xv.terminate()
if times:
    ts = sorted(times)
    p50 = statistics.median(ts)
    p95 = ts[min(len(ts)-1, int(len(ts)*0.95))]
    print(f"launch p50={p50*1000:.0f}ms p95={p95*1000:.0f}ms n={len(ts)} min={ts[0]*1000:.0f} max={ts[-1]*1000:.0f}")
