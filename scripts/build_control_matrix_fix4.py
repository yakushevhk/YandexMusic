#!/usr/bin/env python3
"""Build the FIX4 control inventory merging real direct-control assertions.

Base classification comes from the FIX3 171-site extractor/classifier so no source
site is silently dropped. A site is promoted to TESTED_DIRECT only when the FIX4
control-direct.json file contains a real PASS for that exact index. Non-promoted
shared/blocked rows keep their conservative prior class and rationale.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from build_control_matrix_fix3 import load_inventory_module, classify  # noqa: E402

BASELINE_COMMIT = "1b88ec0bb375cbf807eace508ad3540b3e04a514"
BASELINE_ALIASES = {
    # error/notice close buttons were consolidated into one semantic toast helper.
    "id:error-notification-close": "expr:render_notification_toast:close_id",
}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--direct", type=Path, required=True)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    direct = json.loads(args.direct.read_text())
    by_index: dict[int, list[dict]] = {}
    for row in direct.get("rows", []):
        if row.get("index"):
            by_index.setdefault(int(row["index"]), []).append(row)
    inv_mod = load_inventory_module()
    extracted = inv_mod.extract_source(ROOT / "src" / "app.rs")
    controls = extracted["controls"]
    baseline_controls = controls if len(controls) == 171 else []
    if len(controls) != 171:
        baseline_errors = []
        for revision in (BASELINE_COMMIT, "HEAD"):
            try:
                baseline_source = subprocess.check_output(
                    ["git", "show", f"{revision}:src/app.rs"], cwd=ROOT, text=True, stderr=subprocess.DEVNULL
                )
                candidate = inv_mod.extract_controls(baseline_source)
                if len(candidate) == 171:
                    baseline_controls = candidate
                    break
                baseline_errors.append(f"{revision}: {len(candidate)} sites")
            except Exception as err:
                baseline_errors.append(f"{revision}: {err}")
        if len(baseline_controls) != 171:
            print(
                "warning: could not load baseline 171 controls from git "
                f"({'; '.join(baseline_errors)}); existing direct indices will not be promoted"
            )
            baseline_controls = []
    if len(baseline_controls) != 171:
        print(
            f"warning: baseline extractor returned {len(baseline_controls)} sites, expected 171; "
            "legacy direct-control indices will not be promoted"
        )
    current_by_stable = {row["stable_id"]: row for row in controls}
    baseline_stable = {
        BASELINE_ALIASES.get(row["stable_id"], row["stable_id"]) for row in baseline_controls
    }
    baseline_by_index = {idx: row for idx, row in enumerate(baseline_controls, 1)}
    rows = []
    direct_by_stable: dict[str, list[dict]] = {}
    if len(baseline_controls) == 171:
        for idx, drs in by_index.items():
            base = baseline_by_index.get(idx)
            if base is None:
                continue
            direct_by_stable.setdefault(base["stable_id"], []).extend(drs)
    for idx, base in enumerate(baseline_controls, 1):
        resolved_id = BASELINE_ALIASES.get(base["stable_id"], base["stable_id"])
        source = current_by_stable.get(resolved_id, base)
        role, status, assertions, rationale = classify(idx, source)
        drs = direct_by_stable.get(base["stable_id"], [])
        if drs:
            passed = [r for r in drs if r.get("status") == "PASS"]
            if len(passed) == len(drs):
                status = "TESTED_DIRECT"
                assertions = [f"fix4-direct-{idx}"]
                scenarios = sorted({r["scenario"] for r in passed})
                actions = "; ".join(r["action"] for r in passed)
                assertions_text = "; ".join(r["assertion"] for r in passed)
                rationale = f"FIX4 direct X11 click in {','.join(scenarios)}: {actions} -> {assertions_text}"
            else:
                status = "FAILED_DIRECT"
                assertions = [f"fix4-direct-{idx}"]
                rationale = "; ".join(f"{r['action']} -> {r['detail']}" for r in drs)
        rows.append({
            "index": idx,
            "stable_id": source.get("stable_id"),
            "source_line": source["line"],
            "function": source["function"],
            "expression": source["expression"],
            "static_id": source.get("static_id"),
            "dynamic": source.get("dynamic"),
            "role": role,
            "status": status,
            "assertions": assertions,
            "rationale": rationale,
            "direct_evidence": drs,
        })
    next_index = len(baseline_controls) + 1
    for source in controls:
        if source["stable_id"] in baseline_stable:
            continue
        rows.append({
            "index": next_index,
            "stable_id": source.get("stable_id"),
            "source_line": source["line"],
            "function": source["function"],
            "expression": source["expression"],
            "static_id": source.get("static_id"),
            "dynamic": source.get("dynamic"),
            "role": "additional semantic control added in re-audit remediation",
            "status": "ADDED_SEMANTIC_SITE",
            "assertions": [],
            "rationale": f"Added after the legacy 171-site baseline in {source['function']}; stable_id={source.get('stable_id')}; semantic Button/focus/keyboard behavior comes from the shared Button primitive and is not mapped to an old direct-control index.",
            "direct_evidence": [],
        })
        next_index += 1
    if len(controls) != 171:
        print(
            f"note: source Button/ListItem extractor now reports {len(controls)} sites; "
            f"{len(baseline_controls)} baseline sites kept stable indices and {len(controls)-len(baseline_controls)} new sites appended"
        )
    counts = Counter(r["status"] for r in rows)
    summary = {
        "source": "src/app.rs",
        "extractor": "scripts/build_ui_inventory.py:extract_source",
        "source_sha256": hashlib.sha256((ROOT / "src" / "app.rs").read_bytes()).hexdigest(),
        "total_button_like_sites": len(rows),
        "status_counts": dict(sorted(counts.items())),
        "direct_controls_report": str(args.direct),
        "direct_checks": {
            "total": direct.get("total"),
            "pass": direct.get("pass"),
            "fail": direct.get("fail"),
        },
        "additional_interactive_surface": extracted.get("additional_interactive_surface", {}),
        "denominator_note": extracted.get("denominator_note", ""),
        "baseline_sites": len(baseline_controls),
        "current_sites": len(controls),
        "note": "FIX4 maps legacy control-direct.json indices to baseline stable_ids before promoting PASS rows. TESTED_SHARED_COMPONENT remains conservative: a shared primitive/family is exercised, not every instance individually clicked; the extracted site count is a Button/ListItem subset, not the full interactive denominator. ADDED_SEMANTIC_SITE rows were added after the baseline and are listed separately.",
    }
    (args.out / "control-inventory.json").write_text(json.dumps({"summary": summary, "rows": rows}, ensure_ascii=False, indent=2))
    lines = [
        "# FIX4 control inventory",
        "",
        f"Source: `src/app.rs` (SHA-256 `{summary['source_sha256']}`)",
        f"Total button-like source sites: **{len(rows)}**",
        "",
        "Status counts:",
        "",
    ]
    for status, count in summary["status_counts"].items():
        lines.append(f"- `{status}`: **{count}**")
    lines += ["", "| # | Line | Function | ID/expression | Role | Status | Assertions / rationale |", "|---:|---:|---|---|---|---|---|"]
    for r in rows:
        ident = r["static_id"] or f"`{r['expression']}`"
        mapping = ", ".join(f"`{a}`" for a in r["assertions"]) if r["assertions"] else ""
        if mapping:
            mapping += " — "
        mapping += r["rationale"].replace("|", "/")
        lines.append(f"| {r['index']} | {r['source_line']} | `{r['function']}` | {ident} | {r['role']} | `{r['status']}` | {mapping} |")
    (args.out / "control-inventory.md").write_text("\n".join(lines) + "\n")
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0 if counts.get("FAILED_DIRECT", 0) == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
