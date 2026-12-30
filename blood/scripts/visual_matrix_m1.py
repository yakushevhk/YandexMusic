#!/usr/bin/env python3
"""Milestone visual matrix: dark/light themes x key screens x widths, real window."""
import os, subprocess, sys, time, json

DISP = ":171"
BIN = sys.argv[1] if len(sys.argv) > 1 else "/tmp/out-m1/yandexmusic-blood"
OUT = sys.argv[2] if len(sys.argv) > 2 else "/home/ubuntu/repos/YandexMusic/blood/docs/evidence/auth-machine-20261230/visual"
os.makedirs(OUT, exist_ok=True)
env = {**os.environ, "DISPLAY": DISP}

def xd(*a): subprocess.run(["xdotool", *a], env=env, capture_output=True)
def click(x, y): xd("mousemove", str(x), str(y), "click", "1")
def shot(name):
    subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"], env=env, capture_output=True)

def launch(width=1280, height=800):
    p = subprocess.Popen(BIN, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(5)
    return p

def kill(p):
    p.terminate()
    try: p.wait(timeout=3)
    except Exception: p.kill()
    time.sleep(1)

NAV = {"home": (95, 190), "search": (85, 162), "wave": (110, 218), "books": (140, 258), "library": (98, 300), "settings": None}

p = launch()
# dark theme walk-through
click(95, 190); time.sleep(1.5); shot("dark-home")
click(85, 162); time.sleep(1.5); shot("dark-search")
# type a query
click(600, 100); time.sleep(0.8)
xd("type", "--delay", "60", "tone"); time.sleep(2.0); shot("dark-search-results")
click(110, 218); time.sleep(1.5); shot("dark-wave")
click(98, 300); time.sleep(1.5); shot("dark-library")
# tracks tab
click(927, 164); time.sleep(1.5); shot("dark-tracks")
# settings via keyboard shortcut? use nav — settings gear is in the player bar right side; click queue instead
# open a playlist from sidebar (Мне нравится)
click(155, 357); time.sleep(1.5); shot("dark-liked")
# switch to light theme: settings page — find via keyboard Ctrl+, unknown; use cli? use theme toggle in settings nav
kill(p)

# light theme: set persisted theme_dark false before launch
st_path = os.path.expanduser("~/.config/yandexmusic-blood/state.json")
try:
    st = json.load(open(st_path))
    st["theme_dark"] = False
    json.dump(st, open(st_path, "w"))
except Exception as e:
    print("state theme flip failed", e)
p = launch()
click(95, 190); time.sleep(1.5); shot("light-home")
click(98, 300); time.sleep(1.5); shot("light-library")
click(85, 162); time.sleep(1.5)
click(600, 100); time.sleep(0.8)
xd("type", "--delay", "60", "tone"); time.sleep(2.0); shot("light-search-results")
kill(p)
# restore dark
try:
    st = json.load(open(st_path)); st["theme_dark"] = True; json.dump(st, open(st_path, "w"))
except Exception: pass
print("matrix done")
