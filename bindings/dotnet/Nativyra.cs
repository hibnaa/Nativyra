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
    WordLeft, WordRight, BackspaceWord, DeleteWord, Undo, Redo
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
        if (value.Length > 4096 || Utf8.GetByteCount(value) > 4096)
            throw new ArgumentOutOfRangeException(nameof(value));
        var bytes = Utf8.GetBytes(value);
        return Native.Text(Handle, widget.Value, kind, bytes, (uint)bytes.Length).Checked();
    }

    public Widget Label(string text) => new(Text(default, 1, text).Value);
    public Widget Button(string text) => new(Text(default, 2, text).Value);
    public Widget TextInput(string value = "") => new(Text(default, 4, value).Value);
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

    public Response Send(Input input, Widget target = default, float x = 0, float y = 0)
    {
        var result = Native.Send(Handle, input, target.Value, x, y).Checked();
        return new Response(result.Changed != 0, result.Value == 0 ? null : new Widget(result.Value));
    }

    public void Paint(uint width, uint height, Span<uint> pixels, float scale = 1) =>
        Native.Paint(Handle, width, height, scale, pixels, (ulong)pixels.Length).Checked();
}
