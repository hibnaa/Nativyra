#![windows_subsystem = "windows"]
slint::slint! {
    import { Button, LineEdit, ListView } from "std-widgets.slint";
    export component Main inherits Window {
        title: "cmp"; preferred-width: 800px; preferred-height: 600px;
        VerticalLayout { padding: 12px; spacing: 8px;
            Text { text: "Comparison"; font-size: 22px; }
            HorizontalLayout { spacing: 8px; Button { text: "Run"; } LineEdit { text: "text"; } }
            ListView { for i in 10000: Text { height: 24px; text: "Row " + i; } }
        }
    }
}
fn main() -> Result<(), slint::PlatformError> { Main::new()?.run() }
