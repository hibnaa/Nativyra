"""Start the real desktop app with content that exceeds the atlas and record what the host does."""
import subprocess, sys
from time import perf_counter as now, sleep
from winmon import *
exe = sys.argv[1]
for args in (["controls", "500"], ["controls", "2000"], ["controls", "4000"], ["editor", "200"], ["editor", "440"], ["editor", "512"]):
    p = subprocess.Popen([exe, *args], stderr=subprocess.PIPE, text=True, encoding="utf8", errors="replace")
    t = now()
    while not (h := windows({p.pid})) and now() - t < 10: sleep(.005)
    if args[0] == "controls": win32gui.SetWindowPos(h[0], 0, 0, 0, 1900, 1040, win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
    elif args[0] == "editor": win32gui.SetWindowPos(h[0], 0, 0, 0, 900, 300, win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
    sleep(2)
    procs = [psutil.Process(p.pid)]; g = gpu_memory(procs); m = memory(procs)
    close(h[0]); p.wait(10)
    err = [l for l in p.stderr.read().splitlines() if "GPU" in l]
    print(args, "vram", g["vram_dedicated_mib"], "ws", m["ws_mib"], "exit", p.returncode, err, flush=True)
