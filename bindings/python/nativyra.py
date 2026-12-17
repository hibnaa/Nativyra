"""Typed layout-only access to the Nativyra v1 native library."""
import ctypes as c
from pathlib import Path
from typing import NamedTuple


class Rect(NamedTuple):
    x: float
    y: float
    width: float
    height: float


class _Rect(c.Structure):
    _fields_ = [(name, c.c_float) for name in Rect._fields]


class _Cell(c.Structure):
    _fields_ = [("status", c.c_uint32), ("rect", _Rect)]


class _Rows(c.Structure):
    _fields_ = [(name, c.c_uint32) for name in ("status", "first", "end")]


def _unsigned(value: int, bits: int = 32) -> int:
    if not isinstance(value, int) or not 0 <= value < (1 << bits):
        raise ValueError(f"Expected an unsigned {bits}-bit integer")
    return value


def _check(code: int) -> None:
    if code == 1:
        raise ValueError("Invalid dimensions or coordinates")
    if code == 2:
        raise IndexError("Grid cell outside bounds")
    if code:
        raise RuntimeError(f"Layout error {code}")


class Layout:
    def __init__(self, library: str | Path):
        lib = c.CDLL(str(Path(library).resolve(strict=True)))
        self._lib = lib
        lib.nativyra_v1_version.argtypes = []
        lib.nativyra_v1_version.restype = c.c_uint32
        if lib.nativyra_v1_version() != 1:
            raise RuntimeError("Incompatible Nativyra ABI")
        lib.nativyra_v1_grid_cell.argtypes = [
            _Rect, c.c_uint32, c.c_uint32, c.c_float, c.c_uint64
        ]
        lib.nativyra_v1_grid_cell.restype = _Cell
        lib.nativyra_v1_visible_rows.argtypes = [
            c.c_uint32, c.c_double, c.c_double, c.c_double, c.c_uint32
        ]
        lib.nativyra_v1_visible_rows.restype = _Rows

    def cell(self, bounds: Rect, columns: int, rows: int, index: int, gap: float = 0) -> Rect:
        result = self._lib.nativyra_v1_grid_cell(
            _Rect(*bounds), _unsigned(columns), _unsigned(rows), gap, _unsigned(index, 64)
        )
        _check(result.status)
        r = result.rect
        return Rect(r.x, r.y, r.width, r.height)

    def visible_rows(self, count: int, height: float, offset: float,
                     viewport: float, overscan: int = 0) -> range:
        result = self._lib.nativyra_v1_visible_rows(
            _unsigned(count), height, offset, viewport, _unsigned(overscan)
        )
        _check(result.status)
        return range(result.first, result.end)
