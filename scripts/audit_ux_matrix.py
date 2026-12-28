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

    def locate_ocr(self, path: Path, needle: str) -> tuple[int, int] | None:
        tsv = run_text(["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", "6", "tsv"])
        lines = tsv.splitlines()
        if not lines:
            return None
        header = lines[0].split("\t")
        idx = {k: i for i, k in enumerate(header)}
        tokens = []
        for line in lines[1:]:
            cols = line.split("\t")
            if len(cols) <= idx.get("text", 0):
                continue
            text = cols[idx["text"]].strip().lower().replace("ё", "е")
            if not text:
                continue
            try:
                conf = float(cols[idx["conf"]])
                if conf < 0:
                    continue
            except Exception:
                continue
            try:
                left, top, width, height = (int(cols[idx[k]]) for k in ("left", "top", "width", "height"))
            except Exception:
                continue
            tokens.append((text, left, top, width, height))
        target = needle.lower().replace("ё", "е")
        for text, left, top, width, height in tokens:
            if target in text or text in target:
                return left + width // 2, top + height // 2
        return None

    def click_ocr(self, name: str, needle: str, screenshot: str, double: bool = False, right: bool = False, settle: float = 0.6) -> bool:
        p = self.shot(screenshot)
        pos = self.locate_ocr(p, needle)
        if pos is None:
            return False
        xd(["mousemove", "--window", str(self.wid), str(pos[0]), str(pos[1])])
        if right:
            xd(["click", "3"])
        elif double:
            xd(["click", "--repeat", "2", "--delay", "120", "1"])
        else:
            xd(["click", "1"])
        time.sleep(settle)
        return True

    def type_text(self, text: str):
        xd(["type", "--delay", "35", text])
        time.sleep(0.15)

    def settings(self) -> dict:
        p = self.root / "fixture" / "config" / "yandexfast" / "settings.json"
        return json.loads(p.read_text()).get("data", {})

    def token_exists(self) -> bool:
        return (self.root / "fixture" / "config" / "yandexfast" / "token").exists()

    def pulse_sink_inputs(self) -> str:
        return run_text(["pactl", "list", "sink-inputs"])

    def pixel(self, path: Path, x: int, y: int) -> tuple[int, int, int]:
        from PIL import Image
        im = Image.open(path).convert("RGB")
        return im.getpixel((x, y))

    def run_checks(self):
        self.launch()
        try:
            self.resize(1024, 800)
            # Route checks with OCR-visible titles.
            for key, ident, route, needle in [
                ("ctrl+1", "nav-home", "Home", "волна"),
                ("ctrl+2", "nav-wave", "Wave", "волна"),
                ("ctrl+3", "nav-library", "Library", "Коллекция"),
                ("ctrl+4", "nav-chart", "Chart", "Чарт"),
                ("ctrl+5", "nav-settings", "Settings", "Настройки"),
                ("ctrl+6", "nav-stations", "Stations", "Станции"),
            ]:
                self.key(key, 0.7)
                path, text = self.capture_ocr(ident)
                self.check(ident, route, "sidebar/keyboard navigation", f"xdotool key {key}", f"OCR contains '{needle}'", needle.lower() in text.lower(), path.name)

            # Home customize panel.
            self.key("ctrl+1", 0.6)
            self.click(610, 364, 0.7)
            path, text = self.capture_ocr("wave-settings-open")
            self.check("wave-settings-open", "Home", "Customize My Vibe", "click Customize button", "OCR shows wave settings panel", any(w in text.lower() for w in ("характер", "настроение", "разнообразие", "волна")), path.name)
            self.key("escape", 0.4)

            # Search empty, populated, and offline error with request-log assertion.
            self.key("ctrl+f", 0.5)
            path, text = self.capture_ocr("search-empty")
            self.check("search-empty", "Search", "search input", "Ctrl+F", "OCR shows search prompt/placeholder", "поиск" in text.lower() or "трек" in text.lower(), path.name)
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
            self.key("ctrl+3", 0.7)
            self.click_ocr("track-tab", "Треки", "library-tracks-tab", settle=0.7)
            self.click_ocr("track-modal", "Synthetic Tone Alpha", "track-modal", settle=0.8)
            path, text = self.capture_ocr("track-modal-ocr")
            self.check("track-modal", "Library", "track row", "single click OCR row", "modal shows track text", "synthetic" in text.lower(), path.name)
            self.key("escape", 0.4)
            self.key("escape", 0.4)

            # Context menu via right click on track row.
            right = self.click_ocr("context-menu", "Synthetic Tone Alpha", "context-menu", right=True, settle=0.5)
            path, text = self.capture_ocr("context-menu-open")
            self.check("context-menu", "Library", "track context menu", "right-click row", "OCR shows next/end queue actions", right and any(w in text.lower() for w in ("следующим", "конец очереди", "добавить в конец")), path.name)
            self.key("escape", 0.4)
            self.key("escape", 0.4)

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
            self.click(self.width - 48, 86, 0.5)
            # Pause/resume with keyboard and pixel assertion.
            self.key("ctrl+space", 0.5)
            paused = self.shot("player-paused")
            ppix = self.pixel(paused, 522, 746)
            self.check("pause-key", "Player", "Ctrl+Space pause", "key Ctrl+Space", "central play button no longer yellow", not (ppix[0] > 180 and ppix[1] > 140 and ppix[2] < 100), str(ppix))
            self.key("ctrl+space", 0.5)
            resumed = self.shot("player-resumed")
            rpix = self.pixel(resumed, 522, 746)
            self.check("resume-key", "Player", "Ctrl+Space resume", "key Ctrl+Space", "central pause button yellow again", rpix[0] > 180 and rpix[1] > 140 and rpix[2] < 100, str(rpix))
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
            self.key("ctrl+shift+m", 0.8)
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

            # Compact account menu at 460.
            self.resize(460, 520)
            self.key("ctrl+1", 0.7)
            xd(["mousemove", "--window", str(self.wid), "27", "400"])
            xd(["click", "1"])
            time.sleep(0.5)
            path, text = self.capture_ocr("compact-account-menu")
            self.check("compact-account-460", "Account", "compact account icon", "click account at 460x520", "account menu OCR contains logout", any(w in text.lower() for w in ("выйти", "выход", "аккаунт")), path.name)
            self.key("escape", 0.3)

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
                self.click_ocr("logout", "Выйти", "logout-click", settle=1.0)
                path, text = self.capture_ocr("login-after-logout")
                self.check("logout-synthetic", "Account", "logout", "click logout", "token file removed and login screen shown", token_before and not self.token_exists() and ("войти" in text.lower() or "войдите" in text.lower()), path.name)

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
    args = ap.parse_args()
    args.theme = "dark"
    args.widths = [1024]
    return UXAudit(args).run_checks()


if __name__ == "__main__":
    raise SystemExit(main())
