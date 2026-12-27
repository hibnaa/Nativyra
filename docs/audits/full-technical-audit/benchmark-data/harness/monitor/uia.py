"""CPU per frame before and after a UI Automation client activates the accessibility tree."""
import subprocess, sys
from time import perf_counter as now, sleep
from pywinauto import Application
from winmon import *
exe = sys.argv[1]; print("mode,n,uia,cpu_ms_per_mouse_move,private_mib")
for n in (200, 2000, 10000):
    p = subprocess.Popen([exe, "controls", str(n), "--cpu"])
    while not (h := windows({p.pid})): sleep(.01)
    sleep(1); q = [psutil.Process(p.pid)]
    for uia in (0, 1):
        if uia:
            Application(backend="uia").connect(process=p.pid, timeout=20).window(handle=h[0]).wrapper_object().children(); sleep(1)
        c = cycles(q)
        for i in range(100):
            win32gui.PostMessage(h[0], 0x0200, 0, (100 << 16) | (60 + i % 2 * 300)); sleep(.03)
        print("controls", n, uia, round(cpu_ms(c, cycles(q)) / 100, 3), memory(q)["private_mib"], sep=",", flush=True)
    close(h[0]); p.wait(20)
