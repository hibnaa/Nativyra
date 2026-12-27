"""Typed layout and UI access to the Nativyra v1 native library."""
import ctypes as c
from collections.abc import Iterable, Iterator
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
    UP = 15
    DOWN = 16
    PAGE_UP = 17
    PAGE_DOWN = 18
    TEXT_START = 19
    TEXT_END = 20


class Property(IntEnum):
    CHECKED = 1
    SELECTED = 2
    VALUE = 3
    PART = 4
    SCROLL = 5
    HIDDEN = 6


class Key(IntEnum):
    UP = 1
    DOWN = 2
    LEFT = 3
    RIGHT = 4
    HOME = 5
    END = 6
    PAGE_UP = 7
    PAGE_DOWN = 8
    ENTER = 9
    ESCAPE = 10
    CHARACTER = 11


class Display(IntEnum):
    ROW = 0
    COLUMN = 1
    GRID = 2
    STACK = 3
    FORM = 4


class Justify(IntEnum):
    START = 0
    CENTER = 1
    END = 2
    BETWEEN = 3
    AROUND = 4
    EVENLY = 5


class Place(IntEnum):
    STRETCH = 0
    START = 1
    CENTER = 2
    END = 3


class EventKind(IntEnum):
    ACTIVATED = 1
    EDITED = 2
    TOGGLED = 3
    CHOSE_ITEM = 4
    CHANGED = 5
    CHOSE_MENU = 6
    DISMISSED = 7


class UiEvent(NamedTuple):
    """A change made by the user. The index belongs to items and menus, the
    value to toggled and changed controls."""
    kind: EventKind
    widget: int
    index: int
    value: float


class Part(float):
    """A length relative to the space in the parent, 1 for all of it."""


class Arrange(NamedTuple):
    """How a widget arranges its children and takes its own place."""
    display: Display = Display.ROW
    justify: Justify = Justify.START
    align: Place = Place.STRETCH
    align_self: Place | None = None
    justify_self: Place = Place.STRETCH
    scrolls: bool = False
    wraps: bool = False
    columns: int = 0
    span: int = 1
    gap: float = 0
    padding: float = 0
    grow: float = 0
    max_width: float = 0
    width: float | Part | None = None
    height: float | Part | None = None


class _Length(c.Structure):
    _fields_ = [("unit", c.c_uint32), ("value", c.c_float)]

    @classmethod
    def of(cls, value: float | Part | None) -> "_Length":
        if value is None:
            return cls(0, 0)
        return cls(2 if isinstance(value, Part) else 1, value)


class _Layout(c.Structure):
    _fields_ = [(name, c.c_uint32) for name in (
        "size", "display", "justify", "align", "align_self", "justify_self",
        "flags", "columns", "span"
    )] + [(name, c.c_float) for name in ("gap", "padding", "grow", "max_width")
    ] + [("width", _Length), ("height", _Length)]


class _Number(c.Structure):
    _fields_ = [("status", c.c_uint32), ("value", c.c_double)]


class _UiEvent(c.Structure):
    _fields_ = [("status", c.c_uint32), ("kind", c.c_uint32), ("id", c.c_uint64),
                ("index", c.c_uint32), ("reserved", c.c_uint32), ("value", c.c_double)]


class _Result(c.Structure):
    _fields_ = [("status", c.c_uint32), ("changed", c.c_uint32), ("value", c.c_uint64)]


class Response(NamedTuple):
    changed: bool
    activated: int | None


