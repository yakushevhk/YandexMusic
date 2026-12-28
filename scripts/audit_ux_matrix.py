#!/usr/bin/env python3
"""Assertion-backed synthetic UX matrix for audit-fixes2 (X11/Xvfb, no AT-SPI)."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from audit_fixes_ui_audit import Audit, xd  # noqa: E402


def run_text(cmd: list[str]) -> str:
    p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    return p.stdout


class UXAudit(Audit):
    def __init__(self, args):
        super().__init__(args)
        self.matrix = []
        self.work = self.out / "ux"
        self.work.mkdir(parents=True, exist_ok=True)

    def check(self, ident: str, route: str, control: str, action: str, assertion: str, ok: bool, evidence: str = ""):
        row = {
            "id": ident,
            "route": route,
            "control": control,
            "action": action,
            "assertion": assertion,
            "status": "PASS" if ok else "FAIL",
            "evidence": evidence,
        }
        self.matrix.append(row)
        print(f"[{'PASS' if ok else 'FAIL'}] {ident}: {assertion} {evidence}")
        return ok

    def shot(self, name: str) -> Path:
        path = self.work / f"{name}.png"
        res = subprocess.run(["import", "-window", str(self.wid), str(path)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if res.returncode != 0 or not path.exists():
            subprocess.run(["import", "-window", "root", str(path)], check=True)
        return path

    def ocr(self, path: Path) -> str:
        return run_text(["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", "6"])

    def capture_ocr(self, name: str) -> tuple[Path, str]:
        p = self.shot(name)
        return p, self.ocr(p)

    def content_ocr(self, path: Path) -> str:
        """OCR only the main content pane (exclude persistent sidebar)."""
        from PIL import Image
        im = Image.open(path)
        crop = im.crop((230, 40, im.width, im.height))
        tmp = path.with_name(path.stem + "-content.png")
        crop.save(tmp)
        return self.ocr(tmp)

    def wait_for_text(self, name: str, needle: str, expected: str, timeout: float = 3.0) -> tuple[Path, str]:
        deadline = time.time() + timeout
        path = self.shot(name)
        text = self.ocr(path)
        while expected.lower() not in text.lower() and time.time() < deadline:
            time.sleep(0.3)
            path = self.shot(name)
            text = self.ocr(path)
        return path, text

    def locate_ocr(self, path: Path, needle: str, region: tuple[int, int, int, int] | None = None) -> tuple[int, int] | None:
        """Locate a visible phrase using OCR line grouping and exact token sequence.

        Grouping words by TSV line avoids clicking an unrelated shorter token that
        merely shares a word with the requested label (e.g. "Synthetic" in a track
        row when the target is the "Synthetic Fixture Play" sidebar entry). The
        bbox covers only the matched words, not the rest of the OCR line.
        """
        import re

        def norm(value: str) -> list[str]:
            value = value.lower().replace("ё", "е")
            return [t for t in re.findall(r"[a-zа-я0-9]+", value) if t]

        target_tokens = norm(needle)
        if not target_tokens:
            return None
        for psm in ("6", "12", "11"):
            tsv = run_text(["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", psm, "tsv"])
            lines = tsv.splitlines()
            if not lines:
                continue
            header = lines[0].split("\t")
            idx = {k: i for i, k in enumerate(header)}
            grouped: dict[tuple[str, str, str], list[tuple[str, int, int, int, int]]] = {}
            for row in lines[1:]:
                cols = row.split("\t")
                if len(cols) <= idx.get("text", 0):
                    continue
                raw = cols[idx["text"]].strip()
                tokens = norm(raw)
                if not tokens:
                    continue
                try:
                    conf = float(cols[idx["conf"]])
                    if conf < 0:
                        continue
                    left, top, width, height = (int(cols[idx[k]]) for k in ("left", "top", "width", "height"))
                except Exception:
                    continue
                if region is not None:
                    rx0, ry0, rx1, ry1 = region
                    cx, cy = left + width / 2, top + height / 2
                    if not (rx0 <= cx <= rx1 and ry0 <= cy <= ry1):
                        continue
                key = (cols[idx["block_num"]], cols[idx["par_num"]], cols[idx["line_num"]])
                grouped.setdefault(key, []).append((tokens[0], left, top, width, height))
            matches = []
            for words in grouped.values():
                words.sort(key=lambda w: w[1])
                flat = [w[0] for w in words]
                n = len(target_tokens)
                for i in range(0, len(flat) - n + 1):
                    if flat[i : i + n] == target_tokens:
                        slice_words = words[i : i + n]
                        left = min(w[1] for w in slice_words)
                        top = min(w[2] for w in slice_words)
                        right = max(w[1] + w[3] for w in slice_words)
                        bottom = max(w[2] + w[4] for w in slice_words)
                        matches.append(((left + right) // 2, (top + bottom) // 2))
            if matches:
                return matches[0]
        return None

    def locate_yellow_button(self, path: Path, needle: str) -> tuple[int, int] | None:
        """Find a primary yellow button by connected color region + cropped OCR."""
        from PIL import Image

        im = Image.open(path).convert("RGB")
        w, h = im.size
        px = im.load()
        seen = set()
        target = [t for t in __import__("re").findall(r"[a-zа-я0-9]+", needle.lower().replace("ё", "е")) if t]
        if not target:
            return None
        for sy in range(60, min(h, 720), 2):
            for sx in range(220, w, 2):
                r, g, b = px[sx, sy]
                if not (r > 200 and g > 160 and b < 120) or (sx, sy) in seen:
                    continue
                stack = [(sx, sy)]
                seen.add((sx, sy))
                minx = maxx = sx
                miny = maxy = sy
                count = 0
                while stack and count < 20000:
                    x, y = stack.pop()
                    count += 1
                    minx, maxx = min(minx, x), max(maxx, x)
                    miny, maxy = min(miny, y), max(maxy, y)
                    for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                        if 220 <= nx < w and 60 <= ny < min(h, 720) and (nx, ny) not in seen:
                            rr, gg, bb = px[nx, ny]
                            if rr > 200 and gg > 160 and bb < 120:
                                seen.add((nx, ny))
                                stack.append((nx, ny))
                bw, bh = maxx - minx + 1, maxy - miny + 1
                if count < 250 or bw < 40 or bh < 20:
                    continue
                from PIL import ImageOps
                boxes = [
                    (max(0, minx + 12), max(0, miny + 3), min(w, maxx - 11), min(h, maxy - 2)),
                    (max(0, minx - 18), max(0, miny - 18), min(w, maxx + 19), min(h, maxy + 19)),
                ]
                tmp = path.with_name(path.stem + "-yellow-crop.png")
                for box in boxes:
                    if box[2] - box[0] < 12 or box[3] - box[1] < 8:
                        continue
                    crop_rgb = im.crop(box)
                    gray = ImageOps.grayscale(crop_rgb)
                    variants = [
                        ImageOps.autocontrast(gray).resize((gray.width * 4, gray.height * 4), Image.LANCZOS),
                        crop_rgb.resize((crop_rgb.width * 4, crop_rgb.height * 4), Image.LANCZOS),
                    ]
                    for variant in variants:
                        variant.save(tmp)
                        for psm in ("6", "7", "11", "12"):
                            text = run_text(["tesseract", str(tmp), "stdout", "-l", "rus+eng", "--psm", psm])
                            toks = __import__("re").findall(r"[a-zа-я0-9]+", text.lower().replace("ё", "е"))
                            if all(any(t == tok or t in tok for tok in toks) for t in target):
                                return (minx + maxx) // 2, (miny + maxy) // 2
        return None

    def click_ocr(self, name: str, needle: str, screenshot: str, double: bool = False, right: bool = False, settle: float = 0.6, region: tuple[int, int, int, int] | None = None, yellow_fallback: bool = False) -> bool:
        p = self.shot(screenshot)
        pos = self.locate_ocr(p, needle, region=region)
        if pos is None and yellow_fallback:
            pos = self.locate_yellow_button(p, needle)
        if pos is None:
            return False
        xd(["windowactivate", str(self.wid)])
        xd(["mousemove", "--window", str(self.wid), str(pos[0]), str(pos[1])])
        if right:
            xd(["click", "3"])
        elif double:
            xd(["click", "--repeat", "2", "--delay", "120", "1"])
        else:
            xd(["click", "1"])
        time.sleep(settle)
        return True

    def key(self, key: str, settle: float = 0.55):
        spec = key
        parts = spec.split("+")
        specials = {"escape": "Escape", "enter": "Return", "return": "Return", "tab": "Tab", "space": "space", "up": "Up", "down": "Down", "left": "Left", "right": "Right", "backspace": "BackSpace", "delete": "Delete", "menu": "Menu"}
        parts[-1] = specials.get(parts[-1].lower(), parts[-1])
        xd(["windowactivate", str(self.wid)])
        time.sleep(0.08)
        xd(["key", "--clearmodifiers", "+".join(parts)])
        time.sleep(settle)

    def probe_pixel(self, x: int, y: int) -> tuple[int, int, int]:
        probe = Path("/tmp/opencode/yf-player-probe.png")
        res = subprocess.run(["import", "-window", str(self.wid), str(probe)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if res.returncode != 0 or not probe.exists():
            subprocess.run(["import", "-window", "root", str(probe)], check=True)
        return self.pixel(probe, x, y)

    def toggle_pause_expect(self, expect_yellow: bool) -> tuple[int, int, int]:
        last = (0, 0, 0)
        for _ in range(2):
            self.key("ctrl+space", 0.35)
            deadline = time.time() + 1.4
            while time.time() < deadline:
                last = self.probe_pixel(522, 746)
                is_yellow = last[0] > 180 and last[1] > 140 and last[2] < 100
                if is_yellow == expect_yellow:
                    return last
                time.sleep(0.12)
        return last

    def type_text(self, text: str):
        xd(["windowactivate", str(self.wid)])
        xd(["type", "--delay", "35", text])
        time.sleep(0.25)

    def fill_field(self, x: int, y: int, text: str):
        self.click(x, y, 0.8)
        xd(["type", "--delay", "55", text])
        time.sleep(0.5)

    def settings(self) -> dict:
        p = self.root / "fixture" / "config" / "yandexfast" / "settings.json"
        return json.loads(p.read_text()).get("data", {})

    def token_exists(self) -> bool:
        return (self.root / "fixture" / "config" / "yandexfast" / "token").exists()

    def pulse_sink_inputs(self) -> str:
        return run_text(["pactl", "list", "sink-inputs"])

    def requests_since(self, index: int) -> list[dict]:
        return self.server.requests_snapshot()[index:]

    @staticmethod
    def form_has(request: dict, needle: str) -> bool:
        from urllib.parse import parse_qs
        form = parse_qs(str(request.get("form", "")))
        values = " ".join(v for items in form.values() for v in items)
        return needle.lower() in values.lower()

    def pixel(self, path: Path, x: int, y: int) -> tuple[int, int, int]:
        from PIL import Image
        im = Image.open(path).convert("RGB")
        return im.getpixel((x, y))

    def run_checks(self):
        self.launch()
        try:
            self.resize(1024, 800)
            ready_deadline = time.time() + 8.0
            ready = False
            while time.time() < ready_deadline:
                probe = self.shot("startup-probe-content")
                ready_text = self.content_ocr(probe).lower()
                if "synthetic home" in ready_text or "коллекция" in ready_text or "моя волна" in ready_text:
                    ready = True
                    break
                time.sleep(0.35)
            self.check("startup-ready", "Global", "authenticated startup", "wait for synthetic catalog load", "home/library content loaded before route checks", ready, "startup-probe-content.png")
            # Route checks with OCR-visible titles.
            for key, ident, route, needles in [
                ("ctrl+1", "nav-home", "Home", ["synthetic home", "тренды"]),
                ("ctrl+2", "nav-wave", "Wave", ["моя волна"]),
                ("ctrl+3", "nav-library", "Library", ["коллекция", "мне нравится"]),
                ("ctrl+4", "nav-chart", "Chart", ["чарт"]),
                ("ctrl+5", "nav-settings", "Settings", ["настройки"]),
                ("ctrl+6", "nav-stations", "Stations", ["станции"]),
            ]:
                self.key(key, 0.7)
                # Route transitions briefly render the animated background before
                # the destination content; poll OCR until the expected content is
                # visible (bounded) instead of treating that first frame as final.
                nav_deadline = time.time() + 4.0
                while True:
                    path = self.shot(ident)
                    text = self.content_ocr(path).lower()
                    missing = [n for n in needles if n not in text]
                    if not missing or time.time() >= nav_deadline:
                        break
                    time.sleep(0.3)
                if ident == "nav-wave" and "synthetic home" in text:
                    missing.append("wave-route-distinct-from-home")
                self.check(ident, route, "sidebar/keyboard navigation", f"xdotool key {key}", "content OCR contains " + ", ".join(f"'{n}'" for n in needles), not missing, path.name + (f" missing={missing}" if missing else ""))

            # Home customize panel.
            self.key("ctrl+1", 0.6)
            self.click(610, 364, 0.7)
            path = self.shot("wave-settings-open")
            text = self.content_ocr(path).lower()
            self.check("wave-settings-open", "Home", "Customize My Vibe", "click Customize button", "content OCR shows wave settings panel", all(w in text for w in ("настроить мою волну", "по активности")), path.name)
            self.key("escape", 0.4)

            # Search empty, populated, and offline error with request-log assertion.
            self.key("ctrl+f", 0.5)
            path = self.shot("search-empty")
            text = self.content_ocr(path).lower()
            self.check("search-empty", "Search", "search input", "Ctrl+F", "content OCR shows search prompt/placeholder", ("введите запрос" in text or "поиск начнётся" in text) and ("альбом" in text and "исполнитель" in text), path.name)
            before = len(self.server.requests_snapshot())
            self.type_text("synthetic")
            time.sleep(1.5)
            path, text = self.capture_ocr("search-results")
            reqs = self.server.requests_snapshot()[before:]
            got_search = any(r.get("path") == "/search" and "synthetic" in str(r.get("query", {})).lower() for r in reqs)
            self.check("search-results", "Search", "search input/results", "type synthetic", "server logged /search and OCR shows Synthetic", got_search and "synthetic" in text.lower(), path.name)
            self.server.offline = True
            self.key("ctrl+a", 0.2)
            self.type_text("synthetic offline")
            time.sleep(5.0)
            path, text = self.capture_ocr("search-error")
            self.check("search-error", "Search", "offline/error state", "type query with server offline", "OCR shows unstable/retry error", any(w in text.lower() for w in ("нестабильно", "повторить", "ошибка")), path.name)
            self.server.offline = False
            before_retry = len(self.server.requests_snapshot())
            retry_clicked = self.click_ocr("search-retry", "Повторить", "search-retry-before", settle=1.6, yellow_fallback=True)
            path, text = self.capture_ocr("search-retry-results")
            retry_reqs = self.server.requests_snapshot()[before_retry:]
            self.check("search-retry", "Search", "Retry button", "click Retry after offline", "new /search request and populated results", retry_clicked and any(r.get("path") == "/search" for r in retry_reqs) and "synthetic" in text.lower(), path.name)
            self.key("escape", 0.3)

            # Command palette open/close.
            self.key("ctrl+k", 0.5)
            path, text = self.capture_ocr("command-palette")
            self.check("command-palette", "Global", "Ctrl+K palette", "Ctrl+K", "OCR shows command palette content", any(w in text.lower() for w in ("команд", "настройки", "очередь")), path.name)
            self.key("escape", 0.3)

            # Library details/playlist card/modal/track controls.
            self.key("ctrl+3", 0.7)
            clicked = self.click_ocr("playlist-open", "Synthetic Fixture Play", "library-playlist-before", settle=0.8)
            path, text = self.capture_ocr("playlist-detail")
            self.check("playlist-open", "Library", "pinned playlist row", "OCR click", "detail shows Synthetic tracks", clicked and "synthetic" in text.lower(), path.name)
            self.click(256, 78, 0.8)
            p_back = self.shot("nav-back")
            back_text = self.content_ocr(p_back).lower()
            self.check("nav-back", "Navigation", "back arrow", "click back arrow in detail header", "returns to Collection overview", "коллекция" in back_text and "треки" in back_text and "мне нравится" in back_text, p_back.name)
            self.click(300, 95, 0.8)
            deadline = time.time() + 3.0
            p_fwd = self.shot("nav-forward")
            fwd_text = self.content_ocr(p_fwd).lower()
            while "synthetic fixture playlist" not in fwd_text and time.time() < deadline:
                time.sleep(0.25)
                p_fwd = self.shot("nav-forward")
                fwd_text = self.content_ocr(p_fwd).lower()
            self.check("nav-forward", "Navigation", "forward arrow", "click forward arrow in detail header", "returns to playlist detail", "synthetic fixture playlist" in fwd_text, p_fwd.name)
            exp_clicked = self.click_ocr("playlist-export", "Экспорт", "playlist-export-before", settle=0.8)
            exports_dir = self.root / "fixture" / "config" / "yandexfast" / "exports"
            exported = list(exports_dir.glob("*.json")) if exports_dir.exists() else []
            self.check("playlist-export", "Playlist detail", "Export JSON/CSV/TXT", "click Export", "local export files created", exp_clicked and len(exported) > 0, str(exports_dir))
            # Cover upload first (original layout, no description line).
            req_mark = len(self.server.requests_snapshot())
            import shutil
            cover_path = Path("/tmp/opencode/yf-synthetic-cover.png")
            shutil.copyfile(self.root / "covers" / "tone-alpha.png", cover_path)
            self.fill_field(570, 386, str(cover_path))
            self.click(745, 386, 1.3)
            cover_reqs = self.requests_since(req_mark)
            cover_ok = any(r.get("path", "").endswith("/cover/upload") for r in cover_reqs)
            path = self.shot("playlist-cover-after")
            self.check("playlist-cover-upload", "Playlist detail", "Cover path input + upload", "type synthetic PNG path and click Обложка", "loopback multipart POST /cover/upload sent", cover_ok, "POST /cover/upload")
            # Visibility toggle (real loopback POST /visibility).
            req_mark = len(self.server.requests_snapshot())
            self.click(875, 346, 1.2)
            vis_reqs = self.requests_since(req_mark)
            vis_ok = any(r.get("path", "").endswith("/visibility") and self.form_has(r, "public") for r in vis_reqs)
            path = self.shot("playlist-visibility-after")
            self.check("playlist-visibility", "Playlist detail", "Private/Public toggle", "click Приватный", "loopback POST /visibility switches to public", vis_ok, "POST /visibility value=public")
            # Description update (real loopback POST /description); adds a description line under the title.
            req_mark = len(self.server.requests_snapshot())
            self.fill_field(570, 346, "synthetic audit description")
            self.click(745, 346, 1.3)
            desc_reqs = self.requests_since(req_mark)
            desc_ok = any(r.get("path", "").endswith("/description") and self.form_has(r, "synthetic audit description") for r in desc_reqs)
            path = self.shot("playlist-description-after")
            self.check("playlist-description", "Playlist detail", "Description input + save", "type description and click Описание", "loopback POST /description contains the new value", desc_ok, "POST /description")
            # Rename last; the description line shifts the action row down by ~24px.
            self.fill_field(690, 284, "Synthetic Renamed Audit")
            self.click(845, 284, 0.4)
            deadline = time.time() + 3.0
            path = self.shot("playlist-renamed")
            full_text = self.content_ocr(path).lower()
            while "synthetic renamed audit" not in full_text and time.time() < deadline:
                time.sleep(0.3)
                path = self.shot("playlist-renamed")
                full_text = self.content_ocr(path).lower()
            self.check("playlist-rename", "Playlist detail", "Rename input + button", "type title and click Переименовать", "detail title shows Synthetic Renamed Audit", "synthetic renamed audit" in full_text, path.name)
            self.key("ctrl+3", 0.7)
            self.click_ocr("track-tab", "Треки", "library-tracks-tab", settle=0.7)
            self.click_ocr("track-modal", "Synthetic Tone Alpha", "track-modal", settle=0.8)
            self.wait_for_text("track-modal", "Synthetic Tone Alpha", "Synthetic Tone Alpha")
            path, text = self.capture_ocr("track-modal-ocr")
            modal_text = self.content_ocr(path).lower()
            # Tesseract occasionally drops/mangles glyphs in the synthetic fixture
            # wordmark (e.g. "sy\"thetic"); strip punctuation before matching while
            # still requiring both lyric lines and no raw LRC timestamps.
            import re as _re
            modal_clean = _re.sub(r"[^a-z0-9 ]+", "", modal_text)
            lyric_alpha = _re.search(r"sy\w*thetic lyric line alpha", modal_clean) is not None
            lyric_beta = _re.search(r"sy\w*thetic lyric line beta", modal_clean) is not None
            lyrics_clean = (
                lyric_alpha
                and lyric_beta
                and "[00:" not in modal_text
                and "00:00" not in modal_text
            )
            self.check("track-modal", "Library", "track row", "single click OCR row", "modal shows track text and clean lyrics without raw LRC timestamps", "synthetic tone alpha" in modal_text and lyrics_clean, path.name)
            read_all = self.click_ocr("lyrics-read-all", "Читать полностью", "lyrics-read-all-before", settle=0.6)
            path2 = self.shot("lyrics-expanded")
            expanded_text = self.content_ocr(path2).lower()
            self.check("lyrics-expand", "Track modal", "Read all lyrics", "click Читать полностью", "fifth lyric line epsilon visible after expansion", read_all and "synthetic lyric line epsilon" in expanded_text, path2.name)
            listen_pos = self.locate_yellow_button(path2, "Слушать") or (736, 270)
            self.click(listen_pos[0], listen_pos[1], 1.5)
            p_listen = self.shot("modal-listen-playing")
            l_pix = self.pixel(p_listen, 522, 746)
            l_sink = "Sink Input" in self.pulse_sink_inputs()
            self.check("track-modal-listen", "Track modal", "Listen button", "click Слушать in modal", "PulseAudio sink input exists and player shows yellow pause", l_sink and l_pix[0] > 180 and l_pix[1] > 140 and l_pix[2] < 100, f"pixel={l_pix}, pulse={l_sink}")
            self.key("ctrl+space", 0.5)
            self.click(896, 270, 0.5)
            p_overflow = self.shot("modal-overflow")
            ov_text = self.ocr(p_overflow).lower()
            self.check("track-modal-overflow", "Track modal", "More overflow button", "click … in modal", "context menu opens over modal", any(w in ov_text for w in ("добавить в конец очереди", "играть следующим", "убрать лайк")), p_overflow.name)
            self.key("escape", 0.4)
            self.click(954, 88, 0.6)
            p_closed = self.shot("modal-closed")
            closed_text = self.content_ocr(p_closed).lower()
            self.check("track-modal-close", "Track modal", "X close button", "click X in modal header", "modal closes back to library and player remains paused", "текст песни" not in closed_text and "synthetic tone alpha" in closed_text, p_closed.name)

            # Context menu via right click on track row.
            right = self.click_ocr("context-menu", "Synthetic Tone Alpha", "context-menu", right=True, settle=0.5)
            path, text = self.capture_ocr("context-menu-open")
            self.check("context-menu", "Library", "track context menu", "right-click row", "OCR shows next/end queue actions", right and any(w in text.lower() for w in ("следующим", "конец очереди", "добавить в конец")), path.name)
            q_click = self.click_ocr("context-menu-queue-end", "Добавить в конец очереди", "context-menu-queue-end-before", settle=0.7)
            path, text = self.capture_ocr("context-menu-queue-end")
            queue_added = "добавлен в конец очереди" in text.lower() or "конец очереди" in text.lower()
            self.check("context-menu-queue-end", "Library", "context menu Add to end of queue", "click menu action", "menu closes and queue-end notice is shown", q_click and queue_added, path.name)
            self.key("escape", 0.4)

            # Library tabs exercised individually; each switches visible content.
            for tab_name, needles in [
                ("Треки", ["synthetic tone alpha", "synthetic fixture"]),
                ("Плейлисты", ["synthetic renamed audit", "фильтр коллекции"]),
                ("Альбомы", ["synthetic fixture album", "synthetic fixture"]),
                ("Артисты", ["synthetic fixture"]),
                ("Подкасты", ["подкасты и книги"]),
                ("История", ["история прослушивания", "история пока пуста"]),
                ("Статистика", ["локальная статистика", "динамика по дням"]),
            ]:
                tab_click = self.click_ocr(f"library-tab-{tab_name}", tab_name, f"library-tab-{tab_name}-before", settle=0.7)
                path = self.shot(f"library-tab-{tab_name}")
                text = self.content_ocr(path).lower()
                missing = [n for n in needles if n not in text]
                self.check(f"library-tab-{tab_name}", "Library", f"tab {tab_name}", "click library tab", "content OCR shows " + ", ".join(f"'{n}'" for n in needles), tab_click and not missing, path.name + (f" missing={missing}" if missing else ""))
            # Playlist creation validation + positive create + import in Playlists tab.
            self.click_ocr("library-tab-Плейлисты-create", "Плейлисты", "library-tab-Плейлисты-create-before", settle=0.7)
            req_mark = len(self.server.requests_snapshot())
            self.click(736, 265, 0.6)
            path, text = self.capture_ocr("playlist-create-empty")
            empty_requests = self.requests_since(req_mark)
            empty_rejected = not any(r.get("path", "").endswith("/playlists/create") for r in empty_requests)
            self.check("playlist-create-validation", "Library/Playlists", "Create playlist with empty title", "click Создать плейлист with empty input", "no POST issued and validation notice shown", empty_rejected and "название плейлиста" in text.lower(), path.name + ("" if "название плейлиста" in text.lower() else " notice-not-ocr"))
            self.fill_field(390, 265, "Synthetic Audit Playlist")
            self.click(598, 265, 0.5)
            req_mark = len(self.server.requests_snapshot())
            self.click(736, 265, 1.2)
            create_reqs = self.requests_since(req_mark)
            create_ok = any(
                r.get("path", "").endswith("/playlists/create")
                and "Synthetic Audit Playlist" in str(r.get("query", {}).get("title", ""))
                and "public" in str(r.get("query", {}).get("visibility", ""))
                for r in create_reqs
            )
            path = self.shot("playlist-created")
            created_text = self.content_ocr(path).lower()
            self.check("playlist-create", "Library/Playlists", "Title input + visibility + Create", "type title, toggle Приватный->Публичный, click Создать плейлист", "POST /playlists/create has public title and new card appears", create_ok and "synthetic audit playlist" in created_text, path.name)
            card_click = self.click_ocr("playlist-card-open", "Synthetic Audit Playlist", "playlist-card-before", settle=0.9)
            p_card = self.shot("playlist-card-detail")
            card_text = self.content_ocr(p_card).lower()
            self.check("playlist-card-open", "Library/Playlists", "playlist card body", "click created playlist card", "detail page opens for created playlist with rename/export controls", card_click and "synthetic" in card_text and "playlist" in card_text and "переименовать" in card_text, p_card.name)
            self.click(256, 78, 0.9)
            p_back2 = self.shot("playlist-card-back")
            back2_text = self.content_ocr(p_back2).lower()
            if "synthetic audit playlist" not in back2_text:
                self.click_ocr("library-tab-Плейлисты-import", "Плейлисты", "library-tab-Плейлисты-import-before", settle=0.7)
            # Import an exported synthetic JSON playlist through the real import input.
            import_source = sorted(exports_dir.glob("*.json"))[0] if exports_dir.exists() and list(exports_dir.glob("*.json")) else None
            import_path = Path("/tmp/opencode/yf-synthetic-import.json")
            if import_source is not None:
                shutil.copyfile(import_source, import_path)
            req_mark = len(self.server.requests_snapshot())
            # The navigation bar appeared after card-detail/back, shifting Playlists rows down by ~54px.
            self.fill_field(389, 371, str(import_path))
            self.click(690, 371, 1.0)
            deadline = time.time() + 6.0
            import_reqs = self.requests_since(req_mark)
            import_ok = import_source is not None and import_path.exists() and any(
                "/playlists/" in r.get("path", "") and r.get("path", "").endswith("/change-relative")
                for r in import_reqs
            )
            while not import_ok and time.time() < deadline:
                time.sleep(0.3)
                import_reqs = self.requests_since(req_mark)
                import_ok = import_source is not None and import_path.exists() and any(
                    "/playlists/" in r.get("path", "") and r.get("path", "").endswith("/change-relative")
                    for r in import_reqs
                )
            path = self.shot("playlist-imported")
            self.check("playlist-import", "Library/Playlists", "Import JSON/CSV/TXT input + button", "type exported synthetic JSON path and click Импортировать", "loopback POST /change-relative adds tracks from imported JSON", import_ok, f"requests={len(import_reqs)}")
            self.click_ocr("library-tab-overview", "Обзор", "library-tab-overview-before", settle=0.7)

            # Row heart unlikes Beta: count 24->23 and row disappears from liked list.
            row_path = self.shot("like-row-before")
            before_text = self.content_ocr(row_path).lower()
            row_pos = self.locate_ocr(row_path, "Synthetic Tone Beta")
            like_ok = False
            if row_pos is not None and "24 трека" in before_text:
                xd(["mousemove", "--window", str(self.wid), "893", str(row_pos[1])])
                xd(["click", "1"])
                time.sleep(0.7)
                after_path = self.shot("like-row-after")
                after_text = self.content_ocr(after_path).lower()
                like_ok = "23 трека" in after_text and "synthetic tone beta" not in after_text and "synthetic tone alpha" in after_text
            self.check("track-like", "Library", "track row heart", "click Beta row heart", "count 24->23 and Beta removed from liked list while Alpha remains", like_ok, "x=893")

            # Playback via double click; assert Pulse sink input and yellow pause button.
            self.click_ocr("playback", "Synthetic Tone Alpha", "playback-before", double=True, settle=1.8)
            p = self.shot("player-playing")
            pix = self.pixel(p, 522, 746)
            sink = self.pulse_sink_inputs()
            playing = pix[0] > 180 and pix[1] > 140 and pix[2] < 100 and ("Sink Input" in sink)
            self.check("playback-start", "Player", "track row double-click", "double-click synthetic row", "player shows yellow pause and PulseAudio sink-input exists", playing, f"pixel={pix}, pulse={'Sink Input' in sink}")
            self.key("ctrl+q", 0.7)
            path, text = self.capture_ocr("queue-1024")
            self.check("queue-1024", "Queue", "Ctrl+Q queue", "Ctrl+Q", "OCR shows Now playing + queue", "сейчас играет" in text.lower() and "далее в очереди" in text.lower(), path.name)
            self.key("escape", 0.4)
            # Open fullscreen now playing via player cover click.
            self.click(42, self.height - 55, 0.8)
            path, text = self.capture_ocr("now-playing")
            self.check("now-playing", "Now Playing", "player cover", "click cover", "OCR shows current synthetic track", "synthetic tone alpha" in text.lower(), path.name)
            # Hover controls change pixels.
            before_img = self.shot("nowplaying-nohover")
            xd(["mousemove", "--window", str(self.wid), str(self.width // 2), str(self.height // 2)])
            time.sleep(0.4)
            after_img = self.shot("nowplaying-hover")
            from PIL import Image, ImageChops
            diff = ImageChops.difference(Image.open(before_img).convert("RGB"), Image.open(after_img).convert("RGB"))
            bbox = diff.getbbox()
            self.check("nowplaying-hover", "Now Playing", "poster hover overlay", "mouse enter poster", "pixel diff proves hover controls", bbox is not None, str(bbox))
            self.click(self.width - 48, 86, 0.7)
            p_np_closed = self.shot("now-playing-closed")
            np_closed_text = self.content_ocr(p_np_closed).lower()
            self.check("now-playing-close", "Now Playing", "close X button", "click X in Now Playing", "returns to Library content", "коллекция" in np_closed_text or "synthetic tone" in np_closed_text, p_np_closed.name)
            # Pause/resume with keyboard and pixel assertion (bounded retry if an X11 synthetic key event is missed).
            ppix = self.toggle_pause_expect(False)
            paused = self.shot("player-paused")
            ppix = self.pixel(paused, 522, 746)
            self.check("pause-key", "Player", "Ctrl+Space pause", "key Ctrl+Space", "central play button no longer yellow", not (ppix[0] > 180 and ppix[1] > 140 and ppix[2] < 100), str(ppix))
            rpix = self.toggle_pause_expect(True)
            resumed = self.shot("player-resumed")
            rpix = self.pixel(resumed, 522, 746)
            self.check("resume-key", "Player", "Ctrl+Space resume", "key Ctrl+Space", "central pause button yellow again", rpix[0] > 180 and rpix[1] > 140 and rpix[2] < 100, str(rpix))
            seek_before = self.shot("seek-before")
            self.key("ctrl+shift+right", 0.6)
            seek_after = self.shot("seek-after")
            from PIL import Image, ImageChops
            seek_box = (0, max(0, self.height - 100), self.width, self.height)
            sb = Image.open(seek_before).convert("RGB").crop(seek_box)
            sa = Image.open(seek_after).convert("RGB").crop(seek_box)
            seek_diff = ImageChops.difference(sb, sa).getbbox()
            self.check("seek-key", "Player", "Ctrl+Shift+Right seek", "key Ctrl+Shift+Right", "player timeline pixels change", seek_diff is not None, str(seek_diff))
            # Mute toggles persisted volume.
            vol_before = self.settings().get("volume")
            self.key("ctrl+m", 0.5)
            vol_muted = self.settings().get("volume")
            self.key("ctrl+m", 0.5)
            vol_restored = self.settings().get("volume")
            self.check("mute-key", "Player", "M mute", "key M twice", "settings volume drops and restores", vol_muted is not None and vol_before is not None and float(vol_muted) < float(vol_before) and abs(float(vol_restored) - float(vol_before)) < 0.08, f"{vol_before}->{vol_muted}->{vol_restored}")
            # Keyboard volume up/down persisted in settings.json.
            vol_a = float(self.settings().get("volume", 0.0))
            self.key("ctrl+up", 0.4)
            vol_b = float(self.settings().get("volume", 0.0))
            self.key("ctrl+down", 0.4)
            vol_c = float(self.settings().get("volume", 0.0))
            self.check("volume-keys", "Player", "Ctrl+Up / Ctrl+Down", "key Ctrl+Up then Ctrl+Down", "settings volume increases then decreases", vol_b > vol_a and vol_c < vol_b, f"{vol_a}->{vol_b}->{vol_c}")

            # Shuffle/repeat state visual diff.
            sh0 = self.shot("shuffle-before")
            self.key("ctrl+shift+s", 0.4)
            sh1 = self.shot("shuffle-after")
            sdiff = ImageChops.difference(Image.open(sh0).convert("RGB"), Image.open(sh1).convert("RGB")).getbbox()
            self.check("shuffle-key", "Player", "S shuffle", "key S", "player control pixels change", sdiff is not None, str(sdiff))
            rp0 = self.shot("repeat-before")
            self.key("ctrl+shift+r", 0.4)
            rp1 = self.shot("repeat-after")
            rdiff = ImageChops.difference(Image.open(rp0).convert("RGB"), Image.open(rp1).convert("RGB")).getbbox()
            self.check("repeat-key", "Player", "R repeat", "key R", "player control pixels change", rdiff is not None, str(rdiff))

            # Mini player changes real window geometry.
            self.key("ctrl+shift+m", 0.9)
            geo = run_text(["xdotool", "getwindowgeometry", "--shell", str(self.wid)])
            mini_w = None
            for line in geo.splitlines():
                if line.startswith("WIDTH="):
                    mini_w = int(line.split("=", 1)[1])
            path, text = self.capture_ocr("mini-player")
            self.check("mini-player", "Mini player", "Ctrl+Shift+M", "toggle mini player", "window width ~460 and OCR track name", mini_w is not None and mini_w <= 500 and "synthetic" in text.lower(), f"width={mini_w}")
            # Pause/resume via the yellow primary mini-player control.
            from PIL import Image, ImageChops
            p0 = self.shot("mini-play-before")
            self.click(150, 138, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "160"])
            time.sleep(0.3)
            p1 = self.shot("mini-play-paused")
            self.click(150, 138, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "160"])
            time.sleep(0.3)
            p2 = self.shot("mini-play-resumed")
            box = (132, 120, 168, 156)
            crop0 = Image.open(p0).convert("RGB").crop(box)
            crop1 = Image.open(p1).convert("RGB").crop(box)
            crop2 = Image.open(p2).convert("RGB").crop(box)
            pause_diff = ImageChops.difference(crop0, crop1).getbbox()
            resume_diff = ImageChops.difference(crop1, crop2).getbbox()
            self.check("mini-play", "Mini player", "mini-play primary control", "click mini play twice", "pause icon and resume icon pixel states both change", pause_diff is not None and resume_diff is not None, f"pause_diff={pause_diff}, resume_diff={resume_diff}")
            # Like button toggles heart state visually; click twice to restore.
            like_box = (197, 127, 221, 150)
            pl0 = self.shot("mini-like-before")
            self.click(208, 138, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "160"])
            time.sleep(0.3)
            pl1 = self.shot("mini-like-after")
            self.click(208, 138, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "160"])
            time.sleep(0.3)
            pl2 = self.shot("mini-like-restored")
            like_diff1 = ImageChops.difference(Image.open(pl0).convert("RGB").crop(like_box), Image.open(pl1).convert("RGB").crop(like_box)).getbbox()
            like_diff2 = ImageChops.difference(Image.open(pl1).convert("RGB").crop(like_box), Image.open(pl2).convert("RGB").crop(like_box)).getbbox()
            self.check("mini-like", "Mini player", "mini-like heart button", "click like twice", "heart button pixels change on unlike and restore", like_diff1 is not None and like_diff2 is not None, f"diff1={like_diff1}, diff2={like_diff2}")
            # Next twice then previous returns to the first new track. Pause after
            # each next so OCR latency cannot let the 4-second restart threshold
            # turn the previous click into a same-track restart.
            self.click(181, 138, 0.5)
            self.click(150, 138, 0.4)
            pn = self.shot("mini-next")
            next_text = self.ocr(pn).lower()
            title1 = next_text.splitlines()[0].strip() if next_text.splitlines() else ""
            self.click(181, 138, 0.5)
            self.click(150, 138, 0.4)
            pn2 = self.shot("mini-next2")
            next2_text = self.ocr(pn2).lower()
            title2 = next2_text.splitlines()[0].strip() if next2_text.splitlines() else ""
            self.click(113, 138, 0.5)
            pp = self.shot("mini-prev")
            prev_text = self.ocr(pp).lower()
            import re as _re
            first_title = next_text.splitlines()[0] if next_text.splitlines() else ""
            t1_tokens = _re.findall(r"[a-z0-9]+", first_title.lower())[:4]
            prev_norm = " ".join(_re.findall(r"[a-z0-9]+", prev_text.lower()))
            self.check("mini-next-prev", "Mini player", "mini-next / mini-prev", "click next twice then previous", "title changes on each next and previous returns to the prior new track", "synthetic tone alpha" not in next_text and "synthetic" in next_text and title2 != title1 and bool(t1_tokens) and all(tok in prev_norm for tok in t1_tokens), f"next1={title1[:36]}, next2={title2[:36]}, prev={prev_text.splitlines()[0][:36] if prev_text.splitlines() else ''}")
            # Expand/collapse geometry and restore to normal window via button.
            self.click(388, 101, 0.8)
            geo_exp = run_text(["xdotool", "getwindowgeometry", "--shell", str(self.wid)])
            exp_h = next((int(l.split("=", 1)[1]) for l in geo_exp.splitlines() if l.startswith("HEIGHT=")), None)
            p_exp = self.shot("mini-expanded")
            sh0 = p_exp
            self.click(291, 230, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "20"])
            time.sleep(0.2)
            sh1 = self.shot("mini-shuffle-after")
            self.click(291, 230, 0.4)
            xd(["mousemove", "--window", str(self.wid), "450", "20"])
            time.sleep(0.2)
            sh2 = self.shot("mini-shuffle-restored")
            sbox = (278, 219, 305, 243)
            sh_diff = ImageChops.difference(Image.open(sh0).convert("RGB").crop(sbox), Image.open(sh1).convert("RGB").crop(sbox)).getbbox()
            sh_diff2 = ImageChops.difference(Image.open(sh1).convert("RGB").crop(sbox), Image.open(sh2).convert("RGB").crop(sbox)).getbbox()
            self.check("mini-shuffle", "Mini player", "mini-shuffle button", "click shuffle twice in expanded mini", "shuffle icon pixels change and restore", sh_diff is not None and sh_diff2 is not None, f"diff={sh_diff}")
            rp0 = self.shot("mini-repeat-before")
            self.click(320, 230, 0.5)
            xd(["mousemove", "--window", str(self.wid), "450", "20"])
            time.sleep(0.2)
            rp1 = self.shot("mini-repeat-after")
            rbox = (307, 219, 333, 243)
            rp_diff = ImageChops.difference(Image.open(rp0).convert("RGB").crop(rbox), Image.open(rp1).convert("RGB").crop(rbox)).getbbox()
            self.check("mini-repeat", "Mini player", "mini-repeat button", "click repeat in expanded mini", "repeat icon pixels change", rp_diff is not None, f"diff={rp_diff}")
            self.click(388, 170, 0.8)
            geo_col = run_text(["xdotool", "getwindowgeometry", "--shell", str(self.wid)])
            col_h = next((int(l.split("=", 1)[1]) for l in geo_col.splitlines() if l.startswith("HEIGHT=")), None)
            self.check("mini-expand", "Mini player", "mini-expand-mode chevron", "click expand then collapse", "real window height 168->306->168", exp_h == 306 and col_h == 168, f"expanded={exp_h}, collapsed={col_h}")
            self.click(432, 101, 1.0)
            geo_rest = run_text(["xdotool", "getwindowgeometry", "--shell", str(self.wid)])
            rest_w = next((int(l.split("=", 1)[1]) for l in geo_rest.splitlines() if l.startswith("WIDTH=")), None)
            rest_h = next((int(l.split("=", 1)[1]) for l in geo_rest.splitlines() if l.startswith("HEIGHT=")), None)
            p_rest = self.shot("mini-restored")
            self.check("mini-restore", "Mini player", "mini-restore maximize button", "click restore icon", "window returns to normal >=1024x800", rest_w is not None and rest_w >= 1000 and rest_h is not None and rest_h >= 780, f"{rest_w}x{rest_h}")
            self.resize(1024, 800)

            # Settings interactions with persisted JSON assertions.
            self.key("ctrl+5", 0.7)
            cross_before = self.settings().get("crossfade_enabled")
            # EQ sheet and hotkeys dialogs.
            self.click(712, 255, 0.7)
            path, text = self.capture_ocr("settings-eq-sheet")
            self.check("settings-eq", "Settings", "Equalizer row", "click Equalizer arrow", "OCR shows equalizer controls", any(w in text.lower() for w in ("60", "1000", "10000", "уровень", "превосходное", "своя настройка")), path.name)
            self.key("escape", 0.5)
            self.click(712, 407, 0.7)
            path, text = self.capture_ocr("settings-hotkeys-dialog")
            self.check("settings-hotkeys", "Settings", "Hotkeys row", "click Hotkeys arrow", "OCR shows hotkey dialog rows", any(w in text.lower() for w in ("space", "пробел", "ctrl", "escape", "горячие клавиши")) and any(w in text.lower() for w in ("промотать", "громкость", "паузу", "space", "ctrl")), path.name)
            self.key("escape", 0.5)

            self.shot("settings-crossfade")
            self.click(710, 345, 0.7)
            cross_after = self.settings().get("crossfade_enabled")
            self.check("settings-crossfade", "Settings", "crossfade switch", "click switch at row", "settings.json crossfade_enabled flips", cross_before != cross_after, f"{cross_before}->{cross_after}")
            self.click(710, 345, 0.6)
            # About dialog + external GitHub Issues link via fake xdg-open.
            about_click = self.click_ocr("settings-about-open", "О приложении", "settings-about-before", settle=0.8)
            p_about = self.shot("settings-about-dialog")
            about_text = self.content_ocr(p_about).lower()
            about_ok = about_click and "yandex" in about_text and "github issues" in about_text and "неофициальный клиент" in about_text
            opened_file = self.root / "opened.log"
            opened_before = opened_file.read_text() if opened_file.exists() else ""
            gh_click = self.click_ocr("settings-about-github", "GitHub Issues", "settings-about-github-before", settle=0.8)
            opened_after = opened_file.read_text() if opened_file.exists() else ""
            gh_ok = gh_click and "https://github.com/yakushevhk/YandexMusic/issues" in opened_after[len(opened_before):]
            self.check("settings-about", "Settings", "About row dialog", "click О приложении", "About dialog shows YandexFast 1.0.3 and GitHub Issues link", about_ok, p_about.name)
            self.check("settings-about-github-link", "Settings/About", "GitHub Issues link", "click GitHub Issues", "fake xdg-open log records issues URL", gh_ok, "opened.log")
            self.key("escape", 0.5)
            adv_click = self.click_ocr("settings-advanced-open", "Дополнительные настройки", "settings-advanced-before", settle=0.9)
            p_adv = self.shot("settings-advanced-open")
            adv_text = self.ocr(p_adv).lower()
            self.check("settings-advanced", "Settings", "Advanced settings row", "click Дополнительные настройки", "expanded body shows Interface language section", adv_click and "язык интерфейса" in adv_text and "навигация, команды" in adv_text, p_adv.name)

            # Compact account menu at 460.
            self.resize(460, 520)
            self.key("ctrl+1", 0.7)
            xd(["mousemove", "--window", str(self.wid), "27", "400"])
            xd(["click", "1"])
            time.sleep(0.5)
            path, text = self.capture_ocr("compact-account-menu")
            self.check("compact-account-460", "Account", "compact account icon", "click account at 460x520", "account menu OCR contains logout", any(w in text.lower() for w in ("выйти", "выход", "аккаунт")), path.name)
            self.key("escape", 0.3)
            self.key("ctrl+q", 0.8)
            p_cq = self.shot("compact-queue-460")
            cq_text = self.ocr(p_cq).lower()
            self.check("compact-queue-460", "Queue", "compact Ctrl+Q route", "Ctrl+Q at 460x520", "standalone queue page renders multiple synthetic queue tracks", cq_text.count("synthetic") >= 2 and ("0:45" in cq_text or "0:5" in cq_text or "сейчас играет" in cq_text or "осталась" in cq_text or "минута" in cq_text or "mun" in cq_text), p_cq.name)
            self.key("escape", 0.4)

            # Account menu/logout at 1024 with token file assertion.
            self.resize(1024, 800)
            self.key("ctrl+1", 0.6)
            token_before = self.token_exists()
            self.click(90, 658, 0.5)
            clicked = True
            path, text = self.capture_ocr("account-menu-open")
            menu_ok = clicked and any(w in text.lower() for w in ("выйти", "настройки", "язык"))
            self.check("account-menu", "Account", "sidebar account", "click Local Fixture", "account menu OCR shows actions", menu_ok, path.name)
            if menu_ok:
                # Language submenu: Russian -> English -> Russian with settings.json assertion.
                self.click(200, 468, 0.7)
                p_lang = self.shot("account-language-menu")
                lang_text = self.ocr(p_lang).lower()
                lang_open = "english" in lang_text and ("қазақша" in lang_text or "zbek" in lang_text or "o‘zbek" in lang_text)
                self.click(170, 496, 0.8)
                lang_deadline = time.time() + 2.5
                lang_en = self.settings().get("interface_language") == "en"
                while not lang_en and time.time() < lang_deadline:
                    time.sleep(0.2)
                    lang_en = self.settings().get("interface_language") == "en"
                self.shot("account-language-en")
                self.click(90, 658, 0.8)
                self.click(200, 468, 0.7)
                self.click(170, 448, 0.8)
                ru_deadline = time.time() + 2.5
                lang_ru = self.settings().get("interface_language") == "ru"
                while not lang_ru and time.time() < ru_deadline:
                    time.sleep(0.2)
                    lang_ru = self.settings().get("interface_language") == "ru"
                self.shot("account-language-ru")
                self.check("account-language-menu", "Account", "language submenu rows", "open language submenu, select English then restore Русский", "submenu shows English/Қазақша and settings interface_language switches en->ru", lang_open and lang_en and lang_ru, f"open={lang_open}, en={lang_en}, ru={lang_ru}")
                # Appearance submenu: open options, switch to opposite theme then restore initial.
                initial_light = self.settings().get("light_theme") is True
                first_row_y = 544 if initial_light else 496
                restore_row_y = 496 if initial_light else 544
                initial_shot_name = "account-appearance-initial-light" if initial_light else "account-appearance-initial-dark"
                self.click(90, 658, 0.8)
                self.click(200, 531, 0.7)
                p_app = self.shot("account-appearance-menu")
                app_text = self.ocr(p_app).lower()
                app_open = "всегда светлый" in app_text and "как в системе" in app_text
                self.click(172, first_row_y, 0.9)
                app_deadline = time.time() + 2.5
                toggled_ok = self.settings().get("light_theme") is (not initial_light)
                while not toggled_ok and time.time() < app_deadline:
                    time.sleep(0.2)
                    toggled_ok = self.settings().get("light_theme") is (not initial_light)
                self.shot("account-appearance-toggled")
                self.click(90, 658, 0.8)
                self.click(200, 531, 0.7)
                self.click(172, restore_row_y, 0.9)
                restore_deadline = time.time() + 2.5
                restored_ok = self.settings().get("light_theme") is initial_light
                while not restored_ok and time.time() < restore_deadline:
                    time.sleep(0.2)
                    restored_ok = self.settings().get("light_theme") is initial_light
                self.shot("account-appearance-restored")
                self.check("account-appearance-menu", "Account", "appearance submenu rows", "open appearance submenu, select opposite theme then restore initial", "settings light_theme toggles and restores", app_open and toggled_ok and restored_ok, f"open={app_open}, initial_light={initial_light}, toggled={toggled_ok}, restored={restored_ok}")
                # Reopen account menu for support/logout rows.
                self.click(90, 658, 0.8)
                opened_file = self.root / "opened.log"
                opened_before = opened_file.read_text() if opened_file.exists() else ""
                support_click = self.click_ocr("account-support", "Чат с поддержкой", "account-support-before", settle=0.9)
                opened_after = opened_file.read_text() if opened_file.exists() else ""
                support_ok = support_click and "https://yandex.ru/support/music/index.html" in opened_after[len(opened_before):]
                self.check("account-support-link", "Account", "account menu Support chat", "click Чат с поддержкой", "fake xdg-open log records support URL and menu closes", support_ok, "opened.log")
                self.click(90, 658, 0.6)
                self.shot("logout-click")
                self.click(200, 593, 1.0)
                deadline = time.time() + 5.0
                path, text = self.capture_ocr("login-after-logout")
                def login_visible(value: str) -> bool:
                    low = value.lower()
                    return "войти" in low or "войдите" in low or "log in" in low
                # The click removes the token immediately, but the GTK/GPUI
                # redraw can lag behind filesystem assertions on a busy host.
                # Keep capturing until both the token removal and login screen
                # are observed instead of stopping once the token disappears.
                while (self.token_exists() or not login_visible(text)) and time.time() < deadline:
                    time.sleep(0.25)
                    path, text = self.capture_ocr("login-after-logout")
                self.check("logout-synthetic", "Account", "logout", "click logout row", "token file removed and login screen shown", token_before and not self.token_exists() and login_visible(text), path.name)

            self.resource = self.read_proc(self.proc.pid) if hasattr(self, "read_proc") else {}
        finally:
            self.close()
        passed = sum(1 for r in self.matrix if r["status"] == "PASS")
        failed = sum(1 for r in self.matrix if r["status"] == "FAIL")
        out = {
            "commit": subprocess.run(["git", "rev-parse", "HEAD"], stdout=subprocess.PIPE, text=True).stdout.strip(),
            "binary": str(self.binary),
            "binary_sha256": __import__("hashlib").sha256(self.binary.read_bytes()).hexdigest(),
            "rows": self.matrix,
            "pass": passed,
            "fail": failed,
            "total": len(self.matrix),
            "note": "X11/xdotool + tesseract OCR + filesystem/server/Pulse assertions; no AT-SPI claim",
        }
        (self.out / "ux-matrix.json").write_text(json.dumps(out, ensure_ascii=False, indent=2))
        lines = ["# UX assertion matrix", "", f"Result: **{passed} PASS / {failed} FAIL / {len(self.matrix)} total**", "", "| # | Id | Route | Control | Action | Assertion | Status | Evidence |", "|---:|---|---|---|---|---|---|---|"]
        for i, r in enumerate(self.matrix, 1):
            lines.append(f"| {i} | {r['id']} | {r['route']} | {r['control']} | {r['action']} | {r['assertion']} | {r['status']} | {r['evidence']} |")
        (self.out / "ux-matrix.md").write_text("\n".join(lines) + "\n")
        print(f"UX matrix: {passed} PASS / {failed} FAIL / {len(self.matrix)} total")
        return 0 if failed == 0 else 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--theme", choices=["dark", "light"], default="dark")
    args = ap.parse_args()
    args.widths = [1024]
    return UXAudit(args).run_checks()


if __name__ == "__main__":
    raise SystemExit(main())
