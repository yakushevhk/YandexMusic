#!/usr/bin/env python3
"""Physical deterministic search error-state matrix for the local-only Blood fixture.

Queries are deliberate fixture hooks (401/403/429/451/timeout/offline/error). They never
perform network I/O; they prove loading, terminal error and retry-input recovery rendering.
"""
import argparse, hashlib, json, shutil, sys, time
from pathlib import Path
from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).parent))
import evidence_followup as ev

def img_mae(a: Path, b: Path) -> float:
    ia=Image.open(a).convert("RGB"); ib=Image.open(b).convert("RGB")
    if ia.size != ib.size: return 255.0
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean)/3.0

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":111")
    ap.add_argument("--wgpu-lib", required=True)
    ap.add_argument("--blood-binary", required=True)
    args = ap.parse_args()
    out = Path(args.out); work = Path(args.work)
    shutil.rmtree(work, ignore_errors=True); work.mkdir(parents=True)
    shutil.rmtree(out, ignore_errors=True); out.mkdir(parents=True)
    shared = ev.prepare_shared_fixture(work)
    sb = ev.Sandbox(args)
    sb.cover_server = ev.CoverServer(shared["covers"]); sb.cover_server.__enter__()
    rows=[]
    try:
        sb.start(); sb.blood_fixture=shared["dir"]; sb.theme="dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        time.sleep(0.8)
        def click(x,y,settle=.3):
            env=sb.app_env("blood"); sb.activate_app(env); ox,oy=sb.window_origin
            sb.x("mousemove",str(ox+x),str(oy+y),env=env); time.sleep(.04); sb.x("click","1",env=env); time.sleep(settle)
        sb.key("ctrl+f", .35, "blood")
        click(600,112,.25)
        for q in ["401","403","429","451","timeout","offline","error"]:
            sb.key("ctrl+a", .08, "blood")
            sb.x("type","--clearmodifiers","--delay","5",q,env=sb.app_env("blood"))
            time.sleep(0.11)
            loading=out/f"{q}-loading.png"; sb.shot(loading)
            time.sleep(0.82)
            terminal=out/f"{q}-terminal.png"; sb.shot(terminal)
            def digest(p):
                im=Image.open(p).convert("RGB")
                return {"file":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest(),"size":list(im.size)}
            rows.append({"query":q,"expected":q,"loading":digest(loading),"terminal":digest(terminal),"status":"captured"})
            # Recovery input is a normal fixture query; this proves the terminal state does not wedge the field.
            sb.key("ctrl+a", .08, "blood")
            sb.x("type","--clearmodifiers","--delay","5","tone",env=sb.app_env("blood"))
            time.sleep(.82)
            rec=out/f"{q}-recovery-tone.png"; sb.shot(rec)
            rows[-1]["recovery_tone"]=digest(rec)
            load_diff=img_mae(loading,terminal); recovery_diff=img_mae(terminal,rec)
            rows[-1]["loading_terminal_mae"]=round(load_diff,4)
            rows[-1]["terminal_recovery_mae"]=round(recovery_diff,4)
            rows[-1]["status"]="PASS" if load_diff > 0.01 and recovery_diff > 0.01 else "FAIL"
        (out/"error-matrix.json").write_text(json.dumps({
            "schema":1,
            "boundary":"deterministic local fixture hooks only; no network, no real provider statuses",
            "blood_binary":str(Path(args.blood_binary).resolve()),
            "blood_binary_sha256":ev.sha256_file(Path(args.blood_binary)),
            "total":len(rows),
            "passed":sum(1 for r in rows if r["status"] == "PASS"),
            "failed":sum(1 for r in rows if r["status"] == "FAIL"),
            "queries":rows,
        },indent=2)+"\n")
        print(json.dumps({"rows":len(rows),"passed":sum(r["status"]=="PASS" for r in rows),"out":str(out)},indent=2))
        return 0 if all(r["status"]=="PASS" for r in rows) else 1
    finally:
        try: sb.stop_app()
        except Exception: pass
        try: sb.stop()
        except Exception: pass

if __name__ == "__main__":
    raise SystemExit(main())
