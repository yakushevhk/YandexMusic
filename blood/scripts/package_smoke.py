#!/usr/bin/env python3
"""Clean-extract smoke test for the Linux Blood package archive."""
from __future__ import annotations
import argparse, json, os, shutil, subprocess, sys, tarfile, time
from pathlib import Path
from PIL import Image, ImageStat
sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402


def safe_extract(archive: Path, dest: Path) -> Path:
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    with tarfile.open(archive, "r:gz") as tf:
        for member in tf.getmembers():
            name = member.name
            if name.startswith("/") or ".." in Path(name).parts:
                raise RuntimeError(f"unsafe archive member: {name}")
        tf.extractall(dest)
    root = dest / "yandexmusic-blood"
    if not (root / "run.sh").exists():
        raise RuntimeError("archive lacks yandexmusic-blood/run.sh")
    return root


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--archive", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":133")
    args = ap.parse_args()
    args.wgpu_lib = "/nonexistent-package-smoke"  # run.sh must use its bundled lib, not this path
    args.blood_binary = "/nonexistent-package-smoke"
    args.rust_binary = ""
    archive = Path(args.archive).resolve()
    out = Path(args.out).resolve(); out.mkdir(parents=True, exist_ok=True)
    extract_root = safe_extract(archive, Path(args.work).resolve() / "clean-extract")
    checksum = subprocess.run(["sha256sum", "-c", "SHA256SUMS"], cwd=extract_root, text=True,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if checksum.returncode != 0:
        raise RuntimeError("package SHA256SUMS verification failed:\n" + checksum.stdout[-4000:])
    sb = ev.Sandbox(args)
    try:
        sb.start()
        env = sb.env.copy()
        env.pop("LD_LIBRARY_PATH", None)
        proc = subprocess.Popen([str(extract_root / "run.sh")], cwd=extract_root, env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        sb.app_proc = proc
        deadline = time.time() + 8.0
        window = None
        while time.time() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"packaged app exited early rc={proc.returncode}")
            res = subprocess.run(["xdotool", "search", "--name", "YandexMusic"], env=sb.env,
                                 text=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
            ids = [x for x in res.stdout.splitlines() if x.strip()]
            if ids:
                window = ids[-1].strip()
                break
            time.sleep(0.2)
        if not window:
            raise RuntimeError("packaged app did not map a YandexMusic window")
        sb.window = window
        sb.app_pid = proc.pid
        sb.update_origin()
        time.sleep(1.2)
        shot = out / "clean-extract-launch.png"
        sb.shot(shot)
        im = Image.open(shot).convert("RGB")
        stat = ImageStat.Stat(im)
        nonuniform = any((hi - lo) > 8 for lo, hi in im.getextrema())
        result = {
            "archive": str(archive),
            "archive_bytes": archive.stat().st_size,
            "archive_sha256": ev.sha256_file(archive),
            "sha256sums_verified": True,
            "process_alive": proc.poll() is None,
            "window": window,
            "screenshot": str(shot),
            "screenshot_mean_rgb": [round(x, 3) for x in stat.mean],
            "nonuniform_content": nonuniform,
            "passed": bool(proc.poll() is None and nonuniform),
        }
        (out / "clean-extract-launch.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1
    finally:
        sb.stop()


if __name__ == "__main__":
    raise SystemExit(main())
