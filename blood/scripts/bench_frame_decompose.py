import os, subprocess, time, json
DISP=":175"; BIN="/tmp/out-ux5/yandexmusic-blood"
env={**os.environ,"DISPLAY":DISP}
import sys
sys.path.insert(0,"/home/ubuntu/repos/YandexMusic/blood/scripts")
from bench_targeted_next import make_fixture
from pathlib import Path
make_fixture(Path("/home/ubuntu/repos/YandexMusic/blood/fixtures"), Path("/tmp/fx10k"), 10000)
subprocess.run(["pkill","-x","yandexmusic-blo"],capture_output=True); time.sleep(0.6)
if not Path("/tmp/.X11-unix/X175").exists():
    subprocess.Popen(["Xvfb",DISP,"-screen","0","1280x800x24"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    time.sleep(1.5)
p=subprocess.Popen(BIN,env={**env,"BLOOD_MUSIC_FIXTURE_DIR":"/tmp/fx10k"},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,cwd="/tmp/fx10k")
time.sleep(6)
pid=str(p.pid)
def cpu():
    parts=open(f"/proc/{pid}/stat").read().split()
    return (int(parts[13])+int(parts[14]))/100.0
def xd(*a): subprocess.run(["xdotool",*a],env=env,capture_output=True)
xd("mousemove","85","160","click","1"); time.sleep(1.0)
xd("mousemove","600","100","click","1"); time.sleep(0.5)
subprocess.run(["xdotool","type","--delay","40","Needle"],env=env,capture_output=True)
time.sleep(2.0)
res={}
def burst(key, n, tag):
    c0=cpu()
    for i in range(n):
        xd("key",key); time.sleep(1.2)
    res[tag]=round((cpu()-c0)*1000/n,0)
burst("F15", 6, "noop_f15_ms_per_key")
burst("Right", 6, "caret_right_ms_per_key")
burst("e", 4, "content_e_ms_per_key")
print(json.dumps(res))
p.terminate()
