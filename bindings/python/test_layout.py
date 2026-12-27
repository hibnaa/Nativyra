import sys
import unittest
from pathlib import Path

from concurrent.futures import ThreadPoolExecutor
from nativyra import Layout, Rect, Ui, Event, Edit

NAME = {"win32": "nativyra_ffi.dll", "darwin": "libnativyra_ffi.dylib"}.get(
    sys.platform, "libnativyra_ffi.so"
)
library = Path(__file__).resolve().parents[2] / "target" / "debug" / NAME
layout = Layout(library)


class LayoutTest(unittest.TestCase):
    def test_cells(self):
        bounds = Rect(2, 3, 90, 50)
        self.assertEqual(layout.cell(bounds, 2, 1, 1, gap=2), Rect(48, 3, 44, 50))
        with self.assertRaises(IndexError):
            layout.cell(bounds, 2, 1, 1 << 48)
        with self.assertRaises(ValueError):
            layout.cell(bounds, -1, 1, 0)

    def test_ranges(self):
        self.assertEqual(layout.visible_rows(10**6, 20, 500001, 100, 2), range(24998, 25008))
        with self.assertRaises(ValueError):
            layout.visible_rows(42, float("nan"), 0, 2)


class UiTest(unittest.TestCase):
    def test_editing(self):
        with Ui(library) as ui:
            field = ui.text_input("a\u0301👩‍💻")
            ui.bounds(field, Rect(0, 0, 200, 40))
            with self.assertRaises(ValueError):
                ui.insert(field, "unfocused")
            ui.input(Event.FOCUS, field)
            ui.edit(field, Edit.BACKSPACE)
            self.assertEqual(ui.read(field), "a\u0301")
            ui.edit(field, Edit.LEFT, extend=True)
            ui.preedit(field, "東京")
            self.assertEqual(ui.read(field), "a\u0301")
            ui.insert(field, "東")
            self.assertEqual(ui.read(field), "東")
            with self.assertRaises(ValueError):
                ui.insert(field, "ü" * 256)
            self.assertEqual(ui.read(field), "東")
            ui.remove(field)
            with self.assertRaises(ReferenceError):
                ui.read(field)

    def test_field_modes(self):
        with Ui(library) as ui:
            field = ui.text_input()
            ui.bounds(field, Rect(0, 0, 200, 40))
            ui.input(Event.FOCUS, field)
            self.assertEqual(ui.paste(field, "one\ttwo"), 0)
            self.assertEqual(ui.read(field), "one two")
            ui.edit(field, Edit.BACKSPACE_WORD)
            self.assertEqual(ui.read(field), "one ")
            ui.edit(field, Edit.UNDO)
            self.assertEqual(ui.read(field), "one two")
            ui.max_length(field, 9)
            self.assertEqual(ui.paste(field, "\u00fc" * 3), 4)
            self.assertEqual(ui.read(field), "one two\u00fc")
            with self.assertRaises(ValueError):
                ui.max_length(field, 4097)
            ui.max_length(field, 4096)
            ui.insert(field, "x" * 600)
            plain = bytes(ui.paint(200, 40))
            ui.masked(field, True)
            self.assertNotEqual(plain, bytes(ui.paint(200, 40)))
            ui.read_only(field, True)
            self.assertFalse(ui.edit(field, Edit.BACKSPACE))
            with self.assertRaises(ValueError):
                ui.insert(field, "y")

    def test_tree(self):
        with Ui(library) as ui, Ui(library) as other:
            group = ui.group()
            button = ui.button("Başla")
            ui.parent(button, group)
            for widget in (group, button):
                ui.bounds(widget, Rect(5, 5, 110, 40))
            self.assertTrue(ui.input(Event.TAB).changed)
            self.assertEqual(ui.input(Event.ACTIVATE).activated, button)
            before = ui.paint(120, 50)
            self.assertTrue(ui.set_text(button, "42"))
            self.assertNotEqual(bytes(before), bytes(ui.paint(120, 50)))
            ui.enable(group, False)
            self.assertIsNone(ui.input(Event.CLICK, button).activated)
            with self.assertRaises(ReferenceError):
                other.remove(button)
            with ThreadPoolExecutor(1) as pool:
                with self.assertRaisesRegex(RuntimeError, "thread"):
                    pool.submit(ui.close).result()
            ui.remove(group)
            with self.assertRaises(ReferenceError):
                ui.set_text(button, "late")
        ui.close()
        with self.assertRaises(ReferenceError):
            ui.label("closed")


if __name__ == "__main__":
    unittest.main()
