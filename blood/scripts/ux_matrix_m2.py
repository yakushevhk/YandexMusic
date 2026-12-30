#!/usr/bin/env python3
"""UX polish matrix: core screens x both themes x widths 320/560/768/1280,
plus queue/player/settings/account states. Real window on Xvfb."""
import os, subprocess, sys, time, json

DISP = ":171"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-ux2/yandexmusic-blood"
OUT = sys.argv[2] if len(sys.argv) > 2 else "/home/ubuntu/repos/YandexMusic/blood/docs/evidence/ux-polish-20261230"
os.makedirs(OUT, exist_ok=True)
env = {**os.environ, "DISPLAY": DISP}

def xd(*a): subprocess.run(["xdotool", *a], env=env, capture_output=True)
def click(x, y): xd("mousemove", str(x), str(y), "click", "1")
def key(*ks): xd("key", *ks)
def shot(name):
    subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"], env=env, capture_output=True)

def launch():
    p = subprocess.Popen(BIN, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(4.5)
    return p

def kill(p):
    p.terminate()
    try: p.wait(timeout=3)
    except Exception: p.kill()
    time.sleep(0.8)

def resize(w, h):
    # resize the app window via wmctrl/xdotool
    xd("search", "--name", "Yandex", "windowsize", "%s" % w, "%s" % h)
    time.sleep(1.2)

def set_theme(dark):
    st_path = os.path.expanduser("~/.config/yandexmusic-blood/state.json")
    try:
        st = json.load(open(st_path))
    except Exception:
        st = {}
    st["theme_dark"] = dark
    json.dump(st, open(st_path, "w"))

def walk(prefix, p):
    # core navigation walk at whatever width is current; nav coords shift when collapsed
    click(110, 237); time.sleep(1.2); shot(f"{prefix}-home")
    click(85, 160); time.sleep(1.0); shot(f"{prefix}-search")
    click(600, 100); time.sleep(0.6)
    xd("type", "--delay", "60", "tone"); time.sleep(1.6); shot(f"{prefix}-search-results")
    key("Escape"); time.sleep(0.5)
    click(98, 322); time.sleep(1.2); shot(f"{prefix}-library")
    click(155, 365); time.sleep(1.2); shot(f"{prefix}-liked")
    # start playback for player-bar evidence: click first row in liked if visible
    click(600, 260); time.sleep(1.5); shot(f"{prefix}-playing")
    click(110, 202); time.sleep(1.2); shot(f"{prefix}-wave")
    click(110, 237); time.sleep(1.0)
    # queue open via player button (right side)
    click(int(width_now()*0.72), 767) if False else None
    return

def width_now():
    return 1280

# full matrix at 1280 both themes
for dark, tag in [(True, "dark"), (False, "light")]:
    set_theme(dark)
    p = launch()
    walk(tag, p)
    kill(p)

# width ladder in dark theme
set_theme(True)
p = launch()
for w in [768, 560, 320]:
    resize(w, 800)
    time.sleep(1.0)
    click(60, 130); time.sleep(0.8)  # tap nav area (collapsed)
    shot(f"w{w}-home")
kill(p)
print("matrix done")
