#!/usr/bin/env python3
"""Physical regression for truthful token-removal retry using isolated local files only."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness  # noqa: E402
from ui_animation_settings_audit import finish_quietly  # noqa: E402
from ui_dynamic_local_controls_audit import keyboard_activate  # noqa: E402


def token_warning_visible(h: AppHarness) -> bool:
    # The warning copy is static painted text, but the Retry control is rendered
    # only inside the token_removal_failure branch, so its presence is the
    # accessibility-tree observable for that warning state.
    return any(name == "Повторить" for name in h.a11y.names())


def write_matrix(root: Path, rows: list[dict[str, object]]) -> None:
    counts: dict[str, int] = {}
    for row in rows:
        counts[str(row["status"])] = counts.get(str(row["status"]), 0) + 1
    (root / "token-removal-retry-matrix.json").write_text(json.dumps({"counts": counts, "rows": rows}, ensure_ascii=False, indent=2))
    lines = ["# Token removal retry matrix", "", "| check | status | observed | capture |", "|---|---|---|---|"]
    for row in rows:
        lines.append(f"| {row['control']} | {row['status']} | {str(row['observed']).replace('|','/')} | {row['evidence']} |")
    lines.append(f"\nCounts: `{json.dumps(counts, sort_keys=True)}`")
    (root / "token-removal-retry-matrix.md").write_text("\n".join(lines) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, object]] = []

    h = AppHarness(args.binary.resolve(), out, 1024, 800, "dark", "ru", True, keep_tmp=True)
    try:
        h.launch()
        token_path = h.tmp / "fixture" / "config" / "yandexfast" / "token"
        if not token_path.is_file():
            raise RuntimeError(f"fixture token file missing: {token_path}")
        token_path.unlink()
        token_path.mkdir()

        account_clicked = h.mouse_click_object("Аккаунт", settle=0.4)
        logout_clicked = h.mouse_click_object("Выйти", settle=0.8)
        deadline = time.time() + 3.0
        warning_visible = False
        while time.time() < deadline:
            warning_visible = token_warning_visible(h)
            if warning_visible:
                break
            time.sleep(0.1)
        cap = h.capture("token-removal-failure-warning")
        retry_visible = any(name == "Повторить" for name in h.a11y.names())
        rows.append({"control": "logout token removal failure warning", "status": "PASS" if account_clicked and logout_clicked and warning_visible and retry_visible else "FAIL", "observed": f"account={account_clicked} logout={logout_clicked} warning={warning_visible} retry={retry_visible}", "evidence": cap.name})

        activated, tabs, focused = keyboard_activate(h, "Повторить", max_tabs=40)
        time.sleep(0.3)
        still_warning = token_warning_visible(h)
        cap = h.capture("token-removal-retry-still-blocked")
        rows.append({"control": "keyboard retry keeps truthful filesystem error", "status": "PASS" if activated and still_warning and token_path.is_dir() else "FAIL", "observed": f"tabs={tabs} focused={focused} warning={still_warning} directory={token_path.is_dir()}", "evidence": cap.name})

        token_path.rmdir()
        retry_clicked = h.mouse_click_object("Повторить", settle=0.7)
        time.sleep(0.3)
        cleared = not token_warning_visible(h) and not token_path.exists()
        cap = h.capture("token-removal-retry-cleared")
        rows.append({"control": "mouse retry clears warning after local recovery", "status": "PASS" if retry_clicked and cleared else "FAIL", "observed": f"clicked={retry_clicked} cleared={cleared} token_exists={token_path.exists()}", "evidence": cap.name})
    finally:
        finish_quietly(h)

    write_matrix(out, rows)
    print("COUNTS", {status: sum(row["status"] == status for row in rows) for status in sorted({row["status"] for row in rows})}, flush=True)
    return 1 if any(row["status"] == "FAIL" for row in rows) else 0


if __name__ == "__main__":
    raise SystemExit(main())
