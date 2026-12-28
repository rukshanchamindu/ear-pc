use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{
    Align, Color32, FontId, Frame, Layout, Margin, Painter, Pos2, Rect, RichText, Rounding, Sense,
    Stroke, Ui, Vec2,
};

use crate::state::BatteryLevel;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_GREEN, ACTIVE_WHITE, BORDER, BORDER_STRONG, CARD_BG, CARD_ELEVATED,
    CARD_ROUNDING, NOTHING_RED, TEXT_MUTED, TEXT_ON_LIGHT, TEXT_PRIMARY,
};

/// Map UI ANC strength (1=High, 2=Mid, 3=Low, 4=Adaptive) to `protocol::cmd_set_anc` arg.
pub fn anc_strength_to_cmd_level(strength: u8) -> u8 {
    match strength {
        1 => 4, // High -> 0x01
        2 => 5, // Mid -> 0x02
        3 => 3, // Low -> 0x03
        4 => 6, // Adaptive -> 0x04
        _ => 4,
    }
}

pub fn card_frame() -> Frame {
    Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(CARD_ROUNDING))
        .inner_margin(Margin::same(16.0))
}

pub fn full_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    card_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add_contents(ui);
    });
}

/// Uppercase muted monospace kicker used at the top of every card.
pub fn card_kicker(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .font(FontId::monospace(10.5))
            .strong()
            .color(TEXT_MUTED),
    );
}

/// Nothing X-style pill button: pure white fill with black text when active.
pub fn pill_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    pill_button_inner(ui, label, active, false, None)
}

/// Full-width variant for segmented columns.
pub fn full_pill_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    pill_button_inner(ui, label, active, false, Some(ui.available_width()))
}

/// Red-accent variant reserved for active ringing / destructive actions.
pub fn danger_pill_button(ui: &mut Ui, label: &str, active: bool, full_width: bool) -> egui::Response {
    let w = if full_width {
        Some(ui.available_width())
    } else {
        None
    };
    pill_button_inner(ui, label, active, true, w)
}

fn pill_button_inner(
    ui: &mut Ui,
    label: &str,
    active: bool,
    danger: bool,
    width: Option<f32>,
) -> egui::Response {
    let (fill, stroke, text_color) = if active && danger {
        (NOTHING_RED, Stroke::new(1.0_f32, NOTHING_RED), TEXT_PRIMARY)
    } else if active {
        (
            ACTIVE_WHITE,
            Stroke::new(1.0_f32, ACTIVE_WHITE),
            TEXT_ON_LIGHT,
        )
    } else {
        (CARD_ELEVATED, Stroke::new(1.0_f32, BORDER), TEXT_PRIMARY)
    };

    let text = RichText::new(label).size(12.0).color(text_color);
    let btn = egui::Button::new(text)
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(999.0));

    if let Some(w) = width {
        ui.add_sized([w.max(40.0), 34.0], btn)
    } else {
        ui.add(btn)
    }
}

pub fn toggle_chip(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    let resp = pill_button(ui, label, *value);
    if resp.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// Clean Nothing OS pill switch: crisp white track with black thumb when ON.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> bool {
    let desired = Vec2::new(42.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }

    let painter = ui.painter();
    let track_fill = if *on {
        ACTIVE_WHITE
    } else {
        Color32::from_rgb(0x1E, 0x1E, 0x22)
    };
    let track_stroke = if *on {
        Stroke::new(1.0_f32, ACTIVE_WHITE)
    } else {
        Stroke::new(1.0_f32, BORDER_STRONG)
    };
    painter.rect(rect, Rounding::same(11.0), track_fill, track_stroke);

    let thumb_x = if *on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    let thumb_color = if *on { TEXT_ON_LIGHT } else { TEXT_MUTED };
    painter.circle_filled(Pos2::new(thumb_x, rect.center().y), 7.5, thumb_color);

    resp
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    changed
}

pub fn setting_row(ui: &mut Ui, title: &str, desc: &str, value: &mut bool) -> Option<bool> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).color(TEXT_PRIMARY));
            ui.label(RichText::new(desc).size(11.5).color(TEXT_MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, value) {
                out = Some(*value);
            }
        });
    });
    ui.add_space(4.0);
    out
}

