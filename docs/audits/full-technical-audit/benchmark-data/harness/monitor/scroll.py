"""Wheel scrolling cost across frameworks, reported only with proof that the content moved.
python scroll.py OUT.csv NAME=CMD|ARG ..."""
import csv, subprocess, sys
from time import perf_counter as now, sleep
from PIL import ImageGrab
from winmon import *
rows = []
for a in sys.argv[2:]:
    name, cmd = a.split("=", 1)
    p = subprocess.Popen(cmd.split("|"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    multi = name in ("electron", "tauri"); t0 = now()
    while now() - t0 < 15:
        hs = windows({q.pid for q in tree(p.pid)} if multi else {p.pid})
        if hs: break
        sleep(.02)
    h = hs[0]
    win32gui.SetWindowPos(h, win32con.HWND_TOPMOST, 0, 0, 0, 0, win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE)
    sleep(2.5)
    l, t = win32gui.ClientToScreen(h, (0, 0)); x, y = l + 300, t + 350
    # Deepest child under the point: WebView2 and WinUI host their content in child windows.
    target = h
    while True:
        c = win32gui.ChildWindowFromPoint(target, win32gui.ScreenToClient(target, (x, y)))
        if not c or c == target: break
        target = c
    box = (l + 14, t + 110, l + 500, t + 560); before = ImageGrab.grab(box, all_screens=True).tobytes()
    cx, cy = win32gui.ScreenToClient(target, (x, y))
    win32gui.PostMessage(target, win32con.WM_MOUSEMOVE, 0, cy << 16 | cx)
    procs = tree(p.pid); c, a0 = cycles(procs), now()
    for i in range(180):
        win32gui.PostMessage(target, win32con.WM_MOUSEWHEEL, (-120 & 0xffff) << 16, y << 16 | x); sleep(1 / 60)
    d = now() - a0; cpu = cpu_ms(c, cycles(procs)) / d
    sleep(.4); moved = before != ImageGrab.grab(box, all_screens=True).tobytes()
    r = dict(name=name, moved=moved, scroll_cpu_ms_per_s=round(cpu, 1), wheel_hz=round(180 / d, 1), ws_mib=memory(procs)["ws_mib"])
    rows.append(r); print(r, flush=True); close(h); psutil.wait_procs(procs, timeout=8)
    for q in tree(p.pid): q.kill()
with open(sys.argv[1], "w", newline="") as f:
    w = csv.DictWriter(f, rows[0]); w.writeheader(); w.writerows(rows)
