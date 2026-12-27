"""Use the services of the gallery through UI Automation. Requires pywinauto.

File dialogs are left to `cargo test --test native -- --ignored services`,
because users can replace them with programs this script does not know.
"""
from pathlib import Path
import subprocess
import sys

from pywinauto import Application, Desktop
from pywinauto.timings import wait_until


def check(executable, args):
    process = subprocess.Popen([executable, *args], stderr=subprocess.PIPE)
    try:
        app = Application(backend="uia").connect(process=process.pid, timeout=15)
        window = app.window(title="Nativyra Gallery")
        window.wait("visible", timeout=20)

        def press(name):
            button = window.child_window(title=name, control_type="Button")
            button.wait("enabled", timeout=10)
            button.wrapper_object().invoke()

        def status(text):
            window.child_window(title=text, control_type="Text").wait("exists", timeout=10)

        press("Message")
        dialogs = Desktop(backend="win32")
        message = dialogs.window(title="Nativyra", class_name="#32770", process=process.pid)
        message.wait("visible", timeout=10)
        # The clock behind the message keeps running.
        clock = window.child_window(title_re="Open for .*", control_type="Text").wrapper_object()
        before = clock.window_text()
        wait_until(10, 0.2, lambda: clock.window_text() != before)
        message.child_window(control_id=6).click()
        status("Answer: Yes")

        press("New window")
        app.window(title="Tools").wait("visible", timeout=10)
        press("Modal window")
        # UI Automation lists owned windows below their owner.
        question = window.child_window(title="Question", control_type="Window")
        question.wait("visible", timeout=10)
        question.child_window(title="Done", control_type="Button").wrapper_object().invoke()
        status("Window closed, 1 left")

        press("Notify")
        status("Notifications need the tray icon")
        press("Tray icon")
        status("Tray icon added")
        press("Tray icon")
        status("Tray icon removed")
        press("Animate")

        window.close()
        app.window(title="Tools").close()
        if process.wait(timeout=10):
            raise RuntimeError("Gallery exited unsuccessfully")
    finally:
        if process.poll() is None:
            process.terminate()
        errors = process.communicate(timeout=10)[1].decode(errors="replace")
        if errors:
            print(errors, file=sys.stderr)
    print(f"{args or ['default']} gallery passed", flush=True)


if __name__ == "__main__":
    binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples/gallery.exe")
    check(binary, ["--cpu"])
    check(binary, ["--gpu"])
