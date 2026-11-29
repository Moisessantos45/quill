use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::hash::{DefaultHasher, Hash, Hasher};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Markdown,
    Mermaid,
}

pub struct Segment {
    pub kind: Kind,
    pub text: String,
    pub key: u64,
}

impl Segment {
    fn new(kind: Kind, text: String) -> Self {
        let mut h = DefaultHasher::new();
        text.hash(&mut h);
        (kind == Kind::Mermaid).hash(&mut h);
        Self { kind, key: h.finish(), text }
    }
}

const CHUNK_LINES: usize = 30;

fn push_markdown(out: &mut Vec<Segment>, md: &str) {
    let mut chunk = String::new();
    let mut lines_in_chunk = 0;
    let mut fence = false;
    for line in md.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        chunk.push_str(line);
        lines_in_chunk += 1;
        if !fence && lines_in_chunk >= CHUNK_LINES && line.trim().is_empty() {
            out.push(Segment::new(Kind::Markdown, std::mem::take(&mut chunk)));
            lines_in_chunk = 0;
        }
    }
    if !chunk.is_empty() {
        out.push(Segment::new(Kind::Markdown, chunk));
    }
}

pub fn split(text: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut md = String::new();
    let mut mer: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        match &mut mer {
            Some(code) => {
                if t.starts_with("```") || t.starts_with("~~~") {
                    out.push(Segment::new(Kind::Mermaid, std::mem::take(code)));
                    mer = None;
                } else {
                    code.push_str(line);
                }
            }
            None => {
                if t.starts_with("```mermaid") {
                    if !md.is_empty() {
                        push_markdown(&mut out, &std::mem::take(&mut md));
                    }
                    mer = Some(String::new());
                } else {
                    md.push_str(line);
                }
            }
        }
    }
    if let Some(code) = mer {
        out.push(Segment::new(Kind::Mermaid, code));
    }
    if !md.is_empty() {
        push_markdown(&mut out, &md);
    }
    out
}

pub type Rendered = Result<(TextureHandle, [usize; 2]), String>;

const RASTER_SCALE: f32 = 3.0;

#[derive(Clone, Copy)]
struct View {
    zoom: f32,
    offset: egui::Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self { zoom: 1.0, offset: egui::Vec2::ZERO }
    }
}

type Job = (u64, Result<ColorImage, String>);

pub struct MermaidCache {
    map: HashMap<u64, Rendered>,
    pending: HashSet<u64>,
    views: HashMap<u64, View>,
    fonts: Arc<usvg::fontdb::Database>,
    tx: Sender<Job>,
    rx: Receiver<Job>,
}

impl Default for MermaidCache {
    fn default() -> Self {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            map: HashMap::new(),
            pending: HashSet::new(),
            views: HashMap::new(),
            fonts: Arc::new(db),
            tx,
            rx,
        }
    }
}

fn render_image(fonts: &usvg::fontdb::Database, src: &str, dark: bool) -> Result<ColorImage, String> {
    let mut theme = if dark {
        mermaid_rs_renderer::Theme::dark()
    } else {
        mermaid_rs_renderer::Theme::mermaid_default()
    };
    theme.background = "transparent".into();
    let options = mermaid_rs_renderer::RenderOptions {
        theme,
        layout: mermaid_rs_renderer::LayoutConfig::default(),
    };
    let svg = mermaid_rs_renderer::render_strict(src, options).map_err(|e| e.to_string())?;
    let mut opt = usvg::Options::default();
    *opt.fontdb_mut() = fonts.clone();
    let tree = usvg::Tree::from_str(&svg, &opt).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (w, h) = (
        (size.width() * RASTER_SCALE).ceil() as u32,
        (size.height() * RASTER_SCALE).ceil() as u32,
    );
    if w > 16000 || h > 16000 {
        return Err("diagrama demasiado grande".into());
    }
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("diagrama demasiado grande")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(RASTER_SCALE, RASTER_SCALE), &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data()))
}

impl MermaidCache {
    fn key(src: &str, dark: bool) -> u64 {
        let mut h = DefaultHasher::new();
        src.hash(&mut h);
        dark.hash(&mut h);
        h.finish()
    }

