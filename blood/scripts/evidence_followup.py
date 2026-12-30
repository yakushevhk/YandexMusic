#!/usr/bin/env python3
"""Follow-up evidence harness for the Blood native prototype and the Rust reference.

All content is synthetic non-musical tones/silence + deterministic metadata. No real
Yandex service, credentials, protected assets, or network access is used.

Subcommands:
  screenshots  capture matching Blood and Rust states on the same synthetic fixture
  compare      produce side-by-side PNGs and pixel/geometry metrics
  audio        verify real local PulseAudio monitor output for both apps
  bench        same-host/display/backend benchmark (startup, CPU, RSS/PSS, search, scroll)
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import http.server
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
import threading
import time
import urllib.parse
import wave
from pathlib import Path

try:
    from PIL import Image, ImageChops, ImageDraw, ImageStat
except Exception as exc:  # pragma: no cover
    raise SystemExit(f"Pillow is required for evidence capture: {exc}")

HERE = Path(__file__).resolve().parent
BLOOD_ROOT = HERE.parent
APP_SCREENSHOT_SIZES = [(1280, 800), (1024, 800), (1024, 640), (600, 520), (1440, 900)]
SCREENS = ["home", "wave", "library", "search", "settings", "chart", "stations"]
RUST_APP_NAME = "YandexFast"
BLOOD_APP_NAME = "YandexMusic"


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


def write_private(path: Path, content: str, mode: int = 0o600) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, mode)
    with os.fdopen(fd, "w") as handle:
        handle.write(content)


# ---------------------------------------------------------------------------
# Shared synthetic fixture + Rust-compatible loopback metadata server

def make_cover(path: Path, label: str, index: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    image = Image.new("RGB", (400, 400), (35 + index * 23 % 160, 48 + index * 31 % 150, 96 + index * 17 % 130))
    draw = ImageDraw.Draw(image)
    draw.rectangle((38, 38, 362, 362), outline=(245, 220, 35), width=10)
    draw.line((78, 322, 322, 78), fill=(245, 70 + index * 20 % 150, 120), width=18)
    draw.text((64, 180), label.upper()[:24], fill=(255, 255, 255))
    image.save(path)


class FixtureServer:
    """Loopback-only deterministic synthetic metadata service."""

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.requests: list[dict[str, object]] = []
        self.bulk_n = 0
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, _fmt: str, *args: object) -> None:
                return

            def send_json(self, status: int, payload: dict) -> None:
                body = json.dumps(payload, ensure_ascii=False).encode()
                self.send_response(status)
                self.send_header("content-type", "application/json; charset=utf-8")
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            @staticmethod
            def track(track_id: str, title: str, content_type: str = "", duration_ms: int = 45000) -> dict:
                return {
                    "id": track_id,
                    "title": title,
                    "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}],
                    "albums": [{"id": "fixture-album", "title": "Synthetic Fixture Album"}],
                    "durationMs": duration_ms,
                    "available": True,
                    "lyricsAvailable": False,
                    "contentType": content_type,
                    "rememberPosition": content_type in ("podcast", "audiobook"),
                    "streamProgress": {"endPositionSec": 20.0, "everFinished": False} if content_type else None,
                    "pubDate": "2026-01-01",
                }

            def do_GET(self) -> None:  # noqa: N802
                parsed = urllib.parse.urlparse(self.path)
                params = urllib.parse.parse_qs(parsed.query)
                with outer.lock:
                    outer.requests.append({"path": parsed.path, "query": params, "time": time.time()})
                    bulk_n = outer.bulk_n
                if parsed.path == "/landing/skeleton/main":
                    self.send_json(200, {"blocks": [{"type": "TABS", "data": {"selectedTabIndex": 0, "tabs": [{"title": "Synthetic Home", "blocks": []}]}}]})
                    return
                if parsed.path == "/landing/skeleton/main/tabs":
                    self.send_json(200, {"tabs": [{"title": "Synthetic Home", "subtitle": "Loopback fixture", "covers": []}]})
                    return
                if parsed.path == "/landing3":
                    self.send_json(200, {"result": {"blocks": []}})
                    return
                if parsed.path == "/landing3/chart":
                    self.send_json(200, {"result": {"chart": {"tracks": [{"track": self.track("fixture-chart-tone", "Synthetic Chart Tone")}]}}})
                    return
                if parsed.path == "/landing/skeleton/non_music":
                    self.send_json(200, {"result": {
                        "title": "Synthetic Books",
                        "blocks": [
                            {"type": "CONTINUE_LISTEN", "data": {"source": {"uri": "/landing/continue-listen"}}},
                            {"type": "TABS", "data": {"selectedTabIndex": 0, "tabs": [{"id": "all", "title": "Synthetic Books", "blocks": []}]}},
                        ],
                    }})
                    return
                if parsed.path == "/landing/continue-listen":
                    episode = self.track("episode-alpha", "Synthetic Episode Alpha", "podcast", 90000)
                    self.send_json(200, {"result": {
                        "bookshelf": {"title": "Synthetic Shelf", "covers": [], "bookCount": 1, "podcastCount": 1, "trackCount": 1},
                        "newEpisodes": {"title": "Synthetic New Episodes", "covers": [], "bookCount": 0, "podcastCount": 1, "trackCount": 1},
                        "lastPlayed": {"type": "podcast", "data": {"track": episode, "album": {"id": "fixture-podcast", "title": "Synthetic Podcast", "type": "podcast"}, "durationTotal": 90.0, "durationLeft": 70.0}},
                    }})
                    return
                if parsed.path == "/rotor/wave/settings":
                    def value(key: str, name: str, seed: str) -> dict:
                        return {"value": key, "name": name, "serializedSeed": seed, "imageUrl": ""}
                    self.send_json(200, {"result": {
                        "settingRestrictions": {
                            "diversity": {"name": "По характеру", "possibleValues": [value("favorite", "Любимое", "settingDiversity:favorite"), value("discover", "Незнакомое", "settingDiversity:discover"), value("popular", "Популярное", "settingDiversity:popular")]},
                            "moodEnergy": {"name": "Под настроение", "possibleValues": [value("active", "Бодрое", "settingMoodEnergy:active"), value("fun", "Весёлое", "settingMoodEnergy:fun"), value("calm", "Спокойное", "settingMoodEnergy:calm")]},
                            "language": {"name": "По языку", "possibleValues": [value("any", "Любой", "settingLanguage:any"), value("rus", "Русский", "settingLanguage:rus")]},
                        },
                        "blocks": [{"type": "contexts", "items": [{"id": {"type": "activity", "tag": "workout"}, "name": "Тренировка", "specialContextImage": ""}]}],
                    }})
                    return
                if parsed.path == "/rotor/stations/list":
                    self.send_json(200, {"result": [{"station": {"id": {"type": "genre", "tag": "synthetic"}, "name": "Synthetic Station", "fullImageUrl": ""}, "rupTitle": "Synthetic Station", "rupDescription": "Deterministic loopback station metadata"}]})
                    return
                if parsed.path == "/search/suggest":
                    part = params.get("part", [""])[0]
                    self.send_json(200, {"result": {"suggestions": [part, f"{part} synthetic"] if part else []}})
                    return
                if parsed.path == "/search":
                    text = params.get("text", [""])[0]
                    if text.strip().lower() == "error":
                        self.send_json(503, {"message": "synthetic offline fixture error"})
                        return
                    if bulk_n > 0:
                        tracks = [self.track(f"bulk-{i:05d}", f"Synthetic Tone {i:05d}") for i in range(bulk_n)]
                        result = {
                            "tracks": {"results": tracks, "total": len(tracks)},
                            "albums": {"results": [], "total": 0},
                            "artists": {"results": [], "total": 0},
                            "playlists": {"results": [], "total": 0},
                            "podcast_episodes": {"results": [], "total": 0},
                            "podcasts": {"results": [], "total": 0},
                        }
                        self.send_json(200, {"result": result})
                        return
                    if text.strip().lower() == "empty":
                        empty = {"results": [], "total": 0}
                        self.send_json(200, {"result": {k: dict(empty) for k in ("tracks", "albums", "artists", "playlists", "podcast_episodes", "podcasts")}})
                        return
                    sections = {
                        "tracks": {"results": [self.track(f"search-track-{text}", f"Synthetic Search {text}")], "total": 1},
                        "albums": {"results": [{"id": f"search-album-{text}", "title": f"Synthetic Album {text}", "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}], "year": "2026", "trackCount": 1, "type": "music"}], "total": 1},
                        "artists": {"results": [{"id": f"search-artist-{text}", "name": f"Synthetic Artist {text}", "genres": ["synthetic"], "cover": {}}], "total": 1},
                        "playlists": {"results": [{"uid": 42, "kind": 4242, "title": f"Synthetic Playlist {text}", "owner": {"name": "Fixture"}, "trackCount": 1, "revision": 1}], "total": 1},
                        "podcast_episodes": {"results": [], "total": 0},
                        "podcasts": {"results": [], "total": 0},
                    }
                    self.send_json(200, {"result": sections})
                    return
                if parsed.path.startswith("/tracks/"):
                    track_id = parsed.path.rsplit("/", 1)[-1]
                    self.send_json(200, {"result": [self.track(track_id, "Synthetic Linked Track")]})
                    return
                self.send_json(404, {"error": "unknown fixture endpoint"})

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.started = False

    def start(self) -> "FixtureServer":
        if not self.started:
            self.thread.start()
            self.started = True
        return self

    def stop(self) -> None:
        if self.started:
            self.server.shutdown()
            self.server.server_close()
            self.thread.join(timeout=2)
            self.started = False


class CoverServer:
    def __init__(self, directory: Path) -> None:
        self.directory = directory
        outer = self

        class Handler(http.server.SimpleHTTPRequestHandler):
            def __init__(self, *args: object, **kwargs: object) -> None:
                super().__init__(*args, directory=str(outer.directory), **kwargs)

            def log_message(self, _fmt: str, *args: object) -> None:
                return

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def __enter__(self) -> "CoverServer":
        self.thread.start()
        return self

    def __exit__(self, *_: object) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=2)


def prepare_shared_fixture(work: Path) -> dict[str, Path]:
    shared = work / "shared-fixture"
    shared.mkdir(parents=True, exist_ok=True)
    covers = shared / "covers"
    covers.mkdir(parents=True, exist_ok=True)
    raw_queue = shared / "queue-raw.json"
    subprocess.run(
        [sys.executable, str(HERE / "generate_fixtures.py"), "--out", str(shared), "--rust-queue", str(raw_queue)],
        check=True,
    )
    return {"dir": shared, "covers": covers, "queue_raw": raw_queue}


def prepare_rust_fixture(work: Path, shared: dict[str, Path], cover_port: int, bulk_n: int | None = None) -> dict[str, Path]:
    cfg_root = work / "rust-runtime" / ("bulk" if bulk_n else "shared")
    cfg = cfg_root / "config" / "yandexfast"
    cache = cfg_root / "cache"
    cfg.mkdir(parents=True, exist_ok=True)
    cache.mkdir(parents=True, exist_ok=True)
    raw_tracks = json.loads(shared["queue_raw"].read_text())
    tracks = raw_tracks[: (bulk_n if bulk_n else len(raw_tracks))]
    if bulk_n:
        tracks = []
        for i in range(min(bulk_n, 1000)):
            tracks.append({
                "id": f"bulk-{i:05d}",
                "title": f"Synthetic Tone {i:05d}",
                "artists": ["Synthetic Fixture"],
                "artist_ids": ["fixture-artist"],
                "album_id": "fixture-album",
                "album_title": "Synthetic Fixture Album",
                "duration_ms": 45000,
                "cover_uri": "",
                "available": True,
                "lyrics_available": False,
                "explicit": False,
                "content_type": "",
                "remember_position": False,
                "stream_position_sec": None,
                "stream_finished": False,
                "pub_date": "2026-01-01",
            })
    for index, track in enumerate(tracks):
        safe = re.sub(r"[^A-Za-z0-9_-]", "_", track["id"])
        if not bulk_n:
            track["cover_uri"] = f"http://127.0.0.1:{cover_port}/{safe}.png"
            make_cover(shared["covers"] / f"{safe}.png", safe.replace("-", " "), index)
        else:
            track["cover_uri"] = ""
    queue_path = cfg_root / "queue.json"
    queue_path.write_text(json.dumps(tracks, ensure_ascii=False, indent=2) + "\n")
    write_private(cfg / "token", "local-device-fixture-token")
    write_private(cfg / "positions.json", json.dumps({"longform:episode-alpha": 20.0}))
    return {"root": cfg_root, "config": cfg_root / "config", "cache": cache, "queue": queue_path, "audio": shared["dir"]}


def write_rust_settings(fixture: dict[str, Path], theme: str, width: int = 1280, height: int = 800) -> None:
    settings = {
        "schema": 1,
        "data": {
            "lossless": False,
            "volume": 0.82,
            "onboarding_seen": True,
            "last_changelog_version": "1.0.3",
            "window_width": float(width),
            "window_height": float(height),
            "interface_language": "ru",
            "light_theme": theme == "light",
            "pinned_playlists": ["0:1"],
            "pinned_albums": ["fixture-album"],
            "pinned_artists": ["fixture-artist"],
        },
    }
    write_private(fixture["config"] / "yandexfast" / "settings.json", json.dumps(settings, ensure_ascii=False, indent=2))


# ---------------------------------------------------------------------------
# Isolated X11 + PulseAudio sandbox

def lavapipe_icd() -> str:
    """Return the installed Mesa lavapipe Vulkan ICD, across distro filename variants."""
    for name in ("lvp_icd.json", "lvp_icd.x86_64.json", "lvp_icd.i686.json", "lvp_icd.aarch64.json"):
        path = Path("/usr/share/vulkan/icd.d") / name
        if path.exists():
            return str(path)
    return "/usr/share/vulkan/icd.d/lvp_icd.json"


class Sandbox:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.display = args.display
        self.work = Path(args.work).resolve()
        self.out = Path(args.out).resolve()
        # Keep the runtime root short: PulseAudio unix sockets fail silently when the
        # nested evidence work path exceeds the 108-byte AF_UNIX pathname limit.
        self.runtime = Path(f"/tmp/blood-evrt-{args.display.lstrip(':')}-{os.getpid()}")
        self.home = self.work / "followup-home"
        for p in (self.work, self.out, self.runtime, self.home, self.out / "logs"):
            p.mkdir(parents=True, exist_ok=True)
        try:
            os.chmod(self.runtime, 0o700)
        except OSError:
            pass
        self.procs: list[subprocess.Popen] = []
        self.app_proc: subprocess.Popen | None = None
        self.app_pid: int | None = None
        self.window: str | None = None
        self.window_origin = (0, 0)
        self.client_size = (1280, 800)
        self.env = os.environ.copy()
        self.env.update({
            "DISPLAY": self.display,
            "XDG_RUNTIME_DIR": str(self.runtime),
            "HOME": str(self.home),
            "XDG_CACHE_HOME": str(self.home / ".cache"),
            "XDG_CONFIG_HOME": str(self.home / ".config"),
            "PULSE_SERVER": f"unix:{self.runtime / 'pulse-sock'}",
            "VK_ICD_FILENAMES": lavapipe_icd(),
            "BLOOD_SEARCH_DEBOUNCE_MS": "550",
            "YANDEXFAST_TEST_SEARCH_DEBOUNCE_MS": "550",
        })
        (self.home / ".cache").mkdir(parents=True, exist_ok=True)
        (self.home / ".config").mkdir(parents=True, exist_ok=True)
        # Fontconfig config that prefers the bundled Inter OFL font for sans-serif.
        fonts_conf = self.work / "fonts.conf"
        fonts_conf.write_text(f"""<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <include ignore_missing="yes">/etc/fonts/conf.d</include>
  <dir>/usr/share/fonts</dir>
  <dir>{BLOOD_ROOT / 'fonts'}</dir>
  <cachedir>{self.work / 'fontcache'}</cachedir>
  <match target="pattern">
    <test qual="any" name="family"><string>sans-serif</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>Inter</string></edit>
  </match>
