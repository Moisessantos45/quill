use std::path::PathBuf;

use egui::{Key, KeyboardShortcut, Modifiers, ViewportCommand};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::document::Document;
use crate::find::Find;
use crate::mermaid::{self, Kind, MermaidCache, Segment};
use crate::{theme, titlebar};

pub const ICON_256: &[u8] = include_bytes!("../assets/icon-256.png");

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Edit,
    Split,
    Read,
}

struct Tab {
    id: u64,
    doc: Document,
    cursor: (usize, usize),
    segments: Vec<Segment>,
    seg_version: Option<u64>,
    last_edit: std::time::Instant,
    heights: std::collections::HashMap<u64, f32>,
    heights_width: f32,
    cursor_key: Option<(usize, u64)>,
    find: Find,
}

impl Tab {
    fn new(id: u64, doc: Document) -> Self {
        Self {
            id,
            doc,
            cursor: (1, 1),
            segments: Vec::new(),
            seg_version: None,
            last_edit: std::time::Instant::now(),
            heights: Default::default(),
            heights_width: 0.0,
            cursor_key: None,
            find: Find::default(),
        }
    }

    fn title(&self) -> String {
        if self.doc.path.is_some() {
            self.doc.name()
        } else {
            format!("Sin título {}", self.id + 1)
        }
    }

    fn is_pristine(&self) -> bool {
        self.doc.path.is_none() && !self.doc.dirty && self.doc.text.is_empty()
    }
}

enum TabAction {
    Select(usize),
    Close(usize),
    New,
}

#[derive(Clone, Copy)]
enum ClosePending {
    Tab(usize),
    App,
}

pub struct QuillApp {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    scroll_to_active: bool,
    mode: Mode,
    cache: CommonMarkCache,
    status: String,
    split: f32,
    last_title: String,
    mermaid: MermaidCache,
    about_open: bool,
    pending_close: Option<ClosePending>,
}

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const NEW_TAB: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::T);
const CLOSE_TAB: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::W);
const NEXT_TAB: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::Tab);
const PREV_TAB: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::Tab);
const SAVE_AS: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const FIND_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
const REPLACE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::H);

