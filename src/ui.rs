// SPDX-License-Identifier: MIT
//! Theme tokens, text styles and small reusable drawing helpers.

use crate::model::NodeKind;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, Context, CornerRadius, FontFamily, FontId, Frame,
    Painter, Pos2, Rect, Response, RichText, Stroke, StrokeKind, TextStyle, Ui, Vec2,
};
use serde::{Deserialize, Serialize};

/// The two full interface themes. The dark theme stays the default so existing
/// installations keep their look after updating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Dark => PALETTE_DARK,
            Self::Light => PALETTE_LIGHT,
        }
    }
}

/// One semantic colour for each role in the editor. Widgets read these tokens
/// instead of hard-coding colours, so both themes stay complete and consistent.
#[derive(Clone, Copy)]
pub struct Palette {
    pub is_light: bool,
    pub panel: Color32,
    pub panel_2: Color32,
    pub card: Color32,
    pub subtle_bg: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub input_bg: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_stroke: Color32,
    pub control_hover_stroke: Color32,
    pub open_bg: Color32,
    pub tab_active: Color32,
    pub tab_hover: Color32,
    pub palette_hover: Color32,
    pub close_hover: Color32,
    pub close_hover_text: Color32,
    pub overlay_bg: Color32,
    pub overlay_border: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_stroke: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub selection_bg: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub success_bg: Color32,
    pub success_border: Color32,
    pub success_text: Color32,
    pub warning_bg: Color32,
    pub warning_border: Color32,
    pub warning_text: Color32,
    pub danger_bg: Color32,
    pub danger_border: Color32,
    pub danger_text: Color32,
    pub danger_button_bg: Color32,
    pub danger_button_border: Color32,
    pub danger_button_text: Color32,
    pub logo_bg: Color32,
    pub canvas: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub lane_border: Color32,
    pub lane_outer: Color32,
    pub lane_header: Color32,
    pub lane_text: Color32,
    pub lane_even: Color32,
    pub lane_odd: Color32,
    pub flow_line: Color32,
    pub flow_label_bg: Color32,
    pub flow_label_border: Color32,
    pub node_fill: Color32,
    pub node_outline: Color32,
    pub node_outline_hover: Color32,
    pub node_text: Color32,
    pub event_fill: Color32,
    pub gateway_fill: Color32,
    pub note_text: Color32,
    pub minimap_bg: Color32,
    pub minimap_lane: Color32,
    pub minimap_lane_border: Color32,
    pub minimap_flow: Color32,
}

