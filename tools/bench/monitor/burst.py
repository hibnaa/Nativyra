"""Drive Renderer::Adaptive to the GPU and back while looking at the screen.
python burst.py EXE ; the window must never show anything but its own colors."""
import os, subprocess, sys
from time import perf_counter as now, sleep
from winmon import *

p = subprocess.Popen([os.path.abspath(sys.argv[1]), "burst", "1", "--adaptive"])
q, start = [psutil.Process(p.pid)], now()
while not (h := windows({p.pid})): sleep(.005)
h = h[0]
# With "under", the window opens below the resting pointer.
left, top = (max(0, v - 300) for v in win32gui.GetCursorPos()) if "under" in sys.argv else (0, 0)
win32gui.SetWindowPos(h, win32con.HWND_TOPMOST, left, top, 1900, 1000, win32con.SWP_NOACTIVATE)
sleep(.8)
screen, seen, used, x, y = Screen(), {}, [], *win32gui.ClientToScreen(h, (100, 100))
last = 0
while now() - start < 18:
    c = f"{screen.at(x, y):06x}"
    seen[c] = seen.get(c, 0) + 1
    if now() - last > 1:
        last = now()
        used.append(gpu_memory(q)["vram_dedicated_mib"])
        if used[-1] == 0 and max(used) > 0: break
s = switches(q); sleep(1)
print("colors (BGR)", seen)
print("VRAM each second", used)
print("wakeups per second at the end", switches(q) - s, memory(q))
close(h); code = p.wait(5)
good = len(seen) == 2 and max(used) > 0 and used[-1] == 0 and code == 0
print("ok" if good else "FAILED"); sys.exit(not good)
