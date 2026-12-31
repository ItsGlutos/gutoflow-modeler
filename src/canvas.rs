// SPDX-License-Identifier: MIT
//! The diagram canvas: view transform, input handling and all painting.

use crate::app::{App, ToastKind};
use crate::io;
use crate::model::*;
use crate::routing::{self, Overlap};
use crate::ui::*;
use eframe::egui::epaint::TextShape;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect,
    Sense, Shape, Stroke, Ui, Vec2,
};
use std::collections::HashSet;

pub const GRID: f32 = 20.0;
pub const SNAP: f32 = 10.0;
const LANE_HEADER: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Connect,
    Place(NodeKind),
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub pan: Vec2,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pan: vec2(40.0, 30.0),
            zoom: 0.9,
        }
    }
}

impl View {
    fn safe_zoom(self) -> f32 {
        if self.zoom.is_finite() && self.zoom > 0.0 {
            self.zoom.clamp(0.2, 3.0)
        } else {
            Self::default().zoom
        }
    }

    fn safe_pan(self) -> Vec2 {
        if self.pan.x.is_finite() && self.pan.y.is_finite() {
            self.pan
        } else {
            Vec2::ZERO
        }
    }

    pub fn to_screen(self, rect: Rect, p: Pos2) -> Pos2 {
        rect.min + self.safe_pan() + p.to_vec2() * self.safe_zoom()
    }

    pub fn to_world(self, rect: Rect, s: Pos2) -> Pos2 {
        ((s - rect.min - self.safe_pan()) / self.safe_zoom()).to_pos2()
    }

    pub fn fit(&mut self, rect: Rect, bounds: Rect) {
        // Leave room for the breadcrumb (top), zoom bar (bottom) and minimap (bottom-right).
        self.fit_padded(rect, bounds, vec2(198.0, 104.0), 52.0);
    }

    /// Fit for exports, where the floating overlays are not drawn.
    pub fn fit_clean(&mut self, rect: Rect, bounds: Rect) {
        self.fit_padded(rect, bounds, vec2(44.0, 44.0), 32.0);
    }

    /// Fit while presenting: leave room for the start hint and the edge bars,
    /// which overlap the top and bottom of the window when they slide in.
    pub fn fit_presentation(&mut self, rect: Rect, bounds: Rect) {
        self.fit_padded(rect, bounds, vec2(40.0, 92.0), 60.0);
    }

    /// A fitted presentation view without changing the current one. Used as
    /// the destination of the animated camera when a presentation starts.
    pub fn fitted_presentation(rect: Rect, bounds: Rect) -> Self {
        let mut view = Self::default();
        view.fit_presentation(rect, bounds);
        view
    }

    fn fit_padded(&mut self, rect: Rect, bounds: Rect, pad: Vec2, top: f32) {
        let finite = |x: f32| x.is_finite();
        if !finite(rect.min.x)
            || !finite(rect.min.y)
            || !finite(rect.max.x)
            || !finite(rect.max.y)
            || !finite(bounds.min.x)
            || !finite(bounds.min.y)
            || !finite(bounds.max.x)
            || !finite(bounds.max.y)
        {
            *self = Self::default();
            return;
        }
        let usable = Rect::from_min_max(
            pos2(rect.left() + 18.0, rect.top() + top),
            pos2(
                (rect.right() - pad.x).max(rect.left() + 200.0),
                (rect.bottom() - pad.y).max(rect.top() + 220.0),
            ),
        );
        let avail_w = usable.width().max(120.0);
        let avail_h = usable.height().max(120.0);
        let zoom = (avail_w / bounds.width().max(1.0))
            .min(avail_h / bounds.height().max(1.0))
            .clamp(0.2, 1.35);
        let pan = usable.center() - rect.min - bounds.center().to_vec2() * zoom;
        if !finite(zoom) || !finite(pan.x) || !finite(pan.y) {
            *self = Self::default();
            return;
        }
        self.zoom = zoom;
        self.pan = pan;
    }

    pub fn zoom_around(&mut self, rect: Rect, anchor: Pos2, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 || !anchor.x.is_finite() || !anchor.y.is_finite() {
            return;
        }
        let before = self.to_world(rect, anchor);
        self.zoom = (self.safe_zoom() * factor).clamp(0.2, 3.0);
        let after = self.to_world(rect, anchor);
        let pan = self.safe_pan() + (before - after) * self.zoom;
        if pan.x.is_finite() && pan.y.is_finite() {
            self.pan = pan;
        }
    }
}

pub enum DragState {
    Move {
        start_world: Pos2,
        orig: Vec<(Id, Pos2)>,
        snapshot: Diagram,
        moved: bool,
    },
    Marquee {
        start: Pos2,
        additive: bool,
    },
    Connect {
        from: Id,
        cursor: Pos2,
    },
    FlowSegment {
        flow_id: Id,
        segment: usize,
        start_world: Pos2,
        original: Vec<Pos2>,
        horizontal: bool,
        snapshot: Diagram,
        moved: bool,
    },
    /// A successor tile dragged out of the "Criar a partir de" window. The
    /// preview is rebuilt at every pointer position until the element is dropped.
    NewSuccessor {
        doc: usize,
        source: Id,
        kind: NodeKind,
        cursor: Pos2,
        preview: Option<crate::app::SuccessorPreview>,
    },
    Pan,
}

pub struct RenameState {
    pub id: Id,
    pub text: String,
    pub just_opened: bool,
}

pub struct QuickAddState {
    pub world: Pos2,
    pub screen: Pos2,
    pub filter: String,
    pub just_opened: bool,
}

pub fn screen_rect(view: View, canvas: Rect, r: Rect) -> Rect {
    Rect::from_min_max(view.to_screen(canvas, r.min), view.to_screen(canvas, r.max))
}

fn port_points(r: Rect) -> [Pos2; 4] {
    let c = r.center();
    [
        pos2(c.x, r.top()),
        pos2(r.right(), c.y),
        pos2(c.x, r.bottom()),
        pos2(r.left(), c.y),
    ]
}

fn port_hit(view: View, canvas: Rect, node_rect: Rect, pointer: Pos2) -> bool {
    let pts = port_points(node_rect);
    for (i, p) in pts.iter().enumerate() {
        let s = view.to_screen(canvas, *p);
        // A little extra reach on the outward side makes ports easy to grab.
        let dir = match i {
            0 => vec2(0.0, -1.0),
            1 => vec2(1.0, 0.0),
            2 => vec2(0.0, 1.0),
            _ => vec2(-1.0, 0.0),
        };
        let d = s - pointer;
        let along = d.x * dir.x + d.y * dir.y;
        if d.length() < 9.0 || (along > 0.0 && along < 14.0 && (d - dir * along).length() < 6.0) {
            return true;
        }
    }
    false
}

fn hit_flow(paths: &[(Id, Vec<Pos2>, String)], p: Pos2, tolerance: f32) -> Option<(Id, usize)> {
    let mut best: Option<(Id, usize, f32)> = None;
    for (id, pts, _) in paths {
        for (index, w) in pts.windows(2).enumerate() {
            let d = dist_to_segment(p, w[0], w[1]);
            if d < tolerance && best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
                best = Some((*id, index, d));
            }
        }
    }
    best.map(|(id, index, _)| (id, index))
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 0.0001 {
        return (p - a).length();
    }
    let t = (((p - a).dot(ab)) / len2).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p - proj).length()
}

