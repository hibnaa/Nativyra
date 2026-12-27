"""Run the frames binary and join its per-frame statistics with GPU engine time and memory.
python frames.py EXE OUT.csv 'backend mode n frames w h scale' ..."""
import os, subprocess, sys
from time import sleep
from winmon import *

def run(exe, spec):
    backend, mode, n, frames, wd, h, scale = spec.split()
    env = dict(os.environ); env.pop("WGPU_BACKEND", None)
    if backend not in ("cpu", "auto"): env["WGPU_BACKEND"] = backend
    p = subprocess.Popen([exe, mode, n, frames, wd, h, scale] + (["--cpu"] if backend == "cpu" else []), env=env,
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    out, state = {}, {}
    try:
        for line in p.stdout:
            f = line.strip().split(",")
            if f[0] in ("BEGIN", "END"):
                sleep(0.25)
                procs = [psutil.Process(p.pid)]
                state[f[0]] = (gpu_ms(procs), cycles(procs), switches(procs))
                if f[0] == "END": out |= memory(procs) | gpu_memory(procs)
                p.stdin.write("\n"); p.stdin.flush()
            elif f[0] == "STAT":
                scale_ = 1 if f[1] == "upload_bytes" else 1e6
                for name, v in zip(("mean", "p50", "p95", "p99", "min", "max"), f[3:]):
                    out[f"{f[1]}_{name}"] = round(float(v) / scale_, 4 if scale_ > 1 else 0)
            elif f[0] == "WALL": out["wall_ms"] = float(f[1]) / 1e6
            elif f[0] == "ERROR": out["error"] = ",".join(f[1:])
        p.wait(20)
    finally:
        if p.poll() is None: p.kill()
    err = p.stderr.read()
    out["size"] = next((l[5:] for l in err.splitlines() if l.startswith("size ")), "")
    if "BEGIN" in state and "END" in state:
        a, b = state["BEGIN"], state["END"]; k = int(frames)
        out["gpu_ms_per_frame"] = round((b[0] - a[0]) / k, 4)
        out["process_cpu_ms_per_frame"] = round(cpu_ms(a[1], b[1]) / k, 4)
        out["context_switches_per_frame"] = round((b[2] - a[2]) / k, 2)
        out["fps"] = round(k / out["wall_ms"] * 1000, 1)
    return dict(backend=backend, mode=mode, n=n, frames=frames, w=wd, h=h, scale=scale) | out

if __name__ == "__main__":
    import csv
    rows = []
    for spec in sys.argv[3:]:
        r = run(sys.argv[1], spec); rows.append(r)
        print(spec, "|", r.get("error") or " ".join(f"{k}={r.get(k)}" for k in ("size", "fps", "scene_p50", "present_wall_p50", "thread_cpu_p50", "interval_p50", "interval_p99", "interval_max", "gpu_ms_per_frame", "upload_bytes_p50", "ws_mib", "vram_dedicated_mib", "gpu_committed_mib")), flush=True)
    keys = list(dict.fromkeys(k for r in rows for k in r))
    new = not os.path.exists(sys.argv[2])
    with open(sys.argv[2], "a", newline="") as f:
        c = csv.DictWriter(f, keys); c.writeheader(); c.writerows(rows)