const PALETTE_DARK: Palette = Palette {
    is_light: false,
    panel: Color32::from_rgb(23, 27, 34),
    panel_2: Color32::from_rgb(29, 34, 43),
    card: Color32::from_rgb(35, 42, 53),
    subtle_bg: Color32::from_rgb(28, 33, 42),
    border: Color32::from_rgb(45, 53, 66),
    border_soft: Color32::from_rgb(36, 43, 54),
    text: Color32::from_rgb(231, 236, 244),
    muted: Color32::from_rgb(167, 178, 195),
    faint: Color32::from_rgb(144, 156, 175),
    input_bg: Color32::from_rgb(15, 18, 23),
    control: Color32::from_rgb(32, 38, 48),
    control_hover: Color32::from_rgb(42, 50, 63),
    control_stroke: Color32::from_rgb(46, 54, 68),
    control_hover_stroke: Color32::from_rgb(70, 82, 101),
    open_bg: Color32::from_rgb(42, 50, 63),
    tab_active: Color32::from_rgb(33, 40, 52),
    tab_hover: Color32::from_rgb(27, 32, 41),
    palette_hover: Color32::from_rgb(36, 43, 55),
    close_hover: Color32::from_rgb(70, 42, 48),
    close_hover_text: Color32::WHITE,
    overlay_bg: Color32::from_rgba_premultiplied(17, 21, 27, 230),
    overlay_border: Color32::from_rgb(45, 53, 66),
    accent: Color32::from_rgb(244, 198, 78),
    accent_hover: Color32::from_rgb(255, 214, 107),
    accent_soft: Color32::from_rgb(58, 49, 26),
    accent_stroke: Color32::from_rgb(244, 198, 78),
    accent_text: Color32::from_rgb(247, 206, 101),
    on_accent: Color32::from_rgb(28, 23, 7),
    selection_bg: Color32::from_rgba_premultiplied(61, 50, 20, 64),
    green: Color32::from_rgb(102, 207, 149),
    amber: Color32::from_rgb(242, 189, 88),
    red: Color32::from_rgb(255, 133, 133),
    success_bg: Color32::from_rgb(22, 46, 38),
    success_border: Color32::from_rgb(52, 120, 86),
    success_text: Color32::from_rgb(190, 240, 212),
    warning_bg: Color32::from_rgb(50, 42, 24),
    warning_border: Color32::from_rgb(124, 98, 42),
    warning_text: Color32::from_rgb(250, 225, 160),
    danger_bg: Color32::from_rgb(52, 28, 32),
    danger_border: Color32::from_rgb(140, 62, 68),
    danger_text: Color32::from_rgb(255, 205, 205),
    danger_button_bg: Color32::from_rgb(64, 32, 36),
    danger_button_border: Color32::from_rgb(110, 50, 56),
    danger_button_text: Color32::from_rgb(255, 210, 210),
    logo_bg: Color32::from_rgb(51, 43, 24),
    canvas: Color32::from_rgb(14, 17, 22),
    grid_minor: Color32::from_rgb(24, 29, 37),
    grid_major: Color32::from_rgb(33, 40, 51),
    lane_border: Color32::from_rgb(40, 48, 61),
    lane_outer: Color32::from_rgb(52, 62, 78),
    lane_header: Color32::from_rgb(27, 33, 44),
    lane_text: Color32::from_rgb(176, 188, 208),
    lane_even: Color32::from_rgb(21, 26, 33),
    lane_odd: Color32::from_rgb(18, 22, 28),
    flow_line: Color32::from_rgb(126, 140, 162),
    flow_label_bg: Color32::from_rgb(20, 25, 33),
    flow_label_border: Color32::from_rgb(48, 58, 74),
    node_fill: Color32::from_rgb(35, 42, 54),
    node_outline: Color32::from_rgb(66, 78, 97),
    node_outline_hover: Color32::from_rgb(110, 125, 150),
    node_text: Color32::from_rgb(231, 236, 244),
    event_fill: Color32::from_rgb(26, 32, 41),
    gateway_fill: Color32::from_rgb(44, 39, 56),
    note_text: Color32::from_rgb(168, 180, 198),
    minimap_bg: Color32::from_rgb(12, 15, 20),
    minimap_lane: Color32::from_rgb(25, 31, 41),
    minimap_lane_border: Color32::from_rgb(40, 48, 62),
    minimap_flow: Color32::from_rgb(74, 86, 106),
};