    fn poll(&mut self, ctx: &Context) {
        while let Ok((key, res)) = self.rx.try_recv() {
            self.pending.remove(&key);
            let r = res.map(|img| {
                let px = img.size;
                let tex = ctx.load_texture(format!("mermaid-{key}"), img, TextureOptions::LINEAR);
                (tex, px)
            });
            if self.map.len() > 64 {
                self.map.clear();
            }
            self.map.insert(key, r);
        }
    }

    fn get(&mut self, ctx: &Context, src: &str, dark: bool) -> (u64, Option<&Rendered>) {
        self.poll(ctx);
        let key = Self::key(src, dark);
        if !self.map.contains_key(&key) && !self.pending.contains(&key) {
            self.pending.insert(key);
            let (tx, fonts, src, ctx) = (self.tx.clone(), self.fonts.clone(), src.to_owned(), ctx.clone());
            std::thread::spawn(move || {
                let res = render_image(&fonts, &src, dark);
                let _ = tx.send((key, res));
                ctx.request_repaint();
            });
        }
        (key, self.map.get(&key))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, src: &str) {
        let dark = ui.visuals().dark_mode;
        let ctx = ui.ctx().clone();
        let (key, rendered) = self.get(&ctx, src, dark);
        let (tex_id, natural) = match rendered {
            None => {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Renderizando diagrama…");
                });
                ui.add_space(6.0);
                return;
            }
            Some(Ok((tex, px))) => (tex.id(), egui::vec2(px[0] as f32, px[1] as f32) / RASTER_SCALE),
            Some(Err(e)) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Error en diagrama Mermaid: {e}"));
                return;
            }
        };
        let mut view = self.views.get(&key).copied().unwrap_or_default();

        let width = ui.available_width();
        let fit = (width / natural.x).min(1.0);
        let height = (natural.y * fit + 24.0).clamp(140.0, 560.0);
        ui.add_space(6.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click_and_drag());

        if resp.dragged() {
            view.offset += resp.drag_delta();
        }
        if resp.double_clicked() {
            view = View::default();
        }
        if resp.hovered() {
            let z = ui.input(|i| i.zoom_delta());
            if z != 1.0 {
                view.zoom = (view.zoom * z).clamp(0.2, 8.0);
            }
            if resp.dragged() || resp.hovered() {
                ui.ctx().set_cursor_icon(if resp.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
        }

        let clip = rect.intersect(ui.clip_rect());
        let painter = ui.painter_at(clip);
        painter.rect_stroke(
            rect,
            8.0,
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let size = natural * fit * view.zoom;
        let img_rect = egui::Rect::from_center_size(rect.center() + view.offset, size);
        painter.image(
            tex_id,
            img_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        let pad = egui::Rect::from_min_size(
            rect.right_bottom() - egui::vec2(3.0 * 28.0 + 10.0, 3.0 * 28.0 + 10.0),
            egui::vec2(3.0 * 28.0, 3.0 * 28.0),
        );
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(pad));
        c.set_clip_rect(clip);
        let step = 60.0;
        let btn = |ui: &mut egui::Ui, at: (f32, f32), label: &str| -> bool {
            let r = egui::Rect::from_min_size(
                pad.min + egui::vec2(at.0 * 28.0, at.1 * 28.0),
                egui::vec2(26.0, 26.0),
            );
            ui.put(r, egui::Button::new(egui::RichText::new(label).size(13.0)).corner_radius(6).fill(ui.visuals().window_fill))
                .clicked()
        };
        if btn(&mut c, (1.0, 0.0), "▲") { view.offset.y += step; }
        if btn(&mut c, (2.0, 0.0), "＋") { view.zoom = (view.zoom * 1.25).min(8.0); }
        if btn(&mut c, (0.0, 1.0), "◀") { view.offset.x += step; }
        if btn(&mut c, (1.0, 1.0), "⟲") { view = View::default(); }
        if btn(&mut c, (2.0, 1.0), "▶") { view.offset.x -= step; }
        if btn(&mut c, (1.0, 2.0), "▼") { view.offset.y -= step; }
        if btn(&mut c, (2.0, 2.0), "－") { view.zoom = (view.zoom / 1.25).max(0.2); }
        ui.add_space(6.0);

        self.views.insert(key, view);
    }
}
