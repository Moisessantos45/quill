use egui::{Color32, Context, CornerRadius, Stroke, Theme};

pub const WINDOW_RADIUS: u8 = 12;

pub fn apply(ctx: &Context) {
    ctx.set_theme(egui::ThemePreference::System);
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            let dark = theme == Theme::Dark;
            let v = &mut s.visuals;
            let (bg, panel, hover, active, text) = if dark {
                (c(0x1e1e22), c(0x242429), c(0x34343b), c(0x40404a), c(0xe6e6ea))
            } else {
                (c(0xfafafb), c(0xf0f0f3), c(0xe2e2e8), c(0xd4d4dc), c(0x2a2a30))
            };
            v.panel_fill = bg;
            v.window_fill = panel;
            v.extreme_bg_color = bg;
            v.override_text_color = Some(text);
            v.selection.bg_fill = Color32::from_rgb(0x35, 0x84, 0xe4);
            let r = CornerRadius::same(8);
            for w in [
                &mut v.widgets.noninteractive,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = r;
            }
            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.hovered.weak_bg_fill = hover;
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.widgets.active.weak_bg_fill = active;
            v.widgets.open.weak_bg_fill = hover;
            v.window_corner_radius = CornerRadius::same(12);
            v.menu_corner_radius = CornerRadius::same(10);
            s.spacing.scroll.bar_width = 4.0;
            s.spacing.scroll.floating_width = 2.0;
            s.spacing.scroll.handle_min_length = 24.0;
            s.spacing.scroll.bar_inner_margin = 1.0;
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
        });
    }
}

fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