const PALETTE_LIGHT: Palette = Palette {
    is_light: true,
    panel: Color32::from_rgb(247, 247, 242),
    panel_2: Color32::from_rgb(239, 239, 233),
    card: Color32::from_rgb(255, 255, 255),
    subtle_bg: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(212, 214, 206),
    border_soft: Color32::from_rgb(227, 229, 221),
    text: Color32::from_rgb(28, 33, 38),
    muted: Color32::from_rgb(79, 88, 98),
    faint: Color32::from_rgb(98, 108, 119),
    input_bg: Color32::from_rgb(255, 255, 255),
    control: Color32::from_rgb(255, 255, 255),
    control_hover: Color32::from_rgb(240, 240, 234),
    control_stroke: Color32::from_rgb(205, 208, 199),
    control_hover_stroke: Color32::from_rgb(163, 167, 157),
    open_bg: Color32::from_rgb(255, 255, 255),
    tab_active: Color32::from_rgb(255, 255, 255),
    tab_hover: Color32::from_rgb(233, 234, 227),
    palette_hover: Color32::from_rgb(233, 234, 227),
    close_hover: Color32::from_rgb(251, 227, 225),
    close_hover_text: Color32::from_rgb(142, 27, 22),
    overlay_bg: Color32::from_rgba_premultiplied(242, 242, 239, 242),
    overlay_border: Color32::from_rgb(207, 210, 200),
    accent: Color32::from_rgb(255, 210, 63),
    accent_hover: Color32::from_rgb(255, 221, 102),
    accent_soft: Color32::from_rgb(255, 240, 186),
    accent_stroke: Color32::from_rgb(128, 85, 0),
    accent_text: Color32::from_rgb(111, 76, 0),
    on_accent: Color32::from_rgb(36, 28, 6),
    selection_bg: Color32::from_rgba_premultiplied(26, 17, 0, 52),
    green: Color32::from_rgb(23, 107, 66),
    amber: Color32::from_rgb(128, 85, 0),
    red: Color32::from_rgb(180, 35, 24),
    success_bg: Color32::from_rgb(232, 245, 237),
    success_border: Color32::from_rgb(107, 169, 136),
    success_text: Color32::from_rgb(20, 93, 58),
    warning_bg: Color32::from_rgb(255, 244, 214),
    warning_border: Color32::from_rgb(201, 155, 54),
    warning_text: Color32::from_rgb(91, 61, 0),
    danger_bg: Color32::from_rgb(252, 233, 231),
    danger_border: Color32::from_rgb(213, 143, 139),
    danger_text: Color32::from_rgb(138, 28, 21),
    danger_button_bg: Color32::from_rgb(255, 240, 238),
    danger_button_border: Color32::from_rgb(217, 161, 157),
    danger_button_text: Color32::from_rgb(155, 33, 25),
    logo_bg: Color32::from_rgb(255, 232, 163),
    canvas: Color32::from_rgb(236, 237, 231),
    grid_minor: Color32::from_rgb(226, 228, 220),
    grid_major: Color32::from_rgb(209, 212, 202),
    lane_border: Color32::from_rgb(198, 201, 191),
    lane_outer: Color32::from_rgb(173, 177, 166),
    lane_header: Color32::from_rgb(225, 227, 219),
    lane_text: Color32::from_rgb(68, 80, 92),
    lane_even: Color32::from_rgb(251, 251, 248),
    lane_odd: Color32::from_rgb(243, 244, 239),
    flow_line: Color32::from_rgb(82, 97, 113),
    flow_label_bg: Color32::from_rgb(255, 255, 255),
    flow_label_border: Color32::from_rgb(204, 209, 200),
    node_fill: Color32::from_rgb(255, 255, 255),
    node_outline: Color32::from_rgb(139, 150, 163),
    node_outline_hover: Color32::from_rgb(76, 91, 107),
    node_text: Color32::from_rgb(28, 33, 38),
    event_fill: Color32::from_rgb(255, 255, 255),
    gateway_fill: Color32::from_rgb(255, 248, 229),
    note_text: Color32::from_rgb(67, 80, 94),
    minimap_bg: Color32::from_rgb(250, 250, 246),
    minimap_lane: Color32::from_rgb(244, 244, 238),
    minimap_lane_border: Color32::from_rgb(211, 214, 205),
    minimap_flow: Color32::from_rgb(123, 135, 150),
};

fn theme_id() -> egui::Id {
    egui::Id::new("gutoflow.active_theme")
}

pub fn active_theme(ctx: &Context) -> Theme {
    ctx.data(|data| data.get_temp::<Theme>(theme_id()))
        .unwrap_or_default()
}

pub fn palette(ctx: &Context) -> Palette {
    active_theme(ctx).palette()
}

/// Node colours are content semantics, not chrome: the light palette darkens
/// them so the same BPMN categories stay readable on white surfaces.
pub fn kind_accent(kind: NodeKind, theme: Theme) -> Color32 {
    if theme == Theme::Dark {
        // Two dark-theme marks are nudged up just enough to pass 4.5:1 even
        // on their own softly tinted chip background.
        return match kind {
            NodeKind::EndEvent => Color32::from_rgb(255, 122, 122),
            NodeKind::ServiceTask | NodeKind::ParallelGateway => Color32::from_rgb(185, 146, 255),
            _ => kind.accent(),
        };
    }
    match kind {
        NodeKind::StartEvent => Color32::from_rgb(20, 114, 72),
        NodeKind::EndEvent => Color32::from_rgb(185, 42, 42),
        NodeKind::IntermediateEvent | NodeKind::ExclusiveGateway => Color32::from_rgb(133, 88, 0),
        NodeKind::Task => Color32::from_rgb(42, 91, 159),
        NodeKind::UserTask => Color32::from_rgb(27, 94, 156),
        NodeKind::ServiceTask => Color32::from_rgb(110, 63, 192),
        NodeKind::ScriptTask => Color32::from_rgb(12, 105, 114),
        NodeKind::SubProcess => Color32::from_rgb(47, 93, 168),
        NodeKind::ParallelGateway => Color32::from_rgb(110, 63, 192),
        NodeKind::InclusiveGateway => Color32::from_rgb(12, 105, 114),
        NodeKind::TextNote => Color32::from_rgb(93, 104, 118),
    }
}

