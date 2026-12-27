"""Shared Windows process monitoring: cycles, memory, GPU engine time, windows, input messages."""
import ctypes, sys, time
from ctypes import wintypes as w
import psutil, win32con, win32gui, win32pdh as pdh, win32process

k = ctypes.WinDLL("kernel32", use_last_error=True)
k.OpenProcess.restype = w.HANDLE
k.QueryProcessCycleTime.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_ulonglong)]
k.CloseHandle.argtypes = [w.HANDLE]
GHZ = 3.5  # Nominal TSC rate of the Ryzen 5 5600 used here.


def tree(pid):
    try:
        p = psutil.Process(pid)
        return [p, *p.children(recursive=True)]
    except psutil.Error:
        return []


def cycles(procs):
    total = 0
    for p in procs:
        h = k.OpenProcess(0x1000, False, p.pid)
        if h:
            v = ctypes.c_ulonglong()
            k.QueryProcessCycleTime(h, ctypes.byref(v))
            total += v.value
            k.CloseHandle(h)
    return total


def cpu_ms(before, after):
    return (after - before) / GHZ / 1e6


def switches(procs):
    n = 0
    for p in procs:
        try:
            n += p.num_ctx_switches().voluntary
        except psutil.Error:
            pass
    return n


def memory(procs):
    ws = private = peak = threads = handles = 0
    for p in procs:
        try:
            m = p.memory_info()
            ws, private, peak = ws + m.wset, private + m.private, peak + m.peak_wset
            threads += p.num_threads(); handles += p.num_handles()
        except psutil.Error:
            pass
    return dict(ws_mib=round(ws / 2**20, 1), private_mib=round(private / 2**20, 1),
                peak_ws_mib=round(peak / 2**20, 1), threads=threads, handles=handles, processes=len(procs))


def _sum(group, field, pids):
    names = pdh.EnumObjectItems(None, None, group, 400)[1]
    q = pdh.OpenQuery()
    total = 0
    try:
        cs = [pdh.AddCounter(q, f"\\{group}({n})\\{field}") for n in names
              if any(n.startswith(f"pid_{p}_") for p in pids)]
        if not cs:
            return 0
        pdh.CollectQueryData(q)
        for c in cs:
            try:
                total += pdh.GetFormattedCounterValue(c, pdh.PDH_FMT_LARGE)[1]
            except Exception:
                pass
    finally:
        pdh.CloseQuery(q)
    return total


def gpu_memory(procs):
    pids = [p.pid for p in procs]
    return {n: round(_sum("GPU Process Memory", f, pids) / 2**20, 1)
            for n, f in (("vram_dedicated_mib", "Dedicated Usage"), ("vram_shared_mib", "Shared Usage"), ("gpu_committed_mib", "Total Committed"))}


def gpu_ms(procs):
    """Cumulative busy time over all engines, 100 ns units converted to ms."""
    return _sum("GPU Engine", "Running Time", [p.pid for p in procs]) / 1e4


def windows(pids):
    found = []
    def visit(h, _):
        if win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] in pids:
            l, t, r, b = win32gui.GetWindowRect(h)
            if r - l > 200 and b - t > 150:
                found.append(h)
        return True
    win32gui.EnumWindows(visit, None)
    return found


def close(h):
    win32gui.PostMessage(h, win32con.WM_CLOSE, 0, 0)


def wheel(h, delta):
    l, t, r, b = win32gui.GetWindowRect(h)
    x, y = (l + r) // 2, t + (b - t) * 2 // 3
    win32gui.PostMessage(h, win32con.WM_MOUSEWHEEL, (delta & 0xffff) << 16, (y << 16) | (x & 0xffff))


gdi, user = ctypes.WinDLL("gdi32"), ctypes.WinDLL("user32")
user.GetDC.restype = w.HDC; user.GetDC.argtypes = [w.HWND]
gdi.GetPixel.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int]
gdi.GetPixel.restype = w.DWORD


class Screen:
    """Composited desktop pixels, so results include DWM."""
    def __init__(self):
        self.dc = user.GetDC(None)
    def at(self, x, y):
        return gdi.GetPixel(self.dc, x, y)


def percentiles(v):
    s = sorted(v); n = len(s)
    q = lambda p: s[max(0, -(-p * n // 100) - 1)]
    return dict(n=n, mean=sum(s) / n, p50=q(50), p95=q(95), p99=q(99), min=s[0], max=s[-1])
