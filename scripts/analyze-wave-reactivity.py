#!/usr/bin/env python3
"""Correlate captured Wave brightness/color with logged live music features."""
import json, subprocess, sys
from pathlib import Path
import numpy as np

if len(sys.argv) < 4:
    raise SystemExit('usage: analyze-wave-reactivity.py recording.nut metrics.jsonl capture_start_ms [crop]')
video, metrics_path = sys.argv[1], sys.argv[2]
capture_start_ms = float(sys.argv[3])
crop = sys.argv[4] if len(sys.argv) > 4 else '900x800+460+80'
w, h, x, y = [int(v) for v in crop.replace('+', 'x').split('x')]
cmd = [
    'ffmpeg','-v','error','-i',video,'-vf',f'crop={w}:{h}:{x}:{y}',
    '-f','rawvideo','-pix_fmt','rgb24','-'
]
proc = subprocess.run(cmd, capture_output=True, check=True)
frames = np.frombuffer(proc.stdout, dtype=np.uint8)
count = frames.size // (w*h*3)
frames = frames[:count*w*h*3].reshape(count,h,w,3).astype(np.float32)/255.0
brightness = frames.mean(axis=(1,2,3))
red = frames[:,:,:,0].mean(axis=(1,2))
green = frames[:,:,:,1].mean(axis=(1,2))
blue = frames[:,:,:,2].mean(axis=(1,2))
warmth = (red - blue) / np.maximum(red + blue, 1e-6)

rows=[]
for line in Path(metrics_path).read_text().splitlines():
    try:
        row=json.loads(line)
    except json.JSONDecodeError:
        continue
    row['energy']=row['low']*0.55+row['mid']*0.3+row['high']*0.15
    row['tilt']=row['high']-row['low']
    rows.append(row)
if len(rows)<8:
    raise SystemExit('not enough metrics rows')
ts=np.array([r['ts'] for r in rows],dtype=np.float64)
series={key:np.array([r[key] for r in rows],dtype=np.float32) for key in ('low','mid','high','pulse','energy','tilt')}
fps=30.0

def interp(values, times):
    return np.interp(times,ts,values,left=values[0],right=values[-1])

def pearson(a,b):
    if len(a)<8 or np.std(a)<1e-8 or np.std(b)<1e-8:
        return 0.0
    return float(np.corrcoef(a,b)[0,1])

best=None
# ffmpeg startup and capture scheduling lag varies; search a practical window.
for lag_ms in np.arange(-500,1501,25):
    times=capture_start_ms+lag_ms+np.arange(count)*(1000.0/fps)
    overlap=(times>=ts[0]+400)&(times<=ts[-1]-100)
    if overlap.sum()<30:
        continue
    score=pearson(brightness[overlap],interp(series['pulse'],times[overlap]))
    candidate=(score,lag_ms,overlap)
    if best is None or score>best[0]:
        best=candidate
score,lag_ms,overlap=best
times=capture_start_ms+lag_ms+np.arange(count)*(1000.0/fps)
sampled={key:interp(values,times) for key,values in series.items()}
result={
    'frames': int(count),
    'analyzed_frames': int(overlap.sum()),
    'best_capture_lag_ms': float(lag_ms),
    'brightness_mean': float(brightness.mean()),
    'brightness_range': float(brightness.max()-brightness.min()),
    'brightness_cv_percent': float(brightness.std()/max(brightness.mean(),1e-6)*100),
    'warmth_range': float(warmth.max()-warmth.min()),
    'metric_ranges': {key: float(values.max()-values.min()) for key,values in series.items()},
    'correlations': {
        'brightness_pulse': score,
        'brightness_energy': pearson(brightness[overlap],sampled['energy'][overlap]),
        'brightness_low': pearson(brightness[overlap],sampled['low'][overlap]),
        'brightness_mid': pearson(brightness[overlap],sampled['mid'][overlap]),
        'brightness_high': pearson(brightness[overlap],sampled['high'][overlap]),
        'warmth_tilt': pearson(warmth[overlap],sampled['tilt'][overlap]),
    },
}
print(json.dumps(result,indent=2))
