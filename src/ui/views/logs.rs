use egui::{Align, FontId, Frame, Layout, Margin, RichText, Rounding, ScrollArea, Stroke, Ui};

use crate::app::{EarApp, LogFilter};
use crate::ui::theme::{
    ACCENT_GREEN, BORDER, CARD_ELEVATED, NOTHING_RED, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{card_kicker, full_card, pill_button};

pub fn render(app: &mut EarApp, ui: &mut Ui) {
    full_card(ui, |ui| {
        ui.horizontal(|ui| {
            card_kicker(ui, "PROTOCOL LOG");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Clear").size(11.0).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    app.state.logs.clear();
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Copy All").size(11.0).color(TEXT_PRIMARY))
                            .fill(CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(999.0)),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(app.state.logs.join("\n"));
                }
            });
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (filter, label) in [
                (LogFilter::All, "All"),
                (LogFilter::Rx, "RX"),
                (LogFilter::Tx, "TX"),
                (LogFilter::Unhandled, "Unhandled"),
                (LogFilter::Errors, "Errors"),
            ] {
                if pill_button(ui, label, app.log_filter == filter).clicked() {
                    app.log_filter = filter;
                }
            }
        });

        ui.add_space(10.0);
        Frame::none()
            .fill(egui::Color32::from_rgb(0x07, 0x07, 0x09))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 12.0).max(240.0))
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let matching: Vec<&String> = app
                            .state
                            .logs
                            .iter()
                            .filter(|line| match app.log_filter {
                                LogFilter::All => true,
                                LogFilter::Rx => line.contains("RX"),
                                LogFilter::Tx => line.contains("TX"),
                                LogFilter::Unhandled => line.contains("Unhandled"),
                                LogFilter::Errors => {
                                    line.contains("ERR") || line.contains("Error") || line.contains("failed")
                                }
                            })
                            .collect();

                        if matching.is_empty() {
                            ui.label(
                                RichText::new("No matching log entries.")
                                    .font(FontId::monospace(11.5))
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            for line in matching {
                                let color = if line.contains("ERR")
                                    || line.contains("Error")
                                    || line.contains("failed")
                                {
                                    NOTHING_RED
                                } else if line.contains("RX") {
                                    ACCENT_GREEN
                                } else if line.contains("TX") {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                };
                                ui.label(
                                    RichText::new(line)
                                        .font(FontId::monospace(11.0))
                                        .color(color),
                                );
                            }
                        }
                    });
            });
    });
}
