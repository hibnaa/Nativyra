import sys
import unittest
from pathlib import Path

from concurrent.futures import ThreadPoolExecutor
from nativyra import (
    Arrange, Display, Edit, Event, EventKind, Key, Layout, Part, Place, Property, Rect, Ui
)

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

    def test_form(self):
        with Ui(library) as ui:
            page = ui.group()
            ui.layout(page, Arrange(Display.FORM, gap=8, padding=16, width=Part(1)))
            volume = ui.slider(0, 10, 1, 5)
            size = ui.combo(["Small", "Large"])
            agree = ui.checkbox("I agree")
            for name, widget in (("Volume", volume), ("Size", size)):
                caption = ui.label(name)
                ui.name(widget, name)
                for child in (caption, widget):
                    ui.parent(child, page)
                    ui.layout(child, Arrange())
            ui.parent(agree, page)
            ui.layout(agree, Arrange(span=2, justify_self=Place.START))
            self.assertTrue(ui.arrange(400, 300))
            self.assertFalse(ui.arrange(400, 300))

            ui.input(Event.FOCUS, volume)
            self.assertTrue(ui.key(Key.RIGHT))
            ui.input(Event.CLICK, agree)
            ui.input(Event.CLICK, size)
            self.assertTrue(ui.key(Key.DOWN))
            self.assertTrue(ui.key(Key.ENTER))
            events = list(ui.events())
            self.assertIn((EventKind.CHANGED, volume, 0, 6), events)
            self.assertIn((EventKind.TOGGLED, agree, 0, 1), events)
            chosen = [e.index for e in events if e.kind == EventKind.CHOSE_ITEM]
            self.assertEqual(ui.get(size, Property.SELECTED), chosen[-1])
            self.assertEqual(list(ui.events()), [])

            self.assertTrue(ui.set(volume, Property.VALUE, 99))
            self.assertEqual(ui.get(volume, Property.VALUE), 10)
            self.assertFalse(ui.set(agree, Property.CHECKED, 1))
            with self.assertRaises(ValueError):
                ui.set(size, Property.SELECTED, 2)
            with self.assertRaises(ValueError):
                ui.set(volume, Property.CHECKED, 1)
            with self.assertRaises(ValueError):
                ui.slider(3, 1, 1, 2)
            with self.assertRaises(ValueError):
                ui.layout(page, Arrange(gap=float("nan")))
            ui.set(agree, Property.HIDDEN, 1)
            self.assertEqual(ui.get(agree, Property.HIDDEN), 1)

    def test_popups(self):
        with Ui(library) as ui:
            owner = ui.button("File")
            ui.bounds(owner, Rect(0, 0, 80, 30))
            ui.tooltip(owner, "Menu")
            ui.arrange(400, 300)
            ui.input(Event.MOVE, x=10, y=10)
            redraw, wait = ui.tick()
            self.assertFalse(redraw)
            self.assertGreater(wait, 0)
            ui.open_menu(owner, ["New", "Open"])
            ui.key(Key.DOWN)
            ui.key(Key.DOWN)
            ui.key(Key.ENTER)
            self.assertIn((EventKind.CHOSE_MENU, owner, 1, 0), list(ui.events()))
            dialog = ui.open_dialog("Delete?")
            delete = ui.button("Delete")
            ui.parent(delete, dialog)
            ui.layout(delete, Arrange())
            ui.default_button(dialog, delete)
            ui.arrange(400, 300)
            self.assertIsNone(ui.input(Event.CLICK, owner).activated)
            ui.key(Key.ESCAPE)
            self.assertEqual(list(ui.events()), [(EventKind.DISMISSED, dialog, 0, 0)])
            ui.close_dialog(dialog)
            with self.assertRaises(ReferenceError):
                ui.close_dialog(dialog)
            self.assertEqual(ui.input(Event.CLICK, owner).activated, owner)

    def test_text_area(self):
        with Ui(library) as ui:
            notes = ui.text_area("First\nSecond")
            ui.bounds(notes, Rect(0, 0, 200, 100))
            ui.arrange(300, 200)
            ui.input(Event.FOCUS, notes)
            ui.edit(notes, Edit.TEXT_START)
            ui.edit(notes, Edit.DOWN)
            ui.edit(notes, Edit.END)
            ui.insert(notes, "!\n")
            self.assertEqual(ui.read(notes), "First\nSecond!\n")
            ui.set_text(notes, "x" * 9000)
            self.assertEqual(len(ui.read(notes)), 9000)
            with self.assertRaises(ValueError):
                ui.set_text(notes, "x" * (1 << 20) + "x")
            with self.assertRaises(ValueError):
                ui.label("x" * 5000)

    def test_scroll(self):
        with Ui(library) as ui:
            area = ui.group()
            ui.layout(area, Arrange(Display.COLUMN, scrolls=True, width=Part(1), height=100))
            for i in range(20):
                row = ui.label(f"Row {i}")
                ui.parent(row, area)
                ui.layout(row, Arrange(height=20))
            ui.arrange(200, 200)
            ui.input(Event.MOVE, x=10, y=10)
            self.assertTrue(ui.wheel(50))
            self.assertEqual(ui.get(area, Property.SCROLL), 50)
            self.assertFalse(ui.key(Key.CHARACTER, "x"))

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
