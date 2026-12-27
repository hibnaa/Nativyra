"""Check on the composited screen that a window shows the last frame after changing
between CPU and GPU. python switch.py EXE [STEPS]"""
import os, subprocess, sys
from time import sleep
from winmon import *

def check(exe, backend, steps):
    env = dict(os.environ, WGPU_BACKEND=backend)
    p = subprocess.Popen([exe, steps], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    screen, good = Screen(), True
    for line in p.stdout:
        step, color, ms = line.strip().split(",")
        h = windows({p.pid})[0]
        win32gui.SetWindowPos(h, win32con.HWND_TOPMOST, 40, 40, 0, 0, win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE | win32con.SWP_ASYNCWINDOWPOS)
        sleep(.25)
        x, y = win32gui.ClientToScreen(h, (100, 100))
        c = screen.at(x, y); seen = f"{(c & 255) << 16 | c & 0xff00 | c >> 16 & 255:06x}"
        print(backend, step, "wanted", color, "seen", seen, "ms", ms, "vram", gpu_memory([psutil.Process(p.pid)])["vram_dedicated_mib"], flush=True)
        good &= seen == color
        p.stdin.write("\n"); p.stdin.flush()
    p.wait(10)
    return good

if __name__ == "__main__":
    sys.exit(not all([check(os.path.abspath(sys.argv[1]), b, (sys.argv[2:] or ["cgcggc"])[0]) for b in ("vulkan", "dx12", "gl")]))
