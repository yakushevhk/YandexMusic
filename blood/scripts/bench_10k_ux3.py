#!/usr/bin/env python3
"""10k-track scroll/search latency probe on a single binary. Input-to-visible-change
latency via screenshot MAE polling; p50/p95 over reps. Display :173 (no conflicts)."""
import json, os, subprocess, sys, time, statistics
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from bench_targeted_next import make_fixture

DISP = ":173"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-ux3/yandexmusic-blood"
OUT = Path("/home/ubuntu/repos/YandexMusic/blood/docs/evidence/ux-polish-20261230")
env = {**os.environ, "DISPLAY": DISP}

def xd(*a): subprocess.run(["xdotool", *a], env=env, capture_output=True)
def shot(path): subprocess.run(["import","-window","root",str(path)], env=env, capture_output=True)

def mae(a, b):
    from PIL import Image, ImageChops, ImageStat
    ia = Image.open(a).convert("RGB"); ib = Image.open(b).convert("RGB")
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0

# fixture 10k
fx = make_fixture(Path("/home/ubuntu/repos/YandexMusic/blood/fixtures"), Path("/tmp/fx10k"), 10000)

# no global pkill: dedicated display :173, coexists with soak on :172
if not Path("/tmp/.X11-unix/X173").exists():
    xv = subprocess.Popen(["Xvfb", DISP, "-screen","0","1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(2)
p = subprocess.Popen(BIN, env={**env, "BLOOD_MUSIC_FIXTURE_DIR": "/tmp/fx10k"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd="/tmp/fx10k")
time.sleep(6)

def latency(fn, tag):
    before = "/tmp/_b.png"; probe = "/tmp/_p.png"
    shot(before); t0 = time.monotonic()
    fn()
    deadline = time.monotonic() + 4.0
    while time.monotonic() < deadline:
        time.sleep(0.02)
        shot(probe)
        if mae(before, probe) > 0.15:
            return (time.monotonic() - t0) * 1000.0
    return 4000.0

# navigate to tracks tab: library nav then Tracks tab
xd("mousemove","98","322","click","1"); time.sleep(1.2)
# tracks tab position approx (from prior audits ~927,164 at 1280)
xd("mousemove","927","164","click","1"); time.sleep(1.5)

scrolls=[]
for i in range(5):
    def sc(): xd("mousemove","700","400","click","1") if False else [xd("mousemove","700","400"), xd("click","5"), xd("click","5"), xd("click","5"), xd("click","5"), xd("click","5")]
    scrolls.append(latency(sc, "scroll"))
    time.sleep(0.6)

# search: open search page, type needle query
xd("mousemove","85","160","click","1"); time.sleep(1.0)
searches=[]
for q in ["Needle","zzzzz-no-result"]:
    def typ(q=q):
        xd("mousemove","600","100","click","1")
        time.sleep(0.2)
        subprocess.run(["xdotool","type","--delay","50",q], env=env, capture_output=True)
    searches.append((q, latency(typ, "search")))
    time.sleep(0.8)
    # clear field for next
    xd("key","ctrl+a"); xd("key","Delete"); time.sleep(0.5)

p.terminate()
try: p.wait(timeout=3)
except Exception: p.kill()

res = {
  "scroll_input_to_visible_ms": scrolls,
  "scroll_p50": statistics.median(scrolls),
  "scroll_p95": sorted(scrolls)[min(len(scrolls)-1, int(len(scrolls)*0.95))],
  "search_input_to_visible_ms": {q: round(v,1) for q,v in searches},
  "tracks": 10000, "binary": BIN,
}
print(json.dumps(res, indent=1))
json.dump(res, open(OUT / "bench10k.json","w"))
