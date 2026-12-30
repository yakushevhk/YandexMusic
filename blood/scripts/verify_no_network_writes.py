#!/usr/bin/env python3
"""Validate that representative synthetic local writes produce no inet network syscalls.

Uses strace network syscall capture around the real Linux binary in the isolated X11/Pulse
sandbox. UNIX sockets for X11/PulseAudio are expected; any AF_INET/AF_INET6 address use fails.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402

INET_RE = re.compile(r"AF_INET6?\b")


def ppid_of(pid: int) -> int:
    try:
        return int(Path(f"/proc/{pid}/stat").read_text().split()[3])
    except Exception:
        return 0


def is_descendant(pid: int, root: int) -> bool:
    cur = pid
    for _ in range(32):
        ppid = ppid_of(cur)
        if ppid == root:
            return True
        if ppid <= 1 or ppid == cur:
            return False
        cur = ppid
    return False


def find_strace_child(binary: Path, root: int, timeout: float = 8.0) -> int:
    deadline = time.monotonic() + timeout
    want = str(binary.resolve())
    while time.monotonic() < deadline:
        for ent in Path("/proc").iterdir():
            if not ent.name.isdigit():
                continue
            pid = int(ent.name)
            try:
                if os.readlink(ent / "exe") == want and is_descendant(pid, root):
                    return pid
            except OSError:
                pass
        time.sleep(0.03)
    raise RuntimeError("straced app process was not found")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":145")
    ap.add_argument("--blood-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve(); out.mkdir(parents=True, exist_ok=True)
    shared = ev.prepare_shared_fixture(Path(args.work).resolve())
    sb = ev.Sandbox(args)
    trace_base = out / "network-syscalls"
    try:
        sb.start()
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        env = sb.env.copy()
        env.update({"BLOOD_MUSIC_FIXTURE_DIR": str(shared["dir"]), "BLOOD_MUSIC_THEME": "dark", "BLOOD_MUSIC_LANG": "ru", "BLOOD_SEARCH_DEBOUNCE_MS": "550"})
        log = (out / "logs" / "blood-runtime.log").open("ab")
        proc = subprocess.Popen([
            "strace", "-ff", "-o", str(trace_base), "-e", "trace=network", str(Path(args.blood_binary).resolve())
        ], cwd=str(ev.BLOOD_ROOT), env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        sb.app_proc = proc
        app_pid = find_strace_child(Path(args.blood_binary), proc.pid)
        sb.app_pid = app_pid
        sb.window = sb.wait_window(app_pid)
        sb.activate_app(sb.app_env("blood"))
        time.sleep(0.5)
        # Representative non-secret local writes: theme, volume/mute, like/dislike and queue state.
        for key in ("t", "Up", "Down", "m", "m", "space", "f", "d"):
            sb.key(key, 0.12, "blood")
        time.sleep(1.4)
        state = sb.home / ".config" / "yandexmusic-blood" / "state.json"
        try:
            os.kill(app_pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        time.sleep(0.4)
        sb.stop_app()
        deadline = time.monotonic() + 3.0
        while proc.poll() is None and time.monotonic() < deadline:
            time.sleep(0.05)
        traces = sorted(out.glob("network-syscalls*"))
        text = "\n".join(p.read_text(errors="replace") for p in traces if p.is_file())
        inet_lines = [line for line in text.splitlines() if INET_RE.search(line)]
        result = {
            "generated_at": ev.now_iso(),
            "blood_binary": str(Path(args.blood_binary).resolve()),
            "blood_binary_sha256": ev.sha256_file(Path(args.blood_binary)),
            "trace_files": [p.name for p in traces],
            "state_write_present": state.exists(),
            "inet_syscall_lines": inet_lines[:50],
            "unix_sockets_expected": "AF_UNIX" in text,
            "passed": state.exists() and not inet_lines,
            "assertion": "representative synthetic local writes create state.json while strace network capture contains no AF_INET/AF_INET6 use",
        }
        (out / "no-network-writes.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps({"passed": result["passed"], "inet_lines": len(inet_lines), "state": state.exists()}), flush=True)
        return 0 if result["passed"] else 1
    finally:
        sb.stop()


if __name__ == "__main__":
    raise SystemExit(main())
