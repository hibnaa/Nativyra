"""Navigate a million lines using only the test window. Requires pywinauto."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from pywinauto import Application
import win32con
import win32gui


def check():
    with TemporaryDirectory() as directory:
        path = Path(directory) / "lines.txt"
        path.write_bytes(b"item\n" * 1_000_000)
        proc = subprocess.Popen(["target/release/examples/lines.exe", path])
        try:
            app = Application(backend="uia").connect(process=proc.pid, timeout=15)
            window = app.window(title="Nativyra Lines")
            window.wait("visible", timeout=15)
            window.child_window(title="1  item", control_type="Button").wait("enabled")
            handle = window.wrapper_object().handle
            win32gui.PostMessage(handle, win32con.WM_MOUSEWHEEL, (-1200 & 65535) << 16, 0)
            window.child_window(title="1  item", control_type="Button").wait_not("exists")
            win32gui.PostMessage(handle, win32con.WM_KEYDOWN, win32con.VK_END, 0x014F0001)
            win32gui.PostMessage(handle, win32con.WM_KEYUP, win32con.VK_END, 0xC14F0001)
            last = window.child_window(title="1000000  item", control_type="Button")
            last.wait("enabled", timeout=10)
            assert len(window.descendants(control_type="Button")) < 30
            last.wrapper_object().invoke()
            window.child_window(title="Line 1000000 of 1000000", control_type="Text").wait("exists")
            window.close()
            assert proc.wait(timeout=10) == 0
            print("Million-line wheel, End, activation and shutdown passed")
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


if __name__ == "__main__":
    check()