</fontconfig>
""")
        self.env["FONTCONFIG_FILE"] = str(fonts_conf)
        self.env["LD_LIBRARY_PATH"] = str(Path(args.wgpu_lib).resolve()) + (
            ":" + self.env["LD_LIBRARY_PATH"] if self.env.get("LD_LIBRARY_PATH") else ""
        )
        self.metadata = FixtureServer()
        self.cover_server: CoverServer | None = None

    def start(self) -> None:
        display_num = self.display.lstrip(":")
        if not self.display.startswith(":"):
            raise SystemExit("--display must look like :93")
        sock = Path(f"/tmp/.X11-unix/X{display_num}")
        if sock.exists():
            raise SystemExit(f"display {self.display} already has a socket; choose another --display")
        for stale in (self.runtime / "pulse-sock", Path(f"/tmp/.X{display_num}-lock")):
            try:
                stale.unlink()
            except FileNotFoundError:
                pass
        xlog = (self.out / "logs" / "xvfb.log").open("wb")
        self.procs.append(subprocess.Popen(
            ["Xvfb", self.display, "-screen", "0", "1600x1000x24", "-nolisten", "tcp", "-ac"],
            stdout=xlog, stderr=subprocess.STDOUT, env=self.env,
        ))
        for _ in range(120):
            if sock.exists():
                break
            time.sleep(0.05)
        else:
            raise RuntimeError("Xvfb did not start")
        plog = (self.out / "logs" / "pulseaudio.log").open("wb")
        self.procs.append(subprocess.Popen(
            [
                "pulseaudio", "--daemonize=no", "--exit-idle-time=-1", "--log-target=stderr", "-n",
                "--load=module-native-protocol-unix socket=%s auth-anonymous=1" % (self.runtime / "pulse-sock"),
                "--load=module-null-sink sink_name=blood_test sink_properties=device.description=BloodTest",
                "--load=module-always-sink",
            ],
            stdout=plog, stderr=subprocess.STDOUT, env=self.env,
        ))
        for _ in range(120):
            if (self.runtime / "pulse-sock").exists():
                break
            time.sleep(0.05)
        else:
            raise RuntimeError("PulseAudio did not start")
        self.check(["pactl", "info"])
        self.procs.append(subprocess.Popen(
            ["parec", "--device=blood_test.monitor", "--format=s16le", "--rate=48000", "--channels=2"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=self.env,
        ))
        time.sleep(0.15)
        # Same client-decorated X11 environment for both apps (see dummy_compositor.c).
        comp_src = HERE / "dummy_compositor.c"
        comp_bin = self.work / "dummy-compositor"
        if not comp_bin.exists() or comp_src.stat().st_mtime > comp_bin.stat().st_mtime:
            subprocess.run(["cc", "-O2", "-o", str(comp_bin), str(comp_src), "-lX11"], check=True)
        wlog = (self.out / "logs" / "openbox.log").open("wb")
        self.procs.append(subprocess.Popen(["openbox"], stdout=wlog, stderr=subprocess.STDOUT, env=self.env))
        time.sleep(0.35)
        clog = (self.out / "logs" / "dummy-compositor.log").open("wb")
        self.procs.append(subprocess.Popen([str(comp_bin)], stdout=clog, stderr=subprocess.STDOUT, env=self.env))
        time.sleep(0.35)

    def check(self, argv: list[str], timeout: float = 10.0, env: dict | None = None) -> str:
        p = subprocess.run(argv, env=env or self.env, text=True, capture_output=True, timeout=timeout)
        if p.returncode != 0:
            raise RuntimeError(f"command failed {argv}: {p.stderr.strip()}")
        return p.stdout

    def stop(self) -> None:
        self.stop_app()
        if self.metadata.started:
            self.metadata.stop()
        if self.procs:
            for proc in reversed(self.procs):
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        proc.kill()
            self.procs.clear()

    def x(self, *args: str, timeout: float = 6.0, env: dict | None = None) -> str:
        return self.check(["xdotool", *args], timeout=timeout, env=env)

    def update_origin(self) -> None:
        if not self.window:
            self.window_origin = (0, 0)
            return
        try:
            txt = self.check(["xwininfo", "-id", self.window], timeout=4.0, env=self.env)
            ox = oy = None
            for line in txt.splitlines():
                if "Absolute upper-left X:" in line:
                    ox = int(line.split(":", 1)[1].strip())
                elif "Absolute upper-left Y:" in line:
                    oy = int(line.split(":", 1)[1].strip())
            if ox is not None and oy is not None:
                self.window_origin = (ox, oy)
                return
        except Exception:
            pass
        self.window_origin = (0, 0)

    def activate_app(self, env: dict) -> None:
        if not self.window:
            return
        try:
            self.x("windowraise", self.window, env=env)
            self.x("windowactivate", "--sync", self.window, env=env, timeout=2)
        except Exception:
            try:
                self.x("windowfocus", self.window, env=env, timeout=2)
            except Exception:
                pass
        self.update_origin()

    def wait_window(self, pid: int, timeout: float = 12.0) -> str:
        deadline = time.time() + timeout
        while time.time() < deadline:
            out = subprocess.run(
                ["xdotool", "search", "--onlyvisible", "--pid", str(pid)],
                env=self.env, text=True, capture_output=True, timeout=2,
            )
            ids = [line.strip() for line in out.stdout.splitlines() if line.strip().isdigit()]
            if ids:
                return ids[-1]
            time.sleep(0.01)
        raise RuntimeError("app window was not mapped")

    def stop_app(self) -> None:
        p = self.app_proc
        self.window = None
        self.app_proc = None
        self.app_pid = None
        if p is not None and p.poll() is None:
            p.terminate()
            try:
                p.wait(timeout=4)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait(timeout=2)
        time.sleep(0.2)

    def launch_blood(self, theme: str, width: int, height: int, fixture_dir: Path) -> None:
        self.stop_app()
        env = self.env.copy()
        env.update({
            "BLOOD_MUSIC_FIXTURE_DIR": str(fixture_dir),
            "BLOOD_SEARCH_DEBOUNCE_MS": "550",
        })
        # First launch seeds explicit harness preferences. Once the app has
        # written user state, do not override that state on restart; this lets
        # the physical persistence audit test the real restore path.
        state_file = self.home / ".config" / "yandexmusic-blood" / "state.json"
        if not state_file.exists():
            env["BLOOD_MUSIC_THEME"] = theme
            env["BLOOD_MUSIC_LANG"] = "ru"

        log = (self.out / "logs" / "blood-runtime.log").open("ab")
        t0 = time.monotonic()
        proc = subprocess.Popen([str(Path(self.args.blood_binary).resolve())], cwd=str(BLOOD_ROOT), env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        wid = self.wait_window(proc.pid)
        self.app_proc = proc
        self.app_pid = proc.pid
        self.window = wid
        self.client_size = (width, height)
        self.launch_elapsed = time.monotonic() - t0
        self.x("windowsize", wid, str(width), str(height), env=env)
        time.sleep(0.2)
        self.activate_app(env)
        time.sleep(0.3)

    def launch_rust(self, theme: str, width: int, height: int, fixture: dict[str, Path], shared: dict[str, Path]) -> None:
        self.stop_app()
        write_rust_settings(fixture, theme, width, height)
        env = self.env.copy()
        env.update({
            "XDG_CONFIG_HOME": str(fixture["config"]),
            "XDG_CACHE_HOME": str(fixture["cache"]),
            "YANDEXFAST_TEST_QUEUE_FIXTURE": str(fixture["queue"]),
            "YANDEXFAST_TEST_AUDIO_FIXTURE": str(fixture["audio"]),
            "YANDEXFAST_TEST_FIXTURE_LIMIT": "1000",
            "YANDEXFAST_DEVICE_AUTH_TRANSPORT": "fixture-success",
            "YANDEXFAST_ENABLE_UPDATER": "0",
            "YANDEXFAST_TEST_API_BASE": f"http://127.0.0.1:{self.metadata.port}",
            "YANDEXFAST_TEST_SEARCH_DEBOUNCE_MS": "550",
        })
        log = (self.out / "logs" / "rust-runtime.log").open("ab")
        t0 = time.monotonic()
        proc = subprocess.Popen([str(Path(self.args.rust_binary).resolve())], cwd=str(Path(self.args.rust_binary).resolve().parent), env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        wid = self.wait_window(proc.pid)
        self.app_proc = proc
        self.app_pid = proc.pid
        self.window = wid
        self.client_size = (width, height)
        self.launch_elapsed = time.monotonic() - t0
        self.x("windowsize", wid, str(width), str(height), env=env)
        time.sleep(0.25)
        self.activate_app(env)
        time.sleep(0.6)

    def app_env(self, app: str) -> dict[str, str]:
        env = self.env.copy()
        if app == "blood":
            env.update({
                "BLOOD_MUSIC_FIXTURE_DIR": str(self.blood_fixture),
                "BLOOD_MUSIC_THEME": self.theme,
                "BLOOD_MUSIC_LANG": "ru",
                "BLOOD_SEARCH_DEBOUNCE_MS": "550",
            })
        else:
            env.update({
                "XDG_CONFIG_HOME": str(self.rust_fixture["config"]),
                "XDG_CACHE_HOME": str(self.rust_fixture["cache"]),
            })
        return env

    def key(self, key: str, settle: float = 0.45, app: str = "blood") -> None:
        env = self.app_env(app)
        self.activate_app(env)
        self.x("key", "--clearmodifiers", key, env=env)
        time.sleep(settle)

    def click(self, x: int, y: int, settle: float = 0.45, app: str = "blood") -> None:
        env = self.app_env(app)
        self.activate_app(env)
        ox, oy = self.window_origin
        self.x("mousemove", str(ox + x), str(oy + y), "click", "1", env=env)
        time.sleep(settle)

    def type_text(self, text: str, settle: float = 0.1, app: str = "blood") -> None:
        env = self.app_env(app)
        self.activate_app(env)
        # xdotool remaps unused keysyms for non-ASCII input; a 5ms delay races the
        # keymap propagation and can substitute the wrong Cyrillic character.
        delay = "45" if any(ord(ch) > 127 for ch in text) else "12"
        self.x("type", "--clearmodifiers", "--delay", delay, text, env=env)
        time.sleep(settle)

    def shot(self, path: Path) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        # GPUI/Rust places Vulkan content in a child window on X11; ImageMagick's
        # `-window <client>` reads only the parent and can therefore capture a uniform
        # blank rectangle. Crop the root window at the client geometry instead so
        # descendant GPU windows are included for both applications.
        try:
            txt = self.check(["xwininfo", "-id", self.window], timeout=4.0, env=self.env)
            ox = oy = width = height = None
            for line in txt.splitlines():
                if "Absolute upper-left X:" in line:
                    ox = int(line.split(":", 1)[1].strip())
                elif "Absolute upper-left Y:" in line:
                    oy = int(line.split(":", 1)[1].strip())
                elif "Width:" in line:
                    width = int(line.split(":", 1)[1].strip())
                elif "Height:" in line:
                    height = int(line.split(":", 1)[1].strip())
            if ox is not None and oy is not None and width and height:
                self.check(["import", "-window", "root", "-crop", f"{width}x{height}+{ox}+{oy}", str(path)], timeout=10.0, env=self.env)
                return
        except Exception:
            pass
        self.check(["import", "-window", self.window, str(path)], timeout=10.0, env=self.env)


def app_window_geometry(sb: Sandbox) -> dict[str, int]:
    txt = sb.x("getwindowgeometry", "--shell", sb.window)
    vals: dict[str, int] = {}
    for line in txt.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            if k in {"X", "Y", "WIDTH", "HEIGHT"} and v.strip().lstrip("-").isdigit():
                vals[k] = int(v.strip())
    return vals


# ---------------------------------------------------------------------------
# Screenshots

def drive_screen(sb: Sandbox, app: str, screen: str) -> None:
    env = sb.app_env(app)
    if screen == "home":
        sb.key("ctrl+1", 0.35, app)
    elif screen == "wave":
        sb.key("ctrl+2", 0.35, app)
    elif screen == "library":
        sb.key("ctrl+3", 0.35, app)
    elif screen == "search":
        sb.key("ctrl+f", 0.45, app)
    elif screen == "settings":
        sb.key("ctrl+5", 0.35, app)
    elif screen == "chart":
        sb.key("ctrl+4", 0.35, app)
    elif screen == "stations":
        sb.key("ctrl+6", 0.35, app)
    elif screen == "nonmusic":
        # Sidebar Books & Podcasts row center (same geometry in both shells).
        sb.click(120, 317, 0.5, app)
    time.sleep(0.18)


def capture_app_states(sb: Sandbox, app: str, theme: str, shared: dict[str, Path], out_root: Path) -> list[dict]:
    records: list[dict] = []
    fixture_dir = shared["dir"]
    w, h = 1280, 800
    # Blood draws the reference-style 20 px shadow/frame inside its own window.
    # For visual parity captures, size the window 40 px larger and crop that frame so
    # filenames/manifests represent the logical application surface, matching the cropped
    # authorized Rust reference screenshots.
    frame_inset = 20 if app == "blood" else 0
    if app == "blood":
        sb.blood_fixture = fixture_dir
        sb.theme = theme
        # Screenshot passes are canonical fresh states per theme. Without this,
        # the dark pass persists its theme into the light pass and falsely labels
        # a restored dark window as light-theme evidence.
        state_file = sb.home / ".config" / "yandexmusic-blood" / "state.json"
        try:
            state_file.unlink()
        except FileNotFoundError:
            pass
        sb.launch_blood(theme, w + frame_inset * 2, h + frame_inset * 2, fixture_dir)
    else:
        sb.rust_fixture = prepare_rust_fixture(sb.work, shared, sb.cover_server.port)
        sb.theme = theme
        sb.launch_rust(theme, w, h, sb.rust_fixture, shared)

    def capture(name: str, action: str):
        p = out_root / app / theme / f"{name}.png"
        sb.shot(p)
        if frame_inset:
            im = Image.open(p).convert("RGB")
            logical_w = max(1, im.width - frame_inset * 2)
            logical_h = max(1, im.height - frame_inset * 2)
            im.crop((frame_inset, frame_inset, frame_inset + logical_w, frame_inset + logical_h)).save(p)
        size = png_size(p)
        records.append({"app": app, "theme": theme, "name": name, "action": action, "file": str(p.relative_to(out_root)), "width": size[0], "height": size[1], "bytes": p.stat().st_size, "sha256": sha256_file(p)})

    for (width, height) in APP_SCREENSHOT_SIZES:
        sb.x("windowsize", sb.window, str(width + frame_inset * 2), str(height + frame_inset * 2), env=sb.app_env(app))
        time.sleep(0.3)
        sb.update_origin()
        for screen in SCREENS:
            drive_screen(sb, app, screen)
            capture(f"{width}x{height}-{screen}", f"ctrl/{screen}")
        if screen != "stations":
            pass
    # Extra common screen at canonical 1024x800.
    sb.x("windowsize", sb.window, str(1024 + frame_inset * 2), str(800 + frame_inset * 2), env=sb.app_env(app))
    time.sleep(0.35)
    sb.update_origin()
    drive_screen(sb, app, "home")
    sb.click(120, 317, 0.5, app)
    capture("1280x800-nonmusic" if False else "1024x800-nonmusic", "sidebar Books & Podcasts")
    # Playlist detail via sidebar pinned playlist (cover center x=63,y=533).
    sb.click(63, 533, 0.65, app)
    capture("1024x800-playlist-detail", "sidebar pinned playlist")
    # Artist detail via sidebar Collection -> artists tab -> artist card.
    sb.click(120, 371, 0.5, app)  # sidebar Collection (returns from detail reliably in both)
    sb.click(510, 187, 0.45, app)  # Artists tab
    time.sleep(0.25)
    sb.click(375, 370, 0.65, app)  # artist card center
    capture("1024x800-artist-detail", "library Artists -> artist card")
    # Playing / queue via Collection Tracks liked hero.
    sb.click(120, 371, 0.5, app)  # sidebar Collection
    sb.click(345, 187, 0.45, app)  # Tracks tab
    time.sleep(0.35)
    sb.click(480, 250, 1.4, app)   # empty area of liked hero -> starts liked playback (both)
    capture("1024x800-player", "liked hero playback")
    # Blood's Linux shell reserves Ctrl+Q for quit; plain Q opens the queue there.
    sb.key("q" if app == "blood" else "ctrl+q", 0.6, app)
    capture("1024x800-queue", "queue shortcut -> queue/now playing")
    sb.key("Escape", 0.35, app)
    # Pause state
    sb.key("space", 0.4, app)
    capture("1024x800-paused", "space pause")
    return records


def cmd_screenshots(args: argparse.Namespace) -> int:
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    shared = prepare_shared_fixture(work)
    sb = Sandbox(args)
    sb.cover_server = CoverServer(shared["covers"])
    sb.cover_server.__enter__()
    try:
        sb.start()
        sb.metadata.start()
        records: list[dict] = []
        apps = ["blood", "rust"] if args.app == "both" else [args.app]
        for app in apps:
            for theme in ("dark", "light"):
                records.extend(capture_app_states(sb, app, theme, shared, out))
        manifest = {
            "generated_at": now_iso(),
            "platform": "Linux x86_64 X11 Xvfb 1600x1000x24 (openbox + minimal _GTK_FRAME_EXTENTS compositor selector), Mesa lavapipe software Vulkan, private PulseAudio null sink with monitor reader",
            "fixture": "same 7-track synthetic fixture (library.json/queue.json + generated 8kHz tones) for both apps; covers generated deterministically",
            "logical_capture_note": "Blood windows are captured 40 px larger and the app-drawn 20 px frame is cropped, so screenshot dimensions are logical application-surface sizes comparable to cropped Rust reference captures",
            "apps": {
                "blood": str(Path(args.blood_binary).resolve()),
                "rust": str(Path(args.rust_binary).resolve()),
            },
            "screenshots": records,
        }
        (out / "screenshots-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        print(f"captured {len(records)} screenshots")
        return 0
    finally:
        sb.stop()
        if sb.cover_server:
            sb.cover_server.__exit__(None, None, None)


# ---------------------------------------------------------------------------
# Comparison

def compare_pair(blood_path: Path, rust_path: Path, out_path: Path) -> dict:
    b = Image.open(blood_path).convert("RGB")
    r = Image.open(rust_path).convert("RGB")
    if b.size != r.size:
        r = r.resize(b.size)
    diff = ImageChops.difference(b, r)
    stat = ImageStat.Stat(diff)
    mae = sum(stat.mean) / 3.0
    # fraction of pixels whose max channel difference <= 24
    bd = b.load()
    rd = r.load()
    w, h = b.size
    near = 0
    near_strong = 0
    step = 2 if w * h > 600000 else 1
    total = 0
    for y in range(0, h, step):
        for x in range(0, w, step):
            p = bd[x, y]
            q = rd[x, y]
            m = max(abs(p[0] - q[0]), abs(p[1] - q[1]), abs(p[2] - q[2]))
            if m <= 24:
                near += 1
            if m <= 8:
                near_strong += 1
            total += 1
    near_pct = 100.0 * near / max(1, total)
    near_strong_pct = 100.0 * near_strong / max(1, total)
    # side-by-side with labels
    canvas = Image.new("RGB", (w * 2 + 12, h + 28), (24, 24, 24))
    canvas.paste(b, (0, 28))
    canvas.paste(r, (w + 12, 28))
    draw = ImageDraw.Draw(canvas)
    draw.text((8, 8), "BLOOD (native ui)", fill=(238, 238, 0))
    draw.text((w + 20, 8), "RUST ref 3d1bf99 (GPUI)", fill=(238, 238, 0))
    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path)
    # visual diff image (amplified)
    amp = diff.point(lambda v: min(255, v * 3))
    amp_path = out_path.with_name(out_path.stem + "-diff.png")
    amp.save(amp_path)
    return {
        "blood": str(blood_path),
        "rust": str(rust_path),
        "width": w,
        "height": h,
        "mae_rgb_0_255": round(mae, 3),
        "near_match_pct_tol24": round(near_pct, 2),
        "near_match_pct_tol8": round(near_strong_pct, 2),
        "side_by_side": str(out_path),
        "diff_heatmap": str(amp_path),
    }


def shell_geometry(im: Image.Image) -> dict:
    w, h = im.size
    dark = im.getpixel((w // 2, 400))[0] < 120
    panel_color = (0x12, 0x12, 0x12) if dark else (0xFF, 0xFF, 0xFF)
    player_color = (0x14, 0x14, 0x14) if dark else (0xF5, 0xF5, 0xF5)
    # horizontal run of panel fill around y=400 (prefer y=300 if hero covers)
    def longest_run_row(y: int, color: tuple[int, int, int], x_min: int = 100) -> tuple[int, int] | None:
        best = None
        start = None
        for x in range(x_min, w):
            if im.getpixel((x, y)) == color:
                if start is None:
                    start = x
            else:
                if start is not None:
                    if best is None or (x - start) > (best[1] - best[0] + 1):
                        best = (start, x - 1)
                    start = None
        if start is not None and (best is None or (w - start) > (best[1] - best[0] + 1)):
            best = (start, w - 1)
        return best
    panel_x = None
    for y in (400, 300, 200, 500):
        run = longest_run_row(y, panel_color)
        if run and run[1] - run[0] > w * 0.3:
            panel_x = run
            break
    # player fill bounds at x=w//2
    def color_run_col(x: int, color: tuple[int, int, int], y0: int = 300) -> tuple[int, int] | None:
        best = None
        start = None
        for y in range(y0, h):
            if im.getpixel((x, y)) == color:
                if start is None:
                    start = y
            else:
                if start is not None:
                    if best is None or (y - start) > (best[1] - best[0] + 1):
                        best = (start, y - 1)
                    start = None
        if start is not None and (best is None or (h - start) > (best[1] - best[0] + 1)):
            best = (start, h - 1)
        return best
    player_run = None
    player_x = None
    if dark:
        for xx in (w // 2, w // 3, w // 4):
            run = color_run_col(xx, player_color, 500)
            if run and run[1] - run[0] > 40:
                player_run = run
                break
        row = longest_run_row(h - 100, player_color)
        player_x = row
    return {
        "dark": dark,
        "panel_x": list(panel_x) if panel_x else None,
        "panel_width": (panel_x[1] - panel_x[0] + 1) if panel_x else None,
        "player_y": list(player_run) if player_run else None,
        "player_height": (player_run[1] - player_run[0] + 1) if player_run else None,
        "player_x": list(player_x) if player_x else None,
        "player_width": (player_x[1] - player_x[0] + 1) if player_x else None,
        "outer_bg": "#%02x%02x%02x" % im.getpixel((0, 0)),
        "sample_frame": "#%02x%02x%02x" % im.getpixel((20, h // 2)),
    }


def cmd_compare(args: argparse.Namespace) -> int:
    out = Path(args.out).resolve()
    comp_dir = out / "comparisons"
    comp_dir.mkdir(parents=True, exist_ok=True)
    rows: list[dict] = []
    shell: list[dict] = []
    for bpath in sorted((out / "blood").rglob("*.png")):
        rel = bpath.relative_to(out / "blood")
        rpath = out / "rust" / rel
        if not rpath.exists():
            continue
        row = compare_pair(bpath, rpath, comp_dir / (str(rel).replace("/", "__")))
        row["name"] = str(rel)
        rows.append(row)
        if str(rel).startswith("dark/") and ("1280x800" in str(rel) or "1024x800" in str(rel)):
            bimg = Image.open(bpath).convert("RGB")
            rimg = Image.open(rpath).convert("RGB")
            shell.append({"name": str(rel), "blood": shell_geometry(bimg), "rust": shell_geometry(rimg)})
    summary = {
        "generated_at": now_iso(),
        "method": "Pillow RGB comparison of same-size same-fixture Blood and Rust window captures; near_match = fraction of sampled pixels with max channel delta <= threshold; MAE is mean absolute RGB error 0..255",
        "pairs": rows,
        "shell_geometry": shell,
        "aggregate": {
            "pairs": len(rows),
            "mean_mae": round(statistics.mean([r["mae_rgb_0_255"] for r in rows]), 3) if rows else None,
            "median_near_tol24": round(statistics.median([r["near_match_pct_tol24"] for r in rows]), 2) if rows else None,
        },
    }
    (out / "comparison-metrics.json").write_text(json.dumps(summary, indent=2) + "\n")
    with (out / "comparison-metrics.csv").open("w", newline="") as fh:
        wr = csv.writer(fh)
        wr.writerow(["name", "width", "height", "mae_rgb_0_255", "near_match_pct_tol24", "near_match_pct_tol8", "side_by_side", "diff_heatmap"])
        for r in rows:
            wr.writerow([r["name"], r["width"], r["height"], r["mae_rgb_0_255"], r["near_match_pct_tol24"], r["near_match_pct_tol8"], r["side_by_side"], r["diff_heatmap"]])
    print(f"compared {len(rows)} pairs; aggregate={summary['aggregate']}")
    return 0


# ---------------------------------------------------------------------------
# Audio verification

def analyze_pcm(path: Path, seconds: float) -> dict:
    raw = path.read_bytes()
    n = len(raw) // 4
    vals = []
    peak = 0.0
    sumsq = 0.0
    for i in range(n):
        l = struct.unpack_from("<hh", raw, i * 4)[0] / 32768.0
        vals.append(l)
        if abs(l) > peak:
            peak = abs(l)
        sumsq += l * l
    rms = math.sqrt(sumsq / max(1, n))
    a = int(n * 0.05)
    b = int(n * 0.95)
    crossings = 0
    for i in range(a + 1, b):
        if vals[i - 1] <= 0.0 < vals[i]:
            crossings += 1
    span_s = max(1e-6, (b - a) / 48000.0)
    freq = crossings / span_s
    db = 20.0 * math.log10(rms) if rms > 0 else -120.0
    return {"bytes": len(raw), "frames": n, "seconds": round(seconds, 3), "rms": round(rms, 6), "peak": round(peak, 6), "rms_dbfs": round(db, 2), "estimated_frequency_hz": round(freq, 2)}


def capture_monitor(sb: Sandbox, out_path: Path, seconds: float) -> tuple[float, str]:
    t0 = time.monotonic()
    with out_path.open("wb") as f:
        p = subprocess.Popen(
            ["parec", "--device=blood_test.monitor", "--format=s16le", "--rate=48000", "--channels=2"],
            env=sb.env, stdout=f, stderr=subprocess.PIPE,
        )
        # parec startup can take a few hundred ms under load; start the requested
        # capture window only after the first PCM bytes arrive, otherwise short
        # captures race and yield truncated/empty files.
        first_byte_at: float | None = None
        deadline = t0 + seconds + 2.5
        while time.monotonic() < deadline:
            time.sleep(0.03)
            try:
                size = out_path.stat().st_size
            except OSError:
                size = 0
            if size > 0 and first_byte_at is None:
                first_byte_at = time.monotonic()
            if first_byte_at is not None and time.monotonic() - first_byte_at >= seconds:
                break
            if p.poll() is not None:
                break
        p.terminate()
        try:
            _, err = p.communicate(timeout=3)
        except subprocess.TimeoutExpired:
            p.kill()
            _, err = p.communicate()
    return time.monotonic() - t0, (err or b"").decode(errors="replace")


def cmd_audio(args: argparse.Namespace) -> int:
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    shared = prepare_shared_fixture(work)
    sb = Sandbox(args)
    sb.cover_server = CoverServer(shared["covers"])
    sb.cover_server.__enter__()
    audio_dir = out / "audio"
    audio_dir.mkdir(parents=True, exist_ok=True)
    result: dict[str, object] = {"generated_at": now_iso(), "apps": {}}
    try:
        sb.start()
        sb.metadata.start()
        apps = ("blood", "rust") if args.app == "both" else (args.app,)
        for app in apps:
            if app == "blood":
                sb.blood_fixture = shared["dir"]
                sb.theme = "dark"
                sb.launch_blood("dark", 1024, 800, shared["dir"])
            else:
                sb.rust_fixture = prepare_rust_fixture(work, shared, sb.cover_server.port)
                sb.theme = "dark"
                sb.launch_rust("dark", 1024, 800, sb.rust_fixture, shared)
            env = sb.app_env(app)
            # Space starts playback in Blood; navigate to Library Tracks + hero in both for identical state.
            sb.key("ctrl+3", 0.5, app)
            if app == "rust":
                sb.click(345, 187, 0.45, app)
            else:
                sb.click(345, 187, 0.45, app)
            time.sleep(0.4)
            sb.click(480, 250, 1.0, app)
            sink_inputs = sb.check(["pactl", "list", "short", "sink-inputs"])
            pcm_play = audio_dir / f"{app}-playing.raw"
            elapsed_play, err_play = capture_monitor(sb, pcm_play, 1.2)
            raw = pcm_play.read_bytes()
            wav_play = audio_dir / f"{app}-playing-synthetic-tone-alpha.wav"
            with wave.open(str(wav_play), "wb") as w:
                w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000); w.writeframes(raw)
            play_stats = analyze_pcm(pcm_play, elapsed_play)
            # pause (Space toggles on both apps)
            sb.key("space", 0.55, app)
            pcm_pause = audio_dir / f"{app}-paused.raw"
            elapsed_pause, err_pause = capture_monitor(sb, pcm_pause, 1.0)
            pause_stats = analyze_pcm(pcm_pause, elapsed_pause)
            passed = play_stats["rms"] > 0.02 and 425.0 <= play_stats["estimated_frequency_hz"] <= 455.0 and pause_stats["rms"] < 0.002
            result["apps"][app] = {
                "sink_inputs_playing": [l for l in sink_inputs.splitlines() if l.strip()],
                "playing_capture": play_stats,
                "paused_capture": pause_stats,
                "capture_wav": str(wav_play.relative_to(out)),
                "capture_paused_raw": str(pcm_pause.relative_to(out)),
                "passed": passed,
            }
            print(app, result["apps"][app]["passed"], play_stats, pause_stats)
        result["passed"] = all(v["passed"] for v in result["apps"].values())
        (out / "audio-manifest.json").write_text(json.dumps(result, indent=2) + "\n")
        return 0 if result["passed"] else 1
    finally:
        sb.stop()
        if sb.cover_server:
            sb.cover_server.__exit__(None, None, None)


# ---------------------------------------------------------------------------
# Benchmark

def tree_pids(root: int) -> list[int]:
    children: dict[int, list[int]] = {}
    for proc in Path("/proc").glob("[0-9]*"):
        try:
            parts = (proc / "stat").read_text().split()
            pid = int(parts[0]); ppid = int(parts[3])
            children.setdefault(ppid, []).append(pid)
        except Exception:
            pass
    out: list[int] = []
    stack = [root]
    while stack:
        pid = stack.pop()
        if pid in out:
            continue
        out.append(pid)
        stack.extend(children.get(pid, []))
    return out


def proc_usage(pid: int) -> dict:
    rss_kib = pss_kib = ticks = threads = voluntary = involuntary = 0
    for p in tree_pids(pid):
        try:
            for line in Path(f"/proc/{p}/status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    rss_kib += int(line.split()[1])
                elif line.startswith("voluntary_ctxt_switches:"):
                    voluntary += int(line.split()[1])
                elif line.startswith("nonvoluntary_ctxt_switches:"):
                    involuntary += int(line.split()[1])
            try:
                for line in Path(f"/proc/{p}/smaps_rollup").read_text().splitlines():
                    if line.startswith("Pss:"):
                        pss_kib += int(line.split()[1])
            except OSError:
                pass
            try:
                threads += len(list(Path(f"/proc/{p}/task").iterdir()))
            except OSError:
                pass
            parts = Path(f"/proc/{p}/stat").read_text().split()
            ticks += int(parts[13]) + int(parts[14])
        except OSError:
            pass
    return {
        "rss_mib": round(rss_kib / 1024.0, 3),
        "pss_mib": round(pss_kib / 1024.0, 3),
        "cpu_ticks": ticks,
        "threads": threads,
        "voluntary_ctxt": voluntary,
        "involuntary_ctxt": involuntary,
    }


def measure_usage(pid: int, seconds: float) -> dict:
    hz = os.sysconf("SC_CLK_TCK")
    before = proc_usage(pid)
    t0 = time.monotonic()
    rss = [before["rss_mib"]]; pss = [before["pss_mib"]]
    n = max(1, int(round(seconds / 0.25)))
    for _ in range(n):
        time.sleep(seconds / n)
        s = proc_usage(pid)
        rss.append(s["rss_mib"]); pss.append(s["pss_mib"])
    elapsed = max(0.001, time.monotonic() - t0)
    after = proc_usage(pid)
    cpu = (after["cpu_ticks"] - before["cpu_ticks"]) * 100.0 / (hz * elapsed)
    return {
        "seconds": round(elapsed, 3),
        "rss_mib_end": after["rss_mib"],
        "pss_mib_end": after["pss_mib"],
        "rss_mib_peak": round(max(rss), 3),
        "pss_mib_peak": round(max(pss), 3),
        "cpu_percent_one_core": round(cpu, 3),
        "threads_end": after["threads"],
        "voluntary_ctxt_per_s": round((after["voluntary_ctxt"] - before["voluntary_ctxt"]) / elapsed, 3),
        "involuntary_ctxt_per_s": round((after["involuntary_ctxt"] - before["involuntary_ctxt"]) / elapsed, 3),
    }


def percentile(sorted_values: list[float], p: float) -> float:
    if not sorted_values:
        return 0.0
    k = max(0, min(len(sorted_values) - 1, math.ceil(len(sorted_values) * p) - 1))
    return sorted_values[k]


def summary_stats(values: list[float]) -> dict:
    s = sorted(values)
    return {
        "samples": [round(float(v), 4) for v in values],
        "n": len(values),
        "min": round(min(values), 4) if values else None,
        "median": round(statistics.median(values), 4) if values else None,
        "p95": round(percentile(s, 0.95), 4) if values else None,
        "max": round(max(values), 4) if values else None,
    }


def fresh_window_visible_time(sb: Sandbox, app: str, theme: str, shared: dict, fixture: dict | None) -> tuple[float, float]:
    if app == "blood":
        sb.blood_fixture = shared["dir"]
        env = sb.env.copy(); env.update({"BLOOD_MUSIC_FIXTURE_DIR": str(shared["dir"]), "BLOOD_MUSIC_THEME": theme, "BLOOD_MUSIC_LANG": "ru"})
        cmd = [str(Path(sb.args.blood_binary).resolve())]
        cwd = str(BLOOD_ROOT)
    else:
        write_rust_settings(fixture, theme, 1280, 800)
        env = sb.env.copy(); env.update({
            "XDG_CONFIG_HOME": str(fixture["config"]), "XDG_CACHE_HOME": str(fixture["cache"]),
            "YANDEXFAST_TEST_QUEUE_FIXTURE": str(fixture["queue"]), "YANDEXFAST_TEST_AUDIO_FIXTURE": str(fixture["audio"]),
            "YANDEXFAST_TEST_FIXTURE_LIMIT": "1000", "YANDEXFAST_DEVICE_AUTH_TRANSPORT": "fixture-success",
            "YANDEXFAST_ENABLE_UPDATER": "0", "YANDEXFAST_TEST_API_BASE": f"http://127.0.0.1:{sb.metadata.port}",
        })
        cmd = [str(Path(sb.args.rust_binary).resolve())]
        cwd = str(Path(sb.args.rust_binary).resolve().parent)
    log = (sb.out / "logs" / f"{app}-bench-runtime.log").open("ab")
    t0 = time.monotonic()
    proc = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    sb.app_proc = proc; sb.app_pid = proc.pid
    wid = sb.wait_window(proc.pid, timeout=15.0)
    t_mapped = time.monotonic() - t0
    sb.window = wid
    # First non-uniform rendered frame (capture-based upper bound, same method both apps).
    t_visible = t_mapped
    deadline = time.monotonic() + 5.0
    probe = sb.out / "bench" / "_probe.png"
    probe.parent.mkdir(parents=True, exist_ok=True)
    while time.monotonic() < deadline:
        try:
            sb.shot(probe)
            img = Image.open(probe).convert("RGB")
            colors = img.resize((64, 40)).getcolors(maxcolors=64 * 40)
            if colors and len(colors) >= 4:
                t_visible = time.monotonic() - t0
                break
        except Exception:
            pass
        time.sleep(0.02)
    sb.x("windowsize", wid, "1280", "800", env=env)
    return t_mapped, t_visible


def tracks_tab_xy(sb: Sandbox) -> tuple[int, int]:
    # Compact header stacks tabs below the title; wide header puts tabs on the title row.
    if sb.client_size[0] >= 1080:
        return (765, 130)
    return (345, 187)


def start_playing(sb: Sandbox, app: str, required: bool = True) -> bool:
    sb.key("ctrl+3", 0.45, app)
    tx, ty = tracks_tab_xy(sb)
    sb.click(tx, ty, 0.45, app)
    time.sleep(0.3)
    # Wide library header uses a single row (hero y ~166..254); compact stacks tabs (y~224..312).
    hero_y = 205 if sb.client_size[0] >= 1080 else 250
    sb.click(480, hero_y, 1.2, app)
    # Verify playback started through sink input.
    deadline = time.time() + 4.5
    started = False
    while time.time() < deadline:
        out = sb.check(["pactl", "list", "short", "sink-inputs"])
        if out.strip():
            started = True
            break
        time.sleep(0.15)
    if not started:
        if required:
            raise RuntimeError(f"{app}: playback did not create a PulseAudio sink input")
        return False
    return True


def scroll_sample(sb: Sandbox, app: str, x: int, y: int) -> float:
    env = sb.app_env(app)
    before_path = sb.out / "bench" / "_scroll_before.png"
    after_path = sb.out / "bench" / "_scroll_after.png"
    sb.shot(before_path)
    base = Image.open(before_path).convert("RGB")
    ox, oy = sb.window_origin
    sb.x("mousemove", str(ox + x), str(oy + y), env=env)
    t0 = time.monotonic()
    sb.x("click", "5", env=env)
    latency = None
    deadline = time.time() + 2.5
    while time.time() < deadline:
        sb.shot(after_path)
        img = Image.open(after_path).convert("RGB")
        diff = ImageChops.difference(base, img)
        if sum(ImageStat.Stat(diff).mean) / 3.0 > 0.15:
            latency = (time.monotonic() - t0) * 1000.0
            break
        time.sleep(0.015)
    if latency is None:
        latency = 2500.0
    # scroll back up to restore position
    sb.x("click", "4", env=env)
    time.sleep(0.22)
    return latency


def search_trial(sb: Sandbox, app: str, query: str, final_crop: Path | None) -> tuple[float | None, Path]:
    env = sb.app_env(app)
    probe = sb.out / "bench" / f"_search_{app}.png"
    crop_path = sb.out / "bench" / f"_search_{app}_crop.png"
    # Focus field, select all and type query.
    ox, oy = sb.window_origin
    sb.x("mousemove", str(ox + 520), str(oy + 150), "click", "1", env=env)
    time.sleep(0.1)
    t0 = time.monotonic()
    sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
    sb.x("type", "--clearmodifiers", "--delay", "2", query, env=env)
    # Capture result area template after settle on first call; otherwise compare to existing template.
    deadline = time.monotonic() + 6.0
    latency = None
    while time.monotonic() < deadline:
        sb.shot(probe)
        img = Image.open(probe).convert("RGB")
        # results body region (exclude top search input and sidebar/player)
        w, h = img.size
        crop = img.crop((260, 220, w - 20, h - 130))
        crop.save(crop_path)
        if final_crop is None:
            # Wait until loading skeleton disappears: detect by waiting for stable result rows via time floor.
            if time.monotonic() - t0 > 1.2:
                return None, crop_path
        else:
            ref = Image.open(final_crop).convert("RGB")
            if ref.size != crop.size:
                ref = ref.resize(crop.size)
            mae = sum(ImageStat.Stat(ImageChops.difference(ref, crop)).mean) / 3.0
            if mae < 3.0:
                latency = (time.monotonic() - t0) * 1000.0
                break
        time.sleep(0.015)
    return latency, crop_path


def cmd_bench(args: argparse.Namespace) -> int:
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    bench_dir = out / "benchmark"
    bench_dir.mkdir(parents=True, exist_ok=True)
    shared = prepare_shared_fixture(work)
    # Prepare bulk fixtures for Blood (100/1k/10k) and Rust search server.
    bulk_dirs: dict[int, Path] = {}
    for n in (100, 1000, 10000):
        d = work / f"bulk-fixture-{n}"
        d.mkdir(parents=True, exist_ok=True)
        if not (d / "tone-alpha.wav").exists():
            shutil.copyfile(shared["dir"] / "tone-alpha.wav", d / "tone-alpha.wav")
        tracks = []
        for i in range(n):
            tracks.append({"id": f"bulk-{i:05d}", "title": f"Synthetic Tone {i:05d}", "artist": "Synthetic Fixture", "album": "Synthetic Fixture Album", "path": "tone-alpha.wav", "duration_ms": 45000, "tone_hz": 440, "kind": "tone"})
        (d / "library.json").write_text(json.dumps({"schema": 2, "provenance": "Synthetic bulk benchmark fixture; generated non-musical tones only.", "tracks": tracks, "playlists": []}, ensure_ascii=False))
        bulk_dirs[n] = d
    sb = Sandbox(args)
    sb.cover_server = CoverServer(shared["covers"])
    sb.cover_server.__enter__()
    raw_rows: list[dict] = []
    summary: dict[str, object] = {}
    try:
        sb.start()
        sb.metadata.start()
        rust_shared = prepare_rust_fixture(work, shared, sb.cover_server.port)
        raw: dict[str, object] = {"generated_at": now_iso(), "platform": {}, "samples": raw_rows, "summaries": summary}
        raw["platform"] = {
            "host": platform_uname(),
            "display": sb.display,
            "resolution": "1600x1000 Xvfb X11 (app window 1280x800 for idle/playing/paused)",
            "backend": "Mesa lavapipe software Vulkan (VK_ICD_FILENAMES=lvp_icd.json) for Blood; same X11/software Vulkan environment for Rust GPUI",
            "audio": "PulseAudio 17.0 private null sink blood_test with active monitor reader",
            "rust_binary": str(Path(args.rust_binary).resolve()),
            "blood_binary": str(Path(args.blood_binary).resolve()),
            "jobs_note": "Blood built separately; Rust reference built in isolated target with shared flock and CARGO_BUILD_JOBS=2",
        }
        apps = ["blood", "rust"]
        # --- Startup / time-to-visible: 5 fresh launches each, alternating order
        for app in apps:
            samples_mapped: list[float] = []
            samples_visible: list[float] = []
            fixture = rust_shared
            for trial in range(5):
                if app == "blood":
                    mapped, visible = fresh_window_visible_time(sb, app, "dark", shared, None)
                else:
                    mapped, visible = fresh_window_visible_time(sb, app, "dark", shared, fixture)
                samples_mapped.append(mapped)
                samples_visible.append(visible)
                raw_rows.append({"metric": "startup_to_mapped_window_s", "app": app, "trial": trial + 1, "value": round(mapped, 4)})
                raw_rows.append({"metric": "time_to_visible_first_frame_s", "app": app, "trial": trial + 1, "value": round(visible, 4)})
                sb.stop_app()
            summary[f"{app}_startup_to_mapped_window_s"] = summary_stats(samples_mapped)
            summary[f"{app}_time_to_visible_first_frame_s"] = summary_stats(samples_visible)

        print("bench: startup done", flush=True)
        # --- Idle / playing / paused: 5 trials x 5 s each
        for scenario in ("home_idle", "tracks_playing", "tracks_paused"):
            for app in apps:
                values = []
                peak = {"rss_mib_peak": 0.0, "pss_mib_peak": 0.0, "cpu_percent_one_core": 0.0, "rss_end": 0.0, "pss_end": 0.0}
                for trial in range(5):
                    if app == "blood":
                        sb.blood_fixture = shared["dir"]
                        sb.theme = "dark"
                        sb.launch_blood("dark", 1280, 800, shared["dir"])
                    else:
                        sb.rust_fixture = rust_shared
                        sb.theme = "dark"
                        sb.launch_rust("dark", 1280, 800, rust_shared, shared)
                    if scenario != "home_idle":
                        start_playing(sb, app)
                        if scenario == "tracks_paused":
                            sb.key("space", 0.6, app)
                        time.sleep(0.4)
                    m = measure_usage(sb.app_pid, 5.0)
                    values.append(m)
                    peak["rss_mib_peak"] = max(peak["rss_mib_peak"], m["rss_mib_peak"])
                    peak["pss_mib_peak"] = max(peak["pss_mib_peak"], m["pss_mib_peak"])
                    peak["cpu_percent_one_core"] = max(peak["cpu_percent_one_core"], m["cpu_percent_one_core"])
                    peak["rss_end"] = m["rss_mib_end"]
                    peak["pss_end"] = m["pss_mib_end"]
                    raw_rows.append({"metric": f"{scenario}_rss_mib", "app": app, "trial": trial + 1, "value": m["rss_mib_end"]})
                    raw_rows.append({"metric": f"{scenario}_pss_mib", "app": app, "trial": trial + 1, "value": m["pss_mib_end"]})
                    raw_rows.append({"metric": f"{scenario}_cpu_percent_one_core", "app": app, "trial": trial + 1, "value": m["cpu_percent_one_core"]})
                    sb.stop_app()
                summary[f"{app}_{scenario}"] = {
                    "rss_mib": summary_stats([m["rss_mib_end"] for m in values]),
                    "pss_mib": summary_stats([m["pss_mib_end"] for m in values]),
                    "cpu_percent_one_core": summary_stats([m["cpu_percent_one_core"] for m in values]),
                    "peak_rss_mib": round(peak["rss_mib_peak"], 3),
                    "peak_pss_mib": round(peak["pss_mib_peak"], 3),
                    "note": "5 s window, /proc RSS/PSS and CPU ticks per trial; CPU is percent of one logical core",
                }

        print("bench: idle/playing/paused done", flush=True)
        # --- Search responsiveness 100/1k/10k ---
        for n in (100, 1000, 10000):
            for app in apps:
                fixture = rust_shared
                sb.metadata.bulk_n = n if app == "rust" else 0
                if app == "blood":
                    sb.blood_fixture = bulk_dirs[n]
                    sb.theme = "dark"
                    sb.launch_blood("dark", 1280, 800, bulk_dirs[n])
                else:
                    # Rust fixture search results come from loopback metadata; queue fixture limited to <=1000
                    fixture = prepare_rust_fixture(work, shared, sb.cover_server.port, bulk_n=n)
                    sb.rust_fixture = fixture
                    sb.theme = "dark"
                    sb.launch_rust("dark", 1280, 800, fixture, shared)
                sb.key("ctrl+f", 0.45, app)
                time.sleep(0.3)
                # Warm final result template for query tone: wait past loading skeleton
                # until the result crop differs from loading and is stable.
                env_warm = sb.app_env(app)
                sb.x("key", "--clearmodifiers", "ctrl+a", env=env_warm)
                sb.x("type", "--clearmodifiers", "--delay", "2", "tone", env=env_warm)
                time.sleep(0.25)
                sb.shot(bench_dir / "_warm_loading.png")
                im0 = Image.open(bench_dir / "_warm_loading.png").convert("RGB")
                loading_crop = im0.crop((260, 220, im0.size[0] - 20, im0.size[1] - 130))
                final_crop = bench_dir / f"_final_search_{app}_{n}.png"
                prev_crop = None
                settled = None
                warm_deadline = time.monotonic() + 12.0
                while time.monotonic() < warm_deadline:
                    sb.shot(bench_dir / "_tmp.png")
                    im = Image.open(bench_dir / "_tmp.png").convert("RGB")
                    crop = im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))
                    if crop.size != loading_crop.size:
                        loading_probe = loading_crop.resize(crop.size)
                    else:
                        loading_probe = loading_crop
                    changed = sum(ImageStat.Stat(ImageChops.difference(loading_probe, crop)).mean) / 3.0
                    stable = prev_crop is not None and crop.size == prev_crop.size and sum(ImageStat.Stat(ImageChops.difference(prev_crop, crop)).mean) / 3.0 < 0.5
                    if changed > 3.0 and stable:
                        settled = crop
                        break
                    prev_crop = crop
                    time.sleep(0.06)
                if settled is None:
                    sb.shot(bench_dir / "_tmp.png")
                    im = Image.open(bench_dir / "_tmp.png").convert("RGB")
                    settled = im.crop((260, 220, im.size[0] - 20, im.size[1] - 130))
                settled.save(final_crop)
                latencies = []
                ref = Image.open(final_crop).convert("RGB")
                for trial in range(5):
                    q = "tone"
                    env = sb.app_env(app)
                    # Clear the query and wait until the settled result crop is gone,
                    # so the timer cannot match stale results from the previous trial.
                    sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
                    sb.x("key", "--clearmodifiers", "BackSpace", env=env)
                    cleared_deadline = time.monotonic() + 3.0
                    cleared = False
                    while time.monotonic() < cleared_deadline:
                        sb.shot(bench_dir / "_clear_probe.png")
                        img = Image.open(bench_dir / "_clear_probe.png").convert("RGB")
                        crop = img.crop((260, 220, img.size[0] - 20, img.size[1] - 130))
                        ref2 = ref.resize(crop.size) if ref.size != crop.size else ref
                        mae = sum(ImageStat.Stat(ImageChops.difference(ref2, crop)).mean) / 3.0
                        if mae > 6.0:
                            cleared = True
                            break
                        time.sleep(0.05)
                    if not cleared:
                        time.sleep(0.9)
                    # Type the query; start timer after xdotool typing dispatch.
                    sb.x("type", "--clearmodifiers", "--delay", "2", q, env=env)
                    t0 = time.monotonic()
                    probe = bench_dir / "_probe_search.png"
                    latency = None
                    deadline = time.monotonic() + 12.0
                    while time.monotonic() < deadline:
                        sb.shot(probe)
                        img = Image.open(probe).convert("RGB")
                        crop = img.crop((260, 220, img.size[0] - 20, img.size[1] - 130))
                        if crop.size != ref.size:
                            ref2 = ref.resize(crop.size)
                        else:
                            ref2 = ref
                        mae = sum(ImageStat.Stat(ImageChops.difference(ref2, crop)).mean) / 3.0
                        if mae < 3.0:
                            latency = (time.monotonic() - t0) * 1000.0
                            break
                        time.sleep(0.015)
                    timed_out = latency is None
                    if latency is None:
                        latency = 12000.0
                    latencies.append(latency)
                    raw_rows.append({"metric": f"search_{n}_result_visible_ms_after_typing", "app": app, "trial": trial + 1, "value": round(latency, 2)})
                    if timed_out:
                        raw_rows.append({"metric": f"search_{n}_timeout_flag", "app": app, "trial": trial + 1, "value": 1.0})
                    time.sleep(0.25)
                summary[f"{app}_search_{n}"] = {
                    **summary_stats(latencies),
                    "query": "tone (same query re-typed after select-all each trial)",
                    "debounce_ms": 550,
                    "note": "warm template waits past loading skeleton until result crop is stable; each trial clears the query, waits until previous settled result crop is gone, re-types query; timer starts after xdotool typing dispatch and ends at first capture matching settled result crop; includes 550ms debounce + X11 import capture overhead; excludes typing duration; n=5 in-process warm trials; 12000ms cap flagged in raw CSV (search_*_timeout_flag)",
                }
                sb.stop_app()
        sb.metadata.bulk_n = 0

        print("bench: search done", flush=True)
        # --- Scroll responsiveness on Library Tracks (100/1k both; 10k Blood only due Rust fixture cap 1000)
        for n in (100, 1000, 10000):
            for app in apps:
                if app == "rust" and n > 1000:
                    summary[f"{app}_scroll_{n}"] = {"blocked": True, "reason": "Rust fixture_track_limit is clamped to 1000 in src/app.rs:7620-7626; 10k local library scroll cannot be configured"}
                    continue
                if app == "blood":
                    sb.blood_fixture = bulk_dirs[n]
                    sb.theme = "dark"
                    sb.launch_blood("dark", 1280, 800, bulk_dirs[n])
                else:
                    fixture = prepare_rust_fixture(work, shared, sb.cover_server.port, bulk_n=n)
                    sb.rust_fixture = fixture
                    sb.theme = "dark"
                    sb.launch_rust("dark", 1280, 800, fixture, shared)
                sb.key("ctrl+3", 0.55, app)
                tx, ty = tracks_tab_xy(sb)
                sb.click(tx, ty, 0.55, app)  # Tracks tab
                time.sleep(0.5)
                lat = [scroll_sample(sb, app, 720, 420) for _ in range(5)]
                for trial, v in enumerate(lat):
                    raw_rows.append({"metric": f"scroll_{n}_first_pixel_change_ms", "app": app, "trial": trial + 1, "value": round(v, 2)})
                summary[f"{app}_scroll_{n}"] = {
                    **summary_stats(lat),
                    "note": "input-to-first-changed-pixel upper bound via X11 import capture; includes capture overhead; 5 wheel-down samples after restoring scroll; Blood bulk lists paginate 60 rows per page (show more), Rust library virtualizes with fixture cap 1000",
                }
                sb.stop_app()

        # --- Binary / package sizes
        blood_bin = Path(args.blood_binary).resolve()
        rust_bin = Path(args.rust_binary).resolve()
        wgpu_lib = Path(args.wgpu_lib).resolve() / "libwgpu_native.so"
        sizes = {
            "blood_binary_bytes": blood_bin.stat().st_size,
            "blood_binary_sha256": sha256_file(blood_bin),
            "rust_binary_bytes": rust_bin.stat().st_size,
            "rust_binary_sha256": sha256_file(rust_bin),
            "blood_bundled_wgpu_lib_bytes": wgpu_lib.stat().st_size if wgpu_lib.exists() else None,
            "blood_binary_plus_bundled_wgpu_bytes": blood_bin.stat().st_size + (wgpu_lib.stat().st_size if wgpu_lib.exists() else 0),
            "note": "binary sizes measured separately; Blood tar package and a like-for-like Rust release tar (binary + README/LICENSE) measured by package script / manifest",
        }
        if args.blood_package and Path(args.blood_package).exists():
            sizes["blood_package_tar_gz_bytes"] = Path(args.blood_package).stat().st_size
            sizes["blood_package_tar_gz_sha256"] = sha256_file(Path(args.blood_package))
        if args.rust_package and Path(args.rust_package).exists():
            sizes["rust_package_tar_gz_bytes"] = Path(args.rust_package).stat().st_size
            sizes["rust_package_tar_gz_sha256"] = sha256_file(Path(args.rust_package))
        raw["sizes"] = sizes
        summary["sizes"] = sizes
        (bench_dir / "raw.json").write_text(json.dumps(raw, indent=2) + "\n")
        with (bench_dir / "raw.csv").open("w", newline="") as fh:
            wr = csv.writer(fh)
            wr.writerow(["metric", "app", "trial", "value"])
            for r in raw_rows:
                wr.writerow([r["metric"], r["app"], r["trial"], r["value"]])
        (bench_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
        print(json.dumps({k: v for k, v in summary.items() if k in ("blood_startup_to_mapped_window_s", "rust_startup_to_mapped_window_s", "sizes")}, indent=2))
        return 0
    finally:
        sb.metadata.bulk_n = 0
        sb.stop()
        if sb.cover_server:
            sb.cover_server.__exit__(None, None, None)


def platform_uname() -> str:
    try:
        return subprocess.check_output(["uname", "-a"], text=True).strip()
    except Exception:
        return os.uname().sysname


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("screenshots", "compare", "audio", "bench"):
        p = sub.add_parser(name)
        p.add_argument("--out", default="/var/tmp/opencode-owner-parity-20261229-0512/Blood-followup-1100-evidence")
        p.add_argument("--work", default="/var/tmp/opencode-blood-work")
        p.add_argument("--display", default=":93")
        p.add_argument("--wgpu-lib", default="/tmp/opencode/toolchains/wgpu-v29.0.1.1/lib")
        p.add_argument("--blood-binary", default="/var/tmp/opencode-blood-work/out-followup/yandexmusic-blood")
        p.add_argument("--rust-binary", default="/var/tmp/opencode/rust-ref-3d1bf99-target/release/yandexfast")
        p.add_argument("--app", default="both")
        p.add_argument("--blood-package", default="")
        p.add_argument("--rust-package", default="")
    args = ap.parse_args()
    if args.cmd == "screenshots":
        return cmd_screenshots(args)
    if args.cmd == "compare":
        return cmd_compare(args)
    if args.cmd == "audio":
        return cmd_audio(args)
    return cmd_bench(args)


if __name__ == "__main__":
    raise SystemExit(main())
