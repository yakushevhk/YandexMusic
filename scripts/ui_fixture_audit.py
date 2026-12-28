#!/usr/bin/env python3
"""Deterministic local-fixture UI audit harness for YandexFast.

The harness uses only synthetic metadata, generated non-musical WAV tones and
generated artwork. It never uses or accepts a real Yandex account token.
"""

from __future__ import annotations

import argparse
import functools
import http.server
import json
import math
import os
import re
import shutil
import signal
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import wave
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

try:
    import pyatspi
except ImportError as exc:  # pragma: no cover - depends on host packages
    raise SystemExit(
        "python3-pyatspi is required; install it and run on an X11 desktop"
    ) from exc

try:
    from PIL import Image, ImageDraw
except ImportError as exc:  # pragma: no cover
    raise SystemExit("python3-pil is required") from exc

FIXTURE_TOKEN = "local-device-fixture-token"
APP_NAME = "yandexfast"
WINDOW_TITLE_RE = re.compile(r"^YandexFast")


def run_quiet(args: list[str], timeout: float = 5.0, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        env=env,
        check=False,
    )


def xdotool(args: list[str], timeout: float = 5.0) -> subprocess.CompletedProcess[str]:
    return run_quiet(["xdotool", *args], timeout=timeout)


def display_index() -> str:
    display = os.environ.get("DISPLAY", ":0")
    return display.rsplit(":", 1)[-1].split(".", 1)[0] or "0"


def session_bus_address() -> str:
    if os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        return os.environ["DBUS_SESSION_BUS_ADDRESS"]
    pattern = Path.home().glob(f".dbus/session-bus/*-{display_index()}")
    for path in pattern:
        for line in path.read_text(errors="replace").splitlines():
            if line.startswith("DBUS_SESSION_BUS_ADDRESS='"):
                return line.split("'", 2)[1]
    proc = run_quiet(["dbus-launch", "--autolaunch", "--binary-syntax"], timeout=5)
    first = proc.stdout.splitlines()[0] if proc.stdout.splitlines() else ""
    if not first:
        raise RuntimeError(f"cannot determine DBus session address: {proc.stderr.strip()}")
    return first.split("\x00", 1)[0]


def dbus_call(address: str, *args: str) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    env["DBUS_SESSION_BUS_ADDRESS"] = address
    return run_quiet(["dbus-send", "--session", "--print-reply", *args], env=env)


