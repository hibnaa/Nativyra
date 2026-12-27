"""Which thread wakes an idle app: per-thread switches and CPU, with the module that owns the thread start."""
import ctypes, os, subprocess, sys
from ctypes import wintypes as w
from time import perf_counter as now, sleep
from winmon import *
nt, k = ctypes.WinDLL("ntdll"), ctypes.WinDLL("kernel32")
k.OpenThread.restype = w.HANDLE
def owner(tid, maps):
    h = k.OpenThread(0x40, False, tid); a = ctypes.c_void_p()
    nt.NtQueryInformationThread(w.HANDLE(h), 9, ctypes.byref(a), 8, None); k.CloseHandle(w.HANDLE(h))
    best = [n for b, s, n in maps if b <= (a.value or 0) < b + s]
    return best[0] if best else hex(a.value or 0)
def modules(pid):
    import win32process, win32api
    h = win32api.OpenProcess(0x410, False, pid)
    class MI(ctypes.Structure): _fields_ = [("b", ctypes.c_void_p), ("s", w.DWORD), ("e", ctypes.c_void_p)]
    out = []
    for m in win32process.EnumProcessModules(h):
        i = MI(); ctypes.windll.psapi.GetModuleInformation(w.HANDLE(int(h)), ctypes.c_void_p(m), ctypes.byref(i), ctypes.sizeof(i))
        out.append((i.b, i.s, os.path.basename(win32process.GetModuleFileNameEx(h, m))))
    return out
def counts(pid): # SystemProcessInformation: per-thread context switches
    n = ctypes.c_ulong(0); size = 1 << 22
    buf = ctypes.create_string_buffer(size); nt.NtQuerySystemInformation(5, buf, size, ctypes.byref(n))
    o = 0
    while True:
        nxt = int.from_bytes(buf[o:o+4], "little"); cnt = int.from_bytes(buf[o+4:o+8], "little"); p = int.from_bytes(buf[o+80:o+88], "little")
        if p == pid:
            r = {}
            for i in range(cnt):
                t = o + 256 + i * 80
                r[int.from_bytes(buf[t+48:t+56], "little")] = (int.from_bytes(buf[t+64:t+68], "little"), (int.from_bytes(buf[t:t+8], "little") + int.from_bytes(buf[t+8:t+16], "little")) / 1e4)
            return r
        if not nxt: return {}
        o += nxt
exe, wait, secs = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
for b in sys.argv[4:]:
    env = dict(os.environ); env.pop("WGPU_BACKEND", None); cpu = b == "cpu"
    if not cpu: env["WGPU_BACKEND"] = b
    p = subprocess.Popen([exe, "controls", "200"] + ["--cpu"] * cpu, env=env)
    while not (h := windows({p.pid})): sleep(.01)
    sleep(wait)
    maps = modules(p.pid); a = counts(p.pid); t = now(); sleep(secs); z = counts(p.pid); d = now() - t
    rows = sorted(((z[i][0] - a.get(i, (0, 0))[0]) / d, i) for i in z)[::-1][:6]
    print(b, f"after {wait}s:", [(owner(i, maps), "main" if i == min(z) else i, round(r, 1)) for r, i in rows if r > .2], flush=True)
    close(h[0]); p.wait(10)
