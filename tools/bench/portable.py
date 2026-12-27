"""Pack a check for computers that have no Rust: python tools/bench/portable.py

The zip holds programs for Windows x64 that need no installation. check.cmd
runs the GPU tests and a few hundred frames on every graphics API, which takes
about a minute, and writes results.txt. It sends nothing anywhere.
"""
import json, os, subprocess, sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[2]
CHECK = r"""@echo off
cd /d "%~dp0"
set R=results.txt
echo Nativyra @COMMIT@> %R%
ver >> %R%
for %%B in (vulkan dx12 gl) do (
  echo Testing %%B
  set WGPU_BACKEND=%%B
  echo.>> %R%
  echo ==== %%B tests >> %R%
  "%~dp0gpu-tests.exe" --ignored --skip hardware_soak --test-threads 1 --nocapture >> %R% 2>&1 < nul
  for %%M in ("static 200" "scroll 8" "resize 200") do (
    echo ==== %%B %%~M >> %R%
    "%~dp0frames.exe" %%~M 300 1280 720 1 >> %R% 2>&1 < nul
  )
)
set WGPU_BACKEND=
echo ==== cpu scroll >> %R%
"%~dp0frames.exe" scroll 8 300 1280 720 1 --cpu >> %R% 2>&1 < nul
echo.
echo Done. The results are in results.txt.
if not "%1"=="quiet" pause
"""
README = """Nativyra graphics check (Windows 10 or newer, x64)

Start check.cmd and leave the computer alone for about a minute. Windows open
and close by themselves. Then send back results.txt. It names the Windows
version, graphics card and driver, and holds no other data about you.

STAT lines: name, frames, mean, p50, p95, p99, min, max in nanoseconds
(upload_bytes in bytes). "interval" is the time between frames. "thread_cpu"
assumes a 3.5 GHz time stamp counter, so do not compare it between computers.
"""


def build(*args):
    # A static runtime needs no Visual C++ package. The map keeps the paths of
    # this computer out of messages.
    flags = f"-C target-feature=+crt-static --remap-path-prefix={ROOT}=. --remap-path-prefix={Path.home()}=~"
    command = ["cargo", *args, "--release", "--locked", "--target", "x86_64-pc-windows-msvc",
               "--target-dir", str(ROOT / "target" / "portable"), "--message-format=json"]
    out = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8",
                         env=dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags.replace("-C ", "-C").split(" "))))
    found = (json.loads(line).get("executable") for line in out.stdout.splitlines())
    return [Path(f) for f in found if f]


def main():
    if sys.platform != "win32":
        raise SystemExit("Requires Windows")
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    tests = build("test", "--no-run", "-p", "nativyra-render", "--features", "gpu", "--lib")
    frames = build("build", "-p", "nativyra-bench", "--features", "window", "--bin", "frames")
    path = ROOT / "target" / "nativyra-check-windows-x64.zip"
    with ZipFile(path, "w", ZIP_DEFLATED) as z:
        z.write(tests[0], "gpu-tests.exe")
        z.write(frames[0], "frames.exe")
        z.writestr("check.cmd", CHECK.replace("@COMMIT@", commit).replace("\n", "\r\n"))
        z.writestr("README.txt", README.replace("\n", "\r\n"))
        z.write(ROOT / "LICENSE", "LICENSE")
    print(path, f"{path.stat().st_size / 2**20:.1f} MiB")


if __name__ == "__main__":
    main()
