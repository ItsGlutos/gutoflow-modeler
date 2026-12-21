// SPDX-License-Identifier: MIT
//! Colours, text styles and small reusable drawing helpers.

use crate::model::NodeKind;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Painter,
    Pos2, Rect, Response, RichText, Stroke, StrokeKind, TextStyle, Ui, Vec2,
};

pub const PANEL: Color32 = Color32::from_rgb(23, 27, 34);
pub const PANEL_2: Color32 = Color32::from_rgb(29, 34, 43);
pub const CARD: Color32 = Color32::from_rgb(35, 42, 53);
pub const BORDER: Color32 = Color32::from_rgb(45, 53, 66);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(36, 43, 54);
pub const TEXT: Color32 = Color32::from_rgb(231, 236, 244);
pub const MUTED: Color32 = Color32::from_rgb(151, 162, 180);
pub const FAINT: Color32 = Color32::from_rgb(108, 119, 136);
pub const ACCENT: Color32 = Color32::from_rgb(82, 145, 245);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(110, 165, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(38, 66, 112);
pub const GREEN: Color32 = Color32::from_rgb(70, 190, 120);
pub const AMBER: Color32 = Color32::from_rgb(226, 175, 68);
pub const RED: Color32 = Color32::from_rgb(235, 96, 96);
pub const CANVAS: Color32 = Color32::from_rgb(14, 17, 22);
pub const CANVAS_LIGHT: Color32 = Color32::from_rgb(250, 251, 253);

pub fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL_2;
    v.extreme_bg_color = Color32::from_rgb(15, 18, 23);
    v.faint_bg_color = PANEL_2;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(82, 145, 245, 70);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    v.widgets.inactive.bg_fill = Color32::from_rgb(32, 38, 48);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(32, 38, 48);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(46, 54, 68));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);
    v.widgets.hovered.bg_fill = Color32::from_rgb(42, 50, 63);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(42, 50, 63);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(70, 82, 101));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);
    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(6);
    v.widgets.open.bg_fill = Color32::from_rgb(42, 50, 63);
    v.widgets.open.corner_radius = CornerRadius::same(6);
    style.visuals = v;
    style.spacing.item_spacing = vec2(8.0, 7.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size = vec2(30.0, 26.0);
    style.spacing.slider_width = 120.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(19.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}

pub fn rrect(p: &Painter, r: Rect, rad: f32, fill: Color32) {
    p.rect_filled(r, CornerRadius::same(rad.clamp(0.0, 255.0) as u8), fill);
}

pub fn rrect_stroke(p: &Painter, r: Rect, rad: f32, fill: Color32, stroke: Stroke) {
    p.rect(
        r,
        CornerRadius::same(rad.clamp(0.0, 255.0) as u8),
        fill,
        stroke,
        StrokeKind::Inside,
    );
}

pub fn outline(p: &Painter, r: Rect, rad: f32, stroke: Stroke) {
    p.rect_stroke(
        r,
        CornerRadius::same(rad.clamp(0.0, 255.0) as u8),
        stroke,
        StrokeKind::Inside,
    );
}

pub fn dashed(p: &Painter, points: &[Pos2], stroke: Stroke, dash: f32) {
    if points.len() < 2 {
        return;
    }
    p.extend(egui::Shape::dashed_line(points, stroke, dash, dash * 0.7));
}

/// Wrapped, vertically centred text inside a rectangle, with a row limit.
#[allow(clippy::too_many_arguments)]
pub fn text_in_rect(
    ui: &Ui,
    p: &Painter,
    rect: Rect,
    text: &str,
    size: f32,
    color: Color32,
    align: Align2,
    max_rows: usize,
) {
    if text.is_empty() || rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let font = FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple(
        text.to_string(),
        font,
        color,
        (rect.width() - 6.0).max(10.0),
    );
    job.wrap.max_rows = max_rows.max(1);
    job.wrap.break_anywhere = false;
    let galley = ui.fonts(|f| f.layout_job(job));
    let size = galley.size();
    let pos = match align {
        Align2::CENTER_CENTER => rect.center() - size * 0.5,
        Align2::LEFT_CENTER => pos2(rect.left() + 3.0, rect.center().y - size.y * 0.5),
        Align2::RIGHT_CENTER => pos2(rect.right() - size.x - 3.0, rect.center().y - size.y * 0.5),
        Align2::CENTER_TOP => pos2(rect.center().x - size.x * 0.5, rect.top() + 3.0),
        Align2::CENTER_BOTTOM => pos2(rect.center().x - size.x * 0.5, rect.bottom() - size.y - 3.0),
        _ => rect.center() - size * 0.5,
    };
    p.galley(pos, galley, color);
}

pub fn text_left(ui: &Ui, p: &Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    text_in_rect(ui, p, rect, text, size, color, Align2::LEFT_CENTER, 1);
}

/// Small pictogram used in the palette and on nodes.
pub fn kind_icon(p: &Painter, kind: NodeKind, rect: Rect, color: Color32, width: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new(width, color);
    if kind.is_event() {
        p.circle_stroke(c, s, stroke);
        match kind {
            NodeKind::EndEvent => {
                p.circle_stroke(c, s * 0.72, stroke);
            }
            NodeKind::IntermediateEvent => {
                p.circle_stroke(c, s * 0.7, stroke);
            }
            _ => {}
        }
        return;
    }
    if kind.is_gateway() {
        let pts = vec![
            pos2(c.x, c.y - s),
            pos2(c.x + s, c.y),
            pos2(c.x, c.y + s),
            pos2(c.x - s, c.y),
        ];
        p.add(egui::Shape::closed_line(pts, stroke));
        match kind {
            NodeKind::ExclusiveGateway => {
                let d = s * 0.42;
                p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
                p.line_segment([pos2(c.x - d, c.y + d), pos2(c.x + d, c.y - d)], stroke);
            }
            NodeKind::ParallelGateway => {
                let d = s * 0.5;
                p.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], stroke);
                p.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], stroke);
            }
            _ => {
                p.circle_stroke(c, s * 0.45, stroke);
            }
        }
        return;
    }
    if kind == NodeKind::TextNote {
        let r = rect.shrink(2.0);
        let mut y = r.top() + r.height() * 0.2;
        for i in 0..3 {
            let w = if i == 2 {
                r.width() * 0.55
            } else {
                r.width() * 0.85
            };
            p.line_segment(
                [pos2(r.left() + 3.0, y), pos2(r.left() + 3.0 + w, y)],
                stroke,
            );
            y += r.height() * 0.28;
        }
        p.line_segment(
            [
                pos2(r.left(), r.top() + 2.0),
                pos2(r.left(), r.bottom() - 2.0),
            ],
            stroke,
        );
        return;
    }

    // Activities: rounded box plus a marker for the specific type.
    let r = rect.shrink(1.5);
    rrect_stroke(
        p,
        r,
        3.0,
        color.gamma_multiply(0.16),
        Stroke::new(width, color),
    );
    match kind {
        NodeKind::UserTask => {
            let h = pos2(c.x, c.y - s * 0.28);
            p.circle_stroke(h, s * 0.22, stroke);
            p.add(egui::Shape::line(
                vec![
                    pos2(c.x - s * 0.42, c.y + s * 0.5),
                    pos2(c.x - s * 0.3, c.y + s * 0.14),
                    pos2(c.x, c.y + s * 0.02),
                    pos2(c.x + s * 0.3, c.y + s * 0.14),
                    pos2(c.x + s * 0.42, c.y + s * 0.5),
                ],
                stroke,
            ));
        }
        NodeKind::ServiceTask => {
            p.circle_stroke(c, s * 0.3, stroke);
            for i in 0..6 {
                let a = std::f32::consts::TAU * i as f32 / 6.0;
                p.line_segment(
                    [
                        pos2(c.x + a.cos() * s * 0.36, c.y + a.sin() * s * 0.36),
                        pos2(c.x + a.cos() * s * 0.55, c.y + a.sin() * s * 0.55),
                    ],
                    stroke,
                );
            }
        }
        NodeKind::ScriptTask => {
            for i in 0..3 {
                let y = c.y + (i as f32 - 1.0) * s * 0.3;
                p.line_segment([pos2(c.x - s * 0.38, y), pos2(c.x + s * 0.38, y)], stroke);
            }
        }
        NodeKind::SubProcess => {
            let b = Rect::from_center_size(pos2(c.x, c.y + s * 0.28), Vec2::splat(s * 0.55));
            rrect_stroke(p, b, 1.5, Color32::TRANSPARENT, stroke);
            p.line_segment(
                [
                    pos2(b.center().x - s * 0.14, b.center().y),
                    pos2(b.center().x + s * 0.14, b.center().y),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(b.center().x, b.center().y - s * 0.14),
                    pos2(b.center().x, b.center().y + s * 0.14),
                ],
                stroke,
            );
        }
        _ => {
            p.line_segment(
                [pos2(c.x - s * 0.35, c.y), pos2(c.x + s * 0.35, c.y)],
                stroke,
            );
        }
    }
}

pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(
            RichText::new(label)
                .size(13.0)
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(ACCENT)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(110, 160, 250)))
        .corner_radius(7)
        .min_size(vec2(0.0, 30.0)),
    )
}

pub fn soft_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).size(12.5).color(TEXT))
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(7)
            .min_size(vec2(0.0, 28.0)),
    )
}

pub fn tiny_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(RichText::new(label).size(11.5).color(TEXT))
            .fill(Color32::from_rgb(34, 41, 52))
            .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
            .corner_radius(5)
            .min_size(vec2(0.0, 22.0)),
    )
}

pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(
        Button::new(
            RichText::new(label)
                .size(12.0)
                .color(Color32::from_rgb(255, 210, 210)),
        )
        .fill(Color32::from_rgb(64, 32, 36))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(110, 50, 56)))
        .corner_radius(6)
        .min_size(vec2(0.0, 26.0)),
    )
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(10.5)
            .color(FAINT)
            .strong(),
    );
    ui.add_space(1.0);
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32) {
    Frame {
        fill: color.gamma_multiply(0.18),
        corner_radius: CornerRadius::same(20),
        inner_margin: egui::Margin::symmetric(8, 3),
        ..Default::default()
    }
    .show(ui, |ui| {
        ui.label(RichText::new(text).size(10.5).color(color).strong());
    });
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
