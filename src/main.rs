#![allow(deprecated)]
mod app;
mod document;
mod find;
mod mermaid;
mod theme;
mod titlebar;

fn main() -> eframe::Result {
    let initial: Vec<std::path::PathBuf> = std::env::args().skip(1).map(std::path::PathBuf::from).collect();

    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("quill")
        .with_title("Quill")
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([520.0, 360.0])
        .with_decorations(false)
        .with_transparent(true);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(app::ICON_256) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Quill",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(app::QuillApp::new(initial)))
        }),
    )
}
