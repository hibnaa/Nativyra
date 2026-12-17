import sys
import unittest
from pathlib import Path

from concurrent.futures import ThreadPoolExecutor
from nativyra import Layout, Rect, Ui, Event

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
