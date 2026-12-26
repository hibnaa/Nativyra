"""Run a GPU test executable under Windows process and WDDM memory limits."""
import os
import subprocess
import sys
from time import monotonic

import psutil
from windows_memory import gpu_bytes


def run(binary, backend, seconds):
    if seconds < 60 or backend not in ("dx12", "vulkan"):
        raise ValueError("expected dx12 or vulkan and at least 60 seconds")
    env = dict(os.environ, WGPU_BACKEND=backend, NV_SOAK_SECONDS=str(seconds),
               NV_EXTERNAL_MONITOR="1")
    start = monotonic()
    print("seconds,private,dedicated,shared,committed", flush=True)
    with subprocess.Popen([binary, "--ignored", "--exact", "gpu::tests::hardware_soak"],
                          env=env, stdout=sys.stderr) as child:
        try:
            process = psutil.Process(child.pid)
            baseline = (0, 0)
            breaches = 0
            while True:
                try:
                    child.wait(timeout=5)
                    break
                except subprocess.TimeoutExpired:
                    pass
                elapsed = int(monotonic() - start)
                if elapsed > seconds + 60:
                    raise TimeoutError("GPU test stalled")
                private = process.memory_info().private
                gpu = gpu_bytes(child.pid)
                print(elapsed, private, *gpu, sep=",", flush=True)
                if min(gpu) < 0:
                    raise RuntimeError("missing WDDM counters")
                # Sampling can catch either the upload burst or the idle interval.
                if elapsed <= 30:
                    baseline = max(private, baseline[0]), max(gpu[-1], baseline[1])
                    continue
                if private > baseline[0] + (64 << 20) or gpu[-1] > baseline[1] + (128 << 20):
                    breaches += 1
                else:
                    breaches = 0
                if breaches >= 3:
                    raise MemoryError("private or GPU committed growth exceeded budget")
            if child.returncode or monotonic() - start < seconds or not baseline[0]:
                raise RuntimeError("soak failed or test missing")
        finally:
            if child.poll() is None:
                child.kill()


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2], int(sys.argv[3]))