impl QuillApp {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            scroll_to_active: false,
            mode: Mode::Split,
            cache: CommonMarkCache::default(),
            status: String::new(),
            split: 0.5,
            last_title: String::new(),
            mermaid: MermaidCache::default(),
            about_open: false,
            pending_close: None,
        };

        if paths.is_empty() {
            app.tabs.push(Tab::new(0, Document::default()));
        } else {
            for (i, p) in paths.into_iter().enumerate() {
                match Document::open(p) {
                    Ok(d) => app.tabs.push(Tab::new(i as u64, d)),
                    Err(e) => app.status = format!("Error al abrir: {e}"),
                }
            }
            if app.tabs.is_empty() {
                app.tabs.push(Tab::new(0, Document::default()));
            }
            app.next_id = app.tabs.len() as u64;
        }
        app
    }

    fn add_tab(&mut self, doc: Document) {
        let id = self.next_id;
        self.next_id += 1;
        if self.tabs[self.active].is_pristine() && doc.path.is_some() {
            self.tabs[self.active] = Tab::new(id, doc);
        } else {
            self.tabs.push(Tab::new(id, doc));
            self.active = self.tabs.len() - 1;
        }
        self.scroll_to_active = true;
    }

    fn request_close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].doc.dirty {
            self.pending_close = Some(ClosePending::Tab(i));
        } else {
            self.do_close_tab(i);
        }
    }

    fn do_close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.add_tab(Document::default());
            self.active = 0;
        } else if self.active > i || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        self.scroll_to_active = true;
    }

    fn cycle_tab(&mut self, step: isize) {
        let n = self.tabs.len() as isize;
        self.active = ((self.active as isize + step).rem_euclid(n)) as usize;
        self.scroll_to_active = true;
    }

    fn open_path(&mut self, p: PathBuf) {
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path.as_ref() == Some(&p)) {
            self.active = i;
            self.scroll_to_active = true;
            return;
        }
        match Document::open(p) {
            Ok(d) => self.add_tab(d),
            Err(e) => self.status = format!("Error al abrir: {e}"),
        }
    }

    fn new_doc(&mut self) {
        self.add_tab(Document::default());
    }

    fn open_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown"])
            .pick_file()
        {
            self.open_path(p);
        }
    }

    fn save_as_dialog(&mut self) -> bool {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name(self.tabs[self.active].doc.name())
            .save_file()
        {
            let r = self.tabs[self.active].doc.save_as(p);
            let ok = r.is_ok();
            self.report(r);
            ok
        } else {
            false
        }
    }

    fn save(&mut self) -> bool {
        if self.tabs[self.active].doc.path.is_some() {
            let r = self.tabs[self.active].doc.save();
            let ok = r.is_ok();
            self.report(r);
            ok
        } else {
            self.save_as_dialog()
        }
    }

    fn report(&mut self, r: std::io::Result<()>) {
        self.status = match r {
            Ok(()) => "Guardado".into(),
            Err(e) => format!("Error al guardar: {e}"),
        };
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Archivo", |ui| {
            if ui.add(egui::Button::new("Nuevo").shortcut_text(ui.ctx().format_shortcut(&NEW))).clicked() {
                self.new_doc();
                ui.close();
            }
            if ui.add(egui::Button::new("Abrir…").shortcut_text(ui.ctx().format_shortcut(&OPEN))).clicked() {
                self.open_dialog();
                ui.close();
            }
            ui.separator();
            if ui.add(egui::Button::new("Guardar").shortcut_text(ui.ctx().format_shortcut(&SAVE))).clicked() {
                self.save();
                ui.close();
            }
            if ui.add(egui::Button::new("Guardar como…").shortcut_text(ui.ctx().format_shortcut(&SAVE_AS))).clicked() {
                self.save_as_dialog();
                ui.close();
            }
            ui.separator();
            if ui.add(egui::Button::new("Cerrar pestaña").shortcut_text(ui.ctx().format_shortcut(&CLOSE_TAB))).clicked() {
                self.request_close_tab(self.active);
                ui.close();
            }
            if ui.button("Salir").clicked() {
                if let Some(i) = self.tabs.iter().position(|t| t.doc.dirty) {
                    self.active = i;
                    self.pending_close = Some(ClosePending::App);
                } else {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
                ui.close();
            }
        });
        ui.menu_button("Editar", |ui| {
            if ui.add(egui::Button::new("Buscar…").shortcut_text(ui.ctx().format_shortcut(&FIND_SHORTCUT))).clicked() {
                let tab = &mut self.tabs[self.active];
                tab.find.open = true;
                tab.find.replace_mode = false;
                tab.find.focus = true;
                ui.close();
            }
            if ui.add(egui::Button::new("Reemplazar…").shortcut_text(ui.ctx().format_shortcut(&REPLACE_SHORTCUT))).clicked() {
                let tab = &mut self.tabs[self.active];
                tab.find.open = true;
                tab.find.replace_mode = true;
                tab.find.focus = true;
                ui.close();
            }
        });
        ui.menu_button("Ver", |ui| {
            ui.radio_value(&mut self.mode, Mode::Edit, "Solo editor");
            ui.radio_value(&mut self.mode, Mode::Split, "Dividido");
            ui.radio_value(&mut self.mode, Mode::Read, "Modo lectura");
        });
        ui.menu_button("Ayuda", |ui| {
            if ui.button("Acerca de Quill").clicked() {
                self.about_open = true;
                ui.close();
            }
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<TabAction> = None;
        let scroll_to = std::mem::take(&mut self.scroll_to_active);
        let bar_rect = ui.max_rect();
        let wheel = if ui.rect_contains_pointer(bar_rect) {
            ui.input(|i| i.smooth_scroll_delta)
        } else {
            egui::Vec2::ZERO
        };

        ui.horizontal_centered(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋").on_hover_text("Nueva pestaña (Ctrl+T)").clicked() {
                    action = Some(TabAction::New);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("tab_scroll")
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            let d = wheel.x + wheel.y;
                            if d != 0.0 {
                                ui.scroll_with_delta(egui::vec2(d, 0.0));
                            }
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for (i, tab) in self.tabs.iter().enumerate() {
                                    let selected = i == self.active;
                                    let name = tab.title();
                                    let label = format!("{}{}", if tab.doc.dirty { "● " } else { "" }, name);
                                    let resp = Self::tab_button(ui, &label, selected, &mut action, i);
                                    if selected && scroll_to {
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                    }
                                }
                            });
                        });
                });
            });
        });

        match action {
            Some(TabAction::Select(i)) => self.active = i,
            Some(TabAction::Close(i)) => self.request_close_tab(i),
            Some(TabAction::New) => self.new_doc(),
            None => {}
        }
    }

    fn tab_button(ui: &mut egui::Ui, label: &str, selected: bool, action: &mut Option<TabAction>, i: usize) -> egui::Response {
        let fill = if selected { ui.visuals().widgets.hovered.weak_bg_fill } else { egui::Color32::TRANSPARENT };
        let inner = egui::Frame::new()
            .fill(fill)
            .corner_radius(8)
            .inner_margin(egui::Margin { left: 12, right: 4, top: 3, bottom: 3 })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let text = egui::RichText::new(label).size(13.0);
                    let text = if selected { text.strong() } else { text.weak() };
                    let title = ui.add(egui::Label::new(text).truncate().selectable(false).sense(egui::Sense::click()));
                    let close = ui.add(egui::Button::new(egui::RichText::new("✕").size(11.0)).small().frame(false)).on_hover_text("Cerrar pestaña");
                    (title, close)
                })
                .inner
            });
        let (_title, close) = inner.inner;
        let rect = inner.response.rect;
        let over = ui.rect_contains_pointer(rect);
        let (clicked, middle) = ui.input(|inp| {
            (inp.pointer.primary_clicked(), inp.pointer.button_clicked(egui::PointerButton::Middle))
        });
        if close.clicked() || (over && middle) {
            *action = Some(TabAction::Close(i));
        } else if over && clicked && !close.hovered() {
            *action = Some(TabAction::Select(i));
        }
        if over && !selected {
            ui.painter().rect_filled(rect, 8.0, ui.visuals().widgets.hovered.weak_bg_fill.gamma_multiply(0.4));
        }
        inner.response
    }

    fn find_bar(ui: &mut egui::Ui, tab: &mut Tab) {
        if !tab.find.open {
            return;
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);

            let edit_resp = ui.add(
                egui::TextEdit::singleline(&mut tab.find.query)
                    .hint_text("Buscar…")
                    .desired_width(160.0),
            );
            if tab.find.focus {
                edit_resp.request_focus();
                tab.find.focus = false;
            }
            if edit_resp.changed() {
                tab.find.invalidate();
            }

            let count_text = if tab.find.query.is_empty() {
                "".into()
            } else if tab.find.matches.is_empty() {
                "Sin resultados".into()
            } else {
                format!("{}/{}", tab.find.cur + 1, tab.find.matches.len())
            };
            ui.label(egui::RichText::new(count_text).size(11.0).weak());

            if ui.button("▲").on_hover_text("Anterior (Shift+Enter)").clicked() {
                tab.find.prev();
            }
            if ui.button("▼").on_hover_text("Siguiente (Enter)").clicked() {
                tab.find.next();
            }

            let mut cs = tab.find.case_sensitive;
            if ui.selectable_label(cs, "Aa").on_hover_text("Coincidir mayúsculas y minúsculas").clicked() {
                cs = !cs;
                tab.find.case_sensitive = cs;
                tab.find.invalidate();
            }

            if tab.find.replace_mode {
                ui.separator();
                let r_resp = ui.add(
                    egui::TextEdit::singleline(&mut tab.find.repl)
                        .hint_text("Reemplazar con…")
                        .desired_width(140.0),
                );
                if r_resp.changed() {
                    tab.find.invalidate();
                }
                if ui.button("Reemplazar").clicked() {
                    if tab.find.replace_current(&mut tab.doc.text) {
                        tab.doc.touch();
                    }
                }
                if ui.button("Todos").clicked() {
                    if tab.find.replace_all(&mut tab.doc.text) > 0 {
                        tab.doc.touch();
                    }
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✕").on_hover_text("Cerrar búsqueda (Esc)").clicked() {
                    tab.find.open = false;
                }
            });
        });

        if ui.input(|i| i.key_pressed(Key::Escape)) {
            tab.find.open = false;
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            if ui.input(|i| i.modifiers.shift) {
                tab.find.prev();
            } else {
                tab.find.next();
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let tab = &mut self.tabs[self.active];

        Self::find_bar(ui, tab);
        tab.find.refresh(tab.id, tab.doc.version, &tab.doc.text);

        let avail = ui.available_size();
        let scroll_id = ui.scope_id().with(("editor_scroll", tab.id));
        let dark = ui.visuals().dark_mode;

        let line_count = tab.doc.text.lines().count().max(1);
        let digits = line_count.to_string().len().max(2);
        let gutter_w = (digits as f32 * 7.5 + 14.0).clamp(32.0, 60.0);

        egui::ScrollArea::vertical()
            .id_salt(scroll_id)
            .auto_shrink(false)
            .show(ui, |ui| {
                let margin_left = gutter_w + 10.0;
                let out = if tab.find.active() {
                    let font = egui::FontId::monospace(13.0);
                    let color = ui.visuals().text_color();
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                        let job = tab.find.layout_job(text.as_str(), font.clone(), color, wrap_width, dark);
                        ui.painter().layout_job(job)
                    };
                    egui::TextEdit::multiline(&mut tab.doc.text)
                        .code_editor()
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .min_size(avail)
                        .margin(egui::Margin { left: margin_left as i8, right: 16, top: 12, bottom: 12 })
                        .layouter(&mut layouter)
                        .show(ui)
                } else {
                    egui::TextEdit::multiline(&mut tab.doc.text)
                        .code_editor()
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .min_size(avail)
                        .margin(egui::Margin { left: margin_left as i8, right: 16, top: 12, bottom: 12 })
                        .show(ui)
                };

                if out.response.changed() {
                    tab.doc.touch();
                    tab.last_edit = std::time::Instant::now();
                    tab.find.invalidate();
                }

                if let Some(range) = out.cursor_range {
                    let idx = range.primary.index.0;
                    if tab.cursor_key != Some((idx, tab.doc.version)) {
                        tab.cursor_key = Some((idx, tab.doc.version));
                        let text = &tab.doc.text;
                        let byte = text.char_indices().nth(idx).map_or(text.len(), |(b, _)| b);
                        let before = &text[..byte];
                        let line = before.bytes().filter(|&c| c == b'\n').count() + 1;
                        let line_start = before.rfind('\n').map_or(0, |p| p + 1);
                        tab.cursor = (line, before[line_start..].chars().count() + 1);
                    }
                }

                let clip = ui.clip_rect();
                let painter = ui.painter_at(clip);
                let visible = clip;

                let gutter_bg = if dark {
                    egui::Color32::from_rgb(0x18, 0x18, 0x1b)
                } else {
                    egui::Color32::from_rgb(0xf3, 0xf3, 0xf6)
                };
                let border_col = ui.visuals().widgets.noninteractive.bg_stroke.color;

                let gutter_rect = egui::Rect::from_min_max(
                    egui::pos2(out.response.rect.left(), out.response.rect.top()),
                    egui::pos2(out.response.rect.left() + gutter_w, out.response.rect.bottom()),
                );

                painter.rect_filled(gutter_rect, 0.0, gutter_bg);
                painter.line_segment(
                    [gutter_rect.right_top(), gutter_rect.right_bottom()],
                    egui::Stroke::new(1.0, border_col),
                );

                let num_color = ui.visuals().weak_text_color();
                let font = egui::FontId::monospace(11.5);
                let x = gutter_rect.right() - 6.0;
                let mut line = 1usize;
                let mut starts_line = true;
                for row in &out.galley.rows {
                    let y = out.galley_pos.y + row.pos.y;
                    if starts_line && y + row.height() >= visible.top() && y <= visible.bottom() {
                        painter.text(
                            egui::pos2(x, y + row.height() * 0.5),
                            egui::Align2::RIGHT_CENTER,
                            line.to_string(),
                            font.clone(),
                            num_color,
                        );
                    }
                    starts_line = row.ends_with_newline;
                    if starts_line {
                        line += 1;
                    }
                }
            });
    }

    fn preview(&mut self, ui: &mut egui::Ui) {
        let tab = &mut self.tabs[self.active];
        egui::ScrollArea::vertical().id_salt(("preview", tab.id)).auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 20)).show(ui, |ui| {
                if tab.seg_version != Some(tab.doc.version) {
                    let wait = std::time::Duration::from_millis(150);
                    if !tab.segments.is_empty() && tab.last_edit.elapsed() < wait {
                        ui.ctx().request_repaint_after(wait);
                    } else {
                        tab.segments = mermaid::split(&tab.doc.text);
                        tab.seg_version = Some(tab.doc.version);
                    }
                }

                let width = ui.available_width();
                if (tab.heights_width - width).abs() > 2.0 {
                    tab.heights.clear();
                    tab.heights_width = width;
                }

                let visible = ui.clip_rect().expand(800.0);
                let spacing = ui.spacing().item_spacing.y;
                for seg in &tab.segments {
                    let top = ui.cursor().min.y;
                    let est = match seg.kind {
                        Kind::Markdown => seg.text.lines().count() as f32 * 22.0 + 12.0,
                        Kind::Mermaid => 300.0,
                    };
                    let h = tab.heights.get(&seg.key).copied().unwrap_or(est);
                    if top + h < visible.top() || top > visible.bottom() {
                        ui.allocate_space(egui::vec2(width, (h - spacing).max(0.0)));
                        continue;
                    }
                    ui.push_id(seg.key, |ui| match seg.kind {
                        Kind::Markdown => {
                            CommonMarkViewer::new().show(ui, &mut self.cache, &seg.text);
                        }
                        Kind::Mermaid => self.mermaid.show(ui, &seg.text),
                    });
                    let measured = ui.cursor().min.y - top;
                    tab.heights.insert(seg.key, measured);
                }
            });
        });
    }

    fn split_view(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let handle_w = 8.0;
        let left_w = (rect.width() * self.split - handle_w * 0.5).max(0.0);
        let left = egui::Rect::from_min_size(rect.min, egui::vec2(left_w, rect.height()));
        let handle = egui::Rect::from_min_size(
            egui::pos2(left.right(), rect.top()),
            egui::vec2(handle_w, rect.height()),
        );
        let right = egui::Rect::from_min_max(egui::pos2(handle.right(), rect.top()), rect.max);

        let resp = ui.interact(handle, ui.scope_id().with("split"), egui::Sense::click_and_drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.dragged() {
            let x = resp.interact_pointer_pos().map_or(handle.center().x, |p| p.x);
            self.split = ((x - rect.left()) / rect.width()).clamp(0.15, 0.85);
        }
        let line_color = if resp.hovered() || resp.dragged() {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        };
        ui.painter().rect_filled(
            egui::Rect::from_center_size(handle.center(), egui::vec2(2.0, handle.height())),
            0.0,
            line_color,
        );

        let mut l = ui.new_child(egui::UiBuilder::new().max_rect(left));
        l.set_clip_rect(left);
        self.editor(&mut l);
        let mut r = ui.new_child(egui::UiBuilder::new().max_rect(right));
        r.set_clip_rect(right);
        self.preview(&mut r);
        ui.allocate_rect(rect, egui::Sense::hover());
    }

    fn show_modals(&mut self, ctx: &egui::Context) {
        if self.about_open {
            let mut open = true;
            let mut close_clicked = false;
            egui::Window::new("Acerca de Quill")
                .open(&mut open)
                .resizable(true)
                .collapsible(false)
                .default_size([380.0, 240.0])
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        ui.heading("Quill");
                        ui.label(egui::RichText::new(concat!("Versión ", env!("CARGO_PKG_VERSION"))).weak());
                        ui.add_space(8.0);
                        ui.label("Editor y visor nativo de Markdown con renderizado Mermaid en tiempo real.");
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Desarrollador:").strong());
                        ui.label("Moises Santos");
                        ui.hyperlink_to("Perfil de GitHub", "https://github.com/Moisessantos45");
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Repositorio:").strong());
                        ui.hyperlink_to("https://github.com/Moisessantos45/quill", "https://github.com/Moisessantos45/quill");
                        ui.add_space(12.0);
                        if ui.button("Cerrar").clicked() {
                            close_clicked = true;
                        }
                    });
                });
            if !open || close_clicked {
                self.about_open = false;
            }
        }

        if let Some(pending) = self.pending_close {
            let tab_idx = match pending {
                ClosePending::Tab(i) => i,
                ClosePending::App => self.active,
            };

            let mut proceed = None;
            let doc_name = if tab_idx < self.tabs.len() {
                self.tabs[tab_idx].title()
            } else {
                "Documento".into()
            };

            egui::Window::new("Guardar cambios")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label(format!("El documento \"{}\" tiene cambios sin guardar.\n¿Deseas guardar los cambios antes de cerrar?", doc_name));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Guardar").clicked() {
                            proceed = Some(true);
                        }
                        if ui.button("No guardar").clicked() {
                            proceed = Some(false);
                        }
                        if ui.button("Cancelar").clicked() {
                            self.pending_close = None;
                        }
                    });
                });

            if let Some(save) = proceed {
                match pending {
                    ClosePending::Tab(i) => {
                        if save {
                            let old_active = self.active;
                            self.active = i;
                            let saved = self.save();
                            self.active = old_active;
                            if saved {
                                self.do_close_tab(i);
                            }
                        } else {
                            self.do_close_tab(i);
                        }
                        self.pending_close = None;
                    }
                    ClosePending::App => {
                        if save {
                            let saved = self.save();
                            if saved {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        } else {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        self.pending_close = None;
                    }
                }
            }
        }
    }
}

