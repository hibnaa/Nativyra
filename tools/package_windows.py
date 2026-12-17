"""Build a local Windows x64 preview with Python 3.11+, Rust MSVC and .NET 10."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"
HOST = "x86_64-pc-windows-msvc"


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8").strip()


def build():
    if sys.platform != "win32" or f"host: {HOST}" not in output("rustc", "-vV"):
        raise SystemExit("Requires a native Windows x64 MSVC toolchain")
    env = dict(os.environ, CARGO_TARGET_DIR=str(TARGET), DOTNET_CLI_TELEMETRY_OPTOUT="1")
    # Use the native toolchain's default target directory layout.
    env.pop("CARGO_BUILD_TARGET", None)
    cargo = ["cargo", "build", "--release", "--locked"]
    for cmd in (
        [*cargo, "-p", "nativyra-ffi"],
        [*cargo, "-p", "nativyra", "--examples"],
        [*cargo, "-p", "nativyra", "--no-default-features", "--example",
         "calculator", "--target-dir", "target/no-gpu"],
        ["dotnet", "build", "bindings/dotnet", "-c", "Release"],
    ):
        subprocess.run(cmd, check=True, cwd=ROOT, env=env)


def payload(revision):
    files = {
        name: (ROOT / name).read_bytes() for name in (
            "LICENSE", "CHANGELOG.md", "PLATFORM_SUPPORT.md", "ABI.md", "BENCHMARKS.md",
            "include/nativyra.h", "include/nativyra.hpp", "bindings/python/nativyra.py",
            "bindings/dotnet/Nativyra.cs", "bindings/dotnet/Nativyra.csproj",
            "tests/abi.c", "tests/ui.cpp",
        )
    }
    release = TARGET / "release"
    for name in ("calculator.exe", "lines.exe", "measure.exe"):
        files[name] = (release / "examples" / name).read_bytes()
    for name in ("nativyra_ffi.dll", "nativyra_ffi.dll.lib"):
        files[name] = (release / name).read_bytes()
    files["calculator-cpu.exe"] = (TARGET / "no-gpu/release/examples/calculator.exe").read_bytes()
    files["Nativyra.dll"] = (ROOT / "bindings/dotnet/bin/Release/net10.0/Nativyra.dll").read_bytes()
    # Omit local workspace paths and deduplicate the declared license inventory.
    tree = output("cargo", "tree", "--locked", "--workspace", "--target", HOST,
                  "--prefix", "none", "--format", "{p} | {l}")
    licenses = sorted({line.removesuffix(" (*)") for line in tree.splitlines()
                       if " | " in line and not line.startswith("nativyra")})
    files["DEPENDENCIES.txt"] = ("\n".join(licenses) + "\n").encode()
    files["PREVIEW.txt"] = (
        f"Nativyra Windows x64 development preview {revision}\n"
        "Local testing only. Unsigned. Distribution and license review pending.\n"
        "Run calculator.exe, calculator-cpu.exe or lines.exe CHANGELOG.md.\n"
        "Use nativyra_ffi.dll from this directory for the client examples in ABI.md.\n"
        "For .NET, place Nativyra.dll and nativyra_ffi.dll together.\n"
    ).encode()
    return files


def sha(data):
    return hashlib.sha256(data).hexdigest()


def archive(files, path):
    manifest = "".join(f"{sha(files[name])}  {name}\n" for name in sorted(files))
    with ZipFile(path, "w") as package:
        for name, data in sorted(files.items()):
            package.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)
        package.writestr(ZipInfo("SHA256SUMS"), manifest.encode())


def verify(path):
    with ZipFile(path) as package, tempfile.TemporaryDirectory() as folder:
        names = set()
        for entry in package.read("SHA256SUMS").decode().splitlines():
            checksum, name = entry.split("  ", 1)
            if name in names or sha(package.read(name)) != checksum:
                raise ValueError(f"Invalid package entry {name}")
            names.add(name)
        if len(package.namelist()) != len(names) + 1:
            raise ValueError("Unexpected package contents")
        # Only extract the archive created by this invocation.
        package.extractall(folder)
        subprocess.run([sys.executable, "-B", "-E", "-S", "-c", """
from bindings.python.nativyra import Event, Rect, Ui
with Ui("nativyra_ffi.dll") as ui:
    field = ui.text_input("Hello")
    ui.bounds(field, Rect(0, 0, 120, 50))
    ui.input(Event.FOCUS, field)
    ui.insert(field, "!")
    if ui.read(field) != "Hello!" or len(set(ui.paint(120, 50))) < 2:
        raise RuntimeError("Packaged client smoke test failed")
"""], check=True, cwd=folder)


def main():
    build()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    revision = output("git", "rev-parse", "--short=12", "HEAD")
    if output("git", "status", "--porcelain", "--untracked-files=no"):
        revision += "-dirty"
    path = TARGET / f"nativyra-{version}-{revision}-windows-x64.zip"
    with tempfile.TemporaryDirectory(dir=TARGET) as staging:
        candidate = Path(staging) / path.name
        archive(payload(revision), candidate)
        verify(candidate)
        candidate.replace(path)
    digest = sha(path.read_bytes())
    path.with_suffix(".zip.sha256").write_text(f"{digest}  {path.name}\n", encoding="ascii")
    print(f"{digest}  {path}")


if __name__ == "__main__":
    main()
