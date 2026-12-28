use egui::{Color32, Rounding, Stroke, Vec2, Visuals};

// Authentic Nothing OS / Nothing X palette adapted for OLED / desktop monitors.
pub const BG_OLED: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const RAIL_BG: Color32 = Color32::from_rgb(0x08, 0x08, 0x0A);
pub const CARD_BG: Color32 = Color32::from_rgb(0x10, 0x10, 0x12);
pub const CARD_ELEVATED: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1E);
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x26, 0x2B);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
pub const TEXT_ON_LIGHT: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);

// Active selections use pure white (Nothing X style); red is reserved strictly
// for signature dots, active ringing, and EQ-unlocked / error warnings.
pub const ACTIVE_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const NOTHING_RED: Color32 = Color32::from_rgb(0xD7, 0x19, 0x21);
pub const NOTHING_RED_DIM: Color32 = Color32::from_rgb(0x36, 0x0D, 0x10);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xFF, 0xD6, 0x0A);

pub const RAIL_WIDTH: f32 = 184.0;
pub const CARD_ROUNDING: f32 = 16.0;
pub const GRID_GAP: f32 = 12.0;

/// Returns the Nothing-inspired OLED dark `Visuals` applied to the egui context.
pub fn nothing_visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = BG_OLED;
    v.window_fill = CARD_BG;
    v.extreme_bg_color = Color32::from_rgb(0x06, 0x06, 0x08);
    v.faint_bg_color = CARD_ELEVATED;
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = ACTIVE_WHITE;
    v.selection.stroke = Stroke::new(1.0_f32, TEXT_ON_LIGHT);

    v.widgets.noninteractive.bg_fill = CARD_BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.noninteractive.rounding = Rounding::same(8.0);

    v.widgets.inactive.bg_fill = CARD_ELEVATED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.rounding = Rounding::same(999.0);

    v.widgets.hovered.bg_fill = Color32::from_rgb(0x25, 0x25, 0x2B);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.hovered.rounding = Rounding::same(999.0);

    v.widgets.active.bg_fill = ACTIVE_WHITE;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACTIVE_WHITE);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_ON_LIGHT);
    v.widgets.active.rounding = Rounding::same(999.0);

    v.widgets.open.bg_fill = CARD_ELEVATED;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    v.widgets.open.rounding = Rounding::same(10.0);

    v
}

pub fn apply_style(ctx: &egui::Context) {
    ctx.set_visuals(nothing_visuals());
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(GRID_GAP, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.window_margin = egui::Margin::same(16.0);
    ctx.set_style(style);
}
