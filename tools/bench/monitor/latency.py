"""Posted key press to composited pixel change, for the real desktop app.
python latency.py EXE SAMPLES ; PostMessage starts after the hardware and OS input stack, the
end is a GetPixel read of the DWM-composited desktop, before scanout and panel response."""
import os, subprocess, sys, random
from time import perf_counter as now, sleep
from winmon import *
exe, count = sys.argv[1], int(sys.argv[2])
screen = Screen()

def start(args, backend):
    env = dict(os.environ); env.pop("WGPU_BACKEND", None)
    if backend not in ("auto", "cpu"): env["WGPU_BACKEND"] = backend
    p = subprocess.Popen([exe, *args] + (["--cpu"] if backend == "cpu" else []), env=env, stderr=subprocess.PIPE, text=True, errors="replace")
    t = now()
    while not (h := windows({p.pid})) and now() - t < 10: sleep(.005)
    win32gui.SetWindowPos(h[0], win32con.HWND_TOPMOST, 0, 0, 1900 if args[0] == "dense" else 800, 1040 if args[0] == "dense" else 600, win32con.SWP_NOACTIVATE)
    sleep(1.2)
    return p, h[0]

def press(h, x, y, limit=5):
    a = screen.at(x, y); t = now()
    win32gui.PostMessage(h, win32con.WM_KEYDOWN, 0x42, 0x00300001)
    while screen.at(x, y) == a:
        if now() - t > limit: return None
    d = (now() - t) * 1e3
    win32gui.PostMessage(h, win32con.WM_KEYUP, 0x42, 0xC0300001)
    return d

t = now(); [screen.at(300, 300) for _ in range(200)]
print("probe_read_ms", round((now() - t) * 5, 3))
print("case,backend,n,mean,p50,p95,p99,min,max")
for backend in ("vulkan", "dx12", "gl", "cpu"):
    p, h = start(["latency", "1"], backend)
    l, t0 = win32gui.ClientToScreen(h, (0, 0))
    v = []
    for _ in range(count):
        d = press(h, l + 300, t0 + 300)
        if d: v.append(d)
        sleep(random.uniform(.02, .05))
    close(h); p.wait(10); q = percentiles(v)
    print("key_to_screen", backend, *[round(x, 2) for x in q.values()], sep=",", flush=True)
for n in ("600", "1500"):
    p, h = start(["dense", n], "auto")
    l, t0 = win32gui.ClientToScreen(h, (0, 0))
    d = [press(h, l + 30, t0 + 30) for _ in range(4) if not sleep(.3)]
    vram = gpu_memory([psutil.Process(p.pid)])["vram_dedicated_mib"]
    close(h); p.wait(10)
    print("dense_labels", n, "first press ms then repeats", [round(x, 1) if x else None for x in d], "vram", vram, [x for x in p.stderr.read().splitlines() if "GPU" in x])
