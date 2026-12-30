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
res={}
# 1. idle on home, nothing focused
c0=cpu(); time.sleep(5); res["idle_home_cpu_ms_per_s"]=round((cpu()-c0)/5*1000,1)
# 2. search field FOCUSED but no typing (caret blinking?)
xd("mousemove","85","160","click","1"); time.sleep(1.0)
xd("mousemove","600","100","click","1"); time.sleep(0.6)
c0=cpu(); time.sleep(5); res["focused_idle_cpu_ms_per_s"]=round((cpu()-c0)/5*1000,1)
# 3. single keystroke cost isolated: 10 keys with long gaps
subprocess.run(["xdotool","type","--delay","40","Needle"],env=env,capture_output=True)
time.sleep(1.5)
c0=cpu()
for i in range(10):
    xd("key","e" if i%2==0 else "BackSpace")
    time.sleep(1.5)
c1=cpu()
base=res["focused_idle_cpu_ms_per_s"]*1.5/1000*10
res["keys10_cpu_total_ms"]=round((c1-c0)*1000,0)
res["keys10_minus_baseline_ms"]=round((c1-c0)*1000-base,0)
res["per_key_net_ms"]=round(((c1-c0)*1000-base)/10,0)
print(json.dumps(res))
p.terminate()
