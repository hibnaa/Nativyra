using System.Runtime.InteropServices;
using System.Text;

[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.SafeDirectories)]

namespace Nativyra;

[StructLayout(LayoutKind.Sequential)]
public readonly record struct Rect(float X, float Y, float Width, float Height);
public readonly record struct Widget(ulong Value);
public readonly record struct Response(bool Changed, Widget? Activated);
public enum Input : uint
{
    Move = 1, Down, Up, Cancel, Tab, BackTab, Activate, Focus, Click, Leave
}

public enum Edit : uint
{
    Left = 1, Right, Home, End, Backspace, Delete, SelectAll, CancelPreedit,
    WordLeft, WordRight, BackspaceWord, DeleteWord, Undo, Redo,
    Up, Down, PageUp, PageDown, TextStart, TextEnd
}

public enum Property : uint { Checked = 1, Selected, Value, Part, Scroll, Hidden }
public enum Key : uint
{
    Up = 1, Down, Left, Right, Home, End, PageUp, PageDown, Enter, Escape, Character
}
public enum Display : uint { Row, Column, Grid, Stack, Form }
public enum Justify : uint { Start, Center, End, Between, Around, Evenly }
public enum Place : uint { Stretch, Start, Center, End }
public enum EventKind : uint
{
    Activated = 1, Edited, Toggled, ChoseItem, Changed, ChoseMenu, Dismissed
}
/// <summary>A change made by the user. The index belongs to items and menus,
/// the value to toggled and changed controls.</summary>
public readonly record struct UiEvent(EventKind Kind, Widget Widget, uint Index, double Value);

/// <summary>Automatic by default.</summary>
[StructLayout(LayoutKind.Sequential)]
public readonly record struct Length
{
    private readonly uint unit;
    private readonly float value;
    private Length(uint unit, float value) => (this.unit, this.value) = (unit, value);
    public static Length Px(float value) => new(1, value);
    /// <summary>Relative to the space in the parent, 1 for all of it.</summary>
    public static Length Part(float value) => new(2, value);
}
/// <summary>How a widget arranges its children and takes its own place.</summary>
public sealed record Arrange
{
    public Display Display { get; init; }
    public Justify Justify { get; init; }
    public Place Align { get; init; }
    public Place? AlignSelf { get; init; }
    public Place JustifySelf { get; init; }
    public bool Scrolls { get; init; }
    public bool Wraps { get; init; }
    public uint Columns { get; init; }
    public uint Span { get; init; } = 1;
    public float Gap { get; init; }
    public float Padding { get; init; }
    public float Grow { get; init; }
    public float MaxWidth { get; init; }
    public Length Width { get; init; }
    public Length Height { get; init; }
}

internal static partial class Native
{
    private const string Library = "nativyra_ffi";

