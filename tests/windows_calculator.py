"""Native UI Automation test. Requires Windows, pywinauto and a built calculator."""
from pathlib import Path
import subprocess
import sys
from time import monotonic, sleep

from pywinauto import Application


def check(executable, args):
    process = subprocess.Popen([executable, *args], stderr=subprocess.PIPE)
    try:
        app = Application(backend="uia").connect(process=process.pid, timeout=15)
        window = app.window(title_re="Nativyra.*")
        window.wait("visible", timeout=20)
        for key in ["7", "Çarp", "6", "Eşittir"]:
            button = window.child_window(title=key, control_type="Button")
            button.wait("enabled", timeout=10)
            button.wrapper_object().invoke()

        deadline = monotonic() + 10
        while monotonic() < deadline:
            values = [item.window_text() for item in window.descendants(control_type="Text")]
            if "42" in values:
                break
            sleep(0.1)
        else:
            raise AssertionError(f"Expected 42, received {values}")
        window.close()
        if process.wait(timeout=10):
            raise RuntimeError("Calculator exited unsuccessfully")
    finally:
        if process.poll() is None:
            process.terminate()
        errors = process.communicate(timeout=10)[1].decode(errors="replace")
        if errors:
            print(errors, file=sys.stderr)
    if "switching to CPU" in errors:
        raise AssertionError("Hardware path fell back to software")
    print(f"{args or ['default']} UIA 7 x 6 = 42 passed")


if __name__ == "__main__":
    binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples/calculator.exe")
    check(binary, ["--cpu"])
    check(binary, [])
