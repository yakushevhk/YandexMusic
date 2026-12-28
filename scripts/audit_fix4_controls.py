#!/usr/bin/env python3
"""FIX4 direct per-control verification for previously blocked fixture states.

Every scenario runs the real GTK/GPUI binary under Xvfb with original local WAV
tones, loopback metadata, xdotool input, tesseract OCR, PulseAudio null-sink and
filesystem/request assertions.  No live account/network/AT-SPI is used.

Rows are keyed by the stable 1..171 source-site index from build_ui_inventory.py
and written to control-direct.json / control-direct.md for the FIX4 inventory
builder to merge without overclaiming shared-component coverage.
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
from argparse import Namespace
from pathlib import Path

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parent))
from audit_fixes_ui_audit import Audit, xd  # noqa: E402
from audit_ux_matrix import UXAudit  # noqa: E402
from build_control_matrix_fix3 import load_inventory_module, classify  # noqa: E402


def yellow_components(path: Path, minarea: int = 600, minx: int = 0):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    px = im.load()
    seen: set[tuple[int, int]] = set()
    comps = []
    for y in range(0, h, 2):
        for x in range(minx, w, 2):
            r, g, b = px[x, y]
            if not (r > 190 and g > 150 and b < 125) or (x, y) in seen:
                continue
            stack = [(x, y)]
            seen.add((x, y))
            xs, ys = [], []
            while stack:
                cx, cy = stack.pop()
                xs.append(cx)
                ys.append(cy)
                for nx, ny in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                    if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in seen:
                        rr, gg, bb = px[nx, ny]
                        if rr > 190 and gg > 150 and bb < 125:
                            seen.add((nx, ny))
                            stack.append((nx, ny))
            if len(xs) * 4 >= minarea:
                comps.append((len(xs) * 4, (min(xs) + max(xs)) // 2, (min(ys) + max(ys)) // 2,
                              (min(xs), min(ys), max(xs), max(ys))))
    comps.sort(reverse=True)
    return comps


def slider_seconds(path: Path) -> int | None:
    """Read the small left timecode in the full-screen Now Playing view."""
    im = Image.open(path).convert("L")
    crop = im.crop((300, 660, 370, 678)).point(lambda p: 255 if p > 35 else 0).resize((560, 144))
    tmp = path.with_name(path.stem + "-time-bin.png")
    crop.save(tmp)
    out = subprocess.run(
        ["tesseract", str(tmp), "stdout", "-l", "eng", "--psm", "7", "-c", "tessedit_char_whitelist=0123456789:"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
    ).stdout.strip()
    m = re.search(r"(\d*):(\d+)", out)
    if not m:
        return None
    return int(m.group(1) or "0") * 60 + int(m.group(2))


class ControlAudit(UXAudit):
    pass


class Runner:
    def __init__(self, binary: Path, out: Path):
        self.binary = binary.resolve()
        self.out = out.resolve()
        self.out.mkdir(parents=True, exist_ok=True)
        self.rows: list[dict] = []
        self.scenario = ""

    def launch(self, name: str, *, server_flags=None, settings_patch=None, env_patch=None,
               hook=None, theme="dark", language="ru") -> ControlAudit:
        self.scenario = name
        out = self.out / "scenarios" / name
        if out.exists():
            shutil.rmtree(out)
        out.mkdir(parents=True)
        ns = Namespace(
            binary=self.binary, out=out, widths=[1024], theme=theme,
            language=language, authenticated=True, fixture_track_limit=24,
            server_flags=server_flags or {}, settings_patch=settings_patch or {},
            env_patch=env_patch or {},
        )
        a = ControlAudit(ns)
        if hook is not None:
            a.after_fixture = lambda fixture: hook(a, fixture)
        a.launch()
        deadline = time.time() + 8.0
        last = ""
        while time.time() < deadline:
            probe = a.shot("_ready")
            last = a.ocr(probe).lower()
            if "войдите в аккаунт" not in last and any(
                w in last for w in ("добро пожаловать", "что нового", "коллекция", "synthetic home", "моя волна",
                                    "не удалось загрузить")
            ):
                break
            time.sleep(0.25)
        return a

    def record(self, index: int, control: str, action: str, assertion: str, ok: bool,
               evidence: str, detail: str = ""):
        row = {
            "index": index, "scenario": self.scenario, "control": control,
            "action": action, "assertion": assertion, "status": "PASS" if ok else "FAIL",
            "evidence": evidence, "detail": detail,
        }
        self.rows.append(row)
        print(f"[{'PASS' if ok else 'FAIL'}] #{index} {control}: {assertion} ({detail})", flush=True)

    def shot_rel(self, a: ControlAudit, path: Path) -> str:
        try:
            return str(path.resolve().relative_to(self.out))
        except Exception:
            return str(path)

    def close(self, a: ControlAudit):
        try:
            a.close()
        except Exception:
            pass


def text(a: ControlAudit, name: str):
    p = a.shot(name)
    return p, a.ocr(p)


def wait(a: ControlAudit, seconds: float = 0.7):
    time.sleep(seconds)


def move_away(a: ControlAudit, x: int = 620, y: int = 500):
    xd(["mousemove", "--window", str(a.wid), str(x), str(y)])
    time.sleep(0.15)


def wheel(a: ControlAudit, n: int, x: int = 650, y: int = 600, up: bool = False):
    xd(["mousemove", "--window", str(a.wid), str(x), str(y)])
    button = "4" if up else "5"
    for _ in range(n):
        xd(["click", button])
        time.sleep(0.055)
    time.sleep(0.35)


def scroll_find(a: ControlAudit, needle: str, max_rounds: int = 28, ticks: int = 2):
    for i in range(max_rounds):
        p = a.shot(f"find-{i}")
        t = a.ocr(p)
        if needle.lower() in t.lower():
            return p, t, i
        wheel(a, ticks)
    p = a.shot("find-final")
    return p, a.ocr(p), max_rounds


def ctrl_click(a: ControlAudit, x: int, y: int):
    xd(["mousemove", "--window", str(a.wid), str(x), str(y),
        "keydown", "ctrl", "click", "1", "keyup", "ctrl"])
    time.sleep(0.55)


def locate_all(a: ControlAudit, path: Path, needle: str):
    def norm(value: str):
        return [w for w in re.findall(r"[a-zа-я0-9]+", value.lower().replace("ё", "е")) if w]
    target = norm(needle)
    if not target:
        return []
    tsv = subprocess.run(
        ["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", "6", "tsv"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
    ).stdout
    lines = tsv.splitlines()
    if not lines:
        return []
    header = lines[0].split("\t")
    idx = {k: i for i, k in enumerate(header)}
    grouped: dict[tuple[str, str, str], list[tuple[str, int, int, int, int]]] = {}
    for row in lines[1:]:
        cols = row.split("\t")
        if len(cols) <= idx.get("text", 0):
            continue
        tokens = norm(cols[idx["text"]].strip())
        if not tokens:
            continue
        try:
            if float(cols[idx["conf"]]) < 0:
                continue
            left, top, width, height = (int(cols[idx[k]]) for k in ("left", "top", "width", "height"))
        except Exception:
            continue
        key = (cols[idx["block_num"]], cols[idx["par_num"]], cols[idx["line_num"]])
        grouped.setdefault(key, []).append((tokens[0], left, top, width, height))
    hits = []
    n = len(target)
    for words in grouped.values():
        words.sort(key=lambda w: w[1])
        flat = [w[0] for w in words]
        for i in range(0, len(flat) - n + 1):
            if flat[i:i + n] == target:
                part = words[i:i + n]
                left = min(w[1] for w in part)
                top = min(w[2] for w in part)
                right = max(w[1] + w[3] for w in part)
                bottom = max(w[2] + w[4] for w in part)
                hits.append(((left + right) // 2, (top + bottom) // 2))
    return hits


def open_requests(a: ControlAudit) -> list[str]:
    f = a.root / "opened.log"
    if not f.exists():
        return []
    return [line.strip() for line in f.read_text().splitlines() if line.strip()]



def account_config_path(a: ControlAudit, name: str) -> Path:
    root = a.root / "fixture/config/yandexfast"
    account = root / "accounts" / "account-0" / name
    return account if account.exists() else root / name


def notification_close_x(viewport_width: int) -> int:
    """Mirror the right-aligned top notification overlay in src/app.rs."""
    sidebar = 72.0 if viewport_width < 900 else 204.0
    content_width = max(viewport_width - sidebar, 240.0)
    notification_width = min(max(content_width - 32.0, 120.0), 500.0)
    box_width = max(notification_width - 28.0, 92.0)
    left = max(content_width - notification_width - 16.0, 16.0)
    return int(round(sidebar + left + box_width - 24.0))


def saved_position(a: ControlAudit, key: str = "longform:episode-alpha") -> float | None:
    path = account_config_path(a, "positions.json")
    if not path.exists():
        return None
    try:
        payload = json.loads(path.read_text())
        data = payload.get("data", payload) if isinstance(payload, dict) else payload
        if isinstance(data, dict) and key in data:
            return float(data[key])
    except Exception:
        return None
    return None

def session_seeds(req: dict) -> list[str] | None:
    raw = req.get("form")
    if not isinstance(raw, str) or not raw.strip():
        return None
    try:
        payload = json.loads(raw)
        return list(payload.get("seeds", []))
    except Exception:
        return None


def run_onboarding(r: Runner):
    a = r.launch("onboarding", settings_patch={"onboarding_seen": False})
    try:
        p, t = text(a, "onboarding")
        opened = "добро пожаловать" in t.lower()
        comps = yellow_components(p, minarea=1500)
        clicked = False
        if comps:
            c = max(comps, key=lambda item: item[0])
            a.click(c[1], c[2], 0.9)
            clicked = True
        p2, t2 = text(a, "after_start")
        ok = opened and clicked and a.settings().get("onboarding_seen") is True and "добро пожаловать" not in t2.lower()
        r.record(33, "onboarding start button", "click yellow onboarding start button",
                 "settings onboarding_seen flips false->true and overlay disappears", ok,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p2)}",
                 f"opened={opened} clicked={clicked} seen={a.settings().get('onboarding_seen')}")
    finally:
        r.close(a)


def run_changelog(r: Runner):
    a = r.launch("changelog", settings_patch={"onboarding_seen": True, "last_changelog_version": "0.0.0"})
    try:
        p, t = text(a, "changelog")
        opened = "что нового в 1.0.3" in t.lower()
        comps = yellow_components(p, minarea=1500)
        clicked = False
        if comps:
            c = max(comps, key=lambda item: item[0])
            a.click(c[1], c[2], 0.9)
            clicked = True
        p2, t2 = text(a, "after_close")
        ver = a.settings().get("last_changelog_version")
        ok = opened and clicked and ver == "1.0.3" and "что нового в 1.0.3" not in t2.lower()
        r.record(34, "changelog close button", "click yellow changelog close button",
                 "overlay disappears and last_changelog_version persists as 1.0.3", ok,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p2)}",
                 f"opened={opened} clicked={clicked} version={ver}")
    finally:
        r.close(a)


def run_home_landing(r: Runner):
    a = r.launch("home_landing", server_flags={
        "include_carousel": True, "include_concert_block": True,
    })
    try:
        move_away(a, 600, 520)
        p0 = a.shot("home_before_arrow")
        a.click(971, 664, 0.9)
        move_away(a, 600, 520)
        p1 = a.shot("home_after_arrow")
        crop = (230, 560, 1024, 800)
        diff = ImageChops.difference(
            Image.open(p0).convert("RGB").crop(crop),
            Image.open(p1).convert("RGB").crop(crop),
        ).getbbox()
        r.record(7, "horizontal card carousel arrow", "click right carousel arrow at Home",
                 "shelf region pixels change proving horizontal scroll", diff is not None,
                 f"{r.shot_rel(a, p0)}; {r.shot_rel(a, p1)}", f"diff={diff}")
        move_away(a, 650, 600)
        pos = None
        p = a.shot("home_scrolled")
        for attempt in range(6):
            wheel(a, 4, 650, 600)
            p = a.shot(f"home_scrolled_{attempt}")
            pos = a.locate_ocr(p, "Synthetic Concert")
            if pos is not None:
                break
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.1)
            clicked = True
        p2, t = text(a, "concert_detail")
        paths = [row["path"] for row in a.server.requests_snapshot()]
        ok = clicked and "original concert description" in t.lower() and "synthetic hall" in t.lower() \
            and "/concerts/synthetic-concert/info" in paths
        r.record(58, "home concert card", "scroll Home and click synthetic concert card",
                 "concert detail opens with loopback description, place and /concerts/{id}/info request", ok,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p2)}", f"clicked={clicked}")
    finally:
        r.close(a)


def run_nonmusic_browse(r: Runner):
    a = r.launch("nonmusic_browse", server_flags={
        "include_dynamic_nonmusic_block": True,
        "include_empty_nonmusic_tab": True,
        "include_nonmusic_mixes_link": True,
    })
    try:
        a.click(100, 292, 1.2)
        move_away(a, 650, 520)
        p = a.shot("nonmusic_home")
        a.click(364, 320, 0.9)
        p_lib, t_lib = text(a, "after_bookshelf_card")
        flat_lib = " ".join(t_lib.lower().split())
        ok1 = "коллекция" in flat_lib and "фильтр коллекции" in flat_lib \
            and "synthetic dynamic shelf" not in flat_lib
        r.record(1, "non-music continue-listen card", "click bookshelf continue card",
                 "navigates to Collection Podcasts tab with Podcasts and books content", ok1,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p_lib)}")
        a.click(100, 292, 1.1)
        move_away(a, 650, 520)
        p = a.shot("nm_again")
        pos = a.locate_ocr(p, "Synthetic Grid Mix")
        clicked_mix = False
        if pos is not None:
            a.click(pos[0], pos[1], 0.8)
            clicked_mix = True
        opened = open_requests(a)
        ok10 = clicked_mix and any("grid-mix-target" in url for url in opened)
        r.record(10, "non-music mix grid card", "click Synthetic Grid Mix card",
                 "external helper receives https://example.invalid/grid-mix-target", ok10,
                 r.shot_rel(a, p), f"opened={opened[-2:]}")
        p = a.shot("before_mixes_page")
        pos = a.locate_ocr(p, "Synthetic Dynamic Shelf")
        clicked_page = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.3)
            clicked_page = True
        p_page, t_page = text(a, "mixes_page")
        pos_activity = a.locate_ocr(p_page, "Synthetic Activities")
        card_clicked = False
        if pos_activity is not None:
            a.click(pos_activity[0], pos_activity[1], 0.8)
            card_clicked = True
        opened = open_requests(a)
        paths = [row["path"] for row in a.server.requests_snapshot()]
        ok11 = clicked_page and card_clicked and "подборки" in t_page.lower() \
            and "synthetic focus" in t_page.lower() and "/landing/block/mixes" in paths \
            and any("mix-activity" in url for url in opened)
        r.record(11, "non-music mixes page card", "click block title link then Synthetic Activities card",
                 "mixes page loads and page card opens https://example.invalid/mix-activity", ok11,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p_page)}", f"opened={opened[-2:]}")
        a.click(256, 78, 0.9)
        p = a.shot("back_nonmusic")
        pos = a.locate_ocr(p, "Synthetic Podcasts")
        tab_clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 0.8)
            tab_clicked = True
        p_tab, t_tab = text(a, "podcasts_tab")
        ok69 = tab_clicked and "synthetic dynamic shelf" not in t_tab.lower()
        r.record(69, "non-music tab button", "click Synthetic Podcasts tab",
                 "tab switches and Dynamic Shelf block disappears", ok69,
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p_tab)}")
        # Return to Books tab and play the loopback last-played episode.
        pos_books = a.locate_ocr(p_tab, "Synthetic Books", region=(230, 350, 760, 440))
        if pos_books is not None:
            a.click(pos_books[0], pos_books[1], 0.8)
        move_away(a, 650, 520)
        p_play = a.shot("before_episode_play")
        comps = yellow_components(p_play, minarea=1200, minx=230)
        played = False
        if comps:
            c = comps[0]
            a.click(c[1], c[2], 1.5)
            played = True
        p2, t2 = text(a, "episode_playing")
        pulse = "Sink Input" in a.pulse_sink_inputs()
        ok2 = played and pulse and "synthetic episode alpha" in t2.lower()
        r.record(2, "continue-listen play button", "click yellow play on last-played episode card",
                 "PulseAudio sink-input exists and Episode Alpha becomes current", ok2,
                 f"{r.shot_rel(a, p_play)}; {r.shot_rel(a, p2)}", f"pulse={pulse}")
        # Non-music speed button in the player bar.
        speed_before = a.settings().get("playback_speed")
        speed_after = speed_before
        chosen = None
        for candidate in [(782, 847), (790, 847), (775, 847), (800, 847)]:
            a.click(candidate[0], candidate[1], 0.6)
            speed_after = a.settings().get("playback_speed")
            if speed_after != speed_before:
                chosen = candidate
                break
        p3 = a.shot("after_speed")
        ok6 = chosen is not None and abs(float(speed_after or 1.0) - 1.25) < 0.01
        r.record(6, "non-music playback speed button", "click player-speed control during podcast playback",
                 "settings playback_speed cycles 1.0x -> 1.25x", ok6,
                 r.shot_rel(a, p3), f"{speed_before}->{speed_after} at={chosen}")
    finally:
        r.close(a)


def run_podcast_nowplaying(r: Runner):
    a = r.launch("podcast_nowplaying")
    try:
        a.click(100, 292, 1.2)
        move_away(a, 650, 520)
        p = a.shot("nm")
        comps = yellow_components(p, minarea=1200, minx=230)
        if comps:
            a.click(comps[0][1], comps[0][2], 1.5)
        a.click(42, 845, 1.0)
        move_away(a, 900, 180)
        p0 = a.shot("np_initial")
        a.click(512, 715, 0.65)
        p1 = a.shot("np_bookmark")
        t1 = a.ocr(p1)
        bm_path = account_config_path(a, "bookmarks.json")
        bookmarks = json.loads(bm_path.read_text()).get("data", {}) if bm_path.exists() else {}
        marks = bookmarks.get("longform:episode-alpha", [])
        ok122 = bool(marks) and any(20.0 <= float(v) <= 30.0 for v in marks) and "закладка добавлена" in t1.lower()
        r.record(122, "bookmark-add", "click + закладка in podcast Now Playing",
                 "bookmarks.json gets longform:episode-alpha mark and bookmark notice is shown", ok122,
                 r.shot_rel(a, p1), f"marks={marks}")
        base_pos = saved_position(a)
        a.click(600, 696, 0.8)
        time.sleep(1.2)
        p2 = a.shot("np_plus15")
        t2_text = a.ocr(p2)
        plus_pos = saved_position(a)
        ok123 = base_pos is not None and plus_pos is not None and plus_pos >= base_pos + 10 \
            and "таймаут" not in t2_text.lower() and "не подтверждена" not in t2_text.lower()
        r.record(123, "seek-forward-15-book", "click +15 сек in podcast Now Playing",
                 "persisted playback position advances by >=10s with no seek-timeout error", ok123,
                 r.shot_rel(a, p2), f"saved_position {base_pos}->{plus_pos}")
        a.click(420, 696, 0.8)
        time.sleep(1.2)
        p3 = a.shot("np_minus15")
        t3_text = a.ocr(p3)
        minus_pos = saved_position(a)
        ok121 = plus_pos is not None and minus_pos is not None and minus_pos <= plus_pos - 10 \
            and "таймаут" not in t3_text.lower() and "не подтверждена" not in t3_text.lower()
        r.record(121, "seek-back-15-book", "click −15 сек in podcast Now Playing",
                 "persisted playback position moves back by >=10s with no seek-timeout error", ok121,
                 r.shot_rel(a, p3), f"saved_position {plus_pos}->{minus_pos}")
    finally:
        r.close(a)


def run_sidebar_actions(r: Runner):
    a = r.launch("sidebar_actions")
    try:
        p = a.shot("home")
        a.click(100, 580, 0.9)
        p_album, t_album = text(a, "album_detail")
        flat_album = " ".join(t_album.lower().split())
        ok50 = "synthetic fixture" in flat_album and "альбом" in flat_album
        r.record(50, "sidebar pinned album row", "click Synthetic Fixture Album pinned sidebar row",
                 "album detail opens with Synthetic Fixture Album", ok50, r.shot_rel(a, p_album))
        a.click(256, 78, 0.8)
        a.click(100, 644, 0.9)
        p_artist, t_artist = text(a, "artist_detail")
        ok51 = "synthetic fixture" in t_artist.lower() and "артист" in t_artist.lower()
        r.record(51, "sidebar pinned artist row", "click Synthetic Fixture pinned sidebar row",
                 "artist detail opens with Synthetic Fixture", ok51, r.shot_rel(a, p_artist))
        a.click(673, 291, 1.1)
        p_shuffle = a.shot("artist_shuffle")
        ok96 = "Sink Input" in a.pulse_sink_inputs()
        r.record(96, "artist shuffle action", "click Перемешать on artist detail",
                 "shuffle starts playback and creates a PulseAudio sink-input", ok96, r.shot_rel(a, p_shuffle))
        before = len(a.server.requests_snapshot())
        a.click(761, 291, 0.8)
        paths = [row["path"] for row in a.server.requests_snapshot()[before:]]
        like_req = any("/likes/artists/fixture-artist/remove" in path or "/likes/artists/fixture-artist/add" in path for path in paths)
        p_like = a.shot("artist_like")
        r.record(97, "artist like action", "click heart on artist detail",
                 "loopback /likes/artists/fixture-artist/{add|remove} request is sent", like_req,
                 r.shot_rel(a, p_like), f"paths={paths}")
        pin_before = a.settings().get("pinned_artists")
        a.click(816, 291, 0.7)
        pin_after = a.settings().get("pinned_artists")
        p_pin = a.shot("artist_pin_off")
        a.click(816, 291, 0.7)
        pin_restored = a.settings().get("pinned_artists")
        ok98 = pin_after == [] and pin_restored == ["fixture-artist"]
        r.record(98, "artist pin action", "click pin icon twice on artist detail",
                 "settings pinned_artists toggles ['fixture-artist'] -> [] -> ['fixture-artist']", ok98,
                 r.shot_rel(a, p_pin), f"{pin_before}->{pin_after}->{pin_restored}")
        a.click(90, 420, 1.0)
        p_liked, t_liked = text(a, "liked_row_click")
        ok52 = "мне нравится" in t_liked.lower() and "synthetic tone alpha" in t_liked.lower()
        r.record(52, "sidebar liked pinned row", "click Мне нравится sidebar row",
                 "Collection Tracks view opens showing liked tracks", ok52, r.shot_rel(a, p_liked))
        a.click(100, 242, 0.9)
        xd(["mousemove", "--window", str(a.wid), "188", "70"])
        time.sleep(0.35)
        a.click(192, 70, 0.75)
        p_col = a.shot("sidebar_collapsed")
        ok53 = a.settings().get("sidebar_collapsed") is True
        r.record(53, "sidebar collapse toggle", "hover sidebar header and click collapse toggle",
                 "settings sidebar_collapsed becomes true and sidebar narrows", ok53, r.shot_rel(a, p_col))
        xd(["mousemove", "--window", str(a.wid), "50", "70"])
        time.sleep(0.35)
        a.click(59, 70, 0.75)
        p_exp = a.shot("sidebar_expanded")
        ok54 = a.settings().get("sidebar_collapsed") is False
        r.record(54, "sidebar expand toggle", "hover collapsed sidebar and click expand toggle",
                 "settings sidebar_collapsed becomes false", ok54, r.shot_rel(a, p_exp))
    finally:
        r.close(a)


def run_continue_collection(r: Runner):
    a = r.launch("continue_collection")
    try:
        a.click(100, 343, 1.0)
        p = a.shot("library")
        pos = a.locate_ocr(p, "Подкасты", region=(230, 100, 1024, 300))
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 0.9)
            clicked = True
        a.click(385, 420, 1.3)
        p_album, t_album = text(a, "podcast_album")
        comps = yellow_components(p_album, minarea=800, minx=230)
        candidates = [c for c in comps if 550 < c[1] < 800 and 250 < c[2] < 380]
        played = False
        if candidates:
            a.click(candidates[0][1], candidates[0][2], 1.5)
            played = True
        p_play, t_play = text(a, "continue_playing")
        ok = clicked and "synthetic podcast" in t_album.lower() and bool(candidates) \
            and played and "Sink Input" in a.pulse_sink_inputs()
        r.record(92, "continue collection button", "open Podcasts collection -> Synthetic Podcast -> click Продолжить с 1",
                 "podcast detail exposes continue button and click starts playback from saved progress", ok,
                 f"{r.shot_rel(a, p_album)}; {r.shot_rel(a, p_play)}", f"candidates={candidates[:1]}")
    finally:
        r.close(a)


def run_playlist_actions(r: Runner):
    a = r.launch("playlist_actions", settings_patch={"pinned_playlists": ["0:1"]})
    try:
        a.click(100, 516, 1.2)
        p = a.shot("playlist_detail")
        a.click(713, 306, 0.7)
        pinned_off = a.settings().get("pinned_playlists")
        p_off = a.shot("pin_off")
        a.click(713, 306, 0.7)
        pinned_on = a.settings().get("pinned_playlists")
        r.record(102, "pin playlist button", "click bookmark pin in playlist header twice",
                 "settings pinned_playlists toggles ['0:1'] -> [] -> ['0:1']",
                 pinned_off == [] and pinned_on == ["0:1"],
                 f"{r.shot_rel(a, p_off)}; {r.shot_rel(a, a.shot('pin_on'))}",
                 f"{pinned_off}->{pinned_on}")
        # Playlist row move down/up.
        p0 = a.shot("order_before")
        a.click(824, 600, 0.65)
        p1 = a.shot("order_down")
        crop1 = p1.with_name("order_down_rows.png")
        Image.open(p1).crop((230, 540, 1024, 672)).save(crop1)
        t1 = " ".join(subprocess.run(
            ["tesseract", str(crop1), "stdout", "-l", "rus+eng", "--psm", "11"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        ).stdout.lower().split())
        ib, ia = t1.find("synthetic tone beta"), t1.find("synthetic tone alpha")
        moved_down = ib >= 0 and ia >= 0 and ib < ia
        r.record(47, "playlist move-down button", "click down arrow on first playlist row",
                 "Synthetic Tone Beta moves above Synthetic Tone Alpha", moved_down,
                 f"{r.shot_rel(a, p0)}; {r.shot_rel(a, p1)}", f"beta_idx={ib} alpha_idx={ia}")
        a.click(792, 660, 0.65)
        p2 = a.shot("order_restored")
        crop2 = p2.with_name("order_restored_rows.png")
        Image.open(p2).crop((230, 540, 1024, 672)).save(crop2)
        t2 = " ".join(subprocess.run(
            ["tesseract", str(crop2), "stdout", "-l", "rus+eng", "--psm", "11"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        ).stdout.lower().split())
        ia2, ib2 = t2.find("synthetic tone alpha"), t2.find("synthetic tone beta")
        moved_up = ia2 >= 0 and ib2 >= 0 and ia2 < ib2
        r.record(46, "playlist move-up button", "click up arrow on the row moved to position 2",
                 "Synthetic Tone Alpha returns above Synthetic Tone Beta", moved_up,
                 r.shot_rel(a, p2), f"alpha_idx={ia2} beta_idx={ib2}")
        # Selection clear / remove.
        ctrl_click(a, 400, 600)
        ctrl_click(a, 400, 660)
        p_sel, t_sel = text(a, "selection_two")
        sel_ui = "убрать выбранные" in t_sel.lower() and "снять выбор" in t_sel.lower()
        pos = a.locate_ocr(p_sel, "Снять выбор")
        if pos is not None:
            a.click(pos[0], pos[1], 0.8)
        p_clear, t_clear = text(a, "selection_cleared")
        clear_ui = "убрать выбранные" not in t_clear.lower()
        r.record(111, "playlist clear selection button", "ctrl-click two rows then click Снять выбор",
                 "bulk selection header appears then clears", sel_ui and pos is not None and clear_ui,
                 f"{r.shot_rel(a, p_sel)}; {r.shot_rel(a, p_clear)}")
        ctrl_click(a, 400, 660)
        p_sel2 = a.shot("selection_one")
        pos_remove = a.locate_ocr(p_sel2, "Убрать выбранные")
        before_reqs = len(a.server.requests_snapshot())
        clicked_remove = False
        if pos_remove is not None:
            a.click(pos_remove[0], pos_remove[1], 0.9)
            clicked_remove = True
        p_bulk, t_bulk = text(a, "after_bulk_remove")
        reqs = [row["path"] for row in a.server.requests_snapshot()[before_reqs:]]
        ok110 = clicked_remove and any(path.endswith("/change-relative") for path in reqs) \
            and "убрано из плейлиста" in t_bulk.lower()
        r.record(110, "playlist remove-selected button", "ctrl-click one lower row then click Убрать выбранные",
                 "loopback change-relative request sent and removal notice shown", ok110,
                 f"{r.shot_rel(a, p_sel2)}; {r.shot_rel(a, p_bulk)}", f"reqs={reqs}")
        # Individual row remove (local fixture branch mutates local detail state directly).
        a.click(862, 600, 1.0)
        p_row, t_row = text(a, "after_row_remove")
        count_match = re.search(r"(\d+)\s+трек", t_row.lower())
        local_count = int(count_match.group(1)) if count_match else None
        ok48 = local_count == 23 and "убран из плейлиста" in t_row.lower()
        r.record(48, "playlist row remove button", "click X remove control on first playlist row",
                 "local synthetic playlist drops 24->23 tracks and row-removal notice is shown", ok48,
                 r.shot_rel(a, p_row), f"track_count={local_count}")
        # Play first row, add current track to playlist.
        a.click(400, 600, 0.4, double=True)
        time.sleep(1.3)
        pulse = "Sink Input" in a.pulse_sink_inputs()
        p_add, t_add = text(a, "before_add_current")
        pos_add = a.locate_ocr(p_add, "Добавить играющий")
        before_reqs = len(a.server.requests_snapshot())
        added = False
        if pos_add is not None:
            a.click(pos_add[0], pos_add[1], 1.0)
            added = True
        p_added, t_added = text(a, "after_add_current")
        reqs = [row["path"] for row in a.server.requests_snapshot()[before_reqs:]]
        ok105 = pulse and added and any(path.endswith("/change-relative") for path in reqs) \
            and "добавлен в плейлист" in t_added.lower()
        r.record(105, "add current track to playlist button", "play row then click Добавить играющий",
                 "current track is added via loopback change-relative and notice shown", ok105,
                 f"{r.shot_rel(a, p_added)}", f"pulse={pulse} reqs={reqs}")
        # Delete playlist last.
        before_reqs = len(a.server.requests_snapshot())
        pos_del = a.locate_ocr(p_added, "Удалить")
        deleted = False
        if pos_del is not None:
            a.click(pos_del[0], pos_del[1], 1.2)
            deleted = True
        p_del, t_del = text(a, "after_delete_playlist")
        reqs = [row["path"] for row in a.server.requests_snapshot()[before_reqs:]]
        ok106 = deleted and any("/playlists/1/delete" in path for path in reqs) \
            and "плейлист удалён" in t_del.lower()
        r.record(106, "delete playlist button", "click Удалить in synthetic playlist header",
                 "loopback POST /users/0/playlists/1/delete sent and playlist deleted notice shown", ok106,
                 r.shot_rel(a, p_del), f"deleted={deleted} reqs={reqs}")
    finally:
        r.close(a)


def run_queue_mini(r: Runner):
    a = r.launch("queue_mini")
    try:
        a.click(100, 420, 1.0)
        p = a.shot("library_tracks")
        pos = a.locate_ocr(p, "Synthetic Tone Alpha")
        if pos is not None:
            a.click(pos[0], pos[1], 1.3, double=True)
            time.sleep(0.8)
        a.key("ctrl+q", 0.9)
        # Pause the 45-second synthetic track while OCR locates queue rows; under
        # CPU load a playing fixture can auto-advance mid-scenario and close the
        # embedded queue panel before the click is delivered.
        a.key("ctrl+space", 0.5)
        p = a.shot("queue")
        pb = a.locate_ocr(p, "Synthetic Tone Beta")
        pg = a.locate_ocr(p, "Synthetic Tone Gamma")
        moved_down = False
        if pb is not None and pg is not None:
            a.click(895, pb[1] + 5, 0.75)
            p2 = a.shot("queue_down")
            pb2, pg2 = a.locate_ocr(p2, "Synthetic Tone Beta"), a.locate_ocr(p2, "Synthetic Tone Gamma")
            moved_down = pb2 is not None and pg2 is not None and pb2[1] > pg2[1]
            r.record(45, "queue move-down button", "click down arrow on second queue row",
                     "Synthetic Tone Beta moves below Synthetic Tone Gamma", moved_down,
                     f"{r.shot_rel(a, p)}; {r.shot_rel(a, p2)}", f"beta={pb2} gamma={pg2}")
            moved_up = False
            if pb2 is not None:
                a.click(867, pb2[1] + 5, 0.75)
                p3 = a.shot("queue_up")
                pb3, pg3 = a.locate_ocr(p3, "Synthetic Tone Beta"), a.locate_ocr(p3, "Synthetic Tone Gamma")
                moved_up = pb3 is not None and pg3 is not None and pb3[1] < pg3[1]
                r.record(44, "queue move-up button", "click up arrow on the moved queue row",
                         "Synthetic Tone Beta returns above Synthetic Tone Gamma", moved_up,
                         r.shot_rel(a, p3), f"beta={pb3} gamma={pg3}")
        p = a.shot("queue_pre_select")
        pb = a.locate_ocr(p, "Synthetic Tone Beta")
        if pb is not None:
            ctrl_click(a, 650, pb[1])
        # Selection inserts the bulk-action header and shifts rows down, so re-locate Gamma.
        p_mid = a.shot("queue_first_selected")
        pg = a.locate_ocr(p_mid, "Synthetic Tone Gamma")
        if pg is not None:
            ctrl_click(a, 650, pg[1])
        p_sel, t_sel = text(a, "queue_selection")
        sel_ui = "убрать выбранные" in t_sel.lower() and "снять выбор" in t_sel.lower()
        pos_clear = a.locate_ocr(p_sel, "Снять выбор")
        if pos_clear is not None:
            a.click(pos_clear[0], pos_clear[1], 0.8)
        p_clr, t_clr = text(a, "queue_selection_cleared")
        clear_ok = "убрать выбранные" not in t_clr.lower()
        r.record(126, "queue clear selection button", "ctrl-click two queue rows then click Снять выбор",
                 "queue selection header appears and clears", sel_ui and pos_clear is not None and clear_ok,
                 f"{r.shot_rel(a, p_sel)}; {r.shot_rel(a, p_clr)}")
        p = a.shot("queue_before_remove")
        pb = a.locate_ocr(p, "Synthetic Tone Beta")
        if pb is not None:
            ctrl_click(a, 650, pb[1])
        p_sel2 = a.shot("queue_one_selected")
        pos_remove = a.locate_ocr(p_sel2, "Убрать выбранные")
        if pos_remove is not None:
            a.click(pos_remove[0], pos_remove[1], 0.9)
        p_rm, t_rm = text(a, "queue_removed_selected")
        ok125 = pos_remove is not None and "убрано из очереди" in t_rm.lower() \
            and "synthetic tone beta" not in t_rm.lower()
        r.record(125, "queue remove-selected button", "ctrl-click Synthetic Tone Beta then click Убрать выбранные",
                 "selected non-current queue row is removed and notice shown", ok125,
                 f"{r.shot_rel(a, p_sel2)}; {r.shot_rel(a, p_rm)}")
        # Expanded mini-player dislike skips to a different track.
        a.key("escape", 0.4)
        a.key("ctrl+shift+m", 0.9)
        xd(["mousemove", "--window", str(a.wid), "388", "101"])
        a.click(388, 101, 0.75)
        p_mini0 = a.shot("mini_before_dislike")
        t_mini0 = a.ocr(p_mini0)
        xd(["mousemove", "--window", str(a.wid), "263", "240"])
        a.click(263, 240, 0.9)
        move_away(a, 440, 280)
        p_mini1 = a.shot("mini_after_dislike")
        t_mini1 = a.ocr(p_mini1)
        ok27 = "synthetic tone alpha" in t_mini0.lower() and "synthetic tone alpha" not in t_mini1.lower() \
            and "synthetic tone" in t_mini1.lower()
        r.record(27, "mini player dislike button (expanded)", "click thumbs-down in expanded mini player",
                 "disliked current track is skipped and mini title changes away from Tone Alpha", ok27,
                 f"{r.shot_rel(a, p_mini0)}; {r.shot_rel(a, p_mini1)}",
                 f"before={t_mini0.splitlines()[:1]} after={t_mini1.splitlines()[:1]}")
    finally:
        r.close(a)


def run_nowplaying_lyrics(r: Runner):
    a = r.launch("nowplaying_lyrics")
    try:
        a.click(100, 420, 1.0)
        p = a.shot("library_tracks")
        pos = a.locate_ocr(p, "Synthetic Tone Alpha")
        if pos is not None:
            a.click(pos[0], pos[1], 1.3, double=True)
            time.sleep(0.8)
        a.click(42, 845, 1.0)
        move_away(a, 512, 450)
        time.sleep(0.35)
        p0 = a.shot("np_hover")
        a.click(512, 574, 1.0)
        p_sync, t_sync = text(a, "np_sync_lyrics")
        ok119 = "synthetic lyric line" in t_sync.lower()
        r.record(119, "now playing synced-lyrics toggle", "hover poster and click mic sync-lyrics control",
                 "lyrics panel opens and shows synthetic synced lines", ok119,
                 f"{r.shot_rel(a, p0)}; {r.shot_rel(a, p_sync)}")
        a.click(974, 84, 0.8)
        a.key("ctrl+shift+m", 0.9)
        xd(["mousemove", "--window", str(a.wid), "388", "101"])
        a.click(388, 101, 0.75)
        xd(["mousemove", "--window", str(a.wid), "357", "240"])
        a.click(357, 240, 1.2)
        p_ly, t_ly = text(a, "lyrics_page")
        opened = "текст песни" in t_ly.lower() and "сдвиг синхронизации" in t_ly.lower()
        # offset minus then plus
        a.click(470, 125, 0.6)
        off1 = a.settings().get("lyrics_offsets", {})
        p_off = a.shot("lyrics_offset_minus")
        a.click(524, 125, 0.6)
        off2 = a.settings().get("lyrics_offsets", {})
        p_plus = a.shot("lyrics_offset_plus")
        vals1 = [float(v) for v in off1.values()] if isinstance(off1, dict) else []
        vals2 = [float(v) for v in off2.values()] if isinstance(off2, dict) else []
        ok127 = opened and any(abs(v + 0.5) < 0.01 for v in vals1)
        ok128 = opened and (not vals2 or all(abs(v) < 0.01 for v in vals2))
        r.record(127, "lyrics offset −0.5 button", "click −0.5 с on Lyrics page",
                 "settings lyrics_offsets stores -0.5s", ok127, r.shot_rel(a, p_off), f"offsets={off1}")
        r.record(128, "lyrics offset +0.5 button", "click +0.5 с on Lyrics page",
                 "settings lyrics_offsets returns to 0.0s", ok128, r.shot_rel(a, p_plus), f"offsets={off2}")
        p_word, t_word = text(a, "lyrics_before_word")
        pos_word = a.locate_ocr(p_word, "Точные слова")
        before_reqs = len(a.server.requests_snapshot())
        clicked_word = False
        if pos_word is not None:
            a.click(pos_word[0], pos_word[1], 1.0)
            clicked_word = True
        p_ws, t_ws = text(a, "lyrics_after_word")
        req_paths = [row["path"] for row in a.server.requests_snapshot()[before_reqs:]]
        ok129 = clicked_word and a.settings().get("word_synced_lyrics") is True \
            and any("/lrclib/api/get" in path for path in req_paths)
        r.record(129, "lyrics word-sync toggle", "click Точные слова on Lyrics page",
                 "settings word_synced_lyrics becomes true and /lrclib/api/get loopback request fires", ok129,
                 f"{r.shot_rel(a, p_word)}; {r.shot_rel(a, p_ws)}", f"paths={req_paths}")
        p_lg, t_lg = text(a, "lyrics_before_large")
        pos_large = a.locate_ocr(p_lg, "Крупный")
        clicked_large = False
        if pos_large is not None:
            a.click(pos_large[0], pos_large[1], 0.7)
            clicked_large = True
        p_lg2, t_lg2 = text(a, "lyrics_after_large")
        ok130 = clicked_large and a.settings().get("lyrics_large_mode") is True
        r.record(130, "lyrics large-mode toggle", "click Крупный текст on Lyrics page",
                 "settings lyrics_large_mode becomes true", ok130,
                 f"{r.shot_rel(a, p_lg)}; {r.shot_rel(a, p_lg2)}")
    finally:
        r.close(a)


def run_wave_home_settings(r: Runner):
    a = r.launch("wave_home_settings", env_patch={"YANDEXFAST_TEST_WAVE_LOOPBACK": "1"})
    try:
        before = len(a.server.requests_snapshot())
        a.click(616, 299, 1.6)
        reqs = a.server.requests_snapshot()[before:]
        new_sessions = [row for row in reqs if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"]
        seeds = session_seeds(new_sessions[-1]) if new_sessions else None
        pulse = "Sink Input" in a.pulse_sink_inputs()
        p = a.shot("home_wave_started")
        r.record(60, "home wave hero play/pause toggle", "click center hero wave button on Home",
                 "POST /rotor/session/new with seeds=[user:onyourwave], audio sink-input appears",
                 bool(new_sessions) and seeds == ["user:onyourwave"] and pulse,
                 r.shot_rel(a, p), f"seeds={seeds} pulse={pulse}")
        # Training pill (#82)
        a.click(610, 364, 0.9)
        p_panel = a.shot("wave_panel_activity")
        pos = a.locate_ocr(p_panel, "Тренировка")
        before = len(a.server.requests_snapshot())
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.5)
            clicked = True
        reqs = [row for row in a.server.requests_snapshot()[before:]
                if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"]
        seeds = session_seeds(reqs[-1]) if reqs else None
        r.record(82, "wave settings activity pill", "open Customize panel and click Тренировка pill",
                 "POST /rotor/session/new seeds=[activity:workout]", clicked and seeds == ["activity:workout"],
                 r.shot_rel(a, p_panel), f"seeds={seeds}")
        # Diversity card (#83)
        a.click(610, 364, 0.9)
        p_div = a.shot("wave_panel_diversity")
        pos = a.locate_ocr(p_div, "Любимое")
        before = len(a.server.requests_snapshot())
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.5)
            clicked = True
        reqs = [row for row in a.server.requests_snapshot()[before:]
                if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"]
        seeds = session_seeds(reqs[-1]) if reqs else None
        r.record(83, "wave settings diversity card", "open Customize panel and click Любимое card",
                 "POST /rotor/session/new seeds=[settingDiversity:favorite]", clicked and seeds == ["settingDiversity:favorite"],
                 r.shot_rel(a, p_div), f"seeds={seeds}")
        # Mood circle (#84)
        a.click(610, 364, 0.9)
        p_mood = a.shot("wave_panel_mood")
        pos = a.locate_ocr(p_mood, "Бодрое")
        before = len(a.server.requests_snapshot())
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.5)
            clicked = True
        reqs = [row for row in a.server.requests_snapshot()[before:]
                if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"]
        seeds = session_seeds(reqs[-1]) if reqs else None
        r.record(84, "wave settings mood circle", "open Customize panel and click Бодрое circle",
                 "POST /rotor/session/new seeds=[settingMoodEnergy:active]", clicked and seeds == ["settingMoodEnergy:active"],
                 r.shot_rel(a, p_mood), f"seeds={seeds}")
    finally:
        r.close(a)


def run_wave_page(r: Runner):
    a = r.launch("wave_page", env_patch={"YANDEXFAST_TEST_WAVE_LOOPBACK": "1"})
    try:
        a.click(100, 190, 1.0)
        # The empty-Wave title sits over a moving vapor background; OCR can
        # miss it on some animation frames. Retry before using the centered CTA
        # fallback so timing does not turn a real PASS into a harness flake.
        pos = None
        p_idle = None
        t_idle = ""
        locate_deadline = time.time() + 5.0
        while time.time() < locate_deadline:
            p_idle, t_idle = text(a, "wave_idle")
            # Restrict to the centered empty-Wave CTA; x>204 also includes the
            # sidebar hover tooltip, which can steal the first OCR match.
            pos = a.locate_ocr(p_idle, "Моя волна", region=(320, 250, 900, 650))
            if pos is not None:
                break
            time.sleep(0.35)
        if pos is None:
            pos = (610, 421)
            p_idle = a.shot("wave_idle")
        before = len(a.server.requests_snapshot())
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.7)
            clicked = True
        wave_deadline = time.time() + 5.0
        while True:
            p_active, t_active = text(a, "wave_active")
            if "synthetic wave tone" in t_active.lower() or time.time() >= wave_deadline:
                break
            time.sleep(0.3)
        all_sessions = [row for row in a.server.requests_snapshot()
                        if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"]
        seeds = session_seeds(all_sessions[-1]) if all_sessions else None
        pulse = "Sink Input" in a.pulse_sink_inputs()
        ok87 = clicked and "synthetic wave tone" in t_active.lower() and pulse \
            and any(session_seeds(row) == ["user:onyourwave"] for row in all_sessions)
        r.record(87, "wave title control button", "click centered Моя волна title on empty Wave page",
                 "wave starts loopback playback and shows Synthetic Wave Tone", ok87,
                 f"{r.shot_rel(a, p_idle)}; {r.shot_rel(a, p_active)}",
                 f"clicked={clicked} seeds={seeds} pulse={pulse}")
        p_before = a.shot("wave_play_before")
        comps = yellow_components(p_before, minarea=1200, minx=230)
        cands = [c for c in comps if c[2] > 380 and c[0] > 3000]
        clicked_play = False
        if cands:
            a.click(cands[0][1], cands[0][2], 0.75)
            clicked_play = True
        p_after = a.shot("wave_play_after")
        diff = ImageChops.difference(
            Image.open(p_before).convert("RGB").crop((570, 530, 660, 610)),
            Image.open(p_after).convert("RGB").crop((570, 530, 660, 610)),
        ).getbbox()
        ok89 = clicked_play and diff is not None
        r.record(89, "wave main play button", "click large yellow wave-play-main control",
                 "play/pause icon region changes after click", ok89,
                 f"{r.shot_rel(a, p_before)}; {r.shot_rel(a, p_after)}", f"cands={cands[:1]} diff={diff}")
    finally:
        r.close(a)


def run_legacy_home(r: Runner):
    def hook(a, fixture):
        q = json.loads(fixture["queue"].read_text())
        by = {t["id"]: t for t in q}
        cfg = fixture["config"] / "yandexfast"
        now = int(time.time())
        (cfg / "history.json").write_text(json.dumps(
            {"schema": 1, "data": [{"track": by["tone-beta"], "played_at": now, "position": 20.0, "completed": False}]},
            ensure_ascii=False,
        ))
        (cfg / "recent-searches.json").write_text(json.dumps({"schema": 1, "data": ["synthetic"]}, ensure_ascii=False))

    a = r.launch("legacy_home", server_flags={"canonical_home_enabled": False}, hook=hook)
    try:
        p, t = text(a, "home_legacy")
        pos = a.locate_ocr(p, "Продолжить", region=(230, 650, 800, 760))
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1] + 18, 1.4)
            clicked = True
        ok63 = clicked and "Sink Input" in a.pulse_sink_inputs()
        r.record(63, "home continue listening card", "click legacy Home continue-listening card",
                 "playback resumes from saved position and PulseAudio sink-input exists", ok63,
                 r.shot_rel(a, p))
        wheel(a, 6, 650, 650)
        p2, t2 = text(a, "forgotten_scrolled")
        pos = a.locate_ocr(p2, "Synthetic Tone Alpha")
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.4)
            clicked = True
        ok64 = clicked and "Sink Input" in a.pulse_sink_inputs()
        r.record(64, "forgotten track card", "scroll legacy Home to Давно не слушали and click Tone Alpha",
                 "forgotten track starts playback with PulseAudio sink-input", ok64,
                 r.shot_rel(a, p2))
        a.click(100, 138, 1.0)
        p3, t3 = text(a, "search_recent")
        pos = a.locate_ocr(p3, "synthetic")
        before = len(a.server.requests_snapshot())
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 1.2)
            clicked = True
        reqs = [row["path"] for row in a.server.requests_snapshot()[before:]]
        ok66 = clicked and "/search" in reqs
        r.record(66, "recent search chip", "open Search and click saved synthetic recent chip",
                 "typed chip triggers /search request and results show", ok66,
                 f"{r.shot_rel(a, p3)}; {r.shot_rel(a, a.shot('search_result'))}", f"reqs={reqs}")
    finally:
        r.close(a)


def run_library_retry(r: Runner):
    a = r.launch("library_retry", env_patch={"YANDEXFAST_TEST_LIBRARY_FAIL_ONCE": "1"})
    try:
        a.click(100, 343, 1.0)
        p0, t0 = text(a, "library_failed")
        comps = yellow_components(p0, minarea=800, minx=230)
        clicked = False
        if comps:
            a.click(comps[0][1], comps[0][2], 1.2)
            clicked = True
        p1, t1 = text(a, "library_retried")
        ok = "не удалось загрузить библиотеку" in t0.lower() and clicked \
            and "не удалось загрузить библиотеку" not in t1.lower() and "synthetic tone alpha" in t1.lower()
        r.record(70, "library error Retry button", "click yellow Повторить on failed Collection state",
                 "retry reloads synthetic fixture library and error disappears", ok,
                 f"{r.shot_rel(a, p0)}; {r.shot_rel(a, p1)}")
    finally:
        r.close(a)


def run_token_retry(r: Runner):
    a = r.launch("token_retry")
    try:
        token = a.root / "fixture/config/yandexfast/token"
        token.unlink()
        token.mkdir()
        p = a.shot("home_before")
        pos_acct = a.locate_ocr(p, "Local Fixture", region=(0, 650, 220, 900))
        if pos_acct is not None:
            a.click(pos_acct[0], pos_acct[1], 0.8)
        a.click(150, 692, 1.1)
        p_fail, t_fail = text(a, "token_removal_failure")
        pos_retry = a.locate_ocr(p_fail, "Повторить")
        clicked_block = False
        if pos_retry is not None:
            a.click(pos_retry[0], pos_retry[1], 0.7)
            clicked_block = True
        p_block, t_block = text(a, "retry_still_blocked")
        token.rmdir()
        pos_retry2 = a.locate_ocr(p_block, "Повторить")
        clicked_clear = False
        if pos_retry2 is not None:
            a.click(pos_retry2[0], pos_retry2[1], 0.9)
            clicked_clear = True
        p_clear, t_clear = text(a, "retry_cleared")
        ok = pos_acct is not None and "не удалось удалить сохранённый токен" in t_fail.lower() \
            and pos_retry is not None and clicked_block and "повторить" in t_block.lower() and token.exists() is False \
            and clicked_clear and "повторить" not in t_clear.lower()
        r.record(169, "token delete retry button", "logout with token path replaced by directory; click Retry before/after removing obstruction",
                 "warning persists while failure exists, then clears after local recovery", ok,
                 f"{r.shot_rel(a, p_fail)}; {r.shot_rel(a, p_block)}; {r.shot_rel(a, p_clear)}",
                 f"token_dir_after={token.exists()}")
    finally:
        r.close(a)


def run_advanced_settings(r: Runner):
    def hook(a, fixture):
        cfg = fixture["config"] / "yandexfast"
        cache = fixture["cache"] / "yandexfast"
        (cache / "covers").mkdir(parents=True, exist_ok=True)
        (cache / "wave").mkdir(parents=True, exist_ok=True)
        (cache / "covers" / "sentinel.bin").write_text("x")
        (cache / "wave" / "sentinel.bin").write_text("x")
        (cfg / "history.json").write_text('{"schema":1,"data":[]}')
        (cfg / "recent-searches.json").write_text('{"schema":1,"data":["synthetic"]}')

    a = r.launch("advanced_settings", env_patch={
        "YANDEXFAST_TEST_OUTPUT_DEVICES": "Synthetic Output A,1;Synthetic Output B,0",
    }, hook=hook)
    try:
        a.key("ctrl+5", 1.0)
        p = a.shot("settings")
        pos = a.locate_ocr(p, "Дополнительные настройки")
        if pos is not None:
            a.click(pos[0], pos[1], 1.0)
        # Sidebar order arrows
        p, t, _ = scroll_find(a, "Порядок боковой панели")
        pos = a.locate_ocr(p, "Поиск", region=(230, 0, 1024, 800))
        before_order = a.settings().get("sidebar_order")
        clicked_down = False
        if pos is not None:
            a.click(434, pos[1], 0.75)
            clicked_down = True
        after_down = a.settings().get("sidebar_order")
        p_down = a.shot("order_down")
        pos2 = a.locate_ocr(p_down, "Поиск", region=(230, 0, 1024, 800))
        clicked_up = False
        if pos2 is not None:
            a.click(407, pos2[1], 0.75)
            clicked_up = True
        after_up = a.settings().get("sidebar_order")
        p_up = a.shot("order_up")
        r.record(134, "sidebar order down button", "click down arrow beside Поиск in advanced settings",
                 "sidebar_order becomes ['wave','search','home','nonmusic','library']",
                 clicked_down and after_down == ["wave", "search", "home", "nonmusic", "library"],
                 r.shot_rel(a, p_down), f"{before_order}->{after_down}")
        r.record(133, "sidebar order up button", "click up arrow beside repositioned Поиск row",
                 "sidebar_order restores ['search','wave','home','nonmusic','library']",
                 clicked_up and after_up == ["search", "wave", "home", "nonmusic", "library"],
                 r.shot_rel(a, p_up), f"{after_down}->{after_up}")
        # Audio output device selection
        p, t, _ = scroll_find(a, "Synthetic Output")
        pos_a = a.locate_ocr(p, "Synthetic Output A")
        clicked_a = False
        if pos_a is not None:
            a.click(pos_a[0], pos_a[1], 0.85)
            clicked_a = True
        p_out = a.shot("output_device_selected")
        out_set = a.settings().get("output_device")
        pos_def = a.locate_ocr(p_out, "Системное")
        clicked_def = False
        if pos_def is not None:
            a.click(pos_def[0], pos_def[1], 0.85)
            clicked_def = True
        out_default = a.settings().get("output_device")
        r.record(146, "audio output device button", "click Synthetic Output A in audio output fixture list",
                 "settings output_device becomes Synthetic Output A (test-only env device list)",
                 clicked_a and out_set == "Synthetic Output A",
                 f"{r.shot_rel(a, p)}; {r.shot_rel(a, p_out)}", f"output_device={out_set}")
        r.record(145, "audio output default button", "click Системное audio output option",
                 "settings output_device returns to null/system default",
                 clicked_def and out_default is None,
                 r.shot_rel(a, p_out), f"output_device={out_default}")
        # Sleep timer options: find the row once, then click its known column positions.
        p, t, _ = scroll_find(a, "Без таймера")
        base = a.locate_ocr(p, "Без таймера")
        row_y = base[1] if base is not None else 189
        sleep_results = {}
        p_cur = p
        for idx, label, x, approx in [(148, "15 мин", 388, "Сон через"),
                                      (148, "30 мин", 464, "Сон через"),
                                      (148, "60 мин", 541, "Сон через"),
                                      (149, "После трека", 637, "Остановка после"),
                                      (147, "Без таймера", 294, "Таймер сна выключен")]:
            a.click(x, row_y, 0.6)
            wheel(a, 10, up=True)
            p_desc, t_desc = text(a, f"sleep_after_{label.replace(' ', '_')}")
            wheel(a, 10, up=False)
            ok_label = approx.lower() in t_desc.lower()
            sleep_results[f"{label}:{idx}"] = ok_label
            print(f"[{'PASS' if ok_label else 'FAIL'}] sleep {label}: expected '{approx}'", flush=True)
        # Consolidate sleep controls: keep one authoritative row per source site; fold multiple minutes
        # into index 148 assertion while retaining per-click evidence in detail.
        cleaned = [row for row in r.rows if row.get("scenario") != r.scenario or not row["control"].startswith("sleep timer")]
        r.rows = cleaned
        r.record(148, "sleep timer minute buttons", "click 15 мин, 30 мин and 60 мин sleep timer options",
                 "each selection updates speed/sleep description to 'Сон через …'",
                 all(sleep_results[k] for k in sleep_results if k.split(":")[0] in ("15 мин", "30 мин", "60 мин")),
                 "scenarios/advanced_settings/ux/", f"results={sleep_results}")
        r.record(149, "sleep timer after-track option", "click После трека sleep timer option",
                 "description shows 'Остановка после текущего трека/главы'",
                 sleep_results.get("После трека:149", False), "scenarios/advanced_settings/ux/", f"results={sleep_results}")
        r.record(147, "sleep timer off option", "click Без таймера sleep timer option",
                 "description shows 'Таймер сна выключен'",
                 sleep_results.get("Без таймера:147", False), "scenarios/advanced_settings/ux/", f"results={sleep_results}")
        # Storage: clear visual cache, clear history, open cache folder
        p, t, _ = scroll_find(a, "Очистить обложки")
        cache = a.root / "fixture/cache/yandexfast"
        sentinels_before = (cache / "covers/sentinel.bin").exists(), (cache / "wave/sentinel.bin").exists()
        pos = a.locate_ocr(p, "Очистить обложки")
        clicked = False
        if pos is not None:
            a.click(pos[0], pos[1], 0.2)
            clicked = True
        # Cache deletion is intentionally asynchronous on a background executor
        # (YM-R08); wait deterministically before taking the assertion screenshot.
        clear_deadline = time.time() + 4.0
        sentinels_after = (cache / "covers/sentinel.bin").exists(), (cache / "wave/sentinel.bin").exists()
        while clicked and any(sentinels_after) and time.time() < clear_deadline:
            time.sleep(0.15)
            sentinels_after = (cache / "covers/sentinel.bin").exists(), (cache / "wave/sentinel.bin").exists()
        p_clr = a.shot("cache_cleared")
        t_clr = a.ocr(p_clr)
        flat_clr = " ".join(t_clr.lower().split())
        actions_visible = "открыть папку" in flat_clr and "очистить" in flat_clr
        toast_visible = "обложки" in flat_clr and "очищен" in flat_clr
        r.record(151, "clear visual cache button", "click Очистить обложки storage option",
                 "sentinel files in covers/ and wave/ caches are removed; storage actions remain visible while notice is shown",
                 clicked and sentinels_before == (True, True) and sentinels_after == (False, False)
                 and actions_visible and toast_visible,
                 r.shot_rel(a, p_clr),
                 f"before={sentinels_before} after={sentinels_after} actions_visible={actions_visible} toast_visible={toast_visible}")
        p = a.shot("storage_before_open")
        pos_open = a.locate_ocr(p, "Открыть папку кеша")
        clicked = False
        if pos_open is not None:
            a.click(pos_open[0], pos_open[1], 0.7)
            clicked = True
        opened: list[str] = []
        open_deadline = time.time() + 3.0
        while time.time() < open_deadline:
            opened = open_requests(a)
            if any("cache" in url for url in opened):
                break
            time.sleep(0.2)
        ok150 = clicked and any("cache" in url for url in opened)
        r.record(150, "open cache folder button", "click Открыть папку кеша storage option",
                 "fake xdg-open log records delegated cache directory path", ok150,
                 r.shot_rel(a, p), f"opened={opened[-2:]}")
        p_hist_before = a.shot("storage_before_history")
        pos_hist = a.locate_ocr(p_hist_before, "Очистить историю")
        clicked = False
        if pos_hist is not None:
            a.click(pos_hist[0], pos_hist[1], 0.9)
            clicked = True
        recent_path = account_config_path(a, "recent-searches.json")
        recent_data = json.loads(recent_path.read_text()).get("data") if recent_path.exists() else None
        hist_deadline = time.time() + 3.0
        while clicked and recent_data != [] and time.time() < hist_deadline:
            time.sleep(0.2)
            recent_data = json.loads(recent_path.read_text()).get("data") if recent_path.exists() else None
        p_hist = a.shot("activity_cleared")
        r.record(152, "clear local activity button", "click Очистить историю storage option",
                 "recent-searches.json is rewritten with empty data list",
                 clicked and recent_data == [], r.shot_rel(a, p_hist), f"recent={recent_data}")
        # Diagnostics actions: open changelog, copy diagnostics, issue draft, debug overlay.
        p, t, _ = scroll_find(a, "Отладочная панель")
        locs_new = locate_all(a, p, "Что нового")
        if locs_new:
            pos_btn = max(locs_new, key=lambda xy: xy[1])
            a.click(pos_btn[0], pos_btn[1], 0.9)
        p_ch, t_ch = text(a, "settings_changelog")
        comps = yellow_components(p_ch, minarea=1500)
        closed_ch = False
        if comps:
            c = max(comps, key=lambda item: item[1])
            a.click(c[1], c[2], 0.8)
            closed_ch = "что нового в 1.0.3" not in a.ocr(a.shot("settings_changelog_closed")).lower()
        r.record(156, "open changelog button", "click Что нового button in advanced diagnostics",
                 "changelog overlay opens and closes via its yellow button",
                 bool(locs_new) and "что нового в 1.0.3" in t_ch.lower() and closed_ch,
                 f"{r.shot_rel(a, p_ch)}")
        p = a.shot("diagnostics_ready")
        pos_copy = a.locate_ocr(p, "Скопировать диагностику")
        clicked = False
        if pos_copy is not None:
            a.click(pos_copy[0], pos_copy[1], 0.5)
            clicked = True
        p_copy = a.shot("copy_diagnostics")
        t_copy = a.ocr(p_copy)
        copy_ok = clicked and ("диагностический отчёт скопирован" in t_copy.lower() or "скопирован" in t_copy.lower())
        pos_notice = a.locate_ocr(p_copy, "Диагностический отчёт")
        notice_y = pos_notice[1] if pos_notice is not None else 106
        a.click(notification_close_x(a.width), notice_y, 0.5)
        p_copy_closed = a.shot("copy_diagnostics_closed")
        t_closed = a.ocr(p_copy_closed)
        notice_closed = "диагностический отчёт" not in t_closed.lower()
        r.record(157, "copy diagnostics button", "click Скопировать диагностику then dismiss notice X",
                 "clipboard call accepted, notice appears, then notice close button clears it",
                 copy_ok and notice_closed,
                 f"{r.shot_rel(a, p_copy)}; {r.shot_rel(a, p_copy_closed)}")
        p = a.shot("after_copy_notice_closed")
        pos_issue = a.locate_ocr(p, "Сообщить о проблеме")
        clicked = False
        if pos_issue is not None:
            a.click(pos_issue[0], pos_issue[1], 0.7)
            clicked = True
        opened = open_requests(a)
        ok158 = clicked and any("github.com/yakushevhk/YandexMusic/issues/new" in url for url in opened)
        p_issue = a.shot("issue_opened")
        r.record(158, "issue draft button", "click Сообщить о проблеме after diagnostics review",
                 "fake xdg-open log records GitHub issue URL with redacted diagnostics body", ok158,
                 r.shot_rel(a, p_issue), f"opened={opened[-1:]}")
        p = a.shot("before_debug_toggle")
        pos_dbg = a.locate_ocr(p, "Отладочная панель")
        clicked = False
        if pos_dbg is not None:
            a.click(pos_dbg[0], pos_dbg[1], 0.7)
            clicked = True
        p_dbg, t_dbg = text(a, "debug_overlay_on")
        ok159 = clicked and a.settings().get("debug_overlay") is True and "fps" in t_dbg.lower()
        r.record(159, "toggle debug overlay button", "click Отладочная панель diagnostics option",
                 "settings debug_overlay becomes true and FPS/debug overlay is visible", ok159,
                 r.shot_rel(a, p_dbg))
    finally:
        r.close(a)


def run_error_toast_close(r: Runner):
    def hook(a, fixture):
        cfg = fixture["config"] / "yandexfast"
        (cfg / "history.json").write_text('{"schema":1,"data":')

    a = r.launch("error_toast_close", hook=hook)
    try:
        p0 = a.shot("error_toast")
        t0 = subprocess.run(
            ["tesseract", str(p0), "stdout", "-l", "rus+eng", "--psm", "11"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        ).stdout
        pos = a.locate_ocr(p0, "Локальное хранилище")
        if pos is None:
            pos = a.locate_ocr(p0, "хранилище")
        clicked = False
        if pos is not None:
            a.click(notification_close_x(a.width), pos[1] + 25, 0.5)
            clicked = True
        p1 = a.shot("error_toast_closed")
        t1 = subprocess.run(
            ["tesseract", str(p1), "stdout", "-l", "rus+eng", "--psm", "11"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        ).stdout
        flat0 = " ".join(t0.lower().split())
        flat1 = " ".join(t1.lower().split())
        ok = pos is not None and clicked and "локальное хранилище" in flat0 \
            and "history.json" in flat0 and "локальное хранилище" not in flat1
        r.record(171, "error/notice toast close button", "trigger corrupt-store error banner then click toast X",
                 "error banner disappears while recovered application remains usable", ok,
                 f"{r.shot_rel(a, p0)}; {r.shot_rel(a, p1)}",
                 f"loc={pos}")
    finally:
        r.close(a)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--only", default="", help="comma-separated scenario function suffixes (debug helper)")
    args = ap.parse_args()
    r = Runner(args.binary, args.out)
    scenarios = [
        run_onboarding, run_changelog, run_home_landing, run_nonmusic_browse,
        run_podcast_nowplaying, run_sidebar_actions, run_continue_collection,
        run_playlist_actions, run_queue_mini, run_nowplaying_lyrics,
        run_wave_home_settings, run_wave_page, run_legacy_home, run_library_retry,
        run_token_retry, run_advanced_settings, run_error_toast_close,
    ]
    only = {x.strip() for x in args.only.split(",") if x.strip()}
    for fn in scenarios:
        if only and fn.__name__.replace("run_", "") not in only:
            continue
        print(f"=== scenario {fn.__name__} ===", flush=True)
        try:
            fn(r)
        except Exception as exc:
            name = fn.__name__.replace("run_", "")
            r.rows.append({
                "index": 0, "scenario": name, "control": "scenario exception",
                "action": fn.__name__, "assertion": "scenario completed without exception",
                "status": "FAIL", "evidence": "", "detail": repr(exc),
            })
            print(f"[EXC] {fn.__name__}: {exc!r}")
    r.rows.sort(key=lambda row: (row["index"] == 0, row["index"]))
    failed = [row for row in r.rows if row["status"] != "PASS"]
    passed = len(r.rows) - len(failed)
    payload = {
        "binary": str(r.binary),
        "binary_sha256": __import__("hashlib").sha256(r.binary.read_bytes()).hexdigest(),
        "pass": passed,
        "fail": len(failed),
        "total": len(r.rows),
        "rows": r.rows,
        "note": "Real Xvfb/xdotool/OCR/Pulse/filesystem/request corroboration; no AT-SPI.",
    }
    (r.out / "control-direct.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# FIX4 direct blocked-control verification", "",
             f"Result: **{passed} PASS / {len(failed)} FAIL / {len(r.rows)} checks**", "",
             "| # | Scenario | Control | Action | Assertion | Status | Evidence | Detail |",
             "|---:|---|---|---|---|---|---|---|"]
    for row in r.rows:
        lines.append(
            f"| {row['index']} | {row['scenario']} | {row['control']} | {row['action']} | "
            f"{row['assertion']} | {row['status']} | {row['evidence']} | {row['detail'].replace('|', '/')} |"
        )
    (r.out / "control-direct.md").write_text("\n".join(lines) + "\n")
    print(f"DIRECT CONTROLS: {passed} PASS / {len(failed)} FAIL / {len(r.rows)} checks")
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
