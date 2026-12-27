"""Idle, minimized, covered and background-update cost of the real app. All cases run side by side:
each is measured by its own process cycle counter, so they do not share a clock."""
import os, subprocess, sys
from time import perf_counter as now, sleep
from winmon import *
CASES = [("idle", "controls 200", "auto", 5), ("idle", "controls 200", "dx12", 5), ("idle", "controls 200", "cpu", 5),
         ("minimized", "controls 200", "auto", 6), ("tick60_visible", "tick 60", "auto", 5), ("tick60_minimized", "tick 60", "auto", 6),
         ("tick60_visible", "tick 60", "cpu", 5), ("tick60_hidden", "tick 60", "auto", 0)]
KEYS = 'case app backend cpu_ms_per_s wakeups_per_s gpu_ms_per_s ws_mib private_mib threads handles vram_mib shared_mib committed_mib'.split()

def measure(exe, seconds, cases=CASES):
    rows = []
    for i in range(0, len(cases), 4):
        live = []
        for name, args, backend, show in cases[i:i + 4]:
            env = dict(os.environ); env.pop("WGPU_BACKEND", None)
            if backend == "dx12": env["WGPU_BACKEND"] = "dx12"
            p = subprocess.Popen([exe, *args.split()] + (["--" + backend] if backend in ("cpu", "adaptive") else []), env=env)
            t = now()
            while not (h := windows({p.pid})) and now() - t < 10: sleep(.005)
            win32gui.SetWindowPos(h[0], 0, len(live) * 450, 30, 440, 500, win32con.SWP_NOACTIVATE)
            if show != 5: win32gui.ShowWindow(h[0], show)
            live.append((name, args, backend, p, h[0]))
        # A window that is not shown gives the GPU back after five seconds.
        sleep(8 if any(c[3] != 5 for c in cases[i:i + 4]) else 3)
        a = [(cycles([psutil.Process(l[3].pid)]), switches([psutil.Process(l[3].pid)]), gpu_ms([psutil.Process(l[3].pid)]), now()) for l in live]
        sleep(seconds)
        for l, (c, s, g, t) in zip(live, a):
            q = [psutil.Process(l[3].pid)]; d = now() - t
            m, v = memory(q), gpu_memory(q)
            row = (l[0], l[1], l[2], round(cpu_ms(c, cycles(q)) / d, 4), round((switches(q) - s) / d, 2), round((gpu_ms(q) - g) / d, 3),
                  m["ws_mib"], m["private_mib"], m["threads"], m["handles"], *v.values())
            rows.append(dict(zip(KEYS, row)))
            print(*row, sep=",", file=sys.stderr, flush=True)
        for l in live: close(l[4])
        for l in live: l[3].wait(10)
    return rows

if __name__ == "__main__":
    import csv
    w = csv.DictWriter(sys.stdout, KEYS, lineterminator="\n"); w.writeheader()
    w.writerows(measure(sys.argv[1], float(sys.argv[2])))
