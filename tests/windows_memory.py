"""Windows process and WDDM startup counters. See BENCHMARKS.md."""
import ctypes
import os
import subprocess
import sys
from threading import Timer
from time import perf_counter_ns, sleep
from uuid import UUID

import psutil
import win32gui
import win32pdh as pdh
import win32process


def gpu_bytes(pid):
    group = "GPU Process Memory"
    names = pdh.EnumObjectItems(None, None, group, 400)[1]
    query = pdh.OpenQuery()
    try:
        counters = [
            [pdh.AddCounter(query, f"\\{group}({name})\\{field}")
             for name in names if name.startswith(f"pid_{pid}_")]
            for field in ("Dedicated Usage", "Shared Usage", "Total Committed")
        ]
        if not counters[0]:
            return [-1] * 3
        pdh.CollectQueryData(query)
        return [sum(pdh.GetFormattedCounterValue(c, pdh.PDH_FMT_LARGE)[1] for c in row)
                for row in counters]
    finally:
        pdh.CloseQuery(query)


def sample(pid, mode, stage, *sizes):
    sleep(0.35)
    info = psutil.Process(pid).memory_info()
    print(mode, stage, info.rss, info.private, *gpu_bytes(pid), *sizes, sep=",", flush=True)


def native(api):
    # Bare device control in a separate process. No surface, shader or wgpu.
    def mark(stage):
        print(f"NVPROBE,{stage},-1,-1,0", file=sys.stderr, flush=True)
        input()

    if api == "dx12":
        device = ctypes.c_void_p()
        iid = UUID("189819f1-1db6-4b57-be54-1821339b85f7").bytes_le
        mark("start")
        create = ctypes.WinDLL("d3d12").D3D12CreateDevice
        if create(None, 0xb000, iid, ctypes.byref(device)) != 0:
            raise RuntimeError("D3D12CreateDevice failed")
        mark("device")
        # Process exits here with the device alive.
    else:
        import vulkan as vk
        mark("start")
        instance = vk.vkCreateInstance(vk.VkInstanceCreateInfo(), None)
        adapter = vk.vkEnumeratePhysicalDevices(instance)[0]
        print(vk.vkGetPhysicalDeviceProperties(adapter).deviceName, file=sys.stderr)
        mark("adapter")
        families = vk.vkGetPhysicalDeviceQueueFamilyProperties(adapter)
        index = next(i for i, q in enumerate(families) if q.queueFlags & vk.VK_QUEUE_GRAPHICS_BIT)
        queue = vk.VkDeviceQueueCreateInfo(queueFamilyIndex=index, pQueuePriorities=[1.0])
        device = vk.vkCreateDevice(adapter, vk.VkDeviceCreateInfo(pQueueCreateInfos=[queue]), None)
        mark("device")
        vk.vkDestroyDevice(device, None)
        vk.vkDestroyInstance(instance, None)


def measure(binary, mode, timing=False):
    env = dict(os.environ, NATIVYRA_PROFILE_STARTUP="1")
    env.pop("WGPU_BACKEND", None)
    env.pop("NATIVYRA_TIME_STARTUP", None)
    if timing:
        env["NATIVYRA_TIME_STARTUP"] = "1"
    control = mode.startswith("native-")
    if not control and mode != "auto":
        env["WGPU_BACKEND"] = mode
    cmd = [sys.executable, __file__, "--native", mode[7:]] if control else [binary]
    start = perf_counter_ns()
    with subprocess.Popen(cmd, env=env, stdin=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True, errors="replace") as proc:
        watchdog = Timer(40, proc.kill)
        watchdog.start()
        try:
            for line in proc.stderr:
                if not line.startswith("NVPROBE,"):
                    print(line.strip(), file=sys.stderr)
                    if "switching to CPU" in line:
                        raise RuntimeError("Unexpected CPU fallback")
                    continue
                _, stage, *sizes = line.strip().split(",")
                if timing:
                    print(mode, stage, perf_counter_ns() - start, sep=",")
                else:
                    sample(proc.pid, mode, stage, *sizes)
                    proc.stdin.write("\n")
                    proc.stdin.flush()
                if stage == ("device" if control else "present"):
                    break
            else:
                raise RuntimeError("Missing final checkpoint")
            if not control:
                def close(hwnd, _):
                    if win32process.GetWindowThreadProcessId(hwnd)[1] == proc.pid and win32gui.IsWindowVisible(hwnd):
                        win32gui.PostMessage(hwnd, 0x10, 0, 0)
                    return True
                win32gui.EnumWindows(close, None)
            if proc.wait(timeout=10):
                raise RuntimeError("Child failed")
        finally:
            watchdog.cancel()
            if proc.poll() is None:
                proc.kill()


if __name__ == "__main__":
    if sys.argv[1] == "--native":
        native(sys.argv[2])
    elif "--time" in sys.argv:
        print("mode,stage,elapsed_ns")
        for _ in range(int(sys.argv[2])):
            for backend in ("dx12", "vulkan", "auto"):
                measure(sys.argv[1], backend, timing=True)
    else:
        print("mode,stage,rss,private,dedicated,shared,committed,allocated,reserved,owned")
        for _ in range(int(sys.argv[2])):
            for backend in ("native-dx12", "native-vulkan", "dx12", "vulkan", "auto"):
                measure(sys.argv[1], backend)
