"""Framework-neutral black-box measurement of any GUI executable.
python external.py OUT.csv RUNS NAME=CMDLINE ... ; '|' separates arguments."""
import csv, os, subprocess, sys
from time import perf_counter as now, sleep
from winmon import *

IDLE = float(os.environ.get("IDLE", 6))

def measure(name, cmd, detailed):
    screen = Screen()
    t0 = now()
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    r = dict(name=name)
    try:
        hwnd = None
        while not hwnd and now() - t0 < 20:
            pids = {p.pid} if not detailed.get("multi") else {q.pid for q in tree(p.pid)}
            hs = windows(pids); hwnd = hs[0] if hs else None
            if not hwnd: sleep(0.001)
        if not hwnd: raise RuntimeError("no window")
        r["visible_ms"] = round((now() - t0) * 1e3, 1)
        win32gui.SetWindowPos(hwnd, win32con.HWND_TOPMOST, 0, 0, 0, 0, win32con.SWP_NOSIZE | win32con.SWP_NOMOVE | win32con.SWP_NOACTIVATE)
        # Content exists once a diagonal sample of the client area shows several colors.
        l, t = win32gui.ClientToScreen(hwnd, (0, 0)); _, _, cw, ch = win32gui.GetClientRect(hwnd)
        while now() - t0 < 20:
            c = {screen.at(l + 14 + i * 3, t + 62) for i in range(24)}
            if len(c) > 2: break
        r["content_ms"] = round((now() - t0) * 1e3, 1)
        r["client"] = f"{cw}x{ch}"
        if detailed.get("full"):
            sleep(4)
            procs = tree(p.pid)
            r |= memory(procs) | gpu_memory(procs)
            c, s, g, a = cycles(procs), switches(procs), gpu_ms(procs), now()
            sleep(IDLE)
            procs2 = tree(p.pid); d = now() - a
            r["idle_cpu_ms_per_s"] = round(cpu_ms(c, cycles(procs2)) / d, 3)
            r["idle_switches_per_s"] = round((switches(procs2) - s) / d, 1)
            r["idle_gpu_ms_per_s"] = round((gpu_ms(procs2) - g) / d, 3)
            c, g, a = cycles(procs2), gpu_ms(procs2), now()
            before = [screen.at(l + 40 + i * 5, t + ch * 2 // 3) for i in range(20)]
            for i in range(180):
                wheel(hwnd, -120); sleep(1 / 60)
            d = now() - a; procs3 = tree(p.pid)
            r["scroll_cpu_ms_per_s"] = round(cpu_ms(c, cycles(procs3)) / d, 2)
            r["scroll_gpu_ms_per_s"] = round((gpu_ms(procs3) - g) / d, 2)
            r["scroll_moved"] = before != [screen.at(l + 40 + i * 5, t + ch * 2 // 3) for i in range(20)]
            r["scroll_ws_mib"] = memory(procs3)["ws_mib"]
        procs = tree(p.pid)
        a = now(); close(hwnd)
        psutil.wait_procs(procs, timeout=10)
        r["close_ms"] = round((now() - a) * 1e3, 1); r["exit"] = p.poll()
    except Exception as e:
        r["error"] = repr(e)
    finally:
        for q in tree(p.pid):
            try: q.kill()
            except psutil.Error: pass
    return r

if __name__ == "__main__":
    rows = []
    apps = [a.split("=", 1) for a in sys.argv[3:]]
    for i in range(int(sys.argv[2])):
        for name, cmd in apps:
            multi = name in ("electron", "tauri")
            r = measure(name, cmd.split("|"), dict(full=i == 0 or os.environ.get("FULL"), multi=multi)); r["run"] = i
            rows.append(r); print(r, flush=True); sleep(0.4)
    keys = list(dict.fromkeys(k for r in rows for k in r))
    with open(sys.argv[1], "w", newline="") as f:
        c = csv.DictWriter(f, keys); c.writeheader(); c.writerows(rows)