/// Mixes two opaque sRGB colours. `amount` is the weight of `over`
/// (0.0 keeps `base`, 1.0 returns `over`).
pub fn blend_rgb(over: Color32, base: Color32, amount: f32) -> Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 * amount + b as f32 * (1.0 - amount)).round() as u8;
    Color32::from_rgb(
        mix(over.r(), base.r()),
        mix(over.g(), base.g()),
        mix(over.b(), base.b()),
    )
}

/// Light-theme node body: one flat, pale tint of the category border covering
/// the whole element. Keeping it opaque makes it deterministic over lanes and
/// exports; there is no gradient, highlight or shadow on top of this colour.
pub fn light_node_fill(accent: Color32) -> Color32 {
    blend_rgb(accent, PALETTE_LIGHT.card, 0.24)
}

/// The flat light-theme category fill is the default presentation. An explicit
/// fill chosen by the person is data and must stay untouched.
pub fn light_node_tint_applies(theme: Theme, fill: Option<[u8; 3]>) -> bool {
    theme == Theme::Light && fill.is_none()
}

pub fn apply_style(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|data| data.insert_temp(theme_id(), theme));
    let t = theme.palette();
    let mut style = (*ctx.style()).clone();
    let mut v = if t.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = t.panel;
    v.window_fill = t.panel_2;
    v.extreme_bg_color = t.input_bg;
    v.faint_bg_color = t.panel_2;
    v.code_bg_color = t.card;
    v.window_stroke = Stroke::new(1.0_f32, t.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = t.selection_bg;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent_stroke);
    v.hyperlink_color = t.accent_text;
    v.warn_fg_color = t.amber;
    v.error_fg_color = t.red;
    v.override_text_color = Some(t.text);
    v.widgets.noninteractive.bg_fill = t.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border_soft);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    v.widgets.inactive.bg_fill = t.control;
    v.widgets.inactive.weak_bg_fill = t.control;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.control_stroke);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);
    v.widgets.hovered.bg_fill = t.control_hover;
    v.widgets.hovered.weak_bg_fill = t.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.control_hover_stroke);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);
    v.widgets.active.bg_fill = t.accent_soft;
    v.widgets.active.weak_bg_fill = t.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent_stroke);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.active.corner_radius = CornerRadius::same(6);
    v.widgets.open.bg_fill = t.open_bg;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, t.border);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, t.text);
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
    let t = palette(ui.ctx());
    ui.add(
        Button::new(RichText::new(label).size(13.0).color(t.on_accent).strong())
            .fill(t.accent)
            .stroke(Stroke::new(1.0_f32, t.accent_stroke))
            .corner_radius(7)
            .min_size(vec2(0.0, 30.0)),
    )
}

pub fn soft_button(ui: &mut Ui, label: &str) -> Response {
    let t = palette(ui.ctx());
    ui.add(
        Button::new(RichText::new(label).size(12.5).color(t.text))
            .fill(t.control)
            .stroke(Stroke::new(1.0_f32, t.control_stroke))
            .corner_radius(7)
            .min_size(vec2(0.0, 28.0)),
    )
}

pub fn tiny_button(ui: &mut Ui, label: &str) -> Response {
    let t = palette(ui.ctx());
    ui.add(
        Button::new(RichText::new(label).size(11.5).color(t.text))
            .fill(t.card)
            .stroke(Stroke::new(1.0_f32, t.border_soft))
            .corner_radius(5)
            .min_size(vec2(0.0, 22.0)),
    )
}

pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    let t = palette(ui.ctx());
    ui.add(
        Button::new(RichText::new(label).size(12.0).color(t.danger_button_text))
            .fill(t.danger_button_bg)
            .stroke(Stroke::new(1.0_f32, t.danger_button_border))
            .corner_radius(6)
            .min_size(vec2(0.0, 26.0)),
    )
}

pub fn section_title(ui: &mut Ui, text: &str) {
    let t = palette(ui.ctx());
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(10.5)
            .color(t.faint)
            .strong(),
    );
    ui.add_space(1.0);
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32) {
    let t = palette(ui.ctx());
    let alpha = if t.is_light { 30 } else { 44 };
    Frame {
        fill: Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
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