def ensure_atspi(session_bus: str) -> str:
    if os.environ.get("AT_SPI_BUS_ADDRESS"):
        return os.environ["AT_SPI_BUS_ADDRESS"]
    get_args = (
        "--dest=org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Bus.GetAddress",
    )
    proc = dbus_call(session_bus, *get_args)
    for _ in range(20):
        if proc.returncode == 0:
            match = re.search(r'string\s+"([^"]+)"', proc.stdout)
            if match:
                return match.group(1)
        subprocess.Popen(
            ["/usr/libexec/at-spi-bus-launcher", "--launch-immediately"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        time.sleep(0.2)
        proc = dbus_call(session_bus, *get_args)
    raise RuntimeError(f"cannot determine AT-SPI bus address: {proc.stderr.strip()}")


def set_a11y_enabled(session_bus: str, enabled: bool) -> None:
    dbus_call(
        session_bus,
        "--dest=org.a11y.Bus",
        "/org/a11y/bus",
        "org.freedesktop.DBus.Properties.Set",
        "string:org.a11y.Status",
        "string:IsEnabled",
        f"variant:boolean:{str(enabled).lower()}",
    )


def a11y_enabled(session_bus: str) -> bool:
    proc = dbus_call(
        session_bus,
        "--dest=org.a11y.Bus",
        "/org/a11y/bus",
        "org.freedesktop.DBus.Properties.Get",
        "string:org.a11y.Status",
        "string:IsEnabled",
    )
    return "boolean true" in proc.stdout



def pulse_server_address() -> str:
    if os.environ.get("PULSE_SERVER"):
        return os.environ["PULSE_SERVER"]
    proc = run_quiet(["pactl", "info"], timeout=3)
    if proc.returncode != 0:
        return ""
    for line in proc.stdout.splitlines():
        if line.startswith("Server String:"):
            return line.split(":", 1)[1].strip()
    return ""


def xdotool_key_name(spec: str) -> str:
    parts = spec.split("+")
    key = parts[-1]
    specials = {
        "escape": "Escape",
        "enter": "Return",
        "return": "Return",
        "tab": "Tab",
        "space": "space",
        "up": "Up",
        "down": "Down",
        "left": "Left",
        "right": "Right",
        "backspace": "BackSpace",
        "delete": "Delete",
        "menu": "Menu",
        "[": "bracketleft",
        "]": "bracketright",
    }
    if len(key) == 1 and key.isalpha():
        mapped = key.lower()
    elif re.fullmatch(r"f\d{1,2}", key.lower()):
        mapped = key.upper()
    else:
        mapped = specials.get(key.lower(), key)
    return "+".join([*parts[:-1], mapped])

def write_private(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as handle:
        handle.write(content)


def make_tone(path: Path, frequency: float, seconds: int) -> None:
    sample_rate = 8000
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "w") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(sample_rate)
        frames = bytearray()
        for n in range(sample_rate * seconds):
            gate = 0.45 if (n // (sample_rate // 4)) % 2 == 0 else 0.2
            value = int(12000 * gate * math.sin(2 * math.pi * frequency * n / sample_rate))
            frames.extend(value.to_bytes(2, "little", signed=True))
        wav.writeframes(bytes(frames))


def make_cover(path: Path, label: str, index: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    image = Image.new("RGB", (400, 400), (35 + index * 23 % 160, 48 + index * 31 % 150, 96 + index * 17 % 130))
    draw = ImageDraw.Draw(image)
    draw.rectangle((38, 38, 362, 362), outline=(245, 220, 35), width=10)
    draw.line((78, 322, 322, 78), fill=(245, 70 + index * 20 % 150, 120), width=18)
    draw.text((64, 180), label.upper()[:24], fill=(255, 255, 255))
    image.save(path)


class FakeMetadataServer:
    """Loopback-only deterministic metadata transport used by the fixture harness.

    Scenarios are keyed by exact search text and may define delay, error, empty,
    or artist-only responses. The service emits only synthetic metadata and never
    proxies to an external music service.
    """

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.scenarios: dict[str, dict[str, Any]] = {}
        self.offline = False
        self.track_delay = 0.0
        self.include_carousel = False
        self.include_sticky_tabs = False
        self.fresh_visual_episode = False
        self.canonical_home_enabled = True
        self.include_dynamic_nonmusic_block = False
        self.include_empty_nonmusic_tab = False
        self.include_concert_block = False
        self.include_nonmusic_mixes_link = False
        self.cover_port = 0
        self.wave_session_counter = 0
        self.requests: list[dict[str, Any]] = []
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, _format: str, *args: object) -> None:
                return

            def send_json(self, status: int, payload: dict[str, Any]) -> None:
                body = json.dumps(payload, ensure_ascii=False).encode()
                self.send_response(status)
                self.send_header("content-type", "application/json; charset=utf-8")
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def send_text(self, status: int, text: str) -> None:
                body = text.encode()
                self.send_response(status)
                self.send_header("content-type", "text/plain; charset=utf-8")
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self) -> None:  # noqa: N802 - stdlib handler API
                parsed = urllib.parse.urlparse(self.path)
                params = urllib.parse.parse_qs(parsed.query)
                with outer.lock:
                    outer.requests.append({"path": parsed.path, "query": params, "time": time.time()})
                    offline = outer.offline
                    track_delay = outer.track_delay
                if offline:
                    self.send_json(503, {"error": "fixture metadata offline"})
                    return
                if parsed.path == "/fixture-lyrics.lrc":
                    self.send_text(200, "\n".join([
                        "[00:00.00]Synthetic lyric line alpha",
                        "[00:02.00]Synthetic lyric line beta",
                        "[00:04.00]Synthetic lyric line gamma",
                        "[00:06.00]Synthetic lyric line delta",
                        "[00:08.00]Synthetic lyric line epsilon",
                        "",
                    ]))
                    return
                if parsed.path == "/landing/skeleton/main":
                    def shelf_block(block_id: str) -> dict[str, Any]:
                        return {
                            "id": block_id,
                            "type": "NEW_PLAYLISTS",
                            "data": {
                                "title": "Synthetic Carousel Shelf" if block_id == "synthetic-carousel" else f"Synthetic Shelf {block_id.rsplit('-', 1)[-1]}",
                                "description": "Loopback generated albums",
                                "source": {"uri": f"/landing/block/{block_id}", "countWeb": 12},
                                "viewAllAction": {"weblink": f"/entities?blockId={block_id}"},
                            },
                        }
                    if not outer.canonical_home_enabled:
                        tabs = []
                    elif outer.include_sticky_tabs:
                        first_blocks = [shelf_block(f"synthetic-carousel-{index}") for index in range(5)]
                        second_blocks = [shelf_block(f"synthetic-carousel-{index}") for index in range(5, 8)]
                        tabs = [
                            {"title": "Synthetic Home", "blocks": first_blocks},
                            {"title": "Synthetic Trends", "blocks": second_blocks},
                        ]
                    else:
                        tab_blocks = [shelf_block("synthetic-carousel")] if outer.include_carousel else []
                        tabs = [{"title": "Synthetic Home", "blocks": tab_blocks}]
                    if outer.include_concert_block:
                        concert_block = {
                            "id": "synthetic-concerts",
                            "type": "CONCERTS_TOP",
                            "data": {
                                "title": "Synthetic Concerts",
                                "description": "Loopback concert fixture",
                                "source": {"uri": "/landing/block/synthetic-concerts", "countWeb": 0},
                            },
                        }
                        if tabs:
                            tabs[0].setdefault("blocks", []).append(concert_block)
                        else:
                            tabs = [{"title": "Synthetic Home", "blocks": [concert_block]}]
                    self.send_json(200, {"blocks": [{"type": "TABS", "data": {"selectedTabIndex": 0, "tabs": tabs}}]})
                    return
                if parsed.path == "/landing3":
                    self.send_json(200, {"result": {"blocks": []}})
                    return
                indexed_block = re.fullmatch(r"/landing/block/synthetic-carousel-(\d+)", parsed.path)
                if parsed.path == "/landing/block/synthetic-carousel" or indexed_block:
                    items = []
                    shelf_index = indexed_block.group(1) if indexed_block else None
                    for index in range(12):
                        title = (
                            f"Shelf {shelf_index} Album {index:02d}"
                            if shelf_index is not None
                            else f"Synthetic Carousel Album {index:02d}"
                        )
                        items.append({"type": "album", "data": {
                            "id": f"synthetic-carousel-album-{shelf_index or 'base'}-{index}",
                            "title": title,
                            "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}],
                            "year": "2026",
                            "coverUri": "",
                            "trackCount": 1,
                        }})
                    self.send_json(200, {"items": items})
                    return
                if parsed.path == "/landing/skeleton/main/tabs":
                    tabs = [{"title": "Synthetic Home", "subtitle": "Loopback fixture", "covers": []}]
                    if outer.include_sticky_tabs:
                        tabs.append({"title": "Synthetic Trends", "subtitle": "Deterministic chart fixture", "covers": []})
                    self.send_json(200, {"tabs": tabs})
                    return
                if parsed.path == "/landing/block/synthetic-concerts":
                    cover_uri = (
                        f"http://127.0.0.1:{outer.cover_port}/tone-alpha.png"
                        if outer.cover_port
                        else ""
                    )
                    self.send_json(200, {"concerts": [{
                        "id": "synthetic-concert",
                        "concertTitle": "Synthetic Concert Night",
                        "city": "Synthetic City",
                        "place": "Synthetic Hall",
                        "datetime": "2027-01-15T20:00:00+03:00",
                        "cover": {"uri": cover_uri},
                        "contentRating": "12+",
                        "rank": 1,
                        "eventInfo": {"type": "concert"},
                    }]})
                    return
                concert_info = re.fullmatch(r"/concerts/([^/]+)/info", parsed.path)
                if concert_info:
                    cid = concert_info.group(1)
                    cover_uri = (
                        f"http://127.0.0.1:{outer.cover_port}/tone-alpha.png"
                        if outer.cover_port
                        else ""
                    )
                    self.send_json(200, {
                        "concert": {
                            "id": cid,
                            "concertTitle": "Synthetic Concert Night",
                            "city": "Synthetic City",
                            "place": "Synthetic Hall",
                            "datetime": "2027-01-15T20:00:00+03:00",
                            "cover": {"uri": cover_uri},
                            "contentRating": "12+",
                            "eventInfo": {"type": "concert"},
                        },
                        "description": {"text": "Synthetic original concert description used only by the local fixture."},
                        "minPrice": {"value": 1200, "currencySymbol": "₽"},
                        "leadArtistId": 0,
                    })
                    return
                concert_place = re.fullmatch(r"/concerts/([^/]+)/blocks/place", parsed.path)
                if concert_place:
                    self.send_json(200, {
                        "place": "Synthetic Hall",
                        "city": "Synthetic City",
                        "address": "Fixture Avenue 1",
                        "map": {"imageUrl": ""},
                    })
                    return
                if parsed.path == "/lrclib/api/get":
                    self.send_json(200, {
                        "id": 1,
                        "trackName": "Synthetic Tone Alpha",
                        "lyricsfile": "version: '1.0'\nlines:\n- text: Synthetic lyric line alpha\n  start_ms: 0\n  words:\n  - text: Synthetic \n    start_ms: 0\n  - text: lyric\n    start_ms: 500\n  - text: line\n    start_ms: 1000\n  - text: alpha\n    start_ms: 1500\n- text: Synthetic lyric line beta\n  start_ms: 2000\n",
                    })
                    return
                if parsed.path == "/landing/skeleton/non_music":
                    dynamic_blocks = []
                    if outer.include_dynamic_nonmusic_block:
                        dynamic_blocks.append({
                            "id": "synthetic-dynamic-nonmusic",
                            "type": "DYNAMIC_LOCAL_GRID",
                            "data": {
                                "title": "Synthetic Dynamic Shelf",
                                "description": "Loopback generated local controls",
                                "source": {"uri": "/landing/block/synthetic-dynamic-nonmusic"},
                                "viewAllAction": {"weblink": "https://music.yandex.ru/mixes" if outer.include_nonmusic_mixes_link else ""},
                            },
                        })
                    nonmusic_tabs = [{"id": "all", "title": "Synthetic Books", "blocks": dynamic_blocks}]
                    if outer.include_empty_nonmusic_tab:
                        nonmusic_tabs.append({"id": "podcasts", "title": "Synthetic Podcasts", "blocks": []})
                    self.send_json(200, {"result": {
                        "title": "Synthetic Books",
                        "blocks": [
                            {"type": "CONTINUE_LISTEN", "data": {"source": {"uri": "/landing/continue-listen"}}},
                            {"type": "TABS", "data": {"selectedTabIndex": 0, "tabs": nonmusic_tabs}},
                        ],
                    }})
                    return
                if parsed.path == "/landing/block/synthetic-dynamic-nonmusic":
                    self.send_json(200, {"result": {"items": [
                        {"type": "mix", "data": {
                            "id": "synthetic-grid-mix",
                            "title": "Synthetic Grid Mix",
                            "action": {"weblink": "https://example.invalid/grid-mix-target"},
                            "style": {"imagesLayoutType": "STACK"},
                            "covers": ["", "", ""],
                        }},
                        {"type": "album", "data": {
                            "album": {
                                "id": "fixture-album",
                                "title": "Synthetic Chart Fixture Album",
                                "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}],
                                "year": "2026",
                                "coverUri": "",
                                "trackCount": 1,
                                "type": "music",
                            },
                            "chart": {"position": 1, "progress": "up"},
                            "likesCount": 42,
                        }},
                    ]}})
                    return
                if parsed.path == "/landing/continue-listen":
                    track = outer.track_json("episode-alpha", "Synthetic Episode Alpha")
                    track["type"] = "podcast"
                    track["durationMs"] = 90000
                    track["rememberPosition"] = True
                    track["streamProgress"] = {"endPositionSec": 0.0 if outer.fresh_visual_episode else 20.0, "everFinished": False}
                    self.send_json(200, {"result": {
                        "bookshelf": {"title": "Synthetic Shelf", "covers": [], "bookCount": 1, "podcastCount": 1, "trackCount": 1},
                        "newEpisodes": {"title": "Synthetic New Episodes", "covers": [], "bookCount": 0, "podcastCount": 1, "trackCount": 1},
                        "lastPlayed": {"type": "podcast", "data": {
                            "track": track,
                            "album": {"id": "fixture-podcast", "title": "Synthetic Podcast", "type": "podcast"},
                            "durationTotal": 90.0,
                            "durationLeft": 70.0,
                        }},
                    }})
                    return
                if parsed.path == "/landing3/chart":
                    self.send_json(200, {"result": {"chart": {"tracks": [{"track": outer.track_json("fixture-chart-tone", "Synthetic Chart Tone")}]}}})
                    return
                if parsed.path == "/landing/block/mixes":
                    def mix(mix_id: str, title: str, slug: str, layout: str) -> dict[str, Any]:
                        return {"type": "mix", "data": {
                            "id": mix_id,
                            "title": title,
                            "action": {"weblink": f"https://example.invalid/{slug}"},
                            "style": {"imagesLayoutType": layout},
                            "covers": ["", "", ""],
                        }}
                    self.send_json(200, {"result": {"items": [
                        mix("synthetic-activities", "Synthetic Activities", "mix-activity", "STACK"),
                        mix("synthetic-focus", "Synthetic Focus Mix", "mix-focus", "RADIAL"),
                    ]}})
                    return
                if parsed.path == "/rotor/wave/settings":
                    def value(key: str, name: str, seed: str) -> dict[str, Any]:
                        return {"value": key, "name": name, "serializedSeed": seed, "imageUrl": ""}
                    self.send_json(200, {"result": {
                        "settingRestrictions": {
                            "diversity": {
                                "name": "По характеру",
                                "possibleValues": [
                                    value("favorite", "Любимое", "settingDiversity:favorite"),
                                    value("discover", "Незнакомое", "settingDiversity:discover"),
                                    value("popular", "Популярное", "settingDiversity:popular"),
                                ],
                            },
                            "moodEnergy": {
                                "name": "Под настроение",
                                "possibleValues": [
                                    value("active", "Бодрое", "settingMoodEnergy:active"),
                                    value("fun", "Весёлое", "settingMoodEnergy:fun"),
                                    value("calm", "Спокойное", "settingMoodEnergy:calm"),
                                    value("sad", "Грустное", "settingMoodEnergy:sad"),
                                ],
                            },
                            "language": {
                                "name": "По языку",
                                "possibleValues": [
                                    value("any", "Любой", "settingLanguage:any"),
                                    value("rus", "Русский", "settingLanguage:rus"),
                                ],
                            },
                        },
                        "blocks": [{"type": "contexts", "items": [
                            {"id": {"type": "activity", "tag": "workout"}, "name": "Тренировка", "specialContextImage": ""},
                            {"id": {"type": "activity", "tag": "road-trip"}, "name": "В дороге", "specialContextImage": ""},
                        ]}],
                    }})
                    return
                if parsed.path == "/rotor/stations/list":
                    self.send_json(200, {"result": [{
                        "station": {
                            "id": {"type": "genre", "tag": "synthetic"},
                            "name": "Synthetic Station",
                            "fullImageUrl": "",
                        },
                        "rupTitle": "Synthetic Station",
                        "rupDescription": "Deterministic loopback station metadata",
                    }]})
                    return
                if parsed.path == "/search/suggest":
                    part = params.get("part", [""])[0]
                    scenario = outer.scenario(part)
                    time.sleep(float(scenario.get("delay", 0.0)))
                    if scenario.get("error"):
                        status = int(scenario.get("status", 503))
                        self.send_json(status, {"message": "deterministic connectivity fixture"})
                        return
                    self.send_json(200, {"result": {"suggestions": [part, f"{part} synthetic"] if part else []}})
                    return
                if parsed.path == "/search":
                    text = params.get("text", [""])[0]
                    scenario = outer.scenario(text)
                    time.sleep(float(scenario.get("delay", 0.0)))
                    if scenario.get("error"):
                        status = int(scenario.get("status", 503))
                        self.send_json(status, {"message": "deterministic connectivity fixture"})
                        return
                    mode = str(scenario.get("mode", "mixed"))
                    empty = bool(scenario.get("empty", False)) or mode == "empty"
                    track = outer.track_json(f"search-track-{text}", f"Synthetic Search {text}")
                    album = {
                        "id": f"search-album-{text}",
                        "title": f"Synthetic Album {text}",
                        "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}],
                        "year": "2026",
                        "trackCount": 1,
                        "type": "music",
                    }
                    artist = {
                        "id": f"search-artist-{text}",
                        "name": f"Synthetic Artist {text}",
                        "genres": ["synthetic"],
                        "cover": {},
                    }
                    playlist = {
                        "uid": 42,
                        "kind": 4242,
                        "title": f"Synthetic Playlist {text}",
                        "owner": {"name": "Fixture"},
                        "trackCount": 1,
                        "revision": 1,
                    }
                    sections: dict[str, list[dict[str, Any]]] = {
                        "tracks": [],
                        "albums": [],
                        "artists": [],
                        "playlists": [],
                        "podcast_episodes": [],
                        "podcasts": [],
                    }
                    if not empty:
                        if mode == "artist-only":
                            sections["artists"] = [artist]
                        elif mode == "tracks-only":
                            sections["tracks"] = [track]
                        else:
                            sections["tracks"] = [track]
                            sections["albums"] = [album]
                            sections["artists"] = [artist]
                            sections["playlists"] = [playlist]
                    result = {
                        name: {"results": values, "total": len(values)}
                        for name, values in sections.items()
                    }
                    self.send_json(200, {"result": result})
                    return
                lyrics_match = re.fullmatch(r"/tracks/([^/]+)/lyrics", parsed.path)
                if lyrics_match:
                    self.send_json(200, {"result": {
                        "downloadUrl": f"http://127.0.0.1:{outer.port}/fixture-lyrics.lrc",
                    }})
                    return
                if parsed.path.startswith("/tracks/"):
                    time.sleep(track_delay)
                    track_id = parsed.path.rsplit("/", 1)[-1]
                    self.send_json(200, {"result": [outer.track_json(track_id, "Synthetic Linked Track")]})
                    return
                self.send_json(404, {"error": "unknown fixture endpoint"})

            def do_POST(self) -> None:  # noqa: N802 - stdlib handler API
                parsed = urllib.parse.urlparse(self.path)
                params = urllib.parse.parse_qs(parsed.query)
                length = int(self.headers.get("content-length", "0") or 0)
                body = self.rfile.read(length).decode("utf-8", "replace") if length else ""
                with outer.lock:
                    outer.requests.append({"method": "POST", "path": parsed.path, "query": params, "form": body, "time": time.time()})
                    offline = outer.offline
                if offline:
                    self.send_json(503, {"error": "fixture metadata offline"})
                    return
                if parsed.path == "/rotor/session/new" or re.fullmatch(r"/rotor/session/[^/]+/tracks", parsed.path):
                    with outer.lock:
                        # Session ids are deterministic per fixture process but unique per request.
                        outer.wave_session_counter += 1
                        session_number = outer.wave_session_counter
                    sequence = []
                    for index in range(3):
                        track = outer.track_json(f"synthetic-wave-{session_number}-{index}", f"Synthetic Wave Tone {session_number}-{index}")
                        track["lyricsInfo"] = {"hasAvailableSyncLyrics": True, "hasAvailableTextLyrics": True}
                        sequence.append({"track": track})
                    self.send_json(200, {"result": {
                        "radioSessionId": f"fixture-wave-session-{session_number}",
                        "batchId": f"fixture-wave-batch-{session_number}",
                        "sequence": sequence,
                    }})
                    return
                if re.fullmatch(r"/rotor/session/[^/]+/feedback/", parsed.path):
                    self.send_json(200, {"result": "ok"})
                    return
                if (
                    parsed.path.endswith("/likes/albums/add")
                    or ("/likes/albums/" in parsed.path and parsed.path.endswith("/remove"))
                    or parsed.path.endswith("/likes/artists/add")
                    or ("/likes/artists/" in parsed.path and parsed.path.endswith("/remove"))
                ):
                    self.send_json(200, {"result": "ok"})
                    return
                if parsed.path.endswith("/likes/playlists/add-multiple") or parsed.path.endswith("/likes/playlists/remove"):
                    self.send_json(200, {"result": "ok"})
                    return
                if parsed.path.endswith("/playlists/create"):
                    title = params.get("title", ["Synthetic Imported Fixture"])[0]
                    visibility = params.get("visibility", ["private"])[0]
                    self.send_json(200, {"result": {
                        "uid": 42,
                        "kind": 4321,
                        "title": title,
                        "owner": {"name": "Local Fixture"},
                        "trackCount": 0,
                        "revision": 1,
                        "visibility": visibility,
                        "cover": {"uri": ""},
                    }})
                    return
                if "/playlists/" in parsed.path and parsed.path.endswith("/change-relative"):
                    self.send_json(200, {"result": "ok"})
                    return
                form_values = urllib.parse.parse_qs(body)
                path_parts = parsed.path.split("/")
                playlist_uid = 42
                playlist_kind = 4321
                if "users" in path_parts and "playlists" in path_parts:
                    try:
                        user_index = path_parts.index("users")
                        playlist_index = path_parts.index("playlists")
                        playlist_uid = int(path_parts[user_index + 1])
                        playlist_kind = int(path_parts[playlist_index + 1])
                    except (ValueError, IndexError):
                        pass
                def playlist_response(**updates: Any) -> dict[str, Any]:
                    playlist = {
                        "uid": playlist_uid,
                        "kind": playlist_kind,
                        "title": "Synthetic Fixture Playlist",
                        "owner": {"name": "Local Fixture"},
                        "trackCount": 3,
                        "revision": 3,
                        "visibility": "private",
                        "description": "",
                        "cover": {"uri": ""},
                    }
                    playlist.update(updates)
                    return playlist
                if "/playlists/" in parsed.path and parsed.path.endswith("/name"):
                    title = form_values.get("value", ["Synthetic Renamed Fixture"])[0]
                    self.send_json(200, {"result": playlist_response(title=title)})
                    return
                if "/playlists/" in parsed.path and parsed.path.endswith("/description"):
                    description = form_values.get("value", [""])[0]
                    self.send_json(200, {"result": playlist_response(description=description)})
                    return
                if "/playlists/" in parsed.path and parsed.path.endswith("/visibility"):
                    visibility = form_values.get("value", ["private"])[0]
                    self.send_json(200, {"result": playlist_response(visibility=visibility)})
                    return
                if "/playlists/" in parsed.path and parsed.path.endswith("/cover/upload"):
                    self.send_json(200, {"result": "ok"})
                    return
                if "/playlists/" in parsed.path and parsed.path.endswith("/delete"):
                    self.send_json(200, {"result": "ok"})
                    return
                self.send_json(404, {"error": "unknown fixture write endpoint"})

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.started = False

    def scenario(self, query: str) -> dict[str, Any]:
        with self.lock:
            return dict(self.scenarios.get(query, {}))

    def set_scenario(self, query: str, **scenario: Any) -> None:
        with self.lock:
            self.scenarios[query] = dict(scenario)

    def clear_scenarios(self) -> None:
        with self.lock:
            self.scenarios.clear()

    def requests_snapshot(self) -> list[dict[str, Any]]:
        with self.lock:
            return [dict(row) for row in self.requests]

    def set_offline(self, offline: bool) -> None:
        with self.lock:
            self.offline = offline

    def set_track_delay(self, delay: float) -> None:
        with self.lock:
            self.track_delay = delay

    def start(self) -> "FakeMetadataServer":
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

    @staticmethod
    def track_json(track_id: str, title: str) -> dict[str, Any]:
        return {
            "id": track_id,
            "title": title,
            "artists": [{"id": "fixture-artist", "name": "Synthetic Fixture"}],
            "albums": [{"id": "fixture-album", "title": "Synthetic Fixture Album"}],
            "durationMs": 45000,
            "available": True,
        }


class ThrottledAudioServer:
    """Loopback-only chunked/range WAV server for progressive-player fixture tests."""

    def __init__(self, directory: Path, chunk_bytes: int = 8192, chunk_delay: float = 0.25):
        self.directory = directory
        self.chunk_bytes = chunk_bytes
        self.chunk_delay = chunk_delay
        self.lock = threading.Lock()
        self.requests: list[dict[str, Any]] = []
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, _format: str, *args: object) -> None:
                return

            def do_GET(self) -> None:  # noqa: N802 - stdlib handler API
                with outer.lock:
                    outer.requests.append({"path": self.path, "range": self.headers.get("range", ""), "time": time.time()})
                name = urllib.parse.unquote(urllib.parse.urlparse(self.path).path).rsplit("/", 1)[-1]
                safe = re.sub(r"[^A-Za-z0-9_.-]", "_", name)
                path = outer.directory / safe
                if not path.exists():
                    path = outer.directory / "tone-alpha.wav"
                if not path.exists():
                    self.send_error(404)
                    return
                data = path.read_bytes()
                offset = 0
                range_header = self.headers.get("range", "")
                match = re.fullmatch(r"bytes=(\d+)-", range_header.strip())
                if match:
                    offset = min(int(match.group(1)), len(data))
                body = data[offset:]
                status = 206 if offset else 200
                self.send_response(status)
                self.send_header("content-type", "audio/wav")
                self.send_header("accept-ranges", "bytes")
                self.send_header("content-length", str(len(body)))
                if offset:
                    self.send_header("content-range", f"bytes {offset}-{len(data) - 1}/{len(data)}")
                self.end_headers()
                for index in range(0, len(body), outer.chunk_bytes):
                    try:
                        self.wfile.write(body[index:index + outer.chunk_bytes])
                        self.wfile.flush()
                    except (BrokenPipeError, ConnectionResetError):
                        return
                    time.sleep(outer.chunk_delay)

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.started = False

    def requests_snapshot(self) -> list[dict[str, Any]]:
        with self.lock:
            return [dict(row) for row in self.requests]

    def start(self) -> "ThrottledAudioServer":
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
    def __init__(self, directory: Path):
        requests: list[dict[str, Any]] = []
        requests_lock = threading.Lock()
        class FixtureCoverHandler(http.server.SimpleHTTPRequestHandler):
            def __init__(self, *args: Any, **kwargs: Any):
                super().__init__(*args, directory=str(directory), **kwargs)

            def log_message(self, _format: str, *args: object) -> None:
                return

            def do_GET(self) -> None:  # noqa: N802 - stdlib handler API
                with requests_lock:
                    requests.append({"path": self.path, "time": time.time()})
                if urllib.parse.urlparse(self.path).path.endswith("/slow-cover.png"):
                    time.sleep(7.0)
                    self.path = "/tone-alpha.png"
                super().do_GET()

        handler = FixtureCoverHandler
        class ReuseServer(socketserver.ThreadingTCPServer):
            allow_reuse_address = True
            daemon_threads = True
        self.server = ReuseServer(("127.0.0.1", 0), handler)
        self.requests = requests
        self.requests_lock = requests_lock
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)


    def requests_snapshot(self) -> list[dict[str, Any]]:
        with self.requests_lock:
            return [dict(row) for row in self.requests]

    def __enter__(self) -> "CoverServer":
        self.thread.start()
        return self

    def __exit__(self, *_: object) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=2)


