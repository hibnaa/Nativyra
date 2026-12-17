import sys
import unittest
from pathlib import Path

from nativyra import Layout, Rect

NAME = {"win32": "nativyra_ffi.dll", "darwin": "libnativyra_ffi.dylib"}.get(
    sys.platform, "libnativyra_ffi.so"
)
layout = Layout(Path(__file__).resolve().parents[2] / "target" / "debug" / NAME)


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


if __name__ == "__main__":
    unittest.main()
