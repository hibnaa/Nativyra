#![windows_subsystem = "windows"]
use eframe::egui;
struct App { text: String }
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Comparison");
            ui.horizontal(|ui| { let _ = ui.button("Run"); ui.text_edit_singleline(&mut self.text); });
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 20.0, 10_000, |ui, r| {
                for i in r { ui.label(format!("Row {i}")); }
            });
        });
    }
}
fn main() -> eframe::Result {
    let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([800.0, 600.0]), ..Default::default() };
    eframe::run_native("cmp", o, Box::new(|_| Ok(Box::new(App { text: "text".into() }))))
}
