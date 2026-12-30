#!/usr/bin/env python3
"""Physical local-file security matrix for Blood fixture import/persistence paths.

All cases use isolated HOME/state directories and synthetic files only. The matrix proves that
fixed-name local handoffs reject invalid JSON/WAV, oversize input, directories and symlinks; it
never reads or writes outside the sandbox beyond the user-created fixture symlink target.
"""
import argparse, json, os, shutil, sys, time, hashlib
from pathlib import Path
from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).parent))
import evidence_followup as ev

def mae(a: Path, b: Path) -> float:
    ia=Image.open(a).convert('RGB'); ib=Image.open(b).convert('RGB')
    if ia.size != ib.size: return 255.0
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean)/3.0

def digest(p: Path):
    im=Image.open(p).convert('RGB')
    return {"file":p.name,"sha256":hashlib.sha256(p.read_bytes()).hexdigest(),"size":list(im.size)}

def main() -> int:
    ap=argparse.ArgumentParser()
    ap.add_argument('--out',required=True); ap.add_argument('--work',required=True)
    ap.add_argument('--display',default=':114'); ap.add_argument('--wgpu-lib',required=True); ap.add_argument('--blood-binary',required=True)
    args=ap.parse_args()
    out=Path(args.out); work=Path(args.work)
    shutil.rmtree(work,ignore_errors=True); work.mkdir(parents=True)
    shutil.rmtree(out,ignore_errors=True); out.mkdir(parents=True)
    shared=ev.prepare_shared_fixture(work)
    sb=ev.Sandbox(args); sb.cover_server=ev.CoverServer(shared['covers']); sb.cover_server.__enter__()
    rows=[]
    try:
        sb.start(); sb.blood_fixture=shared['dir']; sb.theme='dark'; sb.launch_blood('dark',1280,800,shared['dir'])
        time.sleep(.8)
        def click(x,y,settle=.55):
            env=sb.app_env('blood'); sb.activate_app(env); ox,oy=sb.window_origin
            sb.x('mousemove',str(ox+x),str(oy+y),env=env); time.sleep(.05); sb.x('click','1',env=env); time.sleep(settle)
        # Correct fixture playlist pin center, then tall layout matching interaction_audit.
        click(130,532,.6)
        sb.x('windowsize',sb.window,'1024','950',env=sb.app_env('blood')); time.sleep(.5); sb.update_origin()
        state_dir=sb.home/'.config/yandexmusic-blood'; state_dir.mkdir(parents=True,exist_ok=True)
        def shoot_case(name, setup, x, y, check):
            for f in ('import.wav','playlist-export.json'):
                fp = state_dir / f
                try:
                    if fp.is_dir() and not fp.is_symlink(): shutil.rmtree(fp)
                    else: fp.unlink()
                except FileNotFoundError: pass
            setup()
            before=out/f'{name}-before.png'; after=out/f'{name}-after.png'
            sb.shot(before); click(x,y,.75); sb.shot(after)
            state_file=state_dir/'state.json'
            state_txt=state_file.read_text(errors='replace') if state_file.exists() else ''
            copied=list(state_dir.glob('local-import-*.wav'))
            ok,detail=check(state_txt,copied)
            visual=mae(before,after)
            rows.append({'case':name,'status':'PASS' if ok and visual>0.003 else 'FAIL','detail':detail,'visual_mae':round(visual,4),'before':digest(before),'after':digest(after),'copied_local_imports':[p.name for p in copied]})
        def no_import_txt(txt,copied): return (not copied and 'local-import-' not in txt, f'no imported WAV persisted/copied; copied={len(copied)}')
        def invalid_wav():
            (state_dir/'import.wav').write_bytes(b'not a valid synthetic wav')
        shoot_case('wav-invalid-bytes',invalid_wav,735,365,no_import_txt)
        def symlink_wav():
            os.symlink(shared['dir']/'tone-alpha.wav',state_dir/'import.wav')
        shoot_case('wav-symlink-rejected',symlink_wav,735,365,no_import_txt)
        def oversized_wav():
            with (state_dir/'import.wav').open('wb') as fh: fh.truncate(33554433)
        shoot_case('wav-oversize-rejected',oversized_wav,735,365,no_import_txt)
        def directory_wav():
            (state_dir/'import.wav').mkdir()
        shoot_case('wav-directory-rejected',directory_wav,735,365,no_import_txt)
        def invalid_playlist_json():
            (state_dir/'playlist-export.json').write_text('{invalid json',encoding='utf-8')
        def no_playlist(txt,_copied):
            return ('pl-imported-' not in txt, 'no imported playlist persisted')
        shoot_case('playlist-invalid-json',invalid_playlist_json,744,320,no_playlist)
        def symlink_playlist():
            target=work/'outside-playlist.json'; target.write_text('{"id":"pl-outside","name":"Outside Playlist","description":"","track_ids":["tone-alpha"],"readonly":false}')
            os.symlink(target,state_dir/'playlist-export.json')
        shoot_case('playlist-symlink-rejected',symlink_playlist,744,320,no_playlist)
        result={'schema':1,'boundary':'isolated local fixture/state only; fixed leaf names; no secrets/network/protected content','blood_binary':str(Path(args.blood_binary).resolve()),'blood_binary_sha256':ev.sha256_file(Path(args.blood_binary)),'total':len(rows),'passed':sum(1 for r in rows if r['status'] == 'PASS'),'failed':sum(1 for r in rows if r['status'] == 'FAIL'),'rows':rows,
                'source_invariants':['import handoff leaf is exactly state_dir/import.wav','playlist import handoff leaf is exactly state_dir/playlist-export.json','state: resolution rejects nested separators and dot-dot leaves',' WAV cap is 32 MiB; playlist/state JSON cap is 4 MiB']}
        (out/'security-matrix.json').write_text(json.dumps(result,indent=2)+'\n')
        print(json.dumps({'total':len(rows),'passed':sum(r['status']=='PASS' for r in rows),'failed':sum(r['status']=='FAIL' for r in rows)},indent=2))
        return 0 if all(r['status']=='PASS' for r in rows) else 1
    finally:
        try: sb.stop_app()
        except Exception: pass
        try: sb.stop()
        except Exception: pass

if __name__=='__main__': raise SystemExit(main())
