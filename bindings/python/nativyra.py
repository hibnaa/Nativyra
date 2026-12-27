"""Typed layout and UI access to the Nativyra v1 native library."""
import ctypes as c
from enum import IntEnum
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
        raise ValueError("Invalid native argument")
    if code == 2:
        raise IndexError("Grid cell outside bounds")
    if code == 4:
        raise ReferenceError("Stale or foreign handle")
    if code == 5:
        raise RuntimeError("Use the UI on its creating thread")
    if code == 6:
        raise BufferError("Insufficient pixel capacity")
    if code:
        raise RuntimeError(f"Native error {code}")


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

class Event(IntEnum):
    MOVE = 1
    DOWN = 2
    UP = 3
    CANCEL = 4
    TAB = 5
    BACKTAB = 6
    ACTIVATE = 7
    FOCUS = 8
    CLICK = 9
    LEAVE = 10


class Edit(IntEnum):
    LEFT = 1
    RIGHT = 2
    HOME = 3
    END = 4
    BACKSPACE = 5
    DELETE = 6
    SELECT_ALL = 7
    CANCEL_PREEDIT = 8
    WORD_LEFT = 9
    WORD_RIGHT = 10
    BACKSPACE_WORD = 11
    DELETE_WORD = 12
    UNDO = 13
    REDO = 14


class _Result(c.Structure):
    _fields_ = [("status", c.c_uint32), ("changed", c.c_uint32), ("value", c.c_uint64)]


class Response(NamedTuple):
    changed: bool
    activated: int | None


class Ui:
    """Use as a context manager on the thread that created the UI."""

    def __init__(self, library: str | Path):
        self._lib = Layout(library)._lib
        h, u, f = c.c_uint64, c.c_uint32, c.c_float
        for name, args in {
            "create": [], "destroy": [h], "text": [h, h, u, c.c_char_p, u],
            "read": [h, h, c.POINTER(c.c_ubyte), u], "edit": [h, h, u, u],
            "bounds": [h, h, _Rect], "control": [h, h, u, h],
            "input": [h, u, h, f, f], "paint": [h, u, u, f, c.POINTER(u), h],
        }.items():
            function = getattr(self._lib, "nativyra_v1_ui_" + name)
            function.argtypes = args
            function.restype = _Result
        result = self._lib.nativyra_v1_ui_create()
        _check(result.status)
        self._handle = result.value

    def __enter__(self) -> "Ui":
        if not self._handle:
            raise ReferenceError("UI closed")
        return self

    def __exit__(self, *exc):
        self.close()

    def close(self) -> None:
        if self._handle:
            _check(self._lib.nativyra_v1_ui_destroy(self._handle).status)
            self._handle = 0

    def _text(self, widget: int, kind: int, text: str) -> _Result:
        data = text.encode("utf-8")
        if len(data) > 4096:
            raise ValueError("Text exceeds 4096 bytes")
        result = self._lib.nativyra_v1_ui_text(
            self._handle, _unsigned(widget, 64), kind, data, len(data)
        )
        _check(result.status)
        return result

    def label(self, text: str) -> int:
        return self._text(0, 1, text).value

    def button(self, text: str) -> int:
        return self._text(0, 2, text).value

    def text_input(self, value: str = "") -> int:
        return self._text(0, 4, value).value

    def insert(self, widget: int, value: str) -> bool:
        return bool(self._text(widget, 5, value).changed)

    def preedit(self, widget: int, value: str) -> bool:
        return bool(self._text(widget, 6, value).changed)

    def paste(self, widget: int, value: str) -> int:
        """Clean the text, insert what fits and return the bytes left out."""
        return self._text(widget, 7, value).value

    def edit(self, widget: int, op: Edit, *, extend: bool = False) -> bool:
        result = self._lib.nativyra_v1_ui_edit(
            self._handle, _unsigned(widget, 64), Edit(op), int(bool(extend))
        )
        _check(result.status)
        return bool(result.changed)

    def read(self, widget: int) -> str:
        read = self._lib.nativyra_v1_ui_read
        size = read(self._handle, _unsigned(widget, 64), None, 0)
        _check(size.status)
        data = (c.c_ubyte * size.value)()
        result = read(self._handle, widget, data, len(data))
        _check(result.status)
        return bytes(data[:result.value]).decode("utf-8")

    def group(self) -> int:
        return self._text(0, 3, "").value

    def set_text(self, widget: int, text: str) -> bool:
        return bool(self._text(widget, 0, text).changed)

    def bounds(self, widget: int, rect: Rect) -> None:
        _check(self._lib.nativyra_v1_ui_bounds(
            self._handle, _unsigned(widget, 64), _Rect(*rect)
        ).status)

    def _control(self, widget: int, op: int, arg: int) -> None:
        _check(self._lib.nativyra_v1_ui_control(
            self._handle, _unsigned(widget, 64), op, _unsigned(arg, 64)
        ).status)

    def remove(self, widget: int) -> None:
        self._control(widget, 1, 0)

    def enable(self, widget: int, enabled: bool) -> None:
        self._control(widget, 2, int(enabled))

    def parent(self, widget: int, group: int | None) -> None:
        self._control(widget, 3, 0 if group is None else group)

    def max_length(self, widget: int, size: int) -> None:
        self._control(widget, 4, size)

    def masked(self, widget: int, on: bool) -> None:
        self._control(widget, 5, int(on))

    def read_only(self, widget: int, on: bool) -> None:
        self._control(widget, 6, int(on))

    def input(self, event: Event, target: int = 0, *, x: float = 0, y: float = 0) -> Response:
        result = self._lib.nativyra_v1_ui_input(
            self._handle, Event(event), _unsigned(target, 64), x, y
        )
        _check(result.status)
        return Response(bool(result.changed), result.value or None)

    def paint(self, width: int, height: int, scale: float = 1) -> c.Array:
        count = _unsigned(width) * _unsigned(height)
        if not 1 <= count <= 16_777_216:
            raise ValueError("Invalid frame size")
        frame = (c.c_uint32 * count)()
        _check(self._lib.nativyra_v1_ui_paint(
            self._handle, width, height, scale, frame, count
        ).status)
        return frame
