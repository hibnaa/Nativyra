"""Fill in the forms example through UI Automation. Requires pywinauto.

Keys and the mouse wheel are posted to the window, so the keyboard and the
pointer of the user stay alone.
"""
from pathlib import Path
import subprocess
import sys
import time

from pywinauto import Application
from pywinauto.timings import wait_until
import win32con
import win32gui

EXTENDED = 1 << 24
KEYS = {"down": 0x28, "right": 0x27, "escape": 0x1B, "enter": 0x0D}


def check(executable, args):
    process = subprocess.Popen([executable, *args], stderr=subprocess.PIPE)
    try:
        app = Application(backend="uia").connect(process=process.pid, timeout=15)
        window = app.window(title="Nativyra Forms")
        window.wait("visible", timeout=20)
        handle = window.wrapper_object().handle

        def control(name, kind):
            found = window.child_window(title=name, control_type=kind)
            found.wait("exists", timeout=10)
            return found.wrapper_object()

        def press(name):
            control(name, "Button").invoke()

        def key(name):
            extended = EXTENDED if name in ("down", "right") else 0
            win32gui.PostMessage(handle, win32con.WM_KEYDOWN, KEYS[name], 1 | extended)
            up = 0xC0000001 - (1 << 32) | extended
            win32gui.PostMessage(handle, win32con.WM_KEYUP, KEYS[name], up)
            time.sleep(0.1)

        def status(text):
            control(text, "Text")

        # Save asks for the check box first.
        press("Save")
        status("Agree to the terms first")
        control("Name", "Edit").iface_value.SetValue("Ada")
        status("Hello Ada")
        # Screen readers follow the lines of the notes by the text pattern.
        notes = control("Notes", "Edit")
        notes.iface_value.SetValue("First\nSecond")
        read = lambda text: text.iface_text.DocumentRange.GetText(-1)
        wait_until(10, 0.1, lambda: read(notes).splitlines() == ["First", "Second"])
        about = control("About this form", "Document")
        if read(about) != "Fields marked with * are needed.":
            raise RuntimeError(f"rich text is read as {read(about)!r}")
        control("Priority", "Slider").iface_range_value.SetValue(8)
        status("Priority 8")
        agree = control("I agree to the terms", "CheckBox")
        agree.toggle()
        wait_until(10, 0.1, lambda: agree.get_toggle_state() == 1)
        control("Afternoon", "RadioButton").select()

        # Escape leaves the dialog, Enter takes its default button.
        for answer, result in (("escape", "Not saved"), ("enter", "Saved")):
            press("Save")
            control("Save now", "Button")
            key(answer)
            status(result)

        # Down to Theme, into its submenu and to the second theme.
        press("Menu")
        control("Theme", "MenuItem")
        for name in ("down", "right", "down", "enter"):
            key(name)
        status("Theme Dark")
        # Assistive technology opens the submenu itself.
        press("Menu")
        control("Theme", "MenuItem").expand()
        window.child_window(title="Light").wait("exists", timeout=10)
        key("escape")
        key("escape")

        tree = control("Groups", "Tree")
        tree.set_focus()
        key("down")
        status("Group Everyone")

        window.close()
        if process.wait(timeout=10):
            raise RuntimeError("Forms exited unsuccessfully")
    finally:
        if process.poll() is None:
            process.terminate()
        errors = process.communicate(timeout=10)[1].decode(errors="replace")
        if errors:
            print(errors, file=sys.stderr)
    print(f"{' '.join(args)} forms passed", flush=True)


if __name__ == "__main__":
    binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples/forms.exe")
    check(binary, ["--cpu", "--light"])
    check(binary, ["--gpu", "--contrast"])
