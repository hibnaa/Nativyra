"""Measure Nativyra with one command and compare with an earlier result.

    python tools/bench/run.py                     quick look at the CPU groups
    python tools/bench/run.py --save base.json    keep the result
    python tools/bench/run.py --compare base.json fail on significant regressions
    python tools/bench/run.py --window            also open windows (Windows only)

Every group runs several times and the median of the medians counts. Counts of
allocations and bytes do not depend on the machine, so CI may gate on them with
`--gate counts`. Times are only comparable on the same machine and are only
compared there. Results are JSON with the hardware and versions they belong to.
"""
import argparse, csv, io, json, os, platform, statistics, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GROUPS = ["tree", "deep", "text", "paint", "data", "table"]
# Cases measured once cannot show a regression in time.
RELATIVE, ABSOLUTE = 1.25, 300
TITLES = {"p50_ns": "time", "allocs_per_op": "allocations", "bytes_per_op": "bytes"}


def output(*command):
    try:
        done = subprocess.run(command, capture_output=True, text=True, cwd=ROOT, timeout=30)
        return done.stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        return ""


def machine():
    cpu, gpu = platform.processor(), ""
    if sys.platform == "win32":
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
            cpu = winreg.QueryValueEx(key, "ProcessorNameString")[0].strip()
        ask = "Get-CimInstance Win32_VideoController | % { $_.Name + ' ' + $_.DriverVersion }"
        gpu = output("powershell", "-NoProfile", "-Command", ask)
    elif sys.platform == "darwin":
        cpu = output("sysctl", "-n", "machdep.cpu.brand_string")
    else:
        names = (l for l in open("/proc/cpuinfo") if l.startswith("model name"))
        cpu = next(names, ":").split(":", 1)[1].strip()
        gpu = "\n".join(l for l in output("lspci").splitlines() if "VGA" in l)
    return dict(system=platform.platform(), cpu=cpu, threads=os.cpu_count(), gpu=gpu.splitlines())


def headless(binary, group):
    out = subprocess.run([binary, group], capture_output=True, text=True, check=True).stdout
    for row in csv.DictReader(io.StringIO(out)):
        name = f"{group}/{row['scenario']}/{row['n']}"
        yield name, {k: float(v) for k, v in row.items() if k not in ("scenario", "n")}


def collect(groups, repeats, quiet=False):
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    binary = target / "release" / ("headless.exe" if os.name == "nt" else "headless")
    runs = {}
    # Repeats lie apart, so a disturbance does not hit all of one case.
    for turn in range(repeats):
        for group in groups:
            if not quiet:
                print(f"{group} {turn + 1}/{repeats}", file=sys.stderr, flush=True)
            for name, values in headless(binary, group):
                runs.setdefault(name, []).append(values)
    cases = {}
    for name, all_ in runs.items():
        case = {key: statistics.median(v[key] for v in all_) for key in all_[0]}
        case["p50_spread"] = max(v["p50_ns"] for v in all_) / max(1, min(v["p50_ns"] for v in all_))
        cases[name] = case
    return cases


def windows():
    sys.path.insert(0, str(Path(__file__).parent / "monitor"))
    import frames, idle
    build = ["cargo", "build", "--release", "-p", "nativyra-bench", "--features", "window"]
    subprocess.run(build, cwd=ROOT, check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release"
    out = {}
    for backend in ("vulkan", "dx12", "cpu"):
        for mode in ("static 200", "scroll 8"):
            r = frames.run(str(target / "frames.exe"), f"{backend} {mode} 300 1920 1080 1")
            out[f"frames/{backend}/{mode.split()[0]}"] = {k: v for k, v in r.items() if isinstance(v, (int, float))}
    for row in idle.measure(str(target / "app.exe"), 5):
        name = f"idle/{row['case']}/{row['app']}/{row['backend']}"
        out[name] = {k: v for k, v in row.items() if isinstance(v, (int, float))}
    return out


def compare(old, new, gate):
    same = old["machine"].get("cpu") == new["machine"].get("cpu")
    keys = ["allocs_per_op", "bytes_per_op"] + (["p50_ns"] if same and gate != "counts" else [])
    worse, better = [], []
    for name, now in new["cases"].items():
        was = old["cases"].get(name)
        if not was:
            continue
        for key in keys:
            a, b = was.get(key, 0), now.get(key, 0)
            if key == "p50_ns":
                if now["samples"] < 5 and "bytes" not in name:
                    continue
                # More than the noise that both results show themselves.
                noise = max(was["p50_spread"], now["p50_spread"])
                factor, least = max(RELATIVE, noise), ABSOLUTE
            else:
                factor, least = 1.1, 2 if key == "allocs_per_op" else 256
            line = f"{name:58} {TITLES[key]:12} {a:14.0f} {b:14.0f} {b / max(a, 1e-9):8.2f}x"
            if b > a * factor and b - a > least:
                worse.append(line)
            elif a > b * factor and a - b > least:
                better.append(line)
    for title, lines in (("Better", better), ("Worse", worse)):
        print(f"\n{title}: {len(lines)}")
        print("\n".join(lines))
    missing = sorted(set(old["cases"]) - set(new["cases"]))
    if not same:
        print("\nOther machine, times were not compared.")
    if missing:
        print(f"\nNot measured now: {len(missing)} cases")
    return not worse


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--groups", nargs="+", default=GROUPS, choices=GROUPS)
    p.add_argument("--repeats", type=int, default=3)
    p.add_argument("--window", action="store_true", help="frames, idle and memory of real windows")
    p.add_argument("--save", type=Path)
    p.add_argument("--csv", type=Path)
    p.add_argument("--compare", type=Path)
    p.add_argument("--gate", choices=["all", "counts"], default="all")
    a = p.parse_args()
    subprocess.run(["cargo", "build", "--release", "-p", "nativyra-bench"], cwd=ROOT, check=True)
    result = dict(
        format=1,
        time=time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        commit=output("git", "rev-parse", "HEAD"),
        changed=bool(output("git", "status", "--porcelain", "--untracked-files=no")),
        rustc=output("rustc", "--version"),
        machine=machine(),
        cases=collect(a.groups, a.repeats),
    )
    if a.window:
        result["windows"] = windows()
    if a.save:
        a.save.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8", newline="\n")
    if a.csv:
        keys = ["case", *dict.fromkeys(k for c in result["cases"].values() for k in c)]
        with a.csv.open("w", newline="") as f:
            w = csv.DictWriter(f, keys)
            w.writeheader()
            w.writerows(dict(case=k, **v) for k, v in result["cases"].items())
    if a.compare:
        old = json.loads(a.compare.read_text(encoding="utf-8"))
        sys.exit(0 if compare(old, result, a.gate) else 1)
    if not a.save:
        for name, case in result["cases"].items():
            print(f"{name:58} {case['p50_ns'] / 1000:12.1f} us {case['allocs_per_op']:10.0f} allocations")


if __name__ == "__main__":
    main()
