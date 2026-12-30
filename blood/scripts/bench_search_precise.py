#!/usr/bin/env python3
"""Precise search latency: single-keystroke dispatch -> visible render change.
Method: search field pre-filled with 'Needl' (results visible), then one keystroke
'e' completes 'Needle' narrowing results. Latency = time from xdotool key dispatch
return to first visible pixel change (MAE>0.15, 15ms poll). No multi-key typing
contamination: exactly one input event per measurement. Rep count 9, report p50/p95.
Also measures backspace widening (cache-hit path) for comparison."""
import json, os, subprocess, sys, time, statistics
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from bench_targeted_next import make_fixture

DISP = ":174"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-ux4/yandexmusic-blood"
OUT = Path("/home/ubuntu/repos/YandexMusic/blood/docs/evidence/ux-polish-20261230")
env = {**os.environ, "DISPLAY": DISP}

def xd(*a): subprocess.run(["xdotool", *a], env=env, capture_output=True)
def shot(path): subprocess.run(["import","-window","root",str(path)], env=env, capture_output=True)

def mae(a, b):
    from PIL import Image, ImageChops, ImageStat
    ia = Image.open(a).convert("RGB"); ib = Image.open(b).convert("RGB")
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0

make_fixture(Path("/home/ubuntu/repos/YandexMusic/blood/fixtures"), Path("/tmp/fx10k"), 10000)

if not Path("/tmp/.X11-unix/X174").exists():
    subprocess.Popen(["Xvfb", DISP, "-screen","0","1280x800x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(2)

p = subprocess.Popen(BIN, env={**env, "BLOOD_MUSIC_FIXTURE_DIR": "/tmp/fx10k"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd="/tmp/fx10k")
time.sleep(6)

# open search page and focus field
xd("mousemove","85","160","click","1"); time.sleep(1.2)
xd("mousemove","600","100","click","1"); time.sleep(0.5)

def measure_key(keyname, tag):
    before="/tmp/_sb.png"; probe="/tmp/_sp.png"
    shot(before)
    t0=time.monotonic()
    xd("key", keyname)  # returns right after dispatch
    dispatch_end=time.monotonic()
    deadline=time.monotonic()+3.0
    while time.monotonic()<deadline:
        time.sleep(0.015)
        shot(probe)
        if mae(before,probe)>0.15:
            return (time.monotonic()-t0)*1000.0
    return 3000.0

# prefill Needl (unmeasured)
subprocess.run(["xdotool","type","--delay","40","Needl"], env=env, capture_output=True)
time.sleep(1.5)
narrow=[]
for i in range(9):
    # type final 'e' (measured, narrows to Needle)
    narrow.append(measure_key("e","narrow"))
    time.sleep(0.7)
    xd("key","BackSpace"); time.sleep(0.9)  # back to Needl (unmeasured)
widen=[]
for i in range(5):
    # re-add e then measure backspace widening
    xd("key","e"); time.sleep(0.9)
    widen.append(measure_key("BackSpace","widen"))
    time.sleep(0.7)
    xd("key","e"); time.sleep(0.9)
    xd("key","BackSpace"); time.sleep(0.7)

p.terminate()
try: p.wait(timeout=3)
except Exception: p.kill()

def stats(v):
    v=sorted(v); return {"p50":round(statistics.median(v),1),"p95":round(v[min(len(v)-1,int(len(v)*0.95))],1),"min":round(v[0],1),"n":len(v)}
res={"binary":BIN,"method":"single-keystroke dispatch->visible, MAE>0.15, 15ms poll, 10k tracks",
     "narrow_Needl_e":stats(narrow),"widen_backspace":stats(widen)}
print(json.dumps(res,indent=1))
json.dump(res,open(OUT/"bench_search_precise.json","w"))
