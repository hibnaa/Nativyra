"""Real app: control-count scaling, repeated open/close, two instances, callback panic, minimize/restore, UIA client cost."""
import csv, os, statistics, subprocess, sys
from time import perf_counter as now, sleep
from winmon import *
exe = sys.argv[1]
def start(*args):
    t = now(); p = subprocess.Popen([exe, *args], stderr=subprocess.PIPE, text=True, errors="replace")
    while not (h := windows({p.pid})) and now() - t < 25 and p.poll() is None: sleep(.002)
    return p, (h or [0])[0], (now() - t) * 1e3
def stats(p): q = [psutil.Process(p.pid)]; return memory(q), gpu_memory(q)
print("kind,mode,n,window_ms,ws_mib,private_mib,vram_mib,committed_mib,resize_cpu_ms,close_ms")
for m in ([], ["--cpu"]):
    for n in (100, 1000, 10000, 100000):
        p, h, t = start("controls", str(n), *m); sleep(1.5); a, g = stats(p); q = [psutil.Process(p.pid)]
        c = cycles(q)
        for i in range(10): win32gui.SetWindowPos(h, 0, 0, 0, 800 + i % 2 * 40, 600, win32con.SWP_NOMOVE | win32con.SWP_NOACTIVATE); sleep(.12)
        r = cpu_ms(c, cycles(q)) / 10; k = now(); close(h); p.wait(30)
        print("controls", "cpu" if m else "gpu", n, round(t, 1), a["ws_mib"], a["private_mib"], g["vram_dedicated_mib"], g["gpu_committed_mib"], round(r, 2), round((now() - k) * 1e3), sep=",", flush=True)
bad = 0; ts = []; cs = []
for i in range(25):
    p, h, t = start("controls", "50", *(["--cpu"] if i % 5 == 4 else [])); 
    if i % 3 == 0: sleep(.2)
    k = now(); close(h); rc = p.wait(20); bad += rc != 0; ts.append(t); cs.append((now() - k) * 1e3)
print("open_close,25,failures", bad, "close p50/max", round(statistics.median(cs)), round(max(cs)), flush=True)
a, h1, _ = start("controls", "200"); b, h2, _ = start("controls", "200"); sleep(1.5)
print("two_instances", [stats(x)[0]["ws_mib"] for x in (a, b)], [stats(x)[1]["gpu_committed_mib"] for x in (a, b)], flush=True)
for h, x in ((h1, a), (h2, b)): close(h); x.wait(10)
p, h, _ = start("table", "1000000"); sleep(1); base = stats(p)
for i in range(30): win32gui.ShowWindow(h, 6 if i % 2 == 0 else 9); sleep(.08)
sleep(.5); after = stats(p)
print("minimize_restore_30x", base[0]["ws_mib"], "->", after[0]["ws_mib"], base[1]["gpu_committed_mib"], "->", after[1]["gpu_committed_mib"], "alive", p.poll() is None, flush=True); close(h); p.wait(10)
p, h, _ = start("crash", "1"); sleep(.8)
l = (30 << 16) | 30
for m_ in (0x0200, 0x0201, 0x0202): win32gui.PostMessage(h, m_, 1 if m_ == 0x0201 else 0, l)
win32gui.PostMessage(h, win32con.WM_KEYDOWN, 0x42, 0x00300001)
try: rc = p.wait(5)
except subprocess.TimeoutExpired: rc = "alive"; p.kill()
print("callback_panic exit", rc, p.stderr.read()[:300].replace("\n", " | "))