/// Nothing X-style discrete dot strength rail (used for ANC strength & Ultra Bass level).
pub fn dot_strength_rail(
    ui: &mut Ui,
    options: &[(&str, u8)],
    selected: u8,
) -> Option<u8> {
    if options.is_empty() {
        return None;
    }
    let mut clicked_val = None;
    let width = ui.available_width().max(120.0);
    let height = 46.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    let rail_y = rect.top() + 14.0;
    let pad_x = 24.0_f32.min(width * 0.12);
    let usable = (width - pad_x * 2.0).max(1.0);
    let n = options.len();

    // Base hairline track
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(rect.center().x, rail_y), Vec2::new(usable + 22.0, 22.0)),
        Rounding::same(11.0),
        CARD_ELEVATED,
    );
    ui.painter().rect_stroke(
        Rect::from_center_size(Pos2::new(rect.center().x, rail_y), Vec2::new(usable + 22.0, 22.0)),
        Rounding::same(11.0),
        Stroke::new(1.0_f32, BORDER),
    );

    for (i, (label, val)) in options.iter().enumerate() {
        let t = if n == 1 {
            0.5
        } else {
            (i as f32) / ((n - 1) as f32)
        };
        let x = rect.left() + pad_x + t * usable;
        let hit_w = (usable / n as f32).max(40.0);
        let hit = Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(hit_w, height));
        let resp = ui.interact(hit, ui.id().with(("dot_rail", *label, i)), Sense::click());
        if resp.clicked() {
            clicked_val = Some(*val);
        }

        let active = *val == selected;
        let hovered = resp.hovered();
        if active {
            ui.painter()
                .circle_filled(Pos2::new(x, rail_y), 7.0, ACTIVE_WHITE);
            ui.painter()
                .circle_stroke(Pos2::new(x, rail_y), 9.0, Stroke::new(1.0_f32, BORDER_STRONG));
        } else {
            let dot_color = if hovered { TEXT_PRIMARY } else { Color32::from_rgb(0x45, 0x45, 0x4E) };
            ui.painter()
                .circle_filled(Pos2::new(x, rail_y), 3.5, dot_color);
        }

        let text_color = if active { TEXT_PRIMARY } else { TEXT_MUTED };
        ui.painter().text(
            Pos2::new(x, rect.bottom() - 9.0),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::monospace(if active { 10.5 } else { 10.0 }),
            text_color,
        );
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    clicked_val
}

pub enum HardwarePart {
    LeftBud,
    RightBud,
    Case,
    Headphone,
}

/// Circular battery ring gauge with the real model product render inside
/// (falls back to minimal procedural silhouette when no texture is provided).
pub fn battery_ring_tile(
    ui: &mut Ui,
    label: &str,
    part: HardwarePart,
    texture: Option<&egui::TextureHandle>,
    battery: Option<&BatteryLevel>,
) {
    let dim = battery.is_none();
    let (pct, charging, color) = match battery {
        Some(b) => {
            let c = if b.charging {
                ACCENT_AMBER
            } else if b.level <= 20 {
                NOTHING_RED
            } else {
                ACTIVE_WHITE
            };
            (b.level as f32 / 100.0, b.charging, c)
        }
        None => (0.0, false, Color32::from_rgb(0x30, 0x30, 0x36)),
    };

    ui.vertical_centered(|ui| {
        let size = 82.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let painter = ui.painter();
        let center = rect.center();
        let radius = 36.0;

        // Track ring
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(3.5_f32, Color32::from_rgb(0x22, 0x22, 0x27)),
        );

        // Progress arc (clockwise from 12 o'clock)
        if pct > 0.005 {
            draw_arc(
                painter,
                center,
                radius,
                -FRAC_PI_2,
                TAU * pct.clamp(0.0, 1.0),
                Stroke::new(3.5_f32, color),
            );
        }

        if let Some(tex) = texture {
            let img_rect = Rect::from_center_size(center, Vec2::splat(48.0));
            let tint = if dim {
                Color32::from_white_alpha(64)
            } else {
                Color32::WHITE
            };
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
        } else {
            let glyph_color = if dim {
                Color32::from_rgb(0x38, 0x38, 0x40)
            } else {
                TEXT_PRIMARY
            };
            draw_hardware_glyph(painter, center, part, glyph_color);
        }

        ui.add_space(4.0);
        let pct_text = match battery {
            Some(b) if b.charging => format!("{}%+", b.level),
            Some(b) => format!("{}%", b.level),
            None => "—".to_string(),
        };
        ui.label(
            RichText::new(pct_text)
                .font(FontId::monospace(17.0))
                .strong()
                .color(if dim { TEXT_MUTED } else { TEXT_PRIMARY }),
        );
        let sub = match battery {
            Some(b) if b.charging => ("CHARGING", ACCENT_AMBER),
            Some(b) if b.level <= 20 => ("LOW", NOTHING_RED),
            Some(_) => (label, TEXT_MUTED),
            None => (label, Color32::from_rgb(0x52, 0x52, 0x5A)),
        };
        ui.label(
            RichText::new(if charging { "CHARGING" } else { sub.0 })
                .font(FontId::monospace(9.5))
                .color(sub.1),
        );
    });
}