def make_fixture(root: Path, cover_port: int, width: int, height: int, theme: str, language: str, authenticated: bool, changelog_version: str = "1.0.3", fixture_track_limit: int | None = None, cover_edge_cases: bool = False, lyrics_fixture: bool = False) -> dict[str, Path]:
    root.mkdir(parents=True, exist_ok=True)
    audio = root / "audio"
    covers = root / "covers"
    specs = [
        ("tone-alpha", "Synthetic Tone Alpha", 440, 45, "music"),
        ("tone-beta", "Synthetic Tone Beta", 523, 45, "music"),
        ("tone-gamma", "Synthetic Tone Gamma", 659, 45, "music"),
        ("tone-delta", "Synthetic Tone Delta", 880, 45, "music"),
        (
            "tone-long",
            "Synthetic Tone With An Extremely Long Regression Title That Must Ellipsize Cleanly In Narrow Player And List Layouts",
            740,
            45,
            "music",
        ),
        ("episode-alpha", "Synthetic Episode Alpha", 220, 90, "podcast"),
        ("book-alpha", "Synthetic Book Chapter", 330, 120, "audiobook"),
    ]
    tracks = []
    for index, (track_id, title, frequency, seconds, kind) in enumerate(specs):
        make_tone(audio / f"{track_id}.wav", frequency, seconds)
        make_cover(covers / f"{track_id}.png", track_id.replace("-", " "), index)
        tracks.append({
            "id": track_id,
            "title": title,
            "artists": ["Synthetic Fixture"],
            "artist_ids": ["fixture-artist"],
            "album_id": "fixture-album",
            "album_title": "Synthetic Fixture Album",
            "duration_ms": seconds * 1000,
            "cover_uri": f"http://127.0.0.1:{cover_port}/{track_id}.png",
            "available": True,
            "lyrics_available": lyrics_fixture and track_id == "tone-alpha",
            "explicit": False,
            "content_type": "" if kind == "music" else kind,
            "remember_position": kind in ("podcast", "audiobook"),
            "stream_position_sec": None,
            "stream_finished": False,
            "pub_date": "2026-01-01",
        })
    if cover_edge_cases:
        edge_rows = []
        for track_id, title, cover_name in [
            ("tone-loading-cover", "Synthetic Loading Cover", "slow-cover.png"),
            ("tone-missing-cover", "Synthetic Missing Cover", "missing-cover.png"),
        ]:
            shutil.copyfile(audio / "tone-alpha.wav", audio / f"{track_id}.wav")
            row = dict(tracks[0])
            row["id"] = track_id
            row["title"] = title
            row["cover_uri"] = f"http://127.0.0.1:{cover_port}/{cover_name}"
            edge_rows.append(row)
        tracks = edge_rows + tracks
    if fixture_track_limit is not None:
        template = tracks[0]
        while len(tracks) < fixture_track_limit:
            index = len(tracks)
            row = dict(template)
            row["id"] = f"fixture-row-{index:04d}"
            row["title"] = f"Synthetic Row {index:04d} " + ("Very Long Ellipsis Stress Title " if index % 17 == 0 else "")
            row["duration_ms"] = 45_000 + (index % 7) * 1000
            tracks.append(row)
        tracks = tracks[:fixture_track_limit]
    queue = root / "queue.json"
    queue.write_text(json.dumps(tracks, ensure_ascii=False, indent=2))
    config = root / "config" / "yandexfast"
    cache = root / "cache"
    config.mkdir(parents=True, exist_ok=True)
    cache.mkdir(parents=True, exist_ok=True)
    if authenticated:
        write_private(config / "token", FIXTURE_TOKEN)
    settings = {
        "schema": 1,
        "data": {
            "lossless": False,
            "volume": 0.82,
            "onboarding_seen": True,
            "last_changelog_version": changelog_version,
            "window_width": float(width),
            "window_height": float(height),
            "interface_language": language,
            "light_theme": theme == "light",
            "pinned_playlists": ["0:1"],
            "pinned_albums": ["fixture-album"],
            "pinned_artists": ["fixture-artist"],
        },
    }
    write_private(config / "settings.json", json.dumps(settings, ensure_ascii=False, indent=2))
    write_private(config / "positions.json", json.dumps({"longform:episode-alpha": 20.0}))
    return {"queue": queue, "audio": audio, "config": root / "config", "cache": cache}


