use egui::{Align, Layout, Rect, Sense, UiBuilder, ViewportCommand};

pub const HEIGHT: f32 = 38.0;

pub fn show(ui: &mut egui::Ui, title: &str, menu: impl FnOnce(&mut egui::Ui)) {
    let rect = Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), HEIGHT));

    let resp = ui.interact(rect, ui.scope_id().with("titlebar"), Sense::click_and_drag());
    if resp.double_clicked() {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    let over_buttons = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.x > rect.right() - 150.0);
    if resp.hovered() && !over_buttons && ui.input(|i| i.pointer.primary_pressed()) {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(14.0),
        ui.visuals().weak_text_color(),
    );

    let mut bar = ui.new_child(
        UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))).layout(Layout::left_to_right(Align::Center)),
    );
    menu(&mut bar);

    let mut right = ui.new_child(
        UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)),
    );
    window_buttons(&mut right);

    ui.allocate_rect(rect, Sense::hover());
}

fn window_buttons(ui: &mut egui::Ui) {
    if ui.button("✕").on_hover_text("Cerrar").clicked() {
        ui.send_viewport_cmd(ViewportCommand::Close);
    }
    let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    if ui.button(if max { "🗗" } else { "🗖" }).on_hover_text("Maximizar").clicked() {
        ui.send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    if ui.button("➖").on_hover_text("Minimizar").clicked() {
        ui.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

pub fn resize_handles(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as D;
    use egui::CursorIcon as C;
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let r = ctx.content_rect();
    let m = 5.0;
    let c = 14.0;
    let left = p.x - r.left() < m;
    let right = r.right() - p.x < m;
    let top = p.y - r.top() < m;
    let bottom = r.bottom() - p.y < m;
    let near_l = p.x - r.left() < c;
    let near_r = r.right() - p.x < c;
    let near_t = p.y - r.top() < c;
    let near_b = r.bottom() - p.y < c;

    let hit = if (left && near_t) || (top && near_l) {
        Some((D::NorthWest, C::ResizeNwSe))
    } else if (right && near_t) || (top && near_r) {
        Some((D::NorthEast, C::ResizeNeSw))
    } else if (left && near_b) || (bottom && near_l) {
        Some((D::SouthWest, C::ResizeNeSw))
    } else if (right && near_b) || (bottom && near_r) {
        Some((D::SouthEast, C::ResizeNwSe))
    } else if left {
        Some((D::West, C::ResizeHorizontal))
    } else if right {
        Some((D::East, C::ResizeHorizontal))
    } else if top {
        Some((D::North, C::ResizeVertical))
    } else if bottom {
        Some((D::South, C::ResizeVertical))
    } else {
        None
    };

    if let Some((dir, cursor)) = hit {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}