fn draw_arc(painter: &Painter, center: Pos2, radius: f32, start: f32, sweep: f32, stroke: Stroke) {
    let steps = ((sweep / TAU) * 48.0).ceil().max(4.0) as usize;
    let mut prev = Pos2::new(center.x + radius * start.cos(), center.y + radius * start.sin());
    for i in 1..=steps {
        let a = start + sweep * (i as f32 / steps as f32);
        let next = Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        painter.line_segment([prev, next], stroke);
        prev = next;
    }
}

fn draw_hardware_glyph(painter: &Painter, c: Pos2, part: HardwarePart, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    match part {
        HardwarePart::LeftBud => {
            // Minimal earbud head + stem (angled left)
            painter.circle_filled(Pos2::new(c.x - 2.0, c.y - 4.0), 6.0, color);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(c.x + 1.0, c.y - 1.0), Pos2::new(c.x + 5.0, c.y + 13.0)),
                Rounding::same(2.0),
                color,
            );
            painter.circle_filled(Pos2::new(c.x - 2.0, c.y - 4.0), 2.2, CARD_BG);
        }
        HardwarePart::RightBud => {
            // Minimal earbud head + stem (mirrored right)
            painter.circle_filled(Pos2::new(c.x + 2.0, c.y - 4.0), 6.0, color);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(c.x - 5.0, c.y - 1.0), Pos2::new(c.x - 1.0, c.y + 13.0)),
                Rounding::same(2.0),
                color,
            );
            painter.circle_filled(Pos2::new(c.x + 2.0, c.y - 4.0), 2.2, CARD_BG);
        }
        HardwarePart::Case => {
            // Rounded square charging case with subtle lid line & LED dot
            let case_rect = Rect::from_center_size(c, Vec2::new(26.0, 22.0));
            painter.rect_stroke(case_rect, Rounding::same(6.0), stroke);
            painter.line_segment(
                [
                    Pos2::new(case_rect.left() + 2.0, c.y - 2.0),
                    Pos2::new(case_rect.right() - 2.0, c.y - 2.0),
                ],
                Stroke::new(1.0_f32, color),
            );
            painter.circle_filled(Pos2::new(c.x, c.y + 5.0), 1.8, color);
        }
        HardwarePart::Headphone => {
            // Headband arc + dual earcups
            draw_arc(painter, Pos2::new(c.x, c.y + 1.0), 11.0, std::f32::consts::PI, std::f32::consts::PI, stroke);
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - 11.0, c.y + 5.0), Vec2::new(5.5, 11.0)),
                Rounding::same(2.5),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + 11.0, c.y + 5.0), Vec2::new(5.5, 11.0)),
                Rounding::same(2.5),
                color,
            );
        }
    }
}