/// Grid positions in world coordinates. The result is capped and skips
/// non-advancing float values: `x += GRID` would spin forever when `|x|` is
/// large enough that the ULP exceeds GRID.
fn grid_lines(min: f32, max: f32) -> Vec<f32> {
    const MAX_GRID_LINES: usize = 600;
    if !min.is_finite() || !max.is_finite() || max < min {
        return Vec::new();
    }
    let start = (min / GRID).floor();
    let end = (max / GRID).ceil();
    if !start.is_finite() || !end.is_finite() {
        return Vec::new();
    }
    let span = end - start;
    if !span.is_finite() || span < 0.0 || span > MAX_GRID_LINES as f32 {
        return Vec::new();
    }
    let count = span as usize;
    let mut lines = Vec::with_capacity(count.saturating_add(1));
    let mut last: Option<f32> = None;
    for index in 0..=count {
        let line = (start + index as f32) * GRID;
        if !line.is_finite() {
            return Vec::new();
        }
        if last != Some(line) {
            lines.push(line);
            last = Some(line);
        }
    }
    lines
}

fn draw_grid(p: &Painter, rect: Rect, view: View, t: &Palette) {
    let step = GRID * view.zoom;
    if !step.is_finite() || step < 7.0 {
        return;
    }
    if !rect.min.x.is_finite()
        || !rect.min.y.is_finite()
        || !rect.max.x.is_finite()
        || !rect.max.y.is_finite()
    {
        return;
    }
    let wl = view.to_world(rect, rect.min);
    let wr = view.to_world(rect, rect.max);
    if !wl.x.is_finite() || !wl.y.is_finite() || !wr.x.is_finite() || !wr.y.is_finite() {
        return;
    }
    let minor = t.grid_minor;
    let major = t.grid_major;
    for x in grid_lines(wl.x, wr.x) {
        let sx = view.to_screen(rect, pos2(x, 0.0)).x;
        if !sx.is_finite() {
            continue;
        }
        let is_major = (x.round() as i64) % 100 == 0;
        p.line_segment(
            [pos2(sx, rect.top()), pos2(sx, rect.bottom())],
            Stroke::new(1.0_f32, if is_major { major } else { minor }),
        );
    }
    for y in grid_lines(wl.y, wr.y) {
        let sy = view.to_screen(rect, pos2(0.0, y)).y;
        if !sy.is_finite() {
            continue;
        }
        let is_major = (y.round() as i64) % 100 == 0;
        p.line_segment(
            [pos2(rect.left(), sy), pos2(rect.right(), sy)],
            Stroke::new(1.0_f32, if is_major { major } else { minor }),
        );
    }
}

fn draw_lanes(ui: &Ui, p: &Painter, rect: Rect, view: View, d: &Diagram, t: &Palette) {
    if d.lanes.is_empty() {
        return;
    }
    let header_w = LANE_HEADER * view.zoom;
    let border = t.lane_border;
    let header_fill = t.lane_header;
    let lane_text = t.lane_text;
    let lane_width = d.lane_width();

    for (i, lane) in d.lanes.iter().enumerate() {
        let lr = Rect::from_min_size(pos2(0.0, lane.y), vec2(lane_width, lane.h));
        let sr = screen_rect(view, rect, lr);
        if !sr.expand(4.0).intersects(rect) {
            continue;
        }
        let fill = if i % 2 == 0 { t.lane_even } else { t.lane_odd };
        p.rect_filled(sr, CornerRadius::ZERO, fill);

        let hr = Rect::from_min_size(sr.min, vec2(header_w.max(2.0), sr.height()));
        p.rect_filled(hr, CornerRadius::ZERO, header_fill);
        p.line_segment(
            [sr.left_bottom(), sr.right_bottom()],
            Stroke::new(1.0_f32, border),
        );
        p.line_segment(
            [hr.right_top(), hr.right_bottom()],
            Stroke::new(1.0_f32, border),
        );

        if view.zoom > 0.32 && !lane.name.is_empty() {
            let fs = (11.5 * view.zoom).clamp(8.5, 13.0);
            let galley = ui.fonts(|f| {
                f.layout(
                    lane.name.clone(),
                    FontId::proportional(fs),
                    lane_text,
                    (sr.height() - 16.0).max(20.0),
                )
            });
            let gs = galley.size();
            let pos = pos2(hr.center().x - gs.y * 0.5, hr.center().y + gs.x * 0.5);
            let mut shape = TextShape::new(pos, galley, lane_text);
            shape.angle = -std::f32::consts::FRAC_PI_2;
            p.add(shape);
        }
    }

    let top = d.lanes.iter().map(|l| l.y).fold(f32::MAX, f32::min);
    let bottom = d.lanes.iter().map(|l| l.y + l.h).fold(f32::MIN, f32::max);
    let outer = screen_rect(
        view,
        rect,
        Rect::from_min_size(pos2(0.0, top), vec2(lane_width, bottom - top)),
    );
    outline(p, outer, 6.0, Stroke::new(1.3_f32, t.lane_outer));
}

pub(crate) fn arrow_head(p: &Painter, pts: &[Pos2], color: Color32, zoom: f32) {
    if pts.len() < 2 {
        return;
    }
    let end = pts[pts.len() - 1];
    let prev = pts[pts.len() - 2];
    let d = end - prev;
    if d.length() < 0.5 {
        return;
    }
    let dir = d.normalized();
    let perp = vec2(-dir.y, dir.x);
    let size = (10.0 * zoom).clamp(7.0, 14.0);
    let base = end - dir * size;
    p.add(Shape::convex_polygon(
        vec![end, base + perp * size * 0.42, base - perp * size * 0.42],
        color,
        Stroke::NONE,
    ));
}

