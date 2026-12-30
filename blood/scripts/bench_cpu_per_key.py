import os, subprocess, time, json
DISP=":175"; BIN="/tmp/out-ux5/yandexmusic-blood"
env={**os.environ,"DISPLAY":DISP}
import sys
sys.path.insert(0,"/home/ubuntu/repos/YandexMusic/blood/scripts")
from bench_targeted_next import make_fixture
from pathlib import Path
make_fixture(Path("/home/ubuntu/repos/YandexMusic/blood/fixtures"), Path("/tmp/fx10k"), 10000)
subprocess.Popen(["Xvfb",DISP,"-screen","0","1280x800x24"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
time.sleep(1.5)
p=subprocess.Popen(BIN,env={**env,"BLOOD_MUSIC_FIXTURE_DIR":"/tmp/fx10k"},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,cwd="/tmp/fx10k")
time.sleep(6)
pid=str(p.pid)
def cpu():
    parts=open(f"/proc/{pid}/stat").read().split()
    return (int(parts[13])+int(parts[14]))/100.0  # seconds
def xd(*a): subprocess.run(["xdotool",*a],env=env,capture_output=True)
# baseline idle cpu
c0=cpu(); time.sleep(3); c1=cpu()
idle_per_s=(c1-c0)/3*1000
# navigate search, focus
xd("mousemove","85","160","click","1"); time.sleep(1.0)
xd("mousemove","600","100","click","1"); time.sleep(0.5)
subprocess.run(["xdotool","type","--delay","40","Needle"],env=env,capture_output=True)
time.sleep(1.5)
# burst: 20 alternating e/BackSpace keystrokes, measure cpu
c0=cpu()
t0=time.monotonic()
N=20
for i in range(N):
    xd("key","e" if i%2==0 else "BackSpace")
    time.sleep(0.35)  # let each render complete
wall=time.monotonic()-t0
c1=cpu()
total_ms=(c1-c0)*1000
print(json.dumps({
 "idle_cpu_ms_per_s": round(idle_per_s,2),
 "keystrokes": N,
 "wall_s": round(wall,1),
 "cpu_total_ms": round(total_ms,1),
 "cpu_per_keystroke_ms": round(total_ms/N,1),
 "note": "cpu across all 38 threads; filter compute at 10k is sub-ms cached, so this is render+raster cost"
}))
p.terminate()