/// Subtle procedural 3x3 dot-matrix graphic for the disconnected hero card.
pub fn draw_dot_matrix_hero(painter: &Painter, center: Pos2, accent: Color32) {
    let radius = 34.0;
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0x22, 0x27)),
    );
    let spacing = 9.0;
    for gy in -2..=2 {
        for gx in -2..=2 {
            let d = ((gx * gx + gy * gy) as f32).sqrt();
            if d > 2.3 {
                continue;
            }
            let pos = Pos2::new(center.x + gx as f32 * spacing, center.y + gy as f32 * spacing);
            let is_center = gx == 0 && gy == 0;
            let color = if is_center {
                accent
            } else {
                Color32::from_rgb(0x36, 0x36, 0x3F)
            };
            painter.circle_filled(pos, if is_center { 3.2 } else { 1.8 }, color);
        }
    }
}

pub fn badge(ui: &mut Ui, label: &str, color: Color32) {
    Frame::none()
        .fill(color.linear_multiply(0.14))
        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.45)))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(8.0, 2.5))
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .font(FontId::monospace(10.0))
                    .strong()
                    .color(color),
            );
        });
}

pub fn status_dot(ui: &mut Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size * 0.5, color);
}

pub fn draw_eq_curve(painter: &Painter, rect: Rect, eq: [f32; 3], locked: bool) {
    painter.rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(0x0A, 0x0A, 0x0C));
    painter.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, BORDER));

    // Dot-matrix background grid
    let cols = 14;
    let rows = 5;
    let dot_color = Color32::from_rgb(0x20, 0x20, 0x26);
    for r in 1..rows {
        let y = rect.top() + (r as f32 / rows as f32) * rect.height();
        for c in 1..cols {
            let x = rect.left() + (c as f32 / cols as f32) * rect.width();
            painter.circle_filled(Pos2::new(x, y), 1.0, dot_color);
        }
    }

    // 0 dB center hairline
    painter.line_segment(
        [
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Pos2::new(rect.right() - 12.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, Color32::from_rgb(0x2E, 0x2E, 0x35)),
    );

    let pad_x = 24.0;
    let pad_y = 14.0;
    let w = (rect.width() - pad_x * 2.0).max(1.0);
    let h = (rect.height() - pad_y * 2.0).max(1.0);

    let map_y = |db: f32| -> f32 {
        let norm = (db.clamp(-6.0, 6.0) + 6.0) / 12.0;
        rect.bottom() - pad_y - norm * h
    };

    let p0 = Pos2::new(rect.left() + pad_x, map_y(eq[0]));
    let p1 = Pos2::new(rect.left() + pad_x + w * 0.5, map_y(eq[1]));
    let p2 = Pos2::new(rect.left() + pad_x + w, map_y(eq[2]));

    let line_color = if locked {
        Color32::from_rgb(0xA0, 0xA0, 0xA8)
    } else {
        ACTIVE_WHITE
    };
    let node_ring = if locked { BORDER_STRONG } else { NOTHING_RED };

    let segments = 28;
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = (i as f32) / (segments as f32);
        let omt = 1.0 - t;
        let x = omt * omt * p0.x + 2.0 * omt * t * p1.x + t * t * p2.x;
        let y = omt * omt * p0.y + 2.0 * omt * t * p1.y + t * t * p2.y;
        pts.push(Pos2::new(x, y));
    }

    for win in pts.windows(2) {
        painter.line_segment([win[0], win[1]], Stroke::new(2.0_f32, line_color));
    }

    for p in [p0, p1, p2] {
        painter.circle_filled(p, 4.0, if locked { CARD_ELEVATED } else { ACTIVE_WHITE });
        painter.circle_stroke(p, 4.5, Stroke::new(1.5_f32, node_ring));
    }
}

pub fn connection_accent(connected: bool) -> Color32 {
    if connected {
        ACCENT_GREEN
    } else {
        NOTHING_RED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anc_strength_to_cmd_level_mapping() {
        assert_eq!(anc_strength_to_cmd_level(1), 4); // High
        assert_eq!(anc_strength_to_cmd_level(2), 5); // Mid
        assert_eq!(anc_strength_to_cmd_level(3), 3); // Low
        assert_eq!(anc_strength_to_cmd_level(4), 6); // Adaptive
        assert_eq!(anc_strength_to_cmd_level(0), 4); // Fallback High
        assert_eq!(anc_strength_to_cmd_level(99), 4); // Fallback High
    }
}
