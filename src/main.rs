//! todo-gui — графический список задач в формате git-MD (todo-zig).

mod app;
mod icons;
mod model;
mod store;
mod theme;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 720.0])
            .with_min_inner_size([840.0, 480.0])
            .with_title("todo-gui"),
        ..Default::default()
    };
    eframe::run_native(
        "todo-gui",
        options,
        Box::new(|cc| Ok(Box::new(app::TodoApp::new(cc)))),
    )
}
