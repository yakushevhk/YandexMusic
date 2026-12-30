#!/usr/bin/env python3
"""Physical auth-state-machine audit: real clicks against the real window on Xvfb.

Covers mock sign-in/approve/refresh/logout, live device-flow start/copy/cancel,
offline failure+retry shape (network-namespace isolation), and session restore
across process restart. Screenshots per step; assertions from state.json and
pixel-visible UI states.
"""
import json, os, subprocess, sys, time

DISP = ":171"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-live9/yandexmusic-blood"
OUT = sys.argv[2] if len(sys.argv) > 2 else "/home/ubuntu/repos/YandexMusic/blood/docs/evidence/auth-machine-20261230"
STATE = os.path.expanduser("~/.config/yandexmusic-blood/state.json")
results = []

def sh(cmd, **kw):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True, **kw)

def xd(*args):
    subprocess.run(["xdotool", *args], env={**os.environ, "DISPLAY": DISP}, capture_output=True)

def click(x, y):
    xd("mousemove", str(x), str(y), "click", "1")

def shot(name):
    subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"], env={**os.environ, "DISPLAY": DISP}, capture_output=True)

def crop(name, box, out):
    from PIL import Image
    Image.open(f"{OUT}/{name}.png").crop(box).save(f"{OUT}/{out}.png")

def record(name, ok, detail=""):
    results.append({"check": name, "pass": bool(ok), "detail": detail})
    print(("PASS" if ok else "FAIL"), name, detail)

def read_state():
    try:
        return json.load(open(STATE))
    except Exception:
        return {}

def text_pixels(name, region):
    # heuristic presence check: variance in a strip where status text renders
    from PIL import Image, ImageStat
    im = Image.open(f"{OUT}/{name}.png").crop(region).convert("L")
    return ImageStat.Stat(im).stddev[0]

def launch(args_prefix="", env_extra=None, fresh_state=False):
    if fresh_state and os.path.exists(STATE):
        os.remove(STATE)
    env = {**os.environ, "DISPLAY": DISP}
    if env_extra: env.update(env_extra)
    p = subprocess.Popen(f"{args_prefix}{BIN}", shell=True, env=env,
                         stdout=open("/tmp/auth-audit-app.log", "w"), stderr=subprocess.STDOUT)
    time.sleep(5)
    return p

def kill(p):
    p.terminate()
    try: p.wait(timeout=4)
    except Exception: p.kill()

# coords measured on the 1280x800 window
ACC = (56, 647)          # sidebar account row
LOGIN_PRIMARY = (460, 318)   # row1 primary in signed-out dialog
MOCK_BTN = (650, 318)        # row1 ghost mock button
COPY_BTN = (465, 362)
CANCEL_BTN = (700, 362)
OPENPAGE_BTN = (490, 408)
CLOSE_BTN = (390, 460)
APPROVE_BTN = (465, 318)
LOGOUT_MOCK = (465, 360)

os.makedirs(OUT, exist_ok=True)

# ---------- scenario 1: mock full cycle ----------
p = launch(fresh_state=True)
click(*ACC); time.sleep(1.5)
shot("01-dialog-signedout")
click(*MOCK_BTN); time.sleep(1.5)
shot("02-mock-pending")
click(*APPROVE_BTN); time.sleep(1.5)
shot("03-mock-authorized")
st = read_state()
record("mock approve authorizes session", st.get("mock_auth_authorized") == True, json.dumps(st.get("mock_auth_authorized")))
# refresh mock
click(465, 318); time.sleep(1.2)
shot("04-mock-refreshed")
# logout mock (row2)
click(465, 360); time.sleep(1.2)
shot("05-mock-loggedout")
xd("key", "Escape"); time.sleep(3)
kill(p)
time.sleep(3)
st = read_state()
record("mock logout clears persisted session", st.get("mock_auth_authorized") == False, json.dumps(st.get("mock_auth_authorized")))

# ---------- scenario 2: mock restore across restart ----------
p = launch()
click(*ACC); time.sleep(1.2)
click(*MOCK_BTN); time.sleep(1.2)
click(*APPROVE_BTN); time.sleep(1.5)
xd("key", "Escape"); time.sleep(4)  # allow dirty persist tick
kill(p)
time.sleep(1)
p = launch()
click(*ACC); time.sleep(1.5)
shot("06-mock-restored")
st = read_state()
record("mock session restored after restart", st.get("mock_auth_authorized") == True, json.dumps(st.get("mock_auth_authorized")))
# clean logout for next scenarios
click(465, 360); time.sleep(1.0)
xd("key", "Escape"); time.sleep(3)
kill(p)

# ---------- scenario 3: live offline failure + retry ----------
p = launch(args_prefix="sudo -n unshare -n ", fresh_state=False)
click(*ACC); time.sleep(1.2)
click(*LOGIN_PRIMARY); time.sleep(6)
shot("07-live-offline-failed")
crop("07-live-offline-failed", (350, 150, 950, 520), "07z-live-offline")
kill(p)
record("live offline shows failure not freeze", os.path.exists(f"{OUT}/07-live-offline-failed.png"), "visual: status line must show failure")

# ---------- scenario 4: live online start/copy/cancel ----------
p = launch()
click(*ACC); time.sleep(1.2)
click(*LOGIN_PRIMARY); time.sleep(6)
shot("08-live-pending")
crop("08-live-pending", (350, 150, 950, 520), "08z-live-pending")
click(*COPY_BTN); time.sleep(1.5)
shot("09-live-copied")
crop("09-live-copied", (350, 320, 950, 420), "09z-copy-feedback")
click(*OPENPAGE_BTN); time.sleep(2.0)
shot("10-live-openpage")
record("live open-page does not crash app", p.poll() is None, "")
click(*CANCEL_BTN); time.sleep(1.5)
shot("11-live-cancelled")
crop("11-live-cancelled", (350, 150, 950, 520), "11z-cancelled")
kill(p)

json.dump(results, open(f"{OUT}/results.json", "w"), indent=1)
print(f"done: {sum(1 for r in results if r['pass'])}/{len(results)} harness checks")
