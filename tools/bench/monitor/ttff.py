"""Time to first correct content. Captures a strip of the composited window repeatedly, then finds the
first capture that matches the settled picture. python ttff.py OUT.csv RUNS NAME=CMD|ARG ..."""
import csv, statistics, subprocess, sys
from time import perf_counter as now, sleep
import numpy as np
from PIL import ImageGrab
from winmon import *
rows = []; apps = [a.split("=", 1) for a in sys.argv[3:]]
for run in range(int(sys.argv[2])):
    for name, cmd in apps:
        multi = name in ("electron", "tauri"); t0 = now()
        p = subprocess.Popen(cmd.split("|"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        while True:
            hs = windows({q.pid for q in tree(p.pid)} if multi else {p.pid})
            if hs or now() - t0 > 15: break
            sleep(.001)
        h = hs[0]; visible = now() - t0
        win32gui.SetWindowPos(h, win32con.HWND_TOPMOST, 0, 0, 0, 0, win32con.SWP_NOSIZE | win32con.SWP_NOMOVE | win32con.SWP_NOACTIVATE)
        l, t = win32gui.ClientToScreen(h, (0, 0)); box = (l + 14, t + 130, l + 134, t + 190); shots = []
        while now() - t0 < visible + 1.3:
            shots.append((now() - t0, np.asarray(ImageGrab.grab(box, all_screens=True), dtype=np.int16)))
        last = shots[-1][1]; blank = last.std() < 2
        first = next(s for s, im in shots if np.abs(im - last).mean() < 3)
        rows.append(dict(name=name, run=run, visible_ms=round(visible * 1e3, 1), content_ms=round(first * 1e3, 1), shot_ms=round(1300 / len(shots), 1), blank=blank))
        procs = tree(p.pid); close(h); psutil.wait_procs(procs, timeout=8)
        for q in tree(p.pid): q.kill()
with open(sys.argv[1], "w", newline="") as f:
    w = csv.DictWriter(f, rows[0]); w.writeheader(); w.writerows(rows)
for name, _ in apps:
    r = [x for x in rows if x["name"] == name]; v = sorted(x["content_ms"] for x in r)
    print(name, "visible", statistics.median(x["visible_ms"] for x in r), "content med/min/max", statistics.median(v), v[0], v[-1], "shot", r[0]["shot_ms"], "blank", any(x["blank"] for x in r), flush=True)