@dataclass
class NodeSnapshot:
    path: str
    role: str
    name: str
    actions: list[str] = field(default_factory=list)
    text: str = ""
    children: int = 0
    value: float | None = None
    states: list[str] = field(default_factory=list)

    def as_dict(self) -> dict[str, Any]:
        return {
            "path": self.path,
            "role": self.role,
            "name": self.name,
            "actions": self.actions,
            "text": self.text,
            "children": self.children,
            "value": self.value,
            "states": self.states,
        }


def a11y_state_names(states) -> list[str]:
    constants = []
    for attr in dir(pyatspi):
        if attr.startswith("STATE_"):
            try:
                constants.append((int(getattr(pyatspi, attr)), attr[6:].lower()))
            except Exception:
                pass
    mapping = dict(constants)
    names = []
    for state in states or []:
        raw = str(state)
        if raw.startswith("STATE_"):
            names.append(raw[6:].lower())
            continue
        match = re.search(r"STATE_([A-Z0-9_]+)", raw)
        if match:
            names.append(match.group(1).lower())
            continue
        try:
            names.append(mapping.get(int(state), str(int(state))))
        except Exception:
            names.append(raw.lower())
    return names


class A11yDriver:
    def __init__(self, atspi_address: str, process_id: int | None = None):
        os.environ["AT_SPI_BUS_ADDRESS"] = atspi_address
        self.process_id = process_id
        self.desktop = pyatspi.Registry.getDesktop(0)

    def application(self):
        fallback = None
        for index in range(self.desktop.childCount):
            app = self.desktop.getChildAtIndex(index)
            if not app or app.name != APP_NAME:
                continue
            if fallback is None:
                fallback = app
            if self.process_id is not None:
                try:
                    if app.get_process_id() == self.process_id:
                        return app
                except Exception:
                    pass
        return fallback

    def wait_application(self, timeout: float = 10.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            app = self.application()
            if app is not None and app.childCount:
                return app
            time.sleep(0.2)
        raise TimeoutError("yandexfast did not appear in the AT-SPI tree")

    def root(self):
        app = self.application()
        if app is None or not app.childCount:
            raise RuntimeError("yandexfast accessibility root is unavailable")
        return app.getChildAtIndex(0)

    def snapshot(self) -> list[NodeSnapshot]:
        rows: list[NodeSnapshot] = []

        def visit(obj, path: str) -> None:
            try:
                role = obj.getRoleName()
            except Exception:
                return
            try:
                name = obj.name or ""
            except Exception:
                name = ""
            actions: list[str] = []
            try:
                action = obj.queryAction()
                actions = [action.getName(i) for i in range(action.nActions)]
            except Exception:
                pass
            text = ""
            try:
                text_obj = obj.queryText()
                text = text_obj.getText(0, -1)
            except Exception:
                pass
            try:
                child_count = obj.childCount
            except Exception:
                child_count = 0
            value = None
            try:
                value = float(obj.queryValue().currentValue)
            except Exception:
                pass
            states = []
            try:
                states = a11y_state_names(obj.getState().get_states())
            except Exception:
                pass
            rows.append(NodeSnapshot(path, role, name, actions, text, child_count, value, states))
            for index in range(child_count):
                try:
                    visit(obj.getChildAtIndex(index), f"{path}.{index}")
                except Exception:
                    continue

        root = self.root()
        for index in range(root.childCount):
            try:
                visit(root.getChildAtIndex(index), str(index))
            except Exception:
                continue
        return rows

    def names(self) -> list[str]:
        return [row.name for row in self.snapshot() if row.name]

    def _find_live(self, name: str, role: str | None = None, occurrence: int = 0):
        matches = []

        def visit(obj) -> None:
            try:
                obj_name = obj.name or ""
                obj_role = obj.getRoleName()
            except Exception:
                return
            if obj_name == name and (role is None or obj_role == role):
                matches.append(obj)
            try:
                count = obj.childCount
            except Exception:
                count = 0
            for index in range(count):
                try:
                    visit(obj.getChildAtIndex(index))
                except Exception:
                    continue

        root = self.root()
        for index in range(root.childCount):
            try:
                visit(root.getChildAtIndex(index))
            except Exception:
                continue
        return matches[occurrence] if len(matches) > occurrence else None

    def value_of(self, name: str, occurrence: int = 0) -> float | None:
        try:
            obj = self._find_live(name, occurrence=occurrence)
            if obj is None:
                return None
            return float(obj.queryValue().currentValue)
        except Exception:
            return None

    def states_of(self, name: str, occurrence: int = 0) -> list[str]:
        try:
            obj = self._find_live(name, occurrence=occurrence)
            if obj is None:
                return []
            return a11y_state_names(obj.getState().get_states())
        except Exception:
            return []

    def extents_of(self, name: str, occurrence: int = 0) -> tuple[int, int, int, int] | None:
        try:
            obj = self._find_live(name, occurrence=occurrence)
            if obj is None:
                return None
            box = obj.queryComponent().getExtents(pyatspi.DESKTOP_COORDS)
            return (int(box.x), int(box.y), int(box.width), int(box.height))
        except Exception:
            return None

    def wait_name(self, name: str, timeout: float = 3.0, role: str | None = None) -> bool:
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                if self._find_live(name, role=role) is not None:
                    return True
            except Exception:
                pass
            time.sleep(0.15)
        return False

    def click(self, name: str, occurrence: int = 0, role: str | None = None, timeout: float = 3.0) -> bool:
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                obj = self._find_live(name, role=role, occurrence=occurrence)
                if obj is not None:
                    action = obj.queryAction()
                    if action.nActions:
                        action.doAction(0)
                        return True
            except Exception:
                pass
            time.sleep(0.15)
        return False

    def first_entry(self):
        def visit(obj):
            try:
                if obj.getRoleName() == "entry":
                    return obj
            except Exception:
                return None
            try:
                count = obj.childCount
            except Exception:
                count = 0
            for index in range(count):
                try:
                    found = visit(obj.getChildAtIndex(index))
                    if found is not None:
                        return found
                except Exception:
                    continue
            return None

        root = self.root()
        for index in range(root.childCount):
            try:
                found = visit(root.getChildAtIndex(index))
                if found is not None:
                    return found
            except Exception:
                continue
        return None

    def set_first_entry_text(self, text: str) -> bool:
        for _ in range(3):
            try:
                entry = self.first_entry()
                if entry is None:
                    return False
                return bool(entry.queryEditableText().setTextContents(text))
            except Exception:
                time.sleep(0.2)
        return False

    def set_entry_text(self, name: str, text: str) -> bool:
        for _ in range(3):
            try:
                entry = self._find_live(name, role="entry")
                if entry is None:
                    return False
                return bool(entry.queryEditableText().setTextContents(text))
            except Exception:
                time.sleep(0.2)
        return False


class AppHarness:
    def __init__(self, binary: Path, output: Path, width: int, height: int, theme: str, language: str, authenticated: bool, keep_tmp: bool = False, changelog_version: str = "1.0.3", metadata_server: FakeMetadataServer | None = None, fixture_track_limit: int | None = None, progressive_audio: bool = False, show_onboarding: bool = False, cover_edge_cases: bool = False, reuse_fixture_root: bool = False, wave_loopback: bool = False, lyrics_fixture: bool = False):
        self.binary = binary
        self.output = output
        self.width = width
        self.height = height
        self.theme = theme
        self.language = language
        self.authenticated = authenticated
        self.changelog_version = changelog_version
        self.show_onboarding = show_onboarding
        self.keep_tmp = keep_tmp
        self.output.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="yandexfast-ui-fixture-"))
        self.proc: subprocess.Popen[str] | None = None
        self.records: list[dict[str, Any]] = []
        self.checks: list[dict[str, Any]] = []
        self.cover_server: CoverServer | None = None
        self.metadata_server = metadata_server
        self.fixture_track_limit = fixture_track_limit
        self.progressive_audio = progressive_audio
        self.cover_edge_cases = cover_edge_cases
        self.reuse_fixture_root = reuse_fixture_root
        self.wave_loopback = wave_loopback
        self.lyrics_fixture = lyrics_fixture
        self.audio_server: ThrottledAudioServer | None = None
        self.a11y: A11yDriver | None = None
        self.initial_a11y_enabled = False
        self.open_log = self.tmp / "opened-urls.log"
        self.session_bus = ""
        self.atspi_bus = ""
        self.started_at = time.time()
        self.launch_started_at: float | None = None
        self.window_mapped_seconds: float | None = None

    def log(self, kind: str, message: str, **extra: Any) -> None:
        row = {"time": round(time.time() - self.started_at, 3), "kind": kind, "message": message, **extra}
        self.records.append(row)
        print(f"[{row['time']:7.3f}] {kind}: {message}")

    def check(self, name: str, passed: bool, detail: str = "") -> bool:
        row = {"name": name, "status": "PASS" if passed else "FAIL", "detail": detail}
        self.checks.append(row)
        self.log("check", f"{row['status']} {name}", detail=detail)
        return passed

    def launch(self) -> None:
        self.session_bus = session_bus_address()
        os.environ["DBUS_SESSION_BUS_ADDRESS"] = self.session_bus
        self.atspi_bus = ensure_atspi(self.session_bus)
        self.initial_a11y_enabled = a11y_enabled(self.session_bus)
        fixture_cover_dir = self.tmp / "fixture-covers"
        fixture_cover_dir.mkdir(parents=True, exist_ok=True)
        self.cover_server = CoverServer(fixture_cover_dir)
        self.cover_server.__enter__()
        # Generate directly into the served directory while keeping queue/audio/config in tmp.
        fixture_root = self.tmp / "fixture"
        reuse_existing = self.reuse_fixture_root and (fixture_root / "config" / "yandexfast" / "settings.json").exists()
        if reuse_existing:
            paths = {
                "queue": fixture_root / "queue.json",
                "audio": fixture_root / "audio",
                "config": fixture_root / "config",
                "cache": fixture_root / "cache",
            }
        else:
            shutil.rmtree(fixture_root, ignore_errors=True)
            fixture_root.mkdir(parents=True, exist_ok=True)
            (fixture_root / "covers").symlink_to(fixture_cover_dir, target_is_directory=True)
            paths = make_fixture(
                fixture_root,
                self.cover_server.port,
                self.width,
                self.height,
                self.theme,
                self.language,
                self.authenticated,
                changelog_version=self.changelog_version,
                fixture_track_limit=self.fixture_track_limit,
                cover_edge_cases=self.cover_edge_cases,
                lyrics_fixture=self.lyrics_fixture,
            )
        if self.show_onboarding:
            settings_path = paths["config"] / "yandexfast" / "settings.json"
            settings = json.loads(settings_path.read_text())
            settings.setdefault("data", {})["onboarding_seen"] = False
            write_private(settings_path, json.dumps(settings, ensure_ascii=False, indent=2))
        if self.metadata_server is not None:
            self.metadata_server.start()
        if self.progressive_audio:
            self.audio_server = ThrottledAudioServer(paths["audio"]).start()
        fakebin = self.tmp / "fakebin"
        fakebin.mkdir(parents=True, exist_ok=True)
        opener = fakebin / "xdg-open"
        opener.write_text("#!/bin/sh\nprintf '%s\\n' \"$1\" >> \"$YANDEXFAST_FAKE_OPEN_LOG\"\n")
        opener.chmod(0o755)
        env = os.environ.copy()
        env.update({
            "DISPLAY": os.environ.get("DISPLAY", ":0"),
            "DBUS_SESSION_BUS_ADDRESS": self.session_bus,
            "AT_SPI_BUS_ADDRESS": self.atspi_bus,
            "XDG_CONFIG_HOME": str(paths["config"]),
            "XDG_CACHE_HOME": str(paths["cache"]),
            "YANDEXFAST_TEST_QUEUE_FIXTURE": str(paths["queue"]),
            "YANDEXFAST_TEST_AUDIO_FIXTURE": str(paths["audio"]),
            "YANDEXFAST_TEST_FIXTURE_LIMIT": str(self.fixture_track_limit or 32),
            "YANDEXFAST_DEVICE_AUTH_TRANSPORT": "fixture-success",
            "YANDEXFAST_ENABLE_UPDATER": "0",
            "YANDEXFAST_FAKE_OPEN_LOG": str(self.open_log),
            "PATH": str(fakebin) + os.pathsep + os.environ.get("PATH", ""),
        })
        if self.audio_server is not None:
            env["YANDEXFAST_TEST_AUDIO_PROGRESSIVE_URL"] = f"http://127.0.0.1:{self.audio_server.port}/{{track}}.wav"
        if self.metadata_server is not None:
            env["YANDEXFAST_TEST_API_BASE"] = f"http://127.0.0.1:{self.metadata_server.port}"
            env["YANDEXFAST_TEST_SEARCH_DEBOUNCE_MS"] = "1000"
            if self.wave_loopback:
                env["YANDEXFAST_TEST_WAVE_LOOPBACK"] = "1"
        pulse_server = pulse_server_address()
        if pulse_server:
            # Isolated XDG_CONFIG_HOME would otherwise make libpulse follow a stale
            # fixture-scoped runtime symlink instead of the desktop Pulse server.
            env["PULSE_SERVER"] = pulse_server
        set_a11y_enabled(self.session_bus, False)
        self.launch_started_at = time.time()
        self.proc = subprocess.Popen(
            [str(self.binary)],
            cwd=str(self.binary.parent.parent.parent),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            preexec_fn=os.setsid,
        )
        self.log("launch", f"pid={self.proc.pid} viewport={self.width}x{self.height} theme={self.theme} locale={self.language} auth={self.authenticated}")
        time.sleep(1.2)
        # accesskit_unix currently activates on the IsEnabled transition rather than the initial value.
        set_a11y_enabled(self.session_bus, True)
        self.a11y = A11yDriver(self.atspi_bus, self.proc.pid if self.proc is not None else None)
        self.a11y.wait_application(timeout=10)
        self.wait_window()
        if self.launch_started_at is not None:
            self.window_mapped_seconds = time.time() - self.launch_started_at
        time.sleep(0.8)
        # Dismiss release-note/onboarding overlays when a clean profile exposes them.
        # The release-notes evidence scenario intentionally keeps the dialog visible.
        if self.changelog_version == "1.0.3" and not self.show_onboarding:
            for label in ("Понятно, начать", "Понятно", "Got it", "Түсінікті", "Tushunarli"):
                if self.a11y.click(label, timeout=0.4):
                    self.log("action", f"dismissed {label}")
                    time.sleep(0.4)

    def wait_window(self, timeout: float = 8.0) -> int:
        deadline = time.time() + timeout
        while time.time() < deadline:
            if self.proc is not None:
                proc = xdotool(["search", "--onlyvisible", "--pid", str(self.proc.pid)], timeout=2)
            else:
                proc = xdotool(["search", "--onlyvisible", "--name", "^YandexFast$"], timeout=2)
            ids = [line for line in proc.stdout.splitlines() if line.strip()]
            if ids:
                return int(ids[0])
            time.sleep(0.2)
        raise TimeoutError("YandexFast window did not map")

    def activate(self) -> None:
        try:
            wid = self.wait_window()
            xdotool(["windowraise", str(wid)], timeout=2)
            xdotool(["windowactivate", "--sync", str(wid)], timeout=2)
        except Exception:
            pass

    def resize_to(self, width: int, height: int, settle: float = 0.8) -> None:
        wid = self.wait_window()
        xdotool(["windowsize", str(wid), str(width), str(height)], timeout=3)
        self.width = width
        self.height = height
        self.activate()
        self.log("action", f"resize {width}x{height}")
        time.sleep(settle)

    def capture(self, label: str) -> Path:
        safe = re.sub(r"[^\w().-]+", "-", label, flags=re.UNICODE).strip("-") or "capture"
        path = self.output / f"{safe}.png"
        wid = self.wait_window()
        proc = run_quiet(["import", "-window", str(wid), str(path)], timeout=8)
        if proc.returncode != 0 or not path.exists():
            raise RuntimeError(f"screenshot failed for {label}: {proc.stderr.strip()}")
        self.log("capture", label, file=path.name)
        return path

    def scroll(self, direction: int = 5, clicks: int = 5, settle: float = 0.5) -> None:
        self.activate()
        wid = self.wait_window()
        proc = xdotool(["getwindowgeometry", "--shell", str(wid)], timeout=2)
        values: dict[str, int] = {}
        for line in proc.stdout.splitlines():
            if "=" in line:
                key, value = line.split("=", 1)
                if key in ("X", "Y") and value.lstrip("-").isdigit():
                    values[key] = int(value)
        x = values.get("X", 0) + int(self.width * 0.62)
        y = values.get("Y", 0) + int(self.height * 0.58)
        xdotool(["mousemove", str(x), str(y)], timeout=2)
        for _ in range(clicks):
            xdotool(["click", str(direction)], timeout=1)
            time.sleep(0.05)
        self.log("action", f"scroll direction={direction} clicks={clicks}")
        time.sleep(settle)

    def mouse_move_fraction(self, x_fraction: float, y_fraction: float, settle: float = 0.45) -> None:
        wid = self.wait_window()
        proc = xdotool(["getwindowgeometry", "--shell", str(wid)], timeout=2)
        values: dict[str, int] = {}
        for line in proc.stdout.splitlines():
            if "=" in line:
                key, value = line.split("=", 1)
                if key in ("X", "Y", "WIDTH", "HEIGHT") and value.lstrip("-").isdigit():
                    values[key] = int(value)
        x = values.get("X", 0) + int(values.get("WIDTH", self.width) * x_fraction)
        y = values.get("Y", 0) + int(values.get("HEIGHT", self.height) * y_fraction)
        xdotool(["mousemove", str(x), str(y)], timeout=2)
        self.log("action", f"mousemove fraction={x_fraction},{y_fraction}")
        time.sleep(settle)

    def window_origin(self) -> tuple[int, int]:
        try:
            wid = self.wait_window()
            proc = xdotool(["getwindowgeometry", "--shell", str(wid)], timeout=2)
            values: dict[str, int] = {}
            for line in proc.stdout.splitlines():
                if "=" in line:
                    key, value = line.split("=", 1)
                    if key in ("X", "Y") and value.lstrip("-").isdigit():
                        values[key] = int(value)
            return (values.get("X", 0), values.get("Y", 0))
        except Exception:
            return (0, 0)

    def object_extents(self, name: str, occurrence: int = 0) -> tuple[int, int, int, int] | None:
        assert self.a11y is not None
        extents = self.a11y.extents_of(name, occurrence=occurrence)
        if extents is None:
            return None
        # accesskit_unix currently reports AT-SPI extents relative to the client
        # window even when DESKTOP_COORDS is requested, so physical xdotool input
        # must add the X11 window origin explicitly.
        origin_x, origin_y = self.window_origin()
        x, y, width, height = extents
        return (x + origin_x, y + origin_y, width, height)

    def mouse_click_object(self, name: str, occurrence: int = 0, button: int = 1, settle: float = 0.7, modifiers: tuple[str, ...] = (), hover_settle: float = 0.0) -> bool:
        extents = self.object_extents(name, occurrence=occurrence)
        if extents is None:
            self.log("action", f"mouse-click {name!r} occurrence={occurrence} -> missing")
            return False
        x, y, width, height = extents
        if width <= 0 or height <= 0:
            self.log("action", f"mouse-click {name!r} occurrence={occurrence} -> empty extents")
            return False
        cx = x + width // 2
        cy = y + height // 2
        self.activate()
        xdotool(["mousemove", str(cx), str(cy)], timeout=2)
        if hover_settle > 0:
            time.sleep(hover_settle)
        else:
            # Virtualized GPUI rows can keep moving briefly after wheel input.
            # Re-read the same accessible object just before the physical click
            # so stale AT-SPI extents do not turn a valid control into a miss.
            time.sleep(0.12)
            fresh_extents = self.object_extents(name, occurrence=occurrence)
            if fresh_extents is not None:
                fx, fy, fwidth, fheight = fresh_extents
                if fwidth > 0 and fheight > 0 and (abs(fx - x) > 4 or abs(fy - y) > 4):
                    x, y, width, height = fx, fy, fwidth, fheight
                    cx = x + width // 2
                    cy = y + height // 2
                    xdotool(["mousemove", str(cx), str(cy)], timeout=2)
                    time.sleep(0.08)
        for modifier in modifiers:
            xdotool(["keydown", modifier], timeout=2)
        try:
            xdotool(["click", str(button)], timeout=2)
        finally:
            for modifier in reversed(modifiers):
                xdotool(["keyup", modifier], timeout=2)
        mod_text = "+".join(modifiers) or "none"
        self.log("action", f"mouse-click {name!r} occurrence={occurrence} button={button} modifiers={mod_text} at={cx},{cy} extents={x},{y},{width},{height}")
        time.sleep(settle)
        return True

    def drag_object_horizontal(self, name: str, start_fraction: float, end_fraction: float, settle: float = 0.7) -> bool:
        extents = self.object_extents(name)
        if extents is None:
            self.log("action", f"drag {name!r} -> missing")
            return False
        x, y, width, height = extents
        if width <= 4 or height <= 0:
            self.log("action", f"drag {name!r} -> bad extents {extents}")
            return False
        cy = y + height // 2
        start_x = x + max(1, min(width - 1, int(width * start_fraction)))
        end_x = x + max(1, min(width - 1, int(width * end_fraction)))
        self.activate()
        xdotool(["mousemove", str(start_x), str(cy)], timeout=2)
        xdotool(["mousedown", "1"], timeout=2)
        time.sleep(0.12)
        midpoint = int((start_x + end_x) / 2)
        xdotool(["mousemove", str(midpoint), str(cy)], timeout=2)
        time.sleep(0.12)
        xdotool(["mousemove", str(end_x), str(cy)], timeout=2)
        time.sleep(0.12)
        xdotool(["mouseup", "1"], timeout=2)
        self.log("action", f"drag {name!r} {start_fraction}->{end_fraction} x={start_x}->{end_x}")
        time.sleep(settle)
        return True

    def click(self, name: str, occurrence: int = 0, role: str | None = None, settle: float = 0.7) -> bool:
        assert self.a11y is not None
        ok = self.a11y.click(name, occurrence=occurrence, role=role)
        self.log("action", f"click {name!r} occurrence={occurrence} -> {ok}")
        time.sleep(settle)
        return ok

    def key(self, key: str, settle: float = 0.5) -> None:
        self.activate()
        mapped = xdotool_key_name(key)
        xdotool(["key", mapped], timeout=2)
        self.log("action", f"key {key}")
        time.sleep(settle)

    def type_text(self, text: str, settle: float = 0.7) -> None:
        assert self.a11y is not None
        # Use real editing keys rather than the AT-SPI setter: the fixture is
        # intentionally a physical-input regression harness, and replacing the
        # whole field prevents one query from being appended to the previous
        # query when a prior response or completion moves focus/caret state.
        self.activate()
        xdotool(["key", "ctrl+a"], timeout=2)
        xdotool(["key", "BackSpace"], timeout=2)
        if text:
            xdotool(["type", "--delay", "12", text], timeout=max(8.0, len(text) * 0.15))
        self.log("action", f"type {text!r}")
        time.sleep(settle)

    def type_entry(self, name: str, text: str, settle: float = 0.7) -> bool:
        assert self.a11y is not None
        ok = self.a11y.set_entry_text(name, text)
        self.log("action", f"type-entry {name!r} {text!r} -> {ok}")
        time.sleep(settle)
        return ok

    def find_name_containing(self, fragment: str) -> str | None:
        assert self.a11y is not None
        for name in self.a11y.names():
            if fragment in name:
                return name
        return None

    def expect(self, name: str, present: bool = True, timeout: float = 2.0) -> bool:
        assert self.a11y is not None
        found = self.a11y.wait_name(name, timeout=timeout)
        return self.check(f"accessibility {'has' if present else 'lacks'} {name!r}", found == present, f"found={found}")

    def slider_values(self) -> list[tuple[str, float]]:
        assert self.a11y is not None
        return [(row.name, row.value) for row in self.a11y.snapshot() if row.role == "slider" and row.value is not None]

    def control_states(self, name: str, occurrence: int = 0) -> list[str]:
        assert self.a11y is not None
        return self.a11y.states_of(name, occurrence=occurrence)

    def seek_fraction(self) -> float | None:
        assert self.a11y is not None
        value = self.a11y.value_of("Перемотка трека")
        if value is None:
            return None
        return max(0.0, min(1.0, value / 1000.0))

    def seek_position_seconds(self, duration: float = 45.0) -> float | None:
        fraction = self.seek_fraction()
        return None if fraction is None else fraction * duration

    def wait_seek_position_above(self, threshold: float, timeout: float = 4.0, duration: float = 45.0) -> float | None:
        deadline = time.time() + timeout
        fraction = self.seek_fraction()
        while time.time() < deadline:
            fraction = self.seek_fraction()
            if fraction is not None and fraction * duration > threshold:
                return fraction * duration
            time.sleep(0.2)
        return None if fraction is None else fraction * duration

    def tree_row(self, name: str) -> dict[str, Any] | None:
        assert self.a11y is not None
        for row in self.a11y.snapshot():
            if row.name == name:
                return row.as_dict()
        return None

    def dump_tree(self, label: str) -> Path:
        assert self.a11y is not None
        rows = [row.as_dict() for row in self.a11y.snapshot()]
        path = self.output / f"{label}-tree.json"
        path.write_text(json.dumps(rows, ensure_ascii=False, indent=2))
        self.log("tree", label, file=path.name, nodes=len(rows))
        return path

    def finish(self) -> dict[str, Any]:
        stdout = ""
        stderr = ""
        if self.proc is not None and self.proc.poll() is None:
            try:
                os.killpg(os.getpgid(self.proc.pid), signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                stdout, stderr = self.proc.communicate(timeout=4)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(os.getpgid(self.proc.pid), signal.SIGKILL)
                except ProcessLookupError:
                    pass
                stdout, stderr = self.proc.communicate(timeout=2)
        elif self.proc is not None:
            stdout, stderr = self.proc.communicate()
        if self.session_bus:
            set_a11y_enabled(self.session_bus, self.initial_a11y_enabled)
        if self.audio_server is not None:
            self.audio_server.stop()
        if self.cover_server is not None:
            self.cover_server.__exit__()
        if self.metadata_server is not None:
            self.metadata_server.stop()
        exit_code = self.proc.returncode if self.proc is not None else None
        summary = {
            "binary": str(self.binary),
            "viewport": [self.width, self.height],
            "theme": self.theme,
            "language": self.language,
            "authenticated_fixture": self.authenticated,
            "exit_code": exit_code,
            "window_mapped_seconds": self.window_mapped_seconds,
            "checks": self.checks,
            "records": self.records,
            "stdout_bytes": len(stdout.encode()),
            "stderr_bytes": len(stderr.encode()),
            "stderr_tail": stderr[-2000:],
            "audio_http_requests": self.audio_server.requests_snapshot() if self.audio_server is not None else [],
        }
        (self.output / "manifest.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2))
        failed = [row for row in self.checks if row["status"] == "FAIL"]
        self.log("finish", f"checks={len(self.checks)} failed={len(failed)} exit={exit_code}")
        if not self.keep_tmp:
            shutil.rmtree(self.tmp, ignore_errors=True)
        return summary

    def close(self) -> None:
        self.finish()


def redact_auth_capture(path: Path) -> None:
    image = Image.open(path).convert("RGB")
    width, height = image.size
    draw = ImageDraw.Draw(image)
    boxes = [
        (0.405, 0.605, 0.595, 0.748),
        (0.378, 0.895, 0.622, 0.950),
    ]
    for x0, y0, x1, y1 in boxes:
        box = (int(width * x0), int(height * y0), int(width * x1), int(height * y1))
        draw.rectangle(box, fill=(8, 8, 8), outline=(245, 220, 35), width=2)
        draw.text((box[0] + 8, box[1] + 6), "FIXTURE SECRET REDACTED", fill=(245, 220, 35))
    image.save(path)


def run_core_flow(harness: AppHarness) -> None:
    harness.capture("01-home-initial")
    harness.dump_tree("01-home-initial")
    harness.expect("Поиск" if harness.language == "ru" else "Search")
    harness.expect("Аккаунт" if harness.language == "ru" else "Account")

    # Sidebar navigation and visible empty/error states.
    if harness.language == "ru":
        nav_flow = (("Поиск", "02-search"), ("Коллекция", "03-library"), ("Книги и подкасты", "04-nonmusic"), ("Моя волна", "05-wave"))
    else:
        nav_flow = (("Search", "02-search"), ("My Collection", "03-library"), ("Books & Podcasts", "04-nonmusic"), ("My Vibe", "05-wave"))
    for name, label in nav_flow:
        harness.click(name)
        harness.capture(label)

    # Search input, clear/reset, filter cycling and explicit error surface.
    harness.key("ctrl+f")
    harness.capture("06-search-empty")
    harness.type_text("synthetic fixture long query with an intentionally extended regression tail that must remain inside the search field zzz")
    harness.capture("07-search-query")
    harness.key("ctrl+tab")
    harness.capture("08-search-filter-cycled")
    harness.key("escape")
    harness.capture("09-search-after-escape")
    retry = "Повторить" if harness.language == "ru" else "Retry"
    if harness.click(retry, settle=0.8):
        harness.capture("09b-search-retry-loading-or-error")

    # Library fixture shell and tabs.
    harness.key("ctrl+3")
    harness.capture("10-library-overview")
    harness.dump_tree("10-library-overview")

    # Track rows must be real accessible actions, not text painted only for sighted users.
    harness.click("Треки" if harness.language == "ru" else "Tracks", settle=0.7)
    first_row = "Synthetic Fixture — Synthetic Tone Alpha"
    harness.capture("10b-library-tracks")
    harness.dump_tree("10b-library-tracks")
    harness.expect(first_row, timeout=1.5)
    harness.click(first_row, settle=1.0)
    harness.capture("10c-track-modal")
    harness.key("escape", settle=0.5)

    # Start deterministic fixture playback through the collection hero. The sidebar
    # pinned playlist has the same visible name, so the hero is the second occurrence.
    liked_label = "Мне нравится" if harness.language == "ru" else "Liked"
    harness.click(liked_label, occurrence=1, settle=2.0)
    harness.capture("11-fixture-playing")
    assert harness.a11y is not None
    playing_pos = harness.wait_seek_position_above(1.0, timeout=4.0)
    harness.check("fixture playback position advances", playing_pos is not None and playing_pos > 1.0, f"position={playing_pos}")
    harness.key("k", settle=0.7)
    harness.capture("12-fixture-paused")
    paused_pos = harness.seek_position_seconds()
    time.sleep(0.55)
    paused_later = harness.seek_position_seconds()
    harness.check("pause freezes fixture position", paused_pos is not None and paused_later is not None and abs(paused_later - paused_pos) < 2.0, f"{paused_pos}->{paused_later}")
    harness.key("space", settle=0.5)
    harness.key("right", settle=0.5)
    harness.capture("13-fixture-seek-forward")
    seek_pos = harness.seek_position_seconds()
    harness.check("forward seek moves fixture position", seek_pos is not None and paused_pos is not None and seek_pos > paused_pos + 5.0, f"{paused_pos}->{seek_pos}")
    harness.key("n", settle=0.8)
    harness.capture("14-fixture-next")
    harness.key("p", settle=0.8)
    harness.capture("15-fixture-previous")
    harness.key("s", settle=0.4)
    harness.capture("16-shuffle-enabled")
    shuffle_states = harness.control_states("Перемешать" if harness.language == "ru" else "Shuffle")
    harness.check("shuffle exposes pressed toggle state", "pressed" in shuffle_states, f"states={shuffle_states}")
    harness.key("r", settle=0.4)
    harness.capture("17-repeat-cycled")
    repeat_states = harness.control_states("Повтор" if harness.language == "ru" else "Repeat")
    harness.check("repeat exposes pressed toggle state", "pressed" in repeat_states, f"states={repeat_states}")
    harness.key("m", settle=0.4)
    harness.capture("18-muted")
    mute_states = harness.control_states("Включить звук" if harness.language == "ru" else "Unmute")
    harness.check("mute exposes pressed toggle state", "pressed" in mute_states, f"states={mute_states}")
    harness.key("m", settle=0.4)
    sliders_before = harness.slider_values()
    volume_before = sliders_before[0][1] if sliders_before else None
    harness.key("up", settle=0.35)
    sliders_up = harness.slider_values()
    volume_up = sliders_up[0][1] if sliders_up else None
    harness.capture("18a-volume-up")
    harness.check("volume up increases volume slider", volume_before is not None and volume_up is not None and volume_up > volume_before, f"{volume_before}->{volume_up}")
    harness.key("down", settle=0.35)
    sliders_down = harness.slider_values()
    volume_down = sliders_down[0][1] if sliders_down else None
    harness.check("volume down decreases volume slider", volume_up is not None and volume_down is not None and volume_down < volume_up, f"{volume_up}->{volume_down}")

    # Queue, fullscreen player, mini player and return.
    harness.key("ctrl+q", settle=0.8)
    harness.capture("19-queue-overlay")
    harness.key("escape", settle=0.5)
    harness.key("w", settle=0.8)
    harness.capture("20-now-playing")
    harness.mouse_move_fraction(0.5, 0.46)
    harness.capture("20a-now-playing-hover-controls")
    harness.key("w", settle=0.5)
    harness.key("ctrl+shift+m", settle=0.8)
    harness.capture("21-mini-player")
    harness.key("ctrl+shift+m", settle=0.8)
    harness.capture("22-main-restored")

    # Wave settings and sound/EQ sheets.
    harness.key("ctrl+2", settle=0.5)
    harness.click("Настроить Мою волну" if harness.language == "ru" else "Customize My Vibe", settle=0.7)
    harness.capture("23-wave-settings")
    harness.key("escape", settle=0.4)
    harness.click("Дополнительные кнопки плеера" if harness.language == "ru" else "More player buttons", settle=0.5)
    harness.capture("24-player-more")
    harness.key("escape", settle=0.4)

    # Settings route and dialogs.
    harness.key("ctrl+5", settle=0.8)
    harness.capture("25-settings")
    harness.dump_tree("25-settings")
    if harness.language == "ru":
        harness.expect("Enabled", present=False, timeout=0.3)
        harness.expect("Disabled", present=False, timeout=0.3)
        harness.click("Эквалайзер", settle=0.6)
        harness.capture("25a-settings-eq-sheet")
        harness.click("Эквалайзер", occurrence=1, settle=0.45)
        harness.capture("25a2-settings-eq-sliders")
        harness.key("escape", settle=0.4)
        lite_before = harness.tree_row("Включить lite-версию")
        harness.check(
            "lite switch exposes accessible toggle state",
            lite_before is not None and lite_before.get("role") == "toggle button",
            f"states={None if lite_before is None else lite_before.get('states')}",
        )
        lite_initial = lite_before is not None and "pressed" in lite_before.get("states", [])
        harness.click("Включить lite-версию", settle=0.4)
        lite_after = harness.tree_row("Включить lite-версию")
        lite_now = lite_after is not None and "pressed" in lite_after.get("states", [])
        harness.check("lite switch toggled state changes", lite_after is not None and lite_now != lite_initial, f"{lite_initial}->{lite_now}")
        harness.capture("25b-settings-lite-toggled")
        harness.click("Включить lite-версию", settle=0.3)
        cross_before = harness.tree_row("Плавные переходы между треками")
        cross_initial = cross_before is not None and "pressed" in cross_before.get("states", [])
        harness.click("Плавные переходы между треками", settle=0.4)
        cross_after = harness.tree_row("Плавные переходы между треками")
        cross_now = cross_after is not None and "pressed" in cross_after.get("states", [])
        harness.check("crossfade switch toggled state changes", cross_after is not None and cross_now != cross_initial, f"{cross_initial}->{cross_now}")
        harness.capture("25c-settings-crossfade-toggled")
        harness.click("Плавные переходы между треками", settle=0.3)
        harness.click("Дополнительные настройки", settle=0.6)
        harness.capture("25d-settings-advanced")
        harness.dump_tree("25d-settings-advanced")
        harness.scroll(direction=5, clicks=7, settle=0.55)
        harness.capture("25d2-settings-advanced-scrolled")
        light_before = harness.tree_row("Светлая тема")
        light_initial = light_before is not None and "pressed" in light_before.get("states", [])
        harness.click("Светлая тема", settle=0.55)
        light_after = harness.tree_row("Светлая тема")
        light_now = light_after is not None and "pressed" in light_after.get("states", [])
        harness.check("light-theme switch toggled state changes", light_after is not None and light_now != light_initial, f"{light_initial}->{light_now}")
        harness.capture("25e-settings-theme-toggled")
        harness.click("Светлая тема", settle=0.4)
        harness.scroll(direction=4, clicks=7, settle=0.45)
        harness.click("Горячие клавиши", settle=0.5)
        harness.capture("26-hotkeys-dialog")
        harness.key("escape", settle=0.4)
        harness.click("О приложении", settle=0.5)
        harness.capture("27-about-dialog")
        harness.key("escape", settle=0.4)


def run_responsive_flow(harness: AppHarness) -> None:
    widths = (900, 1120, 1440)
    harness.capture("responsive-00-initial-loading-or-home")
    harness.click("Коллекция" if harness.language == "ru" else "My Collection", settle=0.7)
    harness.click("Треки" if harness.language == "ru" else "Tracks", settle=0.6)
    harness.capture("responsive-01-library-short-and-long-text")
    liked_label = "Мне нравится" if harness.language == "ru" else "Liked"
    harness.click(liked_label, occurrence=1, settle=1.8)
    assert harness.a11y is not None
    pos = harness.wait_seek_position_above(1.0, timeout=4.0)
    harness.check("responsive fixture playback starts", pos is not None and pos > 1.0, f"position={pos}")
    nonmusic_label = "Книги и подкасты" if harness.language == "ru" else "Books and podcasts"
    playlists_label = "Плейлисты" if harness.language == "ru" else "Playlists"
    back_label = "Назад" if harness.language == "ru" else "Back"
    for width in widths:
        harness.resize_to(width, 800)
        harness.key("ctrl+1", settle=0.45)
        harness.capture(f"responsive-{width}-home-player")
        harness.key("ctrl+2", settle=0.55)
        harness.capture(f"responsive-{width}-wave-player")
        harness.key("ctrl+f", settle=0.45)
        harness.capture(f"responsive-{width}-search")
        harness.key("ctrl+3", settle=0.45)
        harness.capture(f"responsive-{width}-library-player")
        harness.key("ctrl+4", settle=0.55)
        harness.capture(f"responsive-{width}-chart")
        harness.key("ctrl+6", settle=0.55)
        harness.capture(f"responsive-{width}-stations")
        harness.mouse_click_object(nonmusic_label, settle=0.55)
        harness.capture(f"responsive-{width}-nonmusic")
        harness.key("ctrl+3", settle=0.45)
        harness.mouse_click_object(playlists_label, settle=0.45)
        playlist_name = harness.find_name_containing("Synthetic Fixture Playlist")
        if playlist_name:
            harness.mouse_click_object(playlist_name, settle=0.65)
            harness.capture(f"responsive-{width}-playlist-detail")
            harness.mouse_click_object(back_label, settle=0.4)
        harness.key("ctrl+q", settle=0.7)
        harness.capture(f"responsive-{width}-queue-player")
        harness.key("escape", settle=0.35)
        harness.key("w", settle=0.65)
        harness.capture(f"responsive-{width}-now-playing")
        harness.key("w", settle=0.35)
        harness.key("ctrl+5", settle=0.7)
        harness.capture(f"responsive-{width}-settings")
        harness.key("ctrl+3", settle=0.5)
    harness.check("responsive widths completed", True, ",".join(map(str, widths)))


def run_auth_flow(harness: AppHarness) -> None:
    harness.capture("auth-01-login-initial")
    harness.dump_tree("auth-01-login-initial")
    expected = "Войти" if harness.language == "ru" else "Log in"
    harness.expect(expected, timeout=3)
    harness.click(expected, settle=1.2)
    code_capture = harness.capture("auth-02-device-code-redacted")
    redact_auth_capture(code_capture)
    cancel = "Отмена" if harness.language == "ru" else "Cancel"
    harness.click(cancel, settle=0.7)
    harness.capture("auth-03-cancelled")
    retry = "Повторить" if harness.language == "ru" else "Retry"
    harness.expect(retry, timeout=2.0)
    retry_clicked = harness.click(retry, settle=0.8)
    harness.check("auth retry control activates", retry_clicked, f"clicked={retry_clicked}")
    retry_capture = harness.capture("auth-04-retry-device-code-redacted")
    redact_auth_capture(retry_capture)
    # The scripted local transport returns the fixture token after five pending
    # three-second polls. Waiting for the main shell proves retry is not a dead end
    # without contacting any real account service.
    harness.expect("Поиск" if harness.language == "ru" else "Search", timeout=25.0)
    harness.capture("auth-05-fixture-success-shell")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/debug/yandexfast")
    parser.add_argument("--out", required=True)
    parser.add_argument("--scenario", choices=("core", "auth", "responsive", "release-notes"), default="core")
    parser.add_argument("--width", type=int, default=1280)
    parser.add_argument("--height", type=int, default=800)
    parser.add_argument("--theme", choices=("dark", "light"), default="dark")
    parser.add_argument("--language", choices=("ru", "en", "kk", "uz"), default="ru")
    parser.add_argument("--keep-tmp", action="store_true")
    parser.add_argument("--changelog-version", default="1.0.3")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    binary = Path(args.binary).resolve()
    if not binary.exists():
        raise SystemExit(f"binary not found: {binary}")
    output = Path(args.out).resolve()
    harness = AppHarness(
        binary=binary,
        output=output,
        width=args.width,
        height=args.height,
        theme=args.theme,
        language=args.language,
        authenticated=args.scenario != "auth",
        keep_tmp=args.keep_tmp,
        changelog_version=args.changelog_version,
    )
    try:
        harness.launch()
        if args.scenario == "auth":
            run_auth_flow(harness)
        elif args.scenario == "responsive":
            run_responsive_flow(harness)
        elif args.scenario == "release-notes":
            harness.capture("release-notes-current-version")
        else:
            run_core_flow(harness)
        summary = harness.finish()
    except Exception as exc:
        harness.log("error", repr(exc))
        summary = harness.finish()
        print(f"ERROR: {exc}", file=sys.stderr)
        return 2
    failed = [row for row in summary["checks"] if row["status"] == "FAIL"]
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
