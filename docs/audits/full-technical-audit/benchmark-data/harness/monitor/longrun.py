"""Presented-surface run: three backends side by side, constant updates, periodic memory samples."""
import os, subprocess, sys
from time import perf_counter as now, sleep
from winmon import *
exe, secs = sys.argv[1], int(sys.argv[2]); live = []
print("s,backend,private_mib,ws_mib,vram_mib,committed_mib,handles")
for i, b in enumerate(("vulkan", "dx12", "cpu")):
    env = dict(os.environ); env["WGPU_BACKEND"] = b if b != "cpu" else "vulkan"
    p = subprocess.Popen([exe, "table", "1000000"] + ["--cpu"] * (b == "cpu"), env=env)
    while not (h := windows({p.pid})): sleep(.01)
    win32gui.SetWindowPos(h[0], 0, i * 600, 40, 590, 700, win32con.SWP_NOACTIVATE); live.append((b, p, h[0]))
sleep(3); t = now(); nxt = 0; k = 0
while now() - t < secs:
    for b, p, h in live: wheel(h, -120 if k % 400 < 300 else 120)
    k += 1; sleep(1 / 60)
    if now() - t >= nxt:
        for b, p, h in live:
            m, g = memory([psutil.Process(p.pid)]), gpu_memory([psutil.Process(p.pid)])
            print(round(now() - t), b, m["private_mib"], m["ws_mib"], g["vram_dedicated_mib"], g["gpu_committed_mib"], m["handles"], sep=",", flush=True)
        nxt += 10
for b, p, h in live: close(h); print(b, "exit", p.wait(15))