    [StructLayout(LayoutKind.Sequential)]
    internal readonly record struct Cell(uint Status, Rect Bounds);
    [StructLayout(LayoutKind.Sequential)]
    internal readonly record struct Rows(uint Status, uint First, uint End);
    [StructLayout(LayoutKind.Sequential)]
    internal readonly record struct Result(uint Status, uint Changed, ulong Value)
    {
        public Result Checked()
        {
            Check(Status);
            return this;
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    internal readonly record struct Number(uint Status, double Value);
    [StructLayout(LayoutKind.Sequential)]
    internal readonly record struct NativeEvent(uint Status, uint Kind, ulong Id, uint Index, uint Reserved, double Value);
    [StructLayout(LayoutKind.Sequential)]
    internal struct NativeLayout
    {
        internal uint Size, Display, Justify, Align, AlignSelf, JustifySelf, Flags, Columns, Span;
        internal float Gap, Padding, Grow, MaxWidth;
        internal Length Width, Height;
    }

    static Native()
    {
        if (Version() != 1) throw new NotSupportedException("Incompatible Nativyra ABI");
    }

    internal static void Check(uint status)
    {
        switch (status)
        {
            case 0: return;
            case 1: throw new ArgumentException("Invalid native argument");
            case 2: throw new IndexOutOfRangeException("Grid cell outside bounds");
            case 4: throw new InvalidOperationException("Stale or foreign handle");
            case 5: throw new InvalidOperationException("Use the creating thread");
            case 6: throw new ArgumentException("Insufficient pixel capacity");
            default: throw new InvalidOperationException($"Nativyra error {status}");
        }
    }

    [LibraryImport(Library, EntryPoint = "nativyra_v1_version")]
    private static partial uint Version();
    [LibraryImport(Library, EntryPoint = "nativyra_v1_grid_cell")]
    internal static partial Cell GridCell(Rect bounds, uint columns, uint rows, float gap, ulong index);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_visible_rows")]
    internal static partial Rows VisibleRows(uint count, double height, double offset, double viewport, uint overscan);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_create")]
    internal static partial Result Create();
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_destroy")]
    internal static partial Result Destroy(ulong ui);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_text")]
    internal static partial Result Text(ulong ui, ulong widget, uint kind, ReadOnlySpan<byte> data, uint length);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_read")]
    internal static partial Result Read(ulong ui, ulong widget, Span<byte> data, uint length);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_edit")]
    internal static partial Result EditField(ulong ui, ulong widget, Edit op, uint extend);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_bounds")]
    internal static partial Result Bounds(ulong ui, ulong widget, Rect bounds);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_control")]
    internal static partial Result Control(ulong ui, ulong widget, uint op, ulong arg);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_input")]
    internal static partial Result Send(ulong ui, Input input, ulong target, float x, float y);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_paint")]
    internal static partial Result Paint(ulong ui, uint width, uint height, float scale, Span<uint> pixels, ulong capacity);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_number")]
    internal static partial Result NumberControl(ulong ui, uint kind, double min, double max, double step, double value);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_get")]
    internal static partial Number Get(ulong ui, ulong widget, Property property);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_set")]
    internal static partial Result Set(ulong ui, ulong widget, Property property, double value);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_layout")]
    internal static unsafe partial Result SetLayout(ulong ui, ulong widget, NativeLayout* layout);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_arrange")]
    internal static partial Result Arrange(ulong ui, uint width, uint height, float scale);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_key")]
    internal static partial Result Press(ulong ui, Key key, uint character);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_wheel")]
    internal static partial Result Wheel(ulong ui, double pixels);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_tick")]
    internal static partial Result Tick(ulong ui);
    [LibraryImport(Library, EntryPoint = "nativyra_v1_ui_event")]
    internal static partial NativeEvent NextEvent(ulong ui);
}

public static class Layout
{
    public static Rect GridCell(Rect bounds, uint columns, uint rows, ulong index, float gap = 0)
    {
        var cell = Native.GridCell(bounds, columns, rows, gap, index);
        Native.Check(cell.Status);
        return cell.Bounds;
    }

    public static (uint First, uint End) VisibleRows(uint count, double height, double offset,
        double viewport, uint overscan = 0)
    {
        var range = Native.VisibleRows(count, height, offset, viewport, overscan);
        Native.Check(range.Status);
        return (range.First, range.End);
    }
}

/// <summary>Own with a using statement on the creating thread.</summary>
public sealed class Ui : IDisposable
{
    private static readonly UTF8Encoding Utf8 = new(false, true);
    private ulong handle = Native.Create().Checked().Value;
    private ulong Handle => handle != 0 ? handle : throw new ObjectDisposedException(nameof(Ui));

    // A finalizer thread cannot release a thread-owned native context.
    public void Dispose()
    {
        if (handle == 0) return;
        Native.Destroy(handle).Checked();
        handle = 0;
    }

    private Native.Result Text(Widget widget, uint kind, string value)
    {
        ArgumentNullException.ThrowIfNull(value);
        if (value.Length > 1 << 20 || Utf8.GetByteCount(value) > 1 << 20)
            throw new ArgumentOutOfRangeException(nameof(value));
        var bytes = Utf8.GetBytes(value);
        return Native.Text(Handle, widget.Value, kind, bytes, (uint)bytes.Length).Checked();
    }

    public Widget Label(string text) => new(Text(default, 1, text).Value);
    public Widget Button(string text) => new(Text(default, 2, text).Value);
    public Widget TextInput(string value = "") => new(Text(default, 4, value).Value);
    /// <summary>Text field with several lines and up to 1 MiB.</summary>
    public Widget TextArea(string value = "") => new(Text(default, 20, value).Value);
    public bool Insert(Widget field, string value) => Text(field, 5, value).Changed != 0;
    public bool Preedit(Widget field, string value) => Text(field, 6, value).Changed != 0;
    /// <summary>Clean the text, insert what fits and return the bytes left out.</summary>
    public ulong Paste(Widget field, string value) => Text(field, 7, value).Value;
    public void SetMaxLength(Widget field, uint bytes) =>
        Native.Control(Handle, field.Value, 4, bytes).Checked();
    public void SetMasked(Widget field, bool on) =>
        Native.Control(Handle, field.Value, 5, on ? 1UL : 0UL).Checked();
    public void SetReadOnly(Widget field, bool on) =>
        Native.Control(Handle, field.Value, 6, on ? 1UL : 0UL).Checked();
    public bool EditField(Widget field, Edit op, bool extend = false) =>
        Native.EditField(Handle, field.Value, op, extend ? 1U : 0U).Checked().Changed != 0;

    public string Read(Widget widget)
    {
        var size = Native.Read(Handle, widget.Value, default, 0).Checked().Value;
        if (size == 0) return string.Empty;
        var buffer = new byte[checked((int)size)];
        var count = Native.Read(Handle, widget.Value, buffer, (uint)buffer.Length).Checked().Value;
        return Utf8.GetString(buffer, 0, checked((int)count));
    }

    public Widget Group() => new(Text(default, 3, "").Value);
    public bool SetText(Widget widget, string text) => Text(widget, 0, text).Changed != 0;
    public void SetBounds(Widget widget, Rect rect) => Native.Bounds(Handle, widget.Value, rect).Checked();
    public void Remove(Widget widget) => Native.Control(Handle, widget.Value, 1, 0).Checked();
    public void SetEnabled(Widget widget, bool enabled) =>
        Native.Control(Handle, widget.Value, 2, enabled ? 1UL : 0UL).Checked();
    public void SetParent(Widget widget, Widget? group) =>
        Native.Control(Handle, widget.Value, 3, group?.Value ?? 0).Checked();

    private Widget Create(uint kind, string text) => new(Text(default, kind, text).Value);
    private static string Lines(IEnumerable<string> items)
    {
        var list = items.ToArray();
        if (list.Any(item => item.Contains('\n')))
            throw new ArgumentException("Items are single lines", nameof(items));
        return string.Join('\n', list);
    }
    public Widget Link(string text) => Create(11, text);
    public Widget CheckBox(string text) => Create(12, text);
    public Widget Switch(string text) => Create(13, text);
    public Widget Radio(params IEnumerable<string> items) => Create(14, Lines(items));
    public Widget Tabs(params IEnumerable<string> items) => Create(15, Lines(items));
    public Widget Combo(params IEnumerable<string> items) => Create(16, Lines(items));
    public void SetOptions(Widget combo, params IEnumerable<string> items) => Text(combo, 17, Lines(items));
    public void OpenMenu(Widget owner, params IEnumerable<string> items) => Text(owner, 19, Lines(items));
    /// <summary>Returns the group for the content of the dialog.</summary>
    public Widget OpenDialog(string name) => Create(18, name);
    public void SetDefaultButton(Widget dialog, Widget button) =>
        Native.Control(Handle, dialog.Value, 7, button.Value).Checked();
    public void CloseDialog(Widget dialog) => Native.Control(Handle, dialog.Value, 8, 0).Checked();
    public void SetName(Widget widget, string text) => Text(widget, 8, text);
    public void SetPlaceholder(Widget widget, string text) => Text(widget, 9, text);
    public void SetTooltip(Widget widget, string text) => Text(widget, 10, text);
    public Widget Slider(double min, double max, double step, double value) =>
        new(Native.NumberControl(Handle, 1, min, max, step, value).Checked().Value);
    public Widget Number(double min, double max, double step, double value) =>
        new(Native.NumberControl(Handle, 2, min, max, step, value).Checked().Value);
    /// <summary>From zero to one, or null for unknown.</summary>
    public Widget Progress(double? part) =>
        new(Native.NumberControl(Handle, 3, 0, 1, 0, part ?? -1).Checked().Value);

    public double Get(Widget widget, Property property)
    {
        var result = Native.Get(Handle, widget.Value, property);
        Native.Check(result.Status);
        return result.Value;
    }
    public bool Set(Widget widget, Property property, double value) =>
        Native.Set(Handle, widget.Value, property, value).Checked().Changed != 0;

    /// <summary>Let the parent arrange a widget, or null to use bounds again.</summary>
    public unsafe void SetLayout(Widget widget, Arrange? how)
    {
        if (how is null)
        {
            Native.SetLayout(Handle, widget.Value, null).Checked();
            return;
        }
        var layout = new Native.NativeLayout
        {
            Size = (uint)sizeof(Native.NativeLayout),
            Display = (uint)how.Display,
            Justify = (uint)how.Justify,
            Align = (uint)how.Align,
            AlignSelf = how.AlignSelf is { } place ? (uint)place + 1 : 0,
            JustifySelf = (uint)how.JustifySelf,
            Flags = (how.Scrolls ? 1U : 0U) | (how.Wraps ? 2U : 0U),
            Columns = how.Columns,
            Span = how.Span,
            Gap = how.Gap,
            Padding = how.Padding,
            Grow = how.Grow,
            MaxWidth = how.MaxWidth,
            Width = how.Width,
            Height = how.Height,
        };
        Native.SetLayout(Handle, widget.Value, &layout).Checked();
    }
    /// <summary>Apply layouts for a window of this physical size before input.</summary>
    public bool Arrange(uint width, uint height, float scale = 1) =>
        Native.Arrange(Handle, width, height, scale).Checked().Changed != 0;
    /// <summary>Returns whether the UI had a use for the key.</summary>
    public bool Press(Key key, Rune character = default) =>
        Native.Press(Handle, key, (uint)character.Value).Checked().Value != 0;
    public bool Wheel(double pixels) => Native.Wheel(Handle, pixels).Checked().Changed != 0;
    /// <summary>Let time pass for tooltips. Next is null when no call is needed.</summary>
    public (bool Redraw, TimeSpan? Next) Tick()
    {
        var result = Native.Tick(Handle).Checked();
        return (result.Changed != 0,
            result.Value == ulong.MaxValue ? null : TimeSpan.FromMilliseconds((double)result.Value));
    }
    /// <summary>The oldest change made by the user that was not taken yet.</summary>
    public UiEvent? NextEvent()
    {
        var e = Native.NextEvent(Handle);
        Native.Check(e.Status);
        return e.Kind == 0 ? null : new UiEvent((EventKind)e.Kind, new Widget(e.Id), e.Index, e.Value);
    }

    public Response Send(Input input, Widget target = default, float x = 0, float y = 0)
    {
        var result = Native.Send(Handle, input, target.Value, x, y).Checked();
        return new Response(result.Changed != 0, result.Value == 0 ? null : new Widget(result.Value));
    }

    public void Paint(uint width, uint height, Span<uint> pixels, float scale = 1) =>
        Native.Paint(Handle, width, height, scale, pixels, (ulong)pixels.Length).Checked();
}
