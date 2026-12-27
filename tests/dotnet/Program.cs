using Nativyra;
using System.Diagnostics;

static void Require(bool condition)
{
    if (!condition) throw new Exception("Native client assertion failed");
}

static void Throws<T>(Action action) where T : Exception
{
    try { action(); }
    catch (T) { return; }
    throw new Exception($"Expected {typeof(T)}");
}

Require(Layout.GridCell(new Rect(2, 3, 90, 50), 2, 1, 1, 2) == new Rect(48, 3, 44, 50));
Require(Layout.VisibleRows(1_000_000, 20, 500001, 100, 2) == (24998u, 25008u));
Throws<IndexOutOfRangeException>(() => Layout.GridCell(new Rect(0, 0, 100, 100), 2, 2, ulong.MaxValue));
using var ui = new Ui();
var group = ui.Group();
var run = ui.Button("Başla");
ui.SetParent(run, group);
ui.SetBounds(group, new Rect(0, 0, 120, 60));
ui.SetBounds(run, new Rect(5, 5, 110, 50));
ui.Send(Input.Tab);
Require(ui.Send(Input.Activate).Activated == run);
ui.SetEnabled(group, false);
Require(ui.Send(Input.Click, run).Activated == null);
ui.SetEnabled(group, true);
Throws<ArgumentException>(() => ui.SetText(run, "bad\nline"));
Throws<ArgumentException>(() => ui.SetText(run, "\ud800"));
var frame = new uint[120 * 60];
Throws<ArgumentException>(() => ui.Paint(120, 60, frame.AsSpan(1)));
Require(frame.All(pixel => pixel == 0));
ui.Paint(120, 60, frame);
var before = frame.ToArray();
Require(ui.SetText(run, "42"));
Require(!ui.SetText(run, "42"));
ui.Paint(120, 60, frame);
Require(!before.SequenceEqual(frame));
Task.Run(() => Throws<InvalidOperationException>(ui.Dispose)).GetAwaiter().GetResult();
ui.Send(Input.Move, x: 10, y: 10);
ui.Send(Input.Down);
ui.Remove(group);
Require(ui.Send(Input.Up).Activated == null);
Throws<InvalidOperationException>(() => ui.Remove(run));
var field = ui.TextInput("👩‍💻");
ui.SetBounds(field, new Rect(0, 0, 120, 60));
ui.Send(Input.Focus, field);
Require(ui.EditField(field, Edit.Backspace));
Require(ui.Read(field) == "");
Require(ui.Preedit(field, "東京"));
Require(ui.Read(field) == "");
Require(ui.Insert(field, "東"));
Require(ui.Read(field) == "東");
Require(ui.EditField(field, Edit.Undo) && ui.EditField(field, Edit.Redo));
Require(ui.Paste(field, "a\tb") == 0 && ui.Read(field) == "東a b");
ui.SetReadOnly(field, true);
Require(!ui.EditField(field, Edit.Backspace));
Throws<ArgumentException>(() => ui.SetMaxLength(field, 5000));
ui.Remove(field);
var page = ui.Group();
ui.SetLayout(page, new Arrange { Display = Display.Column, Gap = 8, Width = Length.Part(1) });
var volume = ui.Slider(0, 10, 1, 5);
var size = ui.Combo("Small", "Large");
foreach (var widget in new[] { volume, size })
{
    ui.SetParent(widget, page);
    ui.SetLayout(widget, new Arrange());
}
Require(ui.Arrange(300, 200) && !ui.Arrange(300, 200));
ui.Send(Input.Focus, volume);
Require(ui.Press(Key.End));
Require(ui.NextEvent() == new UiEvent(EventKind.Changed, volume, 0, 10) && ui.NextEvent() == null);
Require(ui.Set(size, Property.Selected, 1) && ui.Get(size, Property.Selected) == 1);
Throws<ArgumentException>(() => ui.Set(size, Property.Selected, 2));
Throws<ArgumentException>(() => ui.SetLayout(page, new Arrange { Gap = float.NaN }));
Require(ui.Tick() == (false, null));
ui.Remove(page);
var notes = ui.TextArea("First\nSecond");
ui.SetBounds(notes, new Rect(0, 0, 120, 60));
ui.Arrange(300, 200);
ui.Send(Input.Focus, notes);
ui.EditField(notes, Edit.TextEnd);
Require(ui.Insert(notes, "\nThird") && ui.Read(notes) == "First\nSecond\nThird");
Throws<ArgumentException>(() => ui.Label(new string('x', 5000)));
ui.Remove(notes);
var counter = ui.Button("Count");
ui.SetBounds(counter, new Rect(0, 0, 120, 60));
for (int i = 0; i < 1000; ++i) ui.Send(Input.Click, counter);
var timer = Stopwatch.StartNew();
for (int i = 0; i < 100000; ++i) Require(ui.Send(Input.Click, counter).Activated == counter);
timer.Stop();
Console.WriteLine($"100000 native clicks in {timer.Elapsed.TotalMilliseconds:F2} ms");
ui.Dispose();
Throws<ObjectDisposedException>(() => ui.Button("closed"));
Console.WriteLine("Managed layout, lifecycle, input and pixel checks passed");
