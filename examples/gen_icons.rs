//! Rasterizes assets/quill.svg into PNGs: `cargo run --example gen_icons`
use resvg::{tiny_skia, usvg};

fn main() {
    let svg = std::fs::read("assets/quill.svg").expect("assets/quill.svg");
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default()).expect("valid svg");
    let base = tree.size().width();
    std::fs::
    for size in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
        let s = size as f32 / base;
        resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
        pixmap.save_png(format!("assets/icon-{size}.png")).unwrap();
    }
    println!("icons written to assets/");
}