impl eframe::App for QuillApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        if ctx.input_mut(|i| i.consume_shortcut(&SAVE_AS)) {
            self.save_as_dialog();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
            self.save();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN)) {
            self.open_dialog();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&NEW)) || ctx.input_mut(|i| i.consume_shortcut(&NEW_TAB)) {
            self.new_doc();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&CLOSE_TAB)) {
            self.request_close_tab(self.active);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&PREV_TAB)) {
            self.cycle_tab(-1);
        } else if ctx.input_mut(|i| i.consume_shortcut(&NEXT_TAB)) {
            self.cycle_tab(1);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&FIND_SHORTCUT)) {
            let tab = &mut self.tabs[self.active];
            tab.find.open = true;
            tab.find.replace_mode = false;
            tab.find.focus = true;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&REPLACE_SHORTCUT)) {
            let tab = &mut self.tabs[self.active];
            tab.find.open = true;
            tab.find.replace_mode = true;
            tab.find.focus = true;
        }

        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let radius = if maximized { 0 } else { theme::WINDOW_RADIUS };
        let doc = &self.tabs[self.active].doc;
        let title = format!("{}{} — Quill", if doc.dirty { "● " } else { "" }, doc.name());
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title.clone();
        }

        let frame = egui::Frame::new()
            .fill(ctx.global_style().visuals.panel_fill)
            .corner_radius(radius)
            .stroke(ctx.global_style().visuals.widgets.noninteractive.bg_stroke);

        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            let full = ui.max_rect();
            ui.set_clip_rect(full);

            egui::Panel::top("header")
                .exact_size(titlebar::HEIGHT)
                .frame(egui::Frame::new().fill(ui.visuals().window_fill).corner_radius(egui::CornerRadius { nw: radius, ne: radius, sw: 0, se: 0 }))
                .show(ui, |ui| {
                    titlebar::show(ui, &title, |ui| self.menu(ui));
                });

            let stats = self.tabs[self.active].doc.stats;
            let (cl, cc) = self.tabs[self.active].cursor;
            egui::Panel::top("tabs")
                .exact_size(36.0)
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 3)))
                .show(ui, |ui| self.tab_bar(ui));

            egui::Panel::bottom("status")
                .exact_size(26.0)
                .frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(12, 0)).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: radius, se: radius }))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.selectable_value(&mut self.mode, Mode::Read, "Lectura");
                        ui.selectable_value(&mut self.mode, Mode::Split, "Dividido");
                        ui.selectable_value(&mut self.mode, Mode::Edit, "Editor");
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let small = |t: String| egui::RichText::new(t).size(12.0).weak();
                            ui.label(small(format!("Ln {cl}, Col {cc}")));
                            ui.label(small(format!("{} líneas", stats.lines)));
                            ui.label(small(format!("{} párrafos", stats.paragraphs)));
                            ui.label(small(format!("{} palabras", stats.words)));
                            ui.label(small(format!("{} caracteres", stats.chars)));
                            ui.label(small(self.status.clone()));
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 12 }))
                .show(ui, |ui| match self.mode {
                    Mode::Edit => self.editor(ui),
                    Mode::Read => self.preview(ui),
                    Mode::Split => self.split_view(ui),
                });
        });

        titlebar::resize_handles(ctx);
        self.show_modals(ctx);
    }
}
