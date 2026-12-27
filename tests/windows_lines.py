"""Navigate a million lines using only the test window. Requires pywinauto."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from pywinauto import Application
from pywinauto.timings import wait_until
import win32con
import win32gui


def check():
    with TemporaryDirectory() as directory:
        path = Path(directory) / "lines.txt"
        path.write_bytes(b"item\n42\n" + b"item\n" * 999_998)
        binary = Path("target/release/examples/lines.exe").resolve()
        proc = subprocess.Popen([binary, path])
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

            def key(code, scan, expected=None):
                flags = (scan << 16) | 1
                win32gui.PostMessage(handle, win32con.WM_KEYDOWN, code, flags)
                # Allow TranslateMessage to deliver WM_CHAR before queuing key-up.
                try:
                    if expected is not None:
                        wait_until(5, 0.05, lambda: field.wrapper_object().get_value() == expected)
                finally:
                    win32gui.PostMessage(handle, win32con.WM_KEYUP, code, flags | 0xC0000000)

            # Tab from the last visible row wraps to the search field.
            key(win32con.VK_TAB, 0x0F)
            field = window.child_window(title="Find in lines", control_type="Edit")
            field.wait("enabled")
            wait_until(5, 0.05, lambda: field.wrapper_object().has_keyboard_focus())
            key(ord("4"), 0x05, "4")
            key(ord("3"), 0x04, "43")
            key(win32con.VK_RETURN, 0x1C)
            window.child_window(title="No match", control_type="Text").wait("exists")
            key(win32con.VK_BACK, 0x0E, "4")
            key(ord("2"), 0x03, "42")
            key(win32con.VK_RETURN, 0x1C)
            window.child_window(title="Line 2 of 1000000", control_type="Text").wait("exists")
            # Constrain the header to force the field onto a second row.
            win32gui.SetWindowPos(handle, 0, 0, 0, 335, 440,
                                  win32con.SWP_NOMOVE | win32con.SWP_NOZORDER)
            status = window.child_window(title="Line 2 of 1000000", control_type="Text")
            wait_until(5, 0.05, lambda: field.rectangle().top >= status.rectangle().bottom)
            assert field.wrapper_object().get_value() == "42"
            window.close()
            assert proc.wait(timeout=10) == 0
            print("Million-line wheel, End, activation, search and shutdown passed")
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


if __name__ == "__main__":
    check()