class Ui:
    """Use as a context manager on the thread that created the UI."""

    def __init__(self, library: str | Path):
        self._lib = Layout(library)._lib
        h, u, f, d = c.c_uint64, c.c_uint32, c.c_float, c.c_double
        for name, args in {
            "create": [], "destroy": [h], "text": [h, h, u, c.c_char_p, u],
            "read": [h, h, c.POINTER(c.c_ubyte), u], "edit": [h, h, u, u],
            "bounds": [h, h, _Rect], "control": [h, h, u, h],
            "input": [h, u, h, f, f], "paint": [h, u, u, f, c.POINTER(u), h],
            "number": [h, u, d, d, d, d], "get": [h, h, u], "set": [h, h, u, d],
            "layout": [h, h, c.POINTER(_Layout)], "arrange": [h, u, u, f],
            "key": [h, u, u], "wheel": [h, d], "tick": [h], "event": [h],
        }.items():
            function = getattr(self._lib, "nativyra_v1_ui_" + name)
            function.argtypes = args
            function.restype = {"get": _Number, "event": _UiEvent}.get(name, _Result)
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
        if len(data) > 1 << 20:
            raise ValueError("Text exceeds 1 MiB")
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

    def text_area(self, value: str = "") -> int:
        """Text field with several lines and up to 1 MiB."""
        return self._text(0, 20, value).value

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

    def _new(self, kind: int, text: str) -> int:
        return self._text(0, kind, text).value

    def link(self, text: str) -> int:
        return self._new(11, text)

    def checkbox(self, text: str) -> int:
        return self._new(12, text)

    def switch(self, text: str) -> int:
        return self._new(13, text)

    def _list(self, widget: int, kind: int, items: Iterable[str]) -> int:
        items = list(items)
        if any("\n" in item for item in items):
            raise ValueError("Items are single lines")
        return self._text(widget, kind, "\n".join(items)).value

    def radio(self, items: Iterable[str]) -> int:
        return self._list(0, 14, items)

    def tabs(self, items: Iterable[str]) -> int:
        return self._list(0, 15, items)

    def combo(self, items: Iterable[str]) -> int:
        return self._list(0, 16, items)

    def options(self, combo: int, items: Iterable[str]) -> None:
        self._list(combo, 17, items)

    def open_menu(self, owner: int, items: Iterable[str]) -> None:
        self._list(owner, 19, items)

    def open_dialog(self, name: str) -> int:
        """Return the group for the content of the dialog."""
        return self._new(18, name)

    def default_button(self, dialog: int, button: int) -> None:
        self._control(dialog, 7, button)

    def close_dialog(self, dialog: int) -> None:
        self._control(dialog, 8, 0)

    def name(self, widget: int, text: str) -> None:
        self._text(widget, 8, text)

    def placeholder(self, widget: int, text: str) -> None:
        self._text(widget, 9, text)

    def tooltip(self, widget: int, text: str) -> None:
        self._text(widget, 10, text)

    def _number(self, kind: int, low: float, high: float, step: float, value: float) -> int:
        result = self._lib.nativyra_v1_ui_number(self._handle, kind, low, high, step, value)
        _check(result.status)
        return result.value

    def slider(self, low: float, high: float, step: float, value: float) -> int:
        return self._number(1, low, high, step, value)

    def number(self, low: float, high: float, step: float, value: float) -> int:
        return self._number(2, low, high, step, value)

    def progress(self, part: float | None) -> int:
        return self._number(3, 0, 1, 0, -1 if part is None else part)

    def get(self, widget: int, what: Property) -> float:
        result = self._lib.nativyra_v1_ui_get(
            self._handle, _unsigned(widget, 64), Property(what)
        )
        _check(result.status)
        return result.value

    def set(self, widget: int, what: Property, value: float) -> bool:
        result = self._lib.nativyra_v1_ui_set(
            self._handle, _unsigned(widget, 64), Property(what), value
        )
        _check(result.status)
        return bool(result.changed)

    def layout(self, widget: int, how: Arrange | None) -> None:
        """Let the parent arrange a widget, or None to use bounds again."""
        native = None
        if how is not None:
            own = 0 if how.align_self is None else how.align_self + 1
            native = _Layout(
                c.sizeof(_Layout), how.display, how.justify, how.align, own,
                how.justify_self, how.scrolls | how.wraps << 1,
                _unsigned(how.columns), _unsigned(how.span), how.gap, how.padding,
                how.grow, how.max_width, _Length.of(how.width), _Length.of(how.height)
            )
        _check(self._lib.nativyra_v1_ui_layout(
            self._handle, _unsigned(widget, 64), native and c.byref(native)
        ).status)

    def arrange(self, width: int, height: int, scale: float = 1) -> bool:
        """Apply layouts for a window of this physical size before input."""
        result = self._lib.nativyra_v1_ui_arrange(
            self._handle, _unsigned(width), _unsigned(height), scale
        )
        _check(result.status)
        return bool(result.changed)

    def key(self, key: Key, character: str = "\0") -> bool:
        """Return whether the UI had a use for the key."""
        result = self._lib.nativyra_v1_ui_key(self._handle, Key(key), ord(character))
        _check(result.status)
        return bool(result.value)

    def wheel(self, pixels: float) -> bool:
        result = self._lib.nativyra_v1_ui_wheel(self._handle, pixels)
        _check(result.status)
        return bool(result.changed)

    def tick(self) -> tuple[bool, float | None]:
        """Return whether to redraw and the seconds until the next call."""
        result = self._lib.nativyra_v1_ui_tick(self._handle)
        _check(result.status)
        idle = result.value == (1 << 64) - 1
        return bool(result.changed), None if idle else result.value / 1000

    def events(self) -> Iterator[UiEvent]:
        """Take the changes made by the user since the last call."""
        while True:
            event = self._lib.nativyra_v1_ui_event(self._handle)
            _check(event.status)
            if not event.kind:
                return
            yield UiEvent(EventKind(event.kind), event.id, event.index, event.value)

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
