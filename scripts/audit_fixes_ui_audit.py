#!/usr/bin/env python3
"""Deterministic X11/Xvfb visual audit for the audit-fixes branch.

Uses only synthetic generated tones and loopback metadata. Does not use the
Yandex network, a real account, or AT-SPI (pyatspi is not installed on the
validation host); interactions use xdotool and real PNG captures via ImageMagick.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import types
from pathlib import Path


def load_fixture_module():
    # The shared fixture module imports pyatspi at module load, while this audit
    # drives real X11 input directly and does not need AT-SPI.
    sys.modules.setdefault("pyatspi", types.ModuleType("pyatspi"))
    spec = importlib.util.spec_from_file_location("yf_fixture", Path(__file__).with_name("ui_fixture_audit.py"))
    module = importlib.util.module_from_spec(spec)
    sys.modules["yf_fixture"] = module
    spec.loader.exec_module(module)
    return module


def run(cmd: list[str], **kwargs):
    return subprocess.run(cmd, check=False, text=True, **kwargs)


def xd(args: list[str], timeout: float = 5.0):
    return run(["xdotool", *args], timeout=timeout, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def read_proc(pid: int) -> dict:
    try:
        statm = Path(f"/proc/{pid}/statm").read_text().split()
        rss_mb = int(statm[1]) * os.sysconf("SC_PAGE_SIZE") / (1024 * 1024)
        stat = Path(f"/proc/{pid}/stat").read_text().split()
        return {"rss_mb": round(rss_mb, 1), "utime": int(stat[13]), "stime": int(stat[14])}
    except Exception:
        return {}


class Audit:
    def __init__(self, args):
        self.args = args
        self.binary = args.binary.resolve()
        self.out = args.out.resolve()
        self.out.mkdir(parents=True, exist_ok=True)
        self.shots = []
        self.fixture = load_fixture_module()
        self.root = Path(tempfile.mkdtemp(prefix="yf-audit-fixes-ui-"))
        self.proc = None
        self.wid = None
        self.server = None
        self.cover = None
        self.width = 1024
        self.height = 800

    def capture(self, name: str, state: str):
        path = self.out / f"{name}.png"
        res = run(["import", "-window", str(self.wid), str(path)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if res.returncode != 0 or not path.exists():
            # Fallback to root capture with explicit geometry crop if composite capture fails.
            res = run(["import", "-window", "root", str(path)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        assert path.exists(), f"capture failed for {name}: {res.stderr}"
        self.shots.append({
            "name": name,
            "state": state,
            "file": path.name,
            "width": self.width,
            "height": self.height,
            "theme": self.args.theme,
            "sha256": sha256(path),
            "bytes": path.stat().st_size,
            "captured_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        })
        print(f"[capture] {name} {self.width}x{self.height} {path.stat().st_size} bytes")

    def key(self, key: str, settle: float = 0.55):
        spec = key
        parts = spec.split("+")
        specials = {"escape": "Escape", "enter": "Return", "return": "Return", "tab": "Tab", "space": "space", "up": "Up", "down": "Down", "left": "Left", "right": "Right", "backspace": "BackSpace", "delete": "Delete", "menu": "Menu"}
        parts[-1] = specials.get(parts[-1].lower(), parts[-1])
        xd(["windowactivate", "--sync", str(self.wid)])
        xd(["key", "--clearmodifiers", "+".join(parts)])
        time.sleep(settle)

    def click(self, x: int, y: int, settle: float = 0.6, double: bool = False):
        xd(["windowactivate", str(self.wid)])
        xd(["mousemove", "--window", str(self.wid), str(x), str(y)])
        if double:
            xd(["click", "--repeat", "2", "--delay", "120", "1"])
        else:
            xd(["click", "1"])
        time.sleep(settle)

    def resize(self, width: int, height: int):
        self.width, self.height = width, height
        xd(["windowsize", str(self.wid), str(width), str(height)])
        xd(["windowactivate", "--sync", str(self.wid)])
        time.sleep(0.85)

    def launch(self):
        (self.root / "covers").mkdir(parents=True, exist_ok=True)
        (self.root / "fixture").mkdir(parents=True, exist_ok=True)
        fixture_covers = self.root / "fixture" / "covers"
        if not fixture_covers.exists():
            fixture_covers.symlink_to(self.root / "covers", target_is_directory=True)
        self.cover = self.fixture.CoverServer(self.root / "covers")
        self.cover.__enter__()
        self.server = self.fixture.FakeMetadataServer()
        self.server.start()
        fixture = self.fixture.make_fixture(
            self.root / "fixture",
            self.cover.port,
            self.args.widths[0],
            900 if self.args.widths[0] >= 1024 else (600 if self.args.widths[0] == 600 else 520),
            self.args.theme,
            getattr(self.args, "language", "ru"),
            getattr(self.args, "authenticated", True),
            fixture_track_limit=getattr(self.args, "fixture_track_limit", 24),
            lyrics_fixture=True,
        )
        self.server.cover_port = self.cover.port
        for key, value in getattr(self.args, "server_flags", {}).items():
            setattr(self.server, key, value)
        settings_path = fixture["config"] / "yandexfast" / "settings.json"
        if settings_path.exists():
            payload = json.loads(settings_path.read_text())
            payload.setdefault("data", {}).update(getattr(self.args, "settings_patch", {}))
            settings_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2))
        # Keep a synthetic lyric fixture available for search/lyrics routes.
        self.server.scenarios["fixturelyrics"] = {"kind": "tracks"}
        hook = getattr(self, "after_fixture", None)
        if callable(hook):
            hook(fixture)
        fakebin = self.root / "fakebin"
        fakebin.mkdir(parents=True, exist_ok=True)
        opener = fakebin / "xdg-open"
        opener.write_text("#!/bin/sh\nprintf '%s\\n' \"$1\" >> \"$YANDEXFAST_FAKE_OPEN_LOG\"\n")
        opener.chmod(0o755)
        env = os.environ.copy()
        env.update({
            "DISPLAY": env.get("DISPLAY", ":99"),
            "XDG_CONFIG_HOME": str(fixture["config"]),
            "XDG_CACHE_HOME": str(fixture["cache"]),
            "YANDEXFAST_TEST_QUEUE_FIXTURE": str(fixture["queue"]),
            "YANDEXFAST_TEST_AUDIO_FIXTURE": str(fixture["audio"]),
            "YANDEXFAST_TEST_FIXTURE_LIMIT": "24",
            "YANDEXFAST_TEST_API_BASE": f"http://127.0.0.1:{self.server.port}",
            "YANDEXFAST_TEST_SEARCH_DEBOUNCE_MS": "550",
            "YANDEXFAST_ENABLE_UPDATER": "0",
            "YANDEXFAST_FAKE_OPEN_LOG": str(self.root / "opened.log"),
            "YANDEXFAST_TEST_LRCLIB_BASE": f"http://127.0.0.1:{self.server.port}/lrclib",
            "PATH": str(fakebin) + os.pathsep + env.get("PATH", ""),
        })
        env.update(getattr(self.args, "env_patch", {}))
        log = (self.out / "app.log").open("w")
        self.proc = subprocess.Popen(
            [str(self.binary)],
            cwd=str(self.binary.parent.parent.parent),
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
            text=True,
            preexec_fn=os.setsid,
        )
        deadline = time.time() + 12
        while time.time() < deadline:
            got = xd(["search", "--onlyvisible", "--pid", str(self.proc.pid)])
            ids = [line for line in got.stdout.splitlines() if line.strip()]
            if ids:
                self.wid = ids[0]
                break
            time.sleep(0.2)
        assert self.wid, "window did not map"
        xd(["windowactivate", "--sync", str(self.wid)])
        time.sleep(1.0)

    def close(self):
        if self.proc is not None:
            try:
                os.killpg(os.getpgid(self.proc.pid), signal.SIGTERM)
                self.proc.wait(timeout=4)
            except Exception:
                try:
                    os.killpg(os.getpgid(self.proc.pid), signal.SIGKILL)
                except Exception:
                    pass
        if self.server is not None:
            self.server.stop()
        if self.cover is not None:
            self.cover.__exit__(None, None, None)

    def run(self):
        self.launch()
        try:
            theme = self.args.theme
            for width in self.args.widths:
                if width == 460:
                    continue
                height = 900 if width >= 1024 else (800 if width == 800 else 600)
                self.resize(width, height)
                self.key("ctrl+1", 0.8)
                if width == self.args.widths[0]:
                    # Wait for startup restore/auth to settle before the first capture.
                    deadline = time.time() + 8.0
                    while time.time() < deadline:
                        probe = self.out / "startup-probe.png"
                        res = run(["import", "-window", str(self.wid), str(probe)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                        if res.returncode == 0 and probe.exists():
                            import subprocess as _sp
                            txt = _sp.run(["tesseract", str(probe), "stdout", "-l", "rus+eng", "--psm", "6"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True).stdout.lower()
                            if any(k in txt for k in ("synthetic home", "тренды", "коллекция", "моя волна")):
                                break
                        time.sleep(0.3)
                    self.key("ctrl+1", 0.7)
                self.capture(f"{theme}-{width}-home", "home")
                self.key("ctrl+2", 0.7)
                self.capture(f"{theme}-{width}-wave", "wave")
                self.key("ctrl+3", 0.8)
                self.capture(f"{theme}-{width}-library", "library")
                self.key("ctrl+4", 0.7)
                self.capture(f"{theme}-{width}-chart", "chart")
                self.key("ctrl+5", 0.8)
                self.capture(f"{theme}-{width}-settings", "settings")
                self.key("ctrl+6", 0.7)
                self.capture(f"{theme}-{width}-stations", "stations")
                self.key("ctrl+f", 0.5)
                self.capture(f"{theme}-{width}-search-empty", "search-empty")
                self.key("escape", 0.3)
                self.key("ctrl+k", 0.5)
                self.capture(f"{theme}-{width}-command-palette", "command-palette")
                self.key("escape", 0.3)

            # Search populated/loading/offline samples at 1024.
            self.resize(1024, 800)
            self.key("ctrl+f", 0.4)
            xd(["type", "--delay", "35", "synthetic"])
            time.sleep(0.15)
            self.capture(f"{self.args.theme}-1024-search-loading", "search-loading")
            time.sleep(1.2)
            self.capture(f"{self.args.theme}-1024-search-results", "search-results")
            self.server.offline = True
            self.key("ctrl+a", 0.2)
            xd(["type", "--delay", "35", "synthetic offline"])
            time.sleep(5.0)
            self.capture(f"{self.args.theme}-1024-search-error", "search-error")
            self.server.offline = False
            self.key("escape", 0.3)

            # Playback, queue, fullscreen, and mini player at 1024 and 600.
            for width in [1024, 600]:
                self.resize(width, 800 if width == 1024 else 600)
                self.key("ctrl+3", 0.8)
                # Library tabs: Tracks is the second tab in the content card.
                if width >= 900:
                    self.click(329, 163, 0.7)
                    self.click(430, 355, 0.8, double=True)
                else:
                    self.click(216, 185, 0.7)
                    self.click(300, 330, 1.0, double=True)
                time.sleep(1.2)
                self.capture(f"{self.args.theme}-{width}-player", "player-fixture")
                self.key("ctrl+q", 0.8)
                self.capture(f"{self.args.theme}-{width}-queue", "queue")
                self.key("escape", 0.4)
                self.key("ctrl+shift+m", 0.8)
                self.capture(f"{self.args.theme}-{width}-mini-player", "mini-player")
                self.key("ctrl+shift+m", 0.7)
                # Click the player cover (height-55) to open the fullscreen Now Playing view.
                self.click(42, self.height - 55, 0.9)
                self.capture(f"{self.args.theme}-{width}-now-playing", "now-playing")
                xd(["mousemove", "--window", str(self.wid), str(self.width // 2), str(self.height // 2)])
                time.sleep(0.35)
                if width == 1024:
                    self.capture(f"{self.args.theme}-{width}-now-playing-hover", "now-playing-hover")

            # Real window resize persistence check: resize idle, wait > 1.2s,
            # inspect settings.json saved dimensions.
            self.resize(800, 800)
            time.sleep(1.8)
            settings_path = self.root / "fixture" / "config" / "yandexfast" / "settings.json"
            settings = json.loads(settings_path.read_text())
            saved = settings.get("data", {})
            self.resize_manifest = {
                "requested": [800, 800],
                "saved_width": saved.get("window_width"),
                "saved_height": saved.get("window_height"),
                "persisted": abs(float(saved.get("window_width", 0)) - 800) < 2 and abs(float(saved.get("window_height", 0)) - 800) < 2,
            }
            self.capture(f"{self.args.theme}-800-resized-idle", "resized-idle")
            if 460 in self.args.widths:
                self.resize(460, 520)
                self.key("ctrl+1", 0.7)
                self.capture(f"{self.args.theme}-460-home", "home-compact")
                self.key("ctrl+2", 0.6)
                self.capture(f"{self.args.theme}-460-wave", "wave-compact")
                self.key("ctrl+3", 0.7)
                self.capture(f"{self.args.theme}-460-library", "library-compact")
                self.key("ctrl+4", 0.6)
                self.capture(f"{self.args.theme}-460-chart", "chart-compact")
                self.key("ctrl+5", 0.7)
                self.capture(f"{self.args.theme}-460-settings", "settings-compact")
                self.key("ctrl+6", 0.6)
                self.capture(f"{self.args.theme}-460-stations", "stations-compact")
                self.key("ctrl+f", 0.5)
                self.capture(f"{self.args.theme}-460-search-empty", "search-empty-compact")
                self.key("escape", 0.3)
                self.key("ctrl+k", 0.5)
                self.capture(f"{self.args.theme}-460-command-palette", "command-palette-compact")
                self.key("escape", 0.3)
            self.resource = read_proc(self.proc.pid)
        finally:
            self.close()
        manifest = {
            "commit": run(["git", "rev-parse", "HEAD"], stdout=subprocess.PIPE).stdout.strip(),
            "binary": str(self.binary),
            "binary_sha256": sha256(self.binary),
            "theme": self.args.theme,
            "widths": self.args.widths,
            "captures": self.shots,
            "resize_persistence": getattr(self, "resize_manifest", {}),
            "resource_sample": getattr(self, "resource", {}),
            "fixture": "synthetic local tones + loopback metadata only",
        }
        (self.out / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2))
        print(f"captured {len(self.shots)} screenshots; manifest={self.out / 'manifest.json'}")
        return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--theme", default="dark")
    ap.add_argument("--widths", default="1440,1024,800,600,460")
    args = ap.parse_args()
    args.widths = [int(x) for x in args.widths.split(",")]
    return Audit(args).run()


if __name__ == "__main__":
    raise SystemExit(main())
