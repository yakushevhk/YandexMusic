#!/usr/bin/env python3
"""Re-audit formerly BLOCKED local controls with loopback-only synthetic fixtures.

No protected music, lyrics, artwork, external account, or provider endpoint is used.
The Rotor/lyrics endpoints here are deterministic loopback implementations containing
only original synthetic metadata/text; they prove client-side control wiring, not
commercial service parity.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path
from typing import Any, Callable

sys.path.insert(0, str(Path(__file__).parent))

from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402


def wait_until(predicate: Callable[[], bool], timeout: float = 6.0, interval: float = 0.2) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(interval)
    return predicate()


def rotor_new_requests(server: FakeMetadataServer) -> list[dict[str, Any]]:
    return [
        row for row in server.requests_snapshot()
        if row.get("method") == "POST" and row.get("path") == "/rotor/session/new"
    ]


def feedback_requests(server: FakeMetadataServer) -> list[dict[str, Any]]:
    return [
        row for row in server.requests_snapshot()
        if row.get("method") == "POST" and row.get("path", "").startswith("/rotor/session/") and row.get("path", "").endswith("/feedback/")
    ]


def lyrics_requests(server: FakeMetadataServer) -> list[dict[str, Any]]:
    return [
        row for row in server.requests_snapshot()
        if row.get("path", "").startswith("/tracks/") and row.get("path", "").endswith("/lyrics")
    ]


def body_json(row: dict[str, Any]) -> dict[str, Any]:
    try:
        return json.loads(row.get("form", "") or "{}")
    except Exception:
        return {}


class Matrix:
    def __init__(self) -> None:
        self.rows: list[dict[str, Any]] = []

    def add(self, row_id: str, control: str, expected: str, observed: str, status: str, evidence: str = "") -> None:
        self.rows.append({
            "id": row_id,
            "control": control,
            "expected": expected,
            "observed": observed,
            "status": status,
            "evidence": str(evidence),
        })

    def write(self, output: Path) -> None:
        output.mkdir(parents=True, exist_ok=True)
        (output / "blocked-controls-reaudit-matrix.json").write_text(json.dumps(self.rows, ensure_ascii=False, indent=2))
        lines = [
            "| id | control | expected | observed | status | evidence |",
            "|---|---|---|---|---|---|",
        ]
        for row in self.rows:
            lines.append(
                f"| {row['id']} | {row['control']} | {row['expected']} | {row['observed']} | {row['status']} | {row['evidence']} |"
            )
        (output / "blocked-controls-reaudit-matrix.md").write_text("\n".join(lines) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/yandexfast"))
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if not args.binary.exists():
        raise SystemExit(f"missing binary: {args.binary}")

    matrix = Matrix()
    server = FakeMetadataServer()
    harness = AppHarness(
        args.binary,
        args.out,
        1280,
        800,
        "dark",
        "ru",
        True,
        metadata_server=server,
        wave_loopback=True,
        lyrics_fixture=True,
    )
    try:
        harness.launch()

        # Rotor session load and wave refresh through physical mouse input.
        harness.key("ctrl+2", settle=1.2)
        loaded = wait_until(lambda: len(rotor_new_requests(server)) >= 1, timeout=5.0)
        refresh_visible = harness.a11y is not None and harness.a11y.wait_name("Обновить волну", timeout=3.0)
        cap = harness.capture("01-wave-loopback-session-loaded")
        matrix.add(
            "P021a-local",
            "wave open / Rotor session loopback",
            "opening Wave creates a loopback Rotor session and exposes the start surface",
            f"session-posts={len(rotor_new_requests(server))} refresh-visible={refresh_visible}",
            "PASS" if loaded else "FAIL",
            cap,
        )

        # The refresh utility is rendered for an active wave playback surface, so
        # first start the already loaded synthetic session through the large wave
        # title control. The sidebar item has the same label; use the last occurrence.
        wave_name_count = harness.a11y.names().count("Моя волна") if harness.a11y is not None else 0
        wave_occurrence = max(0, wave_name_count - 1)
        start_clicked = harness.mouse_click_object("Моя волна", occurrence=wave_occurrence, settle=1.6)
        initial_started = wait_until(
            lambda: any("radioStarted" in row.get("form", "") for row in feedback_requests(server)),
            timeout=8.0,
        )
        cap = harness.capture("01b-wave-start-loopback-physical")
        matrix.add(
            "WAVE-start-local",
            "wave title start control",
            "physical mouse start plays the loopback synthetic wave and reaches radioStarted feedback",
            f"occurrence={wave_occurrence}/{wave_name_count} clicked={start_clicked} radioStarted={initial_started}",
            "PASS" if start_clicked and initial_started else "FAIL",
            cap,
        )

        before_refresh = len(rotor_new_requests(server))
        clicked = harness.mouse_click_object("Обновить волну", settle=1.4)
        refreshed = wait_until(lambda: len(rotor_new_requests(server)) > before_refresh, timeout=5.0)
        started = wait_until(
            lambda: any("radioStarted" in row.get("form", "") for row in feedback_requests(server)),
            timeout=7.0,
        )
        cap = harness.capture("02-wave-refresh-loopback-physical")
        matrix.add(
            "P021b-local",
            "wave refresh control",
            "physical mouse refresh starts a new loopback Rotor session and reaches radioStarted feedback",
            f"clicked={clicked} sessions={before_refresh}->{len(rotor_new_requests(server))} radioStarted={started}",
            "PASS" if clicked and refreshed and started else "FAIL",
            cap,
        )
        matrix.add(
            "P021-external",
            "real Rotor streaming",
            "real external Rotor session/stream playback",
            "still BLOCKED by policy: no live service/account/protected stream was contacted; loopback evidence does not claim service parity",
            "BLOCKED",
            cap,
        )

        # Ctrl+T creates a track-seeded radio session through physical keyboard input.
        before_radio = len(rotor_new_requests(server))
        harness.key("ctrl+t", settle=1.0)
        radio_created = wait_until(lambda: len(rotor_new_requests(server)) > before_radio, timeout=5.0)
        latest = rotor_new_requests(server)[-1] if rotor_new_requests(server) else {}
        latest_body = body_json(latest)
        seeds = latest_body.get("seeds", [])
        track_seed = any(str(seed).startswith("track:synthetic-wave-") for seed in seeds)
        cap = harness.capture("03-ctrl-t-track-radio-loopback")
        matrix.add(
            "P259a-local",
            "Ctrl+T track radio",
            "physical Ctrl+T creates a loopback Rotor session seeded by the current synthetic track",
            f"sessions={before_radio}->{len(rotor_new_requests(server))} seeds={seeds} track-seed={track_seed}",
            "PASS" if radio_created and track_seed else "FAIL",
            cap,
        )
        matrix.add(
            "P259-external",
            "track radio from real service metadata",
            "real service radio metadata/stream",
            "still BLOCKED by policy: external protected metadata/streaming was not contacted",
            "BLOCKED",
            cap,
        )

        # Expanded mini-player lyrics button opens the Lyrics page; synthetic original
        # LRC text is served by loopback and must be exposed through AT-SPI labels.
        harness.key("ctrl+shift+m", settle=0.8)
        expanded = harness.mouse_click_object("Расширенный mini player", settle=0.6)
        lyrics_visible = harness.a11y is not None and harness.a11y.wait_name("Текст", timeout=2.5)
        clicked_lyrics = harness.mouse_click_object("Текст", settle=1.2) if lyrics_visible else False
        line_visible = harness.a11y is not None and harness.a11y.wait_name("Synthetic lyric line alpha", timeout=5.0)
        lyric_http = wait_until(lambda: bool(lyrics_requests(server)), timeout=4.0)
        lrc_downloaded = any(row.get("path") == "/fixture-lyrics.lrc" for row in server.requests_snapshot())
        cap = harness.capture("04-mini-lyrics-loopback-open")
        matrix.add(
            "P170a-local",
            "expanded mini lyrics control",
            "physical mouse lyrics click leaves mini player, opens Lyrics, fetches loopback original synthetic LRC and exposes it accessibly",
            f"expanded={expanded} control-visible={lyrics_visible} clicked={clicked_lyrics} lyric-endpoint={lyric_http} lrc={lrc_downloaded} accessible-line={line_visible}",
            "PASS" if expanded and clicked_lyrics and lyric_http and lrc_downloaded and line_visible else "FAIL",
            cap,
        )
        matrix.add(
            "P170-external",
            "protected service lyrics",
            "real protected/synced service lyrics",
            "still BLOCKED by policy: protected lyrics were not fetched or reproduced; only original synthetic fixture text was used",
            "BLOCKED",
            cap,
        )

        # Lyrics offset controls are now exercisable against the same local lyrics state.
        before_offset = harness.a11y is not None and harness.a11y.wait_name("Сдвиг синхронизации: +0.0 с", timeout=1.0)
        minus_clicked = harness.mouse_click_object("−0.5 с", settle=0.5)
        minus_state = harness.a11y is not None and harness.a11y.wait_name("Сдвиг синхронизации: -0.5 с", timeout=2.0)
        plus_clicked = harness.mouse_click_object("+0.5 с", settle=0.5)
        restored_state = harness.a11y is not None and harness.a11y.wait_name("Сдвиг синхронизации: +0.0 с", timeout=2.0)
        cap = harness.capture("05-lyrics-offset-loopback-controls")
        matrix.add(
            "LYR-offset-local",
            "lyrics offset controls",
            "physical −0.5/+0.5 buttons change and restore local sync offset state",
            f"initial0={before_offset} minus-click={minus_clicked} minus-state={minus_state} plus-click={plus_clicked} restored={restored_state}",
            "PASS" if minus_clicked and minus_state and plus_clicked and restored_state else "FAIL",
            cap,
        )

        # The fullscreen synced-lyrics toggle is also local client wiring when the
        # current synthetic track exposes lyrics metadata. Open Now Playing through
        # the command palette and activate it with the physical mouse.
        harness.key("ctrl+k", settle=0.7)
        harness.type_text("сейчас", settle=0.8)
        now_clicked = harness.mouse_click_object("Сейчас играет", settle=1.1)
        sync_visible = harness.a11y is not None and harness.a11y.wait_name("Синхронный текст", timeout=3.0)
        sync_clicked = harness.mouse_click_object("Синхронный текст", settle=0.8, hover_settle=0.45) if sync_visible else False
        # Opening the panel shifts the cover left; keep the pointer over the cover
        # while querying so the hover-revealed control remains genuinely visible.
        harness.mouse_move_fraction(0.22, 0.38, settle=0.55)
        sync_states = harness.a11y.states_of("Синхронный текст") if harness.a11y is not None else []
        sync_pressed = "pressed" in sync_states
        sync_line_visible = harness.a11y is not None and harness.a11y.wait_name("Synthetic lyric line alpha", timeout=3.0)
        cap = harness.capture("06-now-playing-sync-lyrics-loopback")
        matrix.add(
            "NPSYNC-local",
            "now-playing synced lyrics toggle",
            "physical command-palette Now Playing + mouse synced-lyrics toggle exposes pressed state and synthetic lyric panel",
            f"now-click={now_clicked} visible={sync_visible} clicked={sync_clicked} pressed={sync_pressed} line={sync_line_visible} states={sync_states}",
            "PASS" if now_clicked and sync_clicked and sync_pressed and sync_line_visible else "FAIL",
            cap,
        )

        # Explicitly re-check the rows that cannot be honestly exercised in this VM/policy.
        dev_snd = Path("/dev/snd").exists()
        matrix.add(
            "P128-external",
            "real catalog object mutation",
            "pin/like/rename server persistence on a real account",
            "still BLOCKED by policy: real account mutation is forbidden; existing loopback synthetic write evidence is separate",
            "BLOCKED",
            "",
        )
        matrix.add(
            "P176-external",
            "protected streaming parity",
            "real subscription protected stream playback",
            "still BLOCKED by policy: protected music streaming/downloading is forbidden; synthetic WAV evidence is not service parity",
            "BLOCKED",
            "",
        )
        matrix.add(
            "P180-hardware",
            "physical output-device loss/switch",
            "physical device loss and non-default hardware output switching",
            f"still BLOCKED by hardware: /dev/snd exists={dev_snd}; VM exposes a virtual Pulse sink, not switchable physical audio hardware; not simulated",
            "BLOCKED",
            "",
        )
    finally:
        requests = server.requests_snapshot()
        (args.out / "loopback-requests.json").write_text(json.dumps(requests, ensure_ascii=False, indent=2))
        summary = harness.finish()
        matrix.write(args.out)
        (args.out / "harness-summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2))

    failed = [row for row in matrix.rows if row["status"] == "FAIL"]
    print(f"blocked-controls-reaudit rows={len(matrix.rows)} failed={len(failed)}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
