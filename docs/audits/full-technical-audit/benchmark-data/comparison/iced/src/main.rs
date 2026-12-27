#![windows_subsystem = "windows"]
use iced::{Element, Fill, widget::{button, column, row, scrollable, text, text_input}};
#[derive(Default)]
struct App { value: String }
#[derive(Debug, Clone)]
enum Msg { Run, Text(String) }
fn update(a: &mut App, m: Msg) { if let Msg::Text(t) = m { a.value = t } }
// Iced has no virtual list in its core widgets, so all rows are real widgets.
fn view(a: &App) -> Element<'_, Msg> {
    let rows = column((0..10_000).map(|i| text(format!("Row {i}")).size(14).into())).width(Fill).spacing(4);
    column![text("Comparison").size(22), row![button("Run").on_press(Msg::Run), text_input("", &a.value).on_input(Msg::Text)].spacing(8),
        scrollable(rows).height(Fill)].padding(12).spacing(8).into()
}
fn main() -> iced::Result {
    iced::application(App::default, update, view).title("cmp").window_size((800.0, 600.0)).run()
}