fn draw_overlap_markers(painter: &Painter, rect: Rect, view: View, overlaps: &[Overlap]) {
    let mut placed: Vec<Pos2> = Vec::new();
    for overlap in overlaps {
        let collision = view.to_screen(rect, overlap.at);
        if !rect.expand(26.0).contains(collision) {
            continue;
        }
        let mut badge = collision + vec2(32.0, -14.0);
        badge.x = badge.x.clamp(rect.left() + 14.0, rect.right() - 14.0);
        badge.y = badge.y.clamp(rect.top() + 14.0, rect.bottom() - 14.0);
        let mut guard = 0;
        while placed.iter().any(|p| (*p - badge).length() < 19.0) && guard < 12 {
            badge.x += 20.0;
            if badge.x > rect.right() - 14.0 {
                badge.x = rect.left() + 14.0;
                badge.y += 20.0;
            }
            guard += 1;
        }
        placed.push(badge);

        // A short leader keeps the badge "right next to" the actual overlap,
        // even when several marks share the same area.
        painter.line_segment(
            [collision, badge],
            Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(235, 96, 96, 150)),
        );
        painter.circle_filled(badge + vec2(0.0, 1.6), 11.0, Color32::from_black_alpha(85));
        painter.circle_filled(badge, 10.5, Color32::from_rgb(218, 52, 60));
        painter.circle_stroke(
            badge,
            10.5,
            Stroke::new(1.4_f32, Color32::from_rgb(255, 166, 166)),
        );
        painter.line_segment(
            [badge + vec2(0.0, -5.0), badge + vec2(0.0, 1.0)],
            Stroke::new(2.6_f32, Color32::WHITE),
        );
        painter.circle_filled(badge + vec2(0.0, 4.6), 1.55, Color32::WHITE);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_node(
    ui: &Ui,
    p: &Painter,
    n: &Node,
    sr: Rect,
    zoom: f32,
    _selected: bool,
    hovered: bool,
    theme: Theme,
    export_light: bool,
    turbo: bool,
) {
    let t = theme.palette();
    // Custom fills are stored as opaque RGB. A dark fill must keep light text
    // and bright category marks even when the surrounding UI is in light mode.
    let custom_dark_fill = n.fill.is_some_and(|c| {
        (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0 < 0.46
    });
    let content_theme = if custom_dark_fill { Theme::Dark } else { theme };
    let content_palette = content_theme.palette();
    let light_tint = light_node_tint_applies(theme, n.fill);
    let text_col = content_palette.node_text;
    let accent = kind_accent(n.kind, content_theme);
    let base_fill = n
        .fill
        .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
        .unwrap_or(t.node_fill);
    let stroke_col = if hovered {
        content_palette.node_outline_hover
    } else {
        content_palette.node_outline
    };

    match n.kind {
        NodeKind::TextNote => {
            let col = t.note_text;
            let s = (2.0 * zoom).clamp(1.2, 3.0);
            p.line_segment(
                [
                    pos2(sr.left() + s, sr.top() + s),
                    pos2(sr.left() + s, sr.bottom() - s),
                ],
                Stroke::new(s * 1.4, accent.gamma_multiply(0.8)),
            );
            p.line_segment(
                [
                    pos2(sr.left() + s, sr.top() + s),
                    pos2(sr.left() + s * 6.0, sr.top() + s),
                ],
                Stroke::new(s * 1.4, accent.gamma_multiply(0.8)),
            );
            if zoom > 0.3 {
                let fs = (12.0 * zoom).clamp(8.0, 14.0);
                let rows = ((sr.height() - 6.0) / (fs * 1.25)).floor().max(1.0) as usize;
                let inner = sr.shrink2(vec2(10.0 * zoom, 3.0));
                text_in_rect(
                    ui,
                    p,
                    inner,
                    &n.name,
                    fs,
                    col,
                    Align2::LEFT_CENTER,
                    rows.min(8),
                );
            }
            return;
        }
        k if k.is_event() => {
            let r = sr.width().min(sr.height()) * 0.5;
            let c = sr.center();
            let fill = if light_tint {
                light_node_fill(accent)
            } else {
                t.event_fill
            };
            let standard_w = match k {
                NodeKind::EndEvent => (3.4 * zoom).clamp(2.2, 4.5),
                NodeKind::StartEvent => (1.9 * zoom).clamp(1.3, 3.0),
                _ => (1.7 * zoom).clamp(1.2, 2.6),
            };
            let w = if light_tint {
                match k {
                    NodeKind::EndEvent => (3.8 * zoom).clamp(2.5, 4.9),
                    NodeKind::StartEvent => (2.4 * zoom).clamp(1.6, 3.5),
                    _ => (2.1 * zoom).clamp(1.4, 3.0),
                }
            } else {
                standard_w
            };
            if !turbo && zoom > 0.4 && !export_light && !t.is_light {
                p.circle_filled(c + vec2(0.0, 2.5 * zoom), r, Color32::from_black_alpha(55));
            }
            p.circle_filled(c, r, fill);
            p.circle_stroke(c, r, Stroke::new(w, accent));
            if k == NodeKind::IntermediateEvent {
                p.circle_stroke(c, r * 0.8, Stroke::new(w * 0.75, accent));
            }
            if zoom > 0.3 {
                let fs = (11.5 * zoom).clamp(8.0, 13.0);
                let lr = Rect::from_min_max(
                    pos2(sr.center().x - 80.0 * zoom, sr.bottom() + 5.0 * zoom),
                    pos2(sr.center().x + 80.0 * zoom, sr.bottom() + 40.0 * zoom),
                );
                let name = if n.name.trim().is_empty() {
                    k.label()
                } else {
                    &n.name
                };
                text_in_rect(
                    ui,
                    p,
                    lr,
                    name,
                    fs,
                    if n.name.trim().is_empty() {
                        t.faint
                    } else {
                        text_col
                    },
                    Align2::CENTER_TOP,
                    2,
                );
            }
            return;
        }
        k if k.is_gateway() => {
            let c = sr.center();
            let r = sr.width().min(sr.height()) * 0.5 - 1.0;
            let fill = if light_tint {
                light_node_fill(accent)
            } else {
                t.gateway_fill
            };
            let pts = vec![
                pos2(c.x, c.y - r),
                pos2(c.x + r, c.y),
                pos2(c.x, c.y + r),
                pos2(c.x - r, c.y),
            ];
            if !turbo && zoom > 0.4 && !export_light && !t.is_light {
                let shadow: Vec<Pos2> = pts.iter().map(|q| *q + vec2(0.0, 2.5 * zoom)).collect();
                p.add(Shape::convex_polygon(
                    shadow,
                    Color32::from_black_alpha(50),
                    Stroke::NONE,
                ));
            }
            let border_w = if light_tint {
                (2.3 * zoom).clamp(1.5, 3.2)
            } else {
                (1.8 * zoom).clamp(1.2, 2.8)
            };
            p.add(Shape::convex_polygon(
                pts,
                fill,
                Stroke::new(border_w, accent),
            ));
            let gs = Stroke::new((2.0 * zoom).clamp(1.3, 3.0), accent);
            match k {
                NodeKind::ExclusiveGateway => {
                    let q = r * 0.36;
                    p.line_segment([c + vec2(-q, -q), c + vec2(q, q)], gs);
                    p.line_segment([c + vec2(-q, q), c + vec2(q, -q)], gs);
                }
                NodeKind::ParallelGateway => {
                    let q = r * 0.44;
                    p.line_segment([c + vec2(-q, 0.0), c + vec2(q, 0.0)], gs);
                    p.line_segment([c + vec2(0.0, -q), c + vec2(0.0, q)], gs);
                }
                _ => {
                    p.circle_stroke(c, r * 0.4, gs);
                }
            }
            if zoom > 0.3 {
                let fs = (11.5 * zoom).clamp(8.0, 13.0);
                let lr = Rect::from_min_max(
                    pos2(sr.center().x - 85.0 * zoom, sr.bottom() + 5.0 * zoom),
                    pos2(sr.center().x + 85.0 * zoom, sr.bottom() + 44.0 * zoom),
                );
                let name = if n.name.trim().is_empty() {
                    k.label()
                } else {
                    &n.name
                };
                text_in_rect(
                    ui,
                    p,
                    lr,
                    name,
                    fs,
                    if n.name.trim().is_empty() {
                        t.faint
                    } else {
                        text_col
                    },
                    Align2::CENTER_TOP,
                    2,
                );
            }
            return;
        }
        _ => {}
    }

    // Activities.
    let rad = (7.0 * zoom).clamp(2.0, 12.0);
    if !turbo && zoom > 0.4 && !export_light && !t.is_light {
        rrect(
            p,
            sr.translate(vec2(0.0, 2.5 * zoom)),
            rad,
            Color32::from_black_alpha(58),
        );
    }
    let card_fill = if light_tint {
        light_node_fill(accent)
    } else {
        base_fill
    };
    rrect(p, sr, rad, card_fill);
    let border_color = if light_tint { accent } else { stroke_col };
    let border_w = if light_tint {
        if hovered {
            (2.5 * zoom).clamp(1.7, 3.2)
        } else {
            (1.8 * zoom).clamp(1.3, 2.6)
        }
    } else {
        (if hovered { 1.8 } else { 1.25 } * zoom).clamp(1.0, 2.4)
    };
    outline(p, sr, rad, Stroke::new(border_w, border_color));
    // Accent bar on the left edge.
    let bar_w = (4.0 * zoom).clamp(2.0, 6.0);
    let bar = Rect::from_min_max(
        pos2(sr.left() + 1.0, sr.top() + 8.0 * zoom),
        pos2(sr.left() + 1.0 + bar_w, sr.bottom() - 8.0 * zoom),
    );
    rrect(
        p,
        bar,
        bar_w * 0.5,
        if t.is_light {
            accent
        } else {
            accent.gamma_multiply(0.95)
        },
    );

    if zoom > 0.5 && !turbo && n.kind != NodeKind::Task {
        let icon_rect = Rect::from_min_size(
            pos2(sr.left() + 12.0 * zoom, sr.top() + 9.0 * zoom),
            Vec2::splat((15.0 * zoom).clamp(9.0, 18.0)),
        );
        kind_icon(p, n.kind, icon_rect, accent, (1.3 * zoom).clamp(1.0, 1.8));
    }

    if n.kind == NodeKind::SubProcess {
        let size = (14.0 * zoom).clamp(8.0, 18.0);
        let box_r = Rect::from_center_size(
            pos2(sr.center().x, sr.bottom() - 10.0 * zoom),
            Vec2::splat(size),
        );
        rrect_stroke(p, box_r, 2.0, card_fill, Stroke::new(1.2_f32, accent));
        let c = box_r.center();
        p.line_segment(
            [c + vec2(-size * 0.28, 0.0), c + vec2(size * 0.28, 0.0)],
            Stroke::new(1.5_f32, accent),
        );
        p.line_segment(
            [c + vec2(0.0, -size * 0.28), c + vec2(0.0, size * 0.28)],
            Stroke::new(1.5_f32, accent),
        );
    }

    if zoom > 0.3 {
        let fs = (14.0 * zoom).clamp(9.0, 16.5);
        let inner = Rect::from_min_max(
            pos2(sr.left() + 13.0 * zoom, sr.top() + 4.0 * zoom),
            pos2(sr.right() - 8.0 * zoom, sr.bottom() - 5.0 * zoom),
        );
        let rows = ((inner.height() / (fs * 1.22)).floor() as usize).max(1);
        let empty = n.name.trim().is_empty();
        let name = if empty { n.kind.label() } else { &n.name };
        text_in_rect(
            ui,
            p,
            inner,
            name,
            fs,
            if empty { t.faint } else { text_col },
            Align2::CENTER_CENTER,
            rows.min(3),
        );
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    if rect.width() < 20.0 || rect.height() < 20.0 {
        return;
    }
    app.canvas_rect = rect;
    let resp = ui.interact(rect, ui.id().with("canvas"), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    let export_light = app.light_export;
    let theme = if export_light {
        Theme::Light
    } else {
        app.theme
    };
    let t = theme.palette();
    let idx = app.active;

    painter.rect_filled(rect, CornerRadius::ZERO, t.canvas);
    if app.grid {
        draw_grid(&painter, rect, app.view, &t);
    }
    {
        let d = &app.docs[idx].diagram;
        draw_lanes(ui, &painter, rect, app.view, d, &t);
    }

    // Flow routes are computed once per frame and reused for painting and hit tests.
    let paths: Vec<(Id, Vec<Pos2>, String)> = app.docs[idx]
        .diagram
        .flows
        .iter()
        .map(|f| (f.id, app.docs[idx].diagram.flow_points(f), f.label.clone()))
        .collect();

    // ---------- Input ----------
    let (ptr, mods, space, scroll, zoom_delta) = ui.input(|i| {
        (
            i.pointer.clone(),
            i.modifiers,
            i.key_down(egui::Key::Space),
            i.smooth_scroll_delta,
            i.zoom_delta(),
        )
    });
    let pos = ptr.interact_pos();
    let presenting = app.presenting;
    let over_canvas = resp.hovered();
    // Presentation is a read-only viewer: all element hit-testing and editing
    // below is driven by `hovered`, which is disabled in that mode.
    let hovered = over_canvas && !presenting;
    let view = app.view;
    let world = pos.map(|p| view.to_world(rect, p));
    let guide_visible = presenting && !app.presentation.is_entering();
    let nav_choices = if guide_visible {
        app.presentation
            .focus
            .map(|focus| crate::presentation::nav_choices(&app.docs[idx].diagram, focus))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let nav_badges = if guide_visible {
        crate::presentation::layout_nav_badges(
            &nav_choices,
            &app.docs[idx].diagram,
            view,
            rect,
            app.presentation
                .focus_outline
                .is_positive()
                .then_some(app.presentation.focus_outline),
        )
    } else {
        Vec::new()
    };
    let nav_hit = if presenting && over_canvas {
        pos.and_then(|p| {
            nav_badges
                .iter()
                .rev()
                .find(|badge| badge.rect.contains(p))
                .map(|badge| badge.flow)
                .or_else(|| crate::presentation::hit_nav_choice(&nav_choices, view, rect, p))
        })
    } else {
        None
    };
    if presenting {
        app.presentation.nav_hover = nav_hit;
        app.presentation.nav_badges = nav_badges;
    }

    let single_sel: Option<Id> = if app.selection.len() == 1 {
        app.selection.iter().next().copied()
    } else {
        None
    };

    let mut hover_node: Option<Id> = None;
    let mut hover_port: Option<Id> = None;
    if hovered {
        if let Some(w) = world {
            hover_node = app.docs[idx]
                .diagram
                .nodes
                .iter()
                .rev()
                .find(|n| n.rect().contains(w))
                .map(|n| n.id);
        }
        if let Some(p) = pos {
            for nid in hover_node.into_iter().chain(single_sel) {
                if let Some(n) = app.docs[idx].diagram.node(nid) {
                    if port_hit(view, rect, n.rect(), p) {
                        hover_port = Some(nid);
                        break;
                    }
                }
            }
        }
    }
    app.hover_node = hover_node;
    let hover_flow = if hovered
        && hover_node.is_none()
        && hover_port.is_none()
        && matches!(app.tool, Tool::Select)
    {
        world.and_then(|w| hit_flow(&paths, w, 8.0 / view.zoom))
    } else {
        None
    };

    // Cursor feedback.
    if let Some(DragState::FlowSegment { horizontal, .. }) = &app.drag {
        ui.ctx().set_cursor_icon(if *horizontal {
            CursorIcon::ResizeVertical
        } else {
            CursorIcon::ResizeHorizontal
        });
    } else if let Some(DragState::NewSuccessor { .. }) = &app.drag {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if hovered {
        if space {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if hover_port.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        } else if matches!(app.tool, Tool::Place(_)) {
            ui.ctx().set_cursor_icon(CursorIcon::Copy);
        } else if matches!(app.drag, Some(DragState::Move { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if hover_node.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if let Some((fid, segment)) = hover_flow {
            if app.selected_flow == Some(fid) {
                let horizontal = paths
                    .iter()
                    .find(|(id, _, _)| *id == fid)
                    .and_then(|(_, pts, _)| pts.get(segment).zip(pts.get(segment + 1)))
                    .map(|(a, b)| (b.y - a.y).abs() <= (b.x - a.x).abs())
                    .unwrap_or(true);
                ui.ctx().set_cursor_icon(if horizontal {
                    CursorIcon::ResizeVertical
                } else {
                    CursorIcon::ResizeHorizontal
                });
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }

    // Wheel: zoom around the pointer, or scroll the canvas.
    if hovered && !ptr.any_down() {
        if (zoom_delta - 1.0).abs() > 0.001 {
            if let Some(p) = pos {
                app.view.zoom_around(rect, p, zoom_delta);
            }
        } else if scroll != Vec2::ZERO {
            app.view.pan += scroll;
        }
    }

    if presenting {
        // Dragging the diagram itself pans the view; it never selects or moves
        // anything. Wheel and Ctrl+wheel keep their usual scroll/zoom behavior.
        if over_canvas && ptr.button_pressed(egui::PointerButton::Primary) {
            app.presentation.nav_press = nav_hit.map(|flow| {
                (
                    flow,
                    pos.unwrap_or_else(|| view.to_screen(rect, pos2(0.0, 0.0))),
                )
            });
        }
        let starting_pan = over_canvas
            && (ptr.button_pressed(egui::PointerButton::Primary)
                || ptr.button_pressed(egui::PointerButton::Middle))
            && !matches!(app.drag, Some(DragState::Pan));
        if starting_pan {
            app.stop_presentation_camera();
            // The pointer may have moved in the same frame as the press; that
            // pre-press travel must not pan the view.
            app.view.pan -= ptr.delta();
            app.drag = Some(DragState::Pan);
        }
        if over_canvas && !ptr.any_down() {
            if (zoom_delta - 1.0).abs() > 0.001 {
                if let Some(p) = pos {
                    app.stop_presentation_camera();
                    app.view.zoom_around(rect, p, zoom_delta);
                }
            } else if scroll != Vec2::ZERO {
                app.stop_presentation_camera();
                app.view.pan += scroll;
            }
        }
        if over_canvas && !matches!(app.drag, Some(DragState::Pan)) {
            ui.ctx().set_cursor_icon(if nav_hit.is_some() {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Grab
            });
        }
    }

    // Panning with the middle button or Space + drag.
    if hovered && ptr.button_pressed(egui::PointerButton::Middle) {
        app.drag = Some(DragState::Pan);
    }
    if matches!(app.drag, Some(DragState::Pan)) {
        if ptr.any_down() {
            let d = ptr.delta();
            if d != Vec2::ZERO {
                if presenting {
                    app.stop_presentation_camera();
                }
                app.last_canvas_click = None;
            }
            app.view.pan += d;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else {
            app.drag = None;
        }
    }

    if presenting && ptr.button_released(egui::PointerButton::Primary) {
        if let Some((flow, pressed_at)) = app.presentation.nav_press.take() {
            let released_at = pos.or_else(|| ui.input(|i| i.pointer.latest_pos()));
            if released_at.is_some_and(|point| (point - pressed_at).length() <= 7.0) {
                app.presentation_activate_flow(flow);
            }
        }
    }
    if presenting && !app.presentation.is_entering() {
        // Panning or zooming in this frame may have moved the arrows; the
        // outline and keycaps drawn below must use the updated view.
        let (legend, outline) = app
            .presentation
            .focus
            .and_then(|focus| app.docs[idx].diagram.node(focus))
            .map(|node| {
                let screen = screen_rect(app.view, rect, node.rect());
                let legend = crate::presentation::node_legend_rect(ui, node, screen, app.view.zoom)
                    .unwrap_or(egui::Rect::NOTHING);
                let outline = crate::presentation::focus_ring(
                    node,
                    app.view,
                    rect,
                    app.presentation.focus_pulse,
                    legend.is_positive().then_some(legend),
                );
                (legend, outline)
            })
            .unwrap_or((egui::Rect::NOTHING, egui::Rect::NOTHING));
        app.presentation.focus_legend = legend;
        app.presentation.focus_outline = outline;
        // A click on a keycap or arrow may just have changed the focus.
        let fresh_choices = app
            .presentation
            .focus
            .map(|focus| crate::presentation::nav_choices(&app.docs[idx].diagram, focus))
            .unwrap_or_default();
        app.presentation.nav_badges = crate::presentation::layout_nav_badges(
            &fresh_choices,
            &app.docs[idx].diagram,
            app.view,
            rect,
            outline.is_positive().then_some(outline),
        );
    }

    // Primary button pressed.
    if hovered && ptr.button_pressed(egui::PointerButton::Primary) {
        if space {
            app.drag = Some(DragState::Pan);
        } else {
            app.quick_next = None;
            app.quick_next_rect = egui::Rect::NOTHING;
        }
        if space {
            // Panning keeps the contextual popup untouched.
        } else if let Some(from) = hover_port {
            if let Some(w) = world {
                app.drag = Some(DragState::Connect { from, cursor: w });
                app.connect_from = None;
            }
        } else if app.tool == Tool::Connect {
            if let Some(target) = hover_node {
                if let Some(from) = app.connect_from {
                    if from != target {
                        app.add_flow(from, target, "");
                    }
                    app.connect_from = None;
                } else {
                    app.connect_from = Some(target);
                    app.selection.clear();
                    app.selection.insert(target);
                    app.selected_flow = None;
                }
            } else {
                app.connect_from = None;
            }
        } else if let Tool::Place(kind) = app.tool {
            if let Some(w) = world {
                app.place_node(kind, w);
            }
        } else if let Some(id) = hover_node {
            if mods.shift {
                if !app.selection.remove(&id) {
                    app.selection.insert(id);
                }
            } else if !app.selection.contains(&id) {
                app.selection.clear();
                app.selection.insert(id);
            }
            app.selected_flow = None;
            if app.selection.contains(&id) {
                app.quick_next = Some(crate::app::QuickNextState {
                    source: id,
                    just_opened: true,
                });
                let snapshot = app.docs[idx].diagram.clone();
                let orig: Vec<(Id, Pos2)> = app
                    .selection
                    .iter()
                    .filter_map(|sid| {
                        app.docs[idx]
                            .diagram
                            .node(*sid)
                            .map(|n| (*sid, pos2(n.x, n.y)))
                    })
                    .collect();
                if let Some(w) = world {
                    app.drag = Some(DragState::Move {
                        start_world: w,
                        orig,
                        snapshot,
                        moved: false,
                    });
                }
            }
        } else if let Some(w) = world {
            if let Some((fid, segment)) = hit_flow(&paths, w, 8.0 / view.zoom) {
                app.selected_flow = Some(fid);
                app.selection.clear();
                app.drag = None;
                app.quick_add = None;
                let snapshot = app.docs[idx].diagram.clone();
                let materialized = app.docs[idx]
                    .diagram
                    .flow(fid)
                    .and_then(|f| routing::materialize_flow(&app.docs[idx].diagram, f));
                if let Some((full, _, _)) = materialized {
                    if segment + 1 < full.len() {
                        let horizontal = (full[segment + 1].y - full[segment].y).abs()
                            <= (full[segment + 1].x - full[segment].x).abs();
                        app.drag = Some(DragState::FlowSegment {
                            flow_id: fid,
                            segment,
                            start_world: w,
                            original: full,
                            horizontal,
                            snapshot,
                            moved: false,
                        });
                    }
                }
            } else {
                app.selection.clear();
                app.selected_flow = None;
                app.drag = Some(DragState::Marquee {
                    start: w,
                    additive: mods.shift,
                });
            }
        }
    }

    // Dragging.
    if let Some(DragState::Move {
        start_world,
        orig,
        moved,
        ..
    }) = &mut app.drag
    {
        if ptr.primary_down() {
            if let Some(w) = world {
                let delta = w - *start_world;
                if delta.length() > 0.8 {
                    *moved = true;
                }
                // A plain click must not nudge or snap the element: only move once the
                // pointer actually travelled.
                if *moved {
                    app.last_canvas_click = None;
                    app.quick_next = None;
                    app.quick_next_rect = egui::Rect::NOTHING;
                    let snap = app.snap;
                    for (id, o) in orig.iter() {
                        if let Some(n) = app.docs[idx].diagram.node_mut(*id) {
                            let mut nx = o.x + delta.x;
                            let mut ny = o.y + delta.y;
                            if snap {
                                nx = (nx / SNAP).round() * SNAP;
                                ny = (ny / SNAP).round() * SNAP;
                            }
                            n.x = nx;
                            n.y = ny;
                        }
                    }
                    let ids: Vec<Id> = orig.iter().map(|(id, _)| *id).collect();
                    let tolerance = 6.0 / app.view.zoom.max(0.1);
                    let (dx, dy) =
                        routing::magnetic_alignment(&app.docs[idx].diagram, &ids, tolerance);
                    if dx.abs() > 0.001 || dy.abs() > 0.001 {
                        for id in &ids {
                            if let Some(n) = app.docs[idx].diagram.node_mut(*id) {
                                n.x += dx;
                                n.y += dy;
                            }
                        }
                    }
                }
            }
        }
    }
    // Precision recalculates existing arrows live while an element is dragged:
    // start from the drag snapshot, put the moving nodes at their current
    // positions and replan only the routes that need it.
    let live_precision_flows = if app.precision {
        match &app.drag {
            Some(DragState::Move {
                snapshot,
                moved: true,
                orig,
                ..
            }) => {
                let mut next = snapshot.clone();
                for (id, _) in orig {
                    if let (Some(current), Some(previous)) =
                        (app.docs[idx].diagram.node(*id), next.node_mut(*id))
                    {
                        previous.x = current.x;
                        previous.y = current.y;
                    }
                }
                next.apply_precision_routes();
                Some(next.flows)
            }
            _ => None,
        }
    } else {
        None
    };
    if let Some(flows) = live_precision_flows {
        app.docs[idx].diagram.flows = flows;
    }
    if let Some(DragState::FlowSegment {
        flow_id,
        segment,
        start_world,
        original,
        horizontal,
        moved,
        ..
    }) = &mut app.drag
    {
        if ptr.primary_down() {
            if let Some(w) = world {
                let delta = w - *start_world;
                if delta.length() > 0.8 {
                    *moved = true;
                }
                if *moved {
                    app.last_canvas_click = None;
                    app.quick_next = None;
                    app.quick_next_rect = egui::Rect::NOTHING;
                    let raw = if *horizontal {
                        original[*segment].y + delta.y
                    } else {
                        original[*segment].x + delta.x
                    };
                    let coordinate = if app.snap {
                        (raw / SNAP).round() * SNAP
                    } else {
                        raw
                    };
                    let new_points = routing::move_segment(original, *segment, coordinate);
                    let endpoints = app.docs[idx].diagram.flow(*flow_id).and_then(|f| {
                        let a = app.docs[idx].diagram.node(f.from)?.rect();
                        let b = app.docs[idx].diagram.node(f.to)?.rect();
                        Some((a, b))
                    });
                    if let Some((ar, br)) = endpoints {
                        if let Some(flow) = app.docs[idx].diagram.flow_mut(*flow_id) {
                            routing::assign_route(flow, &new_points, ar, br);
                        }
                    }
                }
            }
        }
    }
    if let Some(DragState::Connect { cursor, .. }) = &mut app.drag {
        if let Some(w) = world {
            *cursor = w;
        }
    }
    if let Some(DragState::NewSuccessor { cursor, .. }) = &mut app.drag {
        if let Some(w) = world {
            *cursor = w;
        }
    }
    // Rebuild the provisional node and route at the current pointer position.
    // In Precision mode this includes the new arrow's detour and any existing
    // arrows that benefit from being replanned around the dragged element.
    let new_successor_preview = match &app.drag {
        Some(DragState::NewSuccessor {
            doc,
            source,
            kind,
            cursor,
            ..
        }) if *doc == idx => crate::app::successor_preview(
            &app.docs[idx].diagram,
            *source,
            *kind,
            *cursor,
            app.snap,
            app.precision,
        ),
        _ => None,
    };
    if let Some(DragState::NewSuccessor { preview, .. }) = &mut app.drag {
        *preview = new_successor_preview;
    }

    // Primary button released.
    if ptr.button_released(egui::PointerButton::Primary) {
        if let Some(kind) = app.palette_drag.take() {
            if let Some(w) = world {
                if rect.contains(pos.unwrap_or(rect.min)) {
                    app.place_node(kind, w);
                }
            }
            app.tool = Tool::Select;
        }
        if let Some(drag) = app.drag.take() {
            match drag {
                DragState::Move {
                    snapshot,
                    moved,
                    orig,
                    ..
                } => {
                    let dropped_in_palette = moved
                        && app.palette_rect.is_positive()
                        && pos.is_some_and(|p| app.palette_rect.contains(p));
                    if dropped_in_palette {
                        let removed: HashSet<Id> = orig.iter().map(|(id, _)| *id).collect();
                        let count = removed.len();
                        let d = &mut app.docs[idx];
                        d.diagram.nodes.retain(|n| !removed.contains(&n.id));
                        d.diagram
                            .flows
                            .retain(|f| !removed.contains(&f.from) && !removed.contains(&f.to));
                        d.undo.push(snapshot);
                        if d.undo.len() > 100 {
                            d.undo.remove(0);
                        }
                        d.redo.clear();
                        d.dirty = true;
                        app.selection.clear();
                        app.selected_flow = None;
                        app.quick_next = None;
                        app.quick_next_rect = egui::Rect::NOTHING;
                        app.rename = None;
                        app.connect_from = None;
                        app.last_undo_time = None;
                        let message = if count == 1 {
                            "Elemento excluído.".to_string()
                        } else {
                            format!("{count} elementos excluídos.")
                        };
                        app.toast(&message, ToastKind::Info);
                    } else if moved {
                        let lane_ranges: Vec<(Id, f32, f32)> = app.docs[idx]
                            .diagram
                            .lanes
                            .iter()
                            .map(|l| (l.id, l.y, l.y + l.h))
                            .collect();
                        for n in &mut app.docs[idx].diagram.nodes {
                            let cy = n.center().y;
                            n.lane = lane_ranges
                                .iter()
                                .find(|(_, y0, y1)| cy >= *y0 && cy < *y1)
                                .map(|(lid, _, _)| *lid);
                        }
                        if app.precision {
                            app.docs[idx].diagram.apply_precision_routes();
                        }
                        let d = &mut app.docs[idx];
                        d.undo.push(snapshot);
                        if d.undo.len() > 100 {
                            d.undo.remove(0);
                        }
                        d.redo.clear();
                        d.dirty = true;
                        app.last_undo_time = None;
                    }
                }
                DragState::FlowSegment {
                    snapshot, moved, ..
                } => {
                    if moved {
                        let d = &mut app.docs[idx];
                        d.undo.push(snapshot);
                        if d.undo.len() > 100 {
                            d.undo.remove(0);
                        }
                        d.redo.clear();
                        d.dirty = true;
                        app.last_undo_time = None;
                    }
                }
                DragState::Connect { from, .. } => {
                    if let Some(target) = hover_node {
                        if target != from {
                            app.add_flow(from, target, "");
                        }
                    }
                }
                DragState::Marquee { start, additive } => {
                    if let Some(w) = world {
                        let sel = Rect::from_two_pos(start, w);
                        let hits: Vec<Id> = app.docs[idx]
                            .diagram
                            .nodes
                            .iter()
                            .filter(|n| sel.intersects(n.rect()))
                            .map(|n| n.id)
                            .collect();
                        if !additive {
                            app.selection.clear();
                        }
                        app.selection.extend(hits);
                        app.selected_flow = None;
                    }
                }
                DragState::NewSuccessor {
                    doc,
                    source,
                    kind,
                    cursor,
                    preview,
                } => {
                    if doc == idx && pos.is_some_and(|p| rect.contains(p)) {
                        let ready = preview.or_else(|| {
                            crate::app::successor_preview(
                                &app.docs[idx].diagram,
                                source,
                                kind,
                                world.unwrap_or(cursor),
                                app.snap,
                                app.precision,
                            )
                        });
                        if let Some(preview) = ready {
                            app.commit_successor_preview(preview);
                            ui.ctx().request_repaint();
                        }
                    }
                }
                DragState::Pan => {}
            }
        }
    }
    app.palette_drop_active = app.palette_rect.is_positive()
        && pos.is_some_and(|p| app.palette_rect.contains(p))
        && matches!(&app.drag, Some(DragState::Move { moved: true, .. }));

    // Double click: rename an element, or open the quick-add menu on empty space.
    // egui counts any two fast clicks as a double click, even far apart, so also require
    // that both clicks landed on (almost) the same spot.
    let now = ui.input(|i| i.time);
    let same_spot = match (pos, app.last_canvas_click) {
        (Some(p), Some((t, prev))) => now - t < 0.45 && (p - prev).length() < 8.0,
        _ => false,
    };
    if hovered && resp.double_clicked() && same_spot {
        if let Some(id) = hover_node {
            app.start_rename(id);
            app.quick_next = None;
            app.quick_next_rect = egui::Rect::NOTHING;
        } else if let (Some(w), Some(p)) = (world, pos) {
            app.quick_add = Some(QuickAddState {
                world: w,
                screen: p,
                filter: String::new(),
                just_opened: true,
            });
            app.tool = Tool::Select;
            app.connect_from = None;
            app.quick_next = None;
            app.quick_next_rect = egui::Rect::NOTHING;
        }
    }
    if !presenting && resp.clicked() {
        if let Some(p) = pos {
            app.last_canvas_click = Some((now, p));
        }
    }

    // Right click cancels the current tool.
    if hovered && ptr.button_clicked(egui::PointerButton::Secondary) {
        app.tool = Tool::Select;
        app.connect_from = None;
        app.quick_add = None;
        app.quick_next = None;
        app.quick_next_rect = egui::Rect::NOTHING;
    }

    // ---------- Painting ----------
    let view = app.view;
    let zoom = view.zoom;
    let turbo = app.turbo;
    let d = &app.docs[idx].diagram;
    let successor_preview = match &app.drag {
        Some(DragState::NewSuccessor {
            preview: Some(preview),
            ..
        }) => Some(preview),
        _ => None,
    };
    let preview_paths: Option<Vec<(Id, Vec<Pos2>, String)>> = successor_preview.map(|preview| {
        preview
            .diagram
            .flows
            .iter()
            .map(|flow| {
                (
                    flow.id,
                    preview.diagram.flow_points(flow),
                    flow.label.clone(),
                )
            })
            .collect()
    });
    let paint_paths = preview_paths.as_deref().unwrap_or(&paths);

    // Flows.
    for (fid, pts, label) in paint_paths {
        if pts.len() < 2 {
            continue;
        }
        let spts: Vec<Pos2> = pts.iter().map(|p| view.to_screen(rect, *p)).collect();
        let mut bb = Rect::from_min_max(spts[0], spts[0]);
        for p in &spts {
            bb.extend_with(*p);
        }
        if !bb.expand(30.0).intersects(rect) {
            continue;
        }
        let selected = app.selected_flow == Some(*fid);
        let preview_edge = successor_preview.is_some_and(|preview| preview.flow_id == *fid);
        let color = if selected || preview_edge {
            t.accent_stroke
        } else {
            t.flow_line
        };
        let w = if selected || preview_edge { 2.3 } else { 1.55 } * zoom.clamp(0.65, 1.35);
        if !turbo && !export_light {
            painter.add(Shape::line(
                spts.iter().map(|p| *p + vec2(0.0, 1.5)).collect(),
                Stroke::new(
                    w,
                    Color32::from_black_alpha(if t.is_light { 18 } else { 40 }),
                ),
            ));
        }
        painter.add(Shape::line(spts.clone(), Stroke::new(w, color)));
        arrow_head(&painter, &spts, color, zoom);

        if !label.is_empty() && zoom > 0.42 && (!turbo || selected) {
            let mid_world = io::flow_label_pos(pts);
            let mid = view.to_screen(rect, mid_world);
            let fs = (11.0 * zoom).clamp(8.5, 12.5);
            let galley =
                ui.fonts(|f| f.layout(label.clone(), FontId::proportional(fs), t.text, 160.0));
            let gs = galley.size();
            let chip = Rect::from_center_size(mid, gs + vec2(12.0, 6.0));
            let chip_stroke = if selected {
                Stroke::new(1.2_f32, t.accent_stroke)
            } else {
                Stroke::new(1.0_f32, t.flow_label_border)
            };
            rrect_stroke(&painter, chip, 6.0, t.flow_label_bg, chip_stroke);
            painter.galley(mid - gs * 0.5, galley, t.text);
        }
    }

    // Nodes.
    for n in &d.nodes {
        let sr = screen_rect(view, rect, n.rect());
        if !sr.expand(40.0).intersects(rect) {
            continue;
        }
        let selected = app.selection.contains(&n.id);
        let hovered_n = app.hover_node == Some(n.id);
        draw_node(
            ui,
            &painter,
            n,
            sr,
            zoom,
            selected,
            hovered_n,
            theme,
            export_light,
            turbo,
        );
    }

    if presenting {
        crate::presentation::draw_canvas_guide(app, ui, &painter, rect);
    }

    // Ghost of the successor while it is dragged out of the creation window.
    if !presenting {
        if let Some(preview) = successor_preview {
            if let Some(node) = preview.diagram.node(preview.node_id) {
                let sr = screen_rect(view, rect, node.rect());
                draw_node(
                    ui,
                    &painter,
                    node,
                    sr,
                    zoom,
                    false,
                    false,
                    theme,
                    export_light,
                    turbo,
                );
                outline(
                    &painter,
                    sr.expand(3.0),
                    9.0,
                    Stroke::new(2.0_f32, t.accent_stroke),
                );
            }
        }
    }

    // Adjustable route handles for the selected connection. Each dot sits on
    // the midpoint of a straight segment; dragging it moves that whole segment.
    if !export_light && !presenting {
        if let Some(selected_id) = app.selected_flow {
            if let Some((_, pts, _)) = paths.iter().find(|(id, _, _)| *id == selected_id) {
                let spts: Vec<Pos2> = pts.iter().map(|p| view.to_screen(rect, *p)).collect();
                for (index, seg) in spts.windows(2).enumerate() {
                    let mid = seg[0] + (seg[1] - seg[0]) * 0.5;
                    if !rect.expand(12.0).contains(mid) {
                        continue;
                    }
                    let hot = hover_flow == Some((selected_id, index))
                        || matches!(
                            &app.drag,
                            Some(DragState::FlowSegment { flow_id, segment, .. })
                                if *flow_id == selected_id && *segment == index
                        );
                    let radius = if hot { 7.0 } else { 5.3 };
                    painter.circle_filled(
                        mid,
                        radius + 1.5,
                        Color32::from_black_alpha(if t.is_light { 28 } else { 95 }),
                    );
                    painter.circle_filled(mid, radius, t.canvas);
                    painter.circle_stroke(
                        mid,
                        radius,
                        Stroke::new(if hot { 2.4_f32 } else { 1.8_f32 }, t.accent_stroke),
                    );
                    painter.circle_filled(mid, if hot { 3.0 } else { 2.1 }, t.accent_stroke);
                }
            }
        }
    }

    // Selection outlines and handles.
    if !presenting {
        for id in &app.selection {
            if let Some(n) = d.node(*id) {
                let sr = screen_rect(view, rect, n.rect()).expand(3.0);
                outline(&painter, sr, 9.0, Stroke::new(2.0_f32, t.accent_stroke));
                if app.selection.len() == 1 && app.drag.is_none() && !export_light {
                    let hs = 4.0;
                    for corner in [
                        sr.left_top(),
                        sr.right_top(),
                        sr.left_bottom(),
                        sr.right_bottom(),
                    ] {
                        let hr = Rect::from_center_size(corner, Vec2::splat(hs * 2.0));
                        rrect_stroke(
                            &painter,
                            hr,
                            2.0,
                            t.canvas,
                            Stroke::new(1.6_f32, t.accent_stroke),
                        );
                    }
                }
            }
        }
    }

    // Connection ports.
    if !export_light
        && !presenting
        && app.tool != Tool::Connect
        && !matches!(
            app.drag,
            Some(DragState::Move { .. })
                | Some(DragState::Marquee { .. })
                | Some(DragState::NewSuccessor { .. })
        )
    {
        if let Some(pid) = hover_port.or(hover_node).or(single_sel) {
            if let Some(n) = d.node(pid) {
                for p in port_points(n.rect()) {
                    let s = view.to_screen(rect, p);
                    if !rect.contains(s) {
                        continue;
                    }
                    let hot = hover_port == Some(pid)
                        && pos.map(|m| (m - s).length() < 12.0).unwrap_or(false);
                    let r = if hot { 6.5 } else { 4.5 };
                    painter.circle_filled(s, r, if hot { t.accent_hover } else { t.accent });
                    painter.circle_stroke(s, r, Stroke::new(1.4_f32, t.accent_stroke));
                }
            }
        }
    }

    // Connection preview (port drag or the Connect tool).
    let preview: Option<(Id, Pos2)> = if presenting {
        None
    } else {
        match &app.drag {
            Some(DragState::Connect { from, cursor }) => Some((*from, *cursor)),
            _ => app
                .connect_from
                .map(|from| (from, world.unwrap_or(pos2(0.0, 0.0)))),
        }
    };
    if let Some((from, cursor)) = preview {
        if let Some(n) = d.node(from) {
            let a = view.to_screen(rect, n.center());
            let target = if let Some(h) = hover_node {
                if h != from {
                    d.node(h).map(|t| view.to_screen(rect, t.center()))
                } else {
                    None
                }
            } else {
                None
            };
            let b = target.unwrap_or_else(|| view.to_screen(rect, cursor));
            dashed(
                &painter,
                &[a, b],
                Stroke::new(1.8_f32, t.accent_stroke),
                7.0,
            );
            painter.circle_filled(b, 4.0, t.accent_stroke);
        }
    }

    if !presenting {
        // Marquee.
        if let Some(DragState::Marquee { start, .. }) = &app.drag {
            if let Some(w) = world {
                let a = view.to_screen(rect, *start);
                let b = view.to_screen(rect, w);
                if (b - a).length() > 6.0 {
                    // A real drag is not the first half of a double click.
                    app.last_canvas_click = None;
                }
                let r = Rect::from_two_pos(a, b);
                painter.rect_filled(
                    r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(
                        t.accent.r(),
                        t.accent.g(),
                        t.accent.b(),
                        if t.is_light { 38 } else { 24 },
                    ),
                );
                outline(&painter, r, 0.0, Stroke::new(1.0_f32, t.accent_stroke));
            }
        }

        // Alignment guides while moving.
        if let Some(DragState::Move { orig, .. }) = &app.drag {
            let ids: Vec<Id> = orig.iter().map(|(id, _)| *id).collect();
            let (xs, ys) = routing::alignment_guides(d, &ids, 0.6);
            let guide_stroke = Stroke::new(
                1.1_f32,
                Color32::from_rgba_unmultiplied(t.amber.r(), t.amber.g(), t.amber.b(), 200),
            );
            for x in xs {
                let sx = view.to_screen(rect, pos2(x, 0.0)).x;
                dashed(
                    &painter,
                    &[pos2(sx, rect.top()), pos2(sx, rect.bottom())],
                    guide_stroke,
                    6.0,
                );
            }
            for y in ys {
                let sy = view.to_screen(rect, pos2(0.0, y)).y;
                dashed(
                    &painter,
                    &[pos2(rect.left(), sy), pos2(rect.right(), sy)],
                    guide_stroke,
                    6.0,
                );
            }
        }

        // Ghost while dragging a new element from the palette.
        if let Some(kind) = app.palette_drag {
            if let Some(p) = pos {
                if rect.contains(p) {
                    let size = kind.default_size() * zoom;
                    let r = Rect::from_center_size(p, size);
                    painter.rect_filled(
                        r,
                        CornerRadius::same(8),
                        Color32::from_rgba_unmultiplied(
                            t.accent.r(),
                            t.accent.g(),
                            t.accent.b(),
                            if t.is_light { 58 } else { 42 },
                        ),
                    );
                    outline(&painter, r, 8.0, Stroke::new(1.6_f32, t.accent_stroke));
                    text_in_rect(
                        ui,
                        &painter,
                        r,
                        kind.label(),
                        12.0,
                        t.text,
                        Align2::CENTER_CENTER,
                        2,
                    );
                }
            }
        }
    }

    // One red exclamation per overlap, never just one per element. Markers are
    // hidden when Precision is off and in clean PNG exports.
    if !export_light && app.precision && !presenting {
        let overlaps = successor_preview
            .map(|preview| preview.overlaps.as_slice())
            .unwrap_or(app.overlaps.as_slice());
        draw_overlap_markers(&painter, rect, view, overlaps);
    }

    // Empty-state hint.
    if d.nodes.is_empty() {
        let hint = Rect::from_center_size(rect.center(), vec2(440.0, 110.0));
        text_in_rect(
            ui,
            &painter,
            Rect::from_min_max(hint.min, pos2(hint.max.x, hint.center().y)),
            "Seu diagrama está vazio",
            18.0,
            t.muted,
            Align2::CENTER_CENTER,
            1,
        );
        if !presenting {
            text_in_rect(
                ui,
                &painter,
                Rect::from_min_max(pos2(hint.min.x, hint.center().y), hint.max),
                "Arraste um elemento da paleta ou dê um clique duplo no quadro",
                12.5,
                t.faint,
                Align2::CENTER_CENTER,
                1,
            );
        }
    }
}

/// Rows of the quick-add menu matching a filter.
pub fn quick_add_matches(filter: &str) -> Vec<NodeKind> {
    let f = filter.trim().to_lowercase();
    let mut out: Vec<NodeKind> = NodeKind::ALL
        .iter()
        .copied()
        .filter(|k| {
            f.is_empty()
                || k.label().to_lowercase().contains(&f)
                || k.short_label().to_lowercase().contains(&f)
                || k.category().to_lowercase().contains(&f)
        })
        .collect();
    out.truncate(8);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_are_bounded_for_extreme_and_non_finite_ranges() {
        assert!(grid_lines(f32::NAN, 100.0).is_empty());
        assert!(grid_lines(0.0, f32::INFINITY).is_empty());
        assert!(grid_lines(0.0, 20.0 * 10_000.0).is_empty());
        assert!(grid_lines(1e38, 1e38).len() <= 1);
        let lines = grid_lines(-50.0, 150.0);
        assert!(lines.len() <= 600);
        assert!(lines.contains(&0.0));
        assert!(lines.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn fit_rejects_non_finite_geometry_and_keeps_a_usable_view() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));
        let bad = Rect::from_min_max(pos2(f32::NAN, 0.0), pos2(100.0, 100.0));
        let mut view = View::default();
        view.fit(rect, bad);
        assert!(view.zoom.is_finite() && view.pan.x.is_finite() && view.pan.y.is_finite());
        view.zoom_around(rect, pos2(500.0, 400.0), f32::NAN);
        assert!(view.zoom.is_finite() && view.zoom >= 0.2 && view.zoom <= 3.0);
    }
}
