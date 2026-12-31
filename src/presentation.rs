// SPDX-License-Identifier: MIT
//! Presentation mode: a read-only, guided tour of the flow with smooth camera
//! transitions, clickable arrows, auto-hiding edge controls and a drawer-style
//! exit animation for the editor chrome.

use crate::app::App;
use crate::canvas::{self, DragState, Tool, View};
use crate::model::{display_name, Diagram, Id, Node, NodeKind};
use crate::ui::*;
use eframe::egui::emath::TSTransform;
use eframe::egui::layers::ShapeIdx;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, Context, CornerRadius, Frame, Id as UiId, Key,
    LayerId, Layout, Margin, Order, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::time::{Duration, Instant};

/// Warning shown every time presentation mode starts.
pub const HINT_TEXT: &str = "Modo apresentação · Pressione ESC para sair";
const TOP_BAR_HEIGHT: f32 = 46.0;
const BOTTOM_BAR_HEIGHT: f32 = 42.0;
/// How close to the window edge the pointer must get to reveal a hidden bar.
const EDGE_ZONE: f32 = 8.0;
/// Extra grace around an open bar so it does not flicker while the pointer moves.
const STAY_ZONE: f32 = 10.0;
const SLIDE_SECONDS: f32 = 0.16;
const HINT_SECONDS: f32 = 6.0;
/// Duration of each drawer leaving through its screen edge.
const ENTRY_DRAWER_SECONDS: f32 = 0.42;
/// All drawers are gone after the last staggered delay plus their slide.
const ENTRY_SECONDS: f32 = 0.50;
/// Delays (seconds) in the order top bar, toolbar, status bar, palette, inspector.
const ENTRY_DELAYS: [f32; 5] = [0.0, 0.03, 0.08, 0.04, 0.06];
const ENTRY_DISTANCES: [f32; 5] = [50.0, 38.0, 27.0, 228.0, 308.0];
const CAMERA_SECONDS: f32 = 0.44;
const ENTRY_CAMERA_SECONDS: f32 = 0.54;
const FOCUS_PULSE_SECONDS: f32 = 0.30;
const NAV_HIT_RADIUS: f32 = 11.0;

/// One of the four visual directions of a flow arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDirection {
    Left,
    Up,
    Right,
    Down,
}

impl NavDirection {
    pub fn from_key(key: Key) -> Option<Self> {
        match key {
            Key::ArrowLeft => Some(Self::Left),
            Key::ArrowUp => Some(Self::Up),
            Key::ArrowRight => Some(Self::Right),
            Key::ArrowDown => Some(Self::Down),
            _ => None,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Left => "esquerda",
            Self::Right => "direita",
            Self::Up => "cima",
            Self::Down => "baixo",
        }
    }
}

/// An adjacent connection that the guided presentation can follow.
#[derive(Clone, Debug)]
pub struct NavChoice {
    pub flow: Id,
    pub other: Id,
    /// Direction to travel from the current element (the arrowhead direction
    /// when moving forward, its opposite when going back to the source).
    pub direction: NavDirection,
    pub forward: bool,
    pub points: Vec<Pos2>,
    pub distance: f32,
}

/// A small keycap drawn beside one adjacent arrow: its arrow icon shows the
/// direction of the key that follows that path (or goes back through it).
#[derive(Clone, Debug)]
pub struct NavBadge {
    pub flow: Id,
    pub direction: NavDirection,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct CameraMove {
    from: View,
    to: View,
    elapsed: f32,
    duration: f32,
}

impl CameraMove {
    fn new(from: View, to: View, duration: f32) -> Self {
        Self {
            from,
            to,
            elapsed: 0.0,
            duration,
        }
    }

    fn advance(&mut self, dt: f32, view: &mut View) -> bool {
        self.elapsed += dt;
        let t = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let eased = ease_in_out_cubic(t);
        view.pan = self.from.pan + (self.to.pan - self.from.pan) * eased;
        view.zoom = self.from.zoom + (self.to.zoom - self.from.zoom) * eased;
        t >= 1.0
    }
}

#[derive(Clone, Debug)]
struct EntryAnimation {
    elapsed: f32,
}

impl EntryAnimation {
    #[cfg(test)]
    fn overall_progress(&self) -> f32 {
        (self.elapsed / ENTRY_SECONDS).clamp(0.0, 1.0)
    }

    /// Translation applied to each editor drawer (top bar, toolbar, status,
    /// palette, inspector) in this frame.
    fn offsets(&self) -> [Vec2; 5] {
        let mut offsets = [Vec2::ZERO; 5];
        for (index, offset) in offsets.iter_mut().enumerate() {
            let local =
                ((self.elapsed - ENTRY_DELAYS[index]) / ENTRY_DRAWER_SECONDS).clamp(0.0, 1.0);
            let eased = ease_in_out_cubic(local);
            let distance = ENTRY_DISTANCES[index] * eased;
            *offset = match index {
                0 | 1 => vec2(0.0, -distance),
                2 => vec2(0.0, distance),
                3 => vec2(-distance, 0.0),
                _ => vec2(distance, 0.0),
            };
        }
        offsets
    }
}

/// Transient UI state while presentation mode is active.
#[derive(Clone, Debug)]
pub struct Presentation {
    pub top_reveal: f32,
    pub bottom_reveal: f32,
    pub top_open: bool,
    pub bottom_open: bool,
    pub hint_started: Option<Instant>,
    /// Screen rectangles of the open edge bars, used by tests and hit checks.
    pub top_bar: Rect,
    pub bottom_bar: Rect,
    pub exit_button: Rect,
    pub fit_button: Rect,
    /// Entry animation in progress; `None` means the editor chrome is gone.
    entering: Option<EntryAnimation>,
    /// Element currently highlighted by the guided tour.
    pub focus: Option<Id>,
    /// Elements visited before the current one, used as the ← fallback.
    pub history: Vec<Id>,
    /// Smooth camera movement currently being interpolated.
    pub camera: Option<CameraMove>,
    /// Seconds since the focus changed, for the highlight's entrance pulse.
    pub focus_pulse: f32,
    /// Connection under the pointer, if it is a valid guided choice.
    pub nav_hover: Option<Id>,
    /// Flow pressed on the canvas, resolved on release when it was a click.
    pub nav_press: Option<(Id, Pos2)>,
    pub nav_dock: Rect,
    pub nav_prev_button: Rect,
    pub nav_next_button: Rect,
    /// Current screen rectangles of the direction keycaps, used by hit tests.
    pub nav_badges: Vec<NavBadge>,
    /// Screen outline around the focused symbol and its legend.
    pub focus_outline: Rect,
    /// Screen bounds of the wrapped legend text below the focused symbol.
    pub focus_legend: Rect,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            top_reveal: 0.0,
            bottom_reveal: 0.0,
            top_open: false,
            bottom_open: false,
            hint_started: None,
            top_bar: Rect::NOTHING,
            bottom_bar: Rect::NOTHING,
            exit_button: Rect::NOTHING,
            fit_button: Rect::NOTHING,
            entering: None,
            focus: None,
            history: Vec::new(),
            camera: None,
            focus_pulse: FOCUS_PULSE_SECONDS,
            nav_hover: None,
            nav_press: None,
            nav_dock: Rect::NOTHING,
            nav_prev_button: Rect::NOTHING,
            nav_next_button: Rect::NOTHING,
            nav_badges: Vec::new(),
            focus_outline: Rect::NOTHING,
            focus_legend: Rect::NOTHING,
        }
    }
}

impl Presentation {
    pub(crate) fn starting() -> Self {
        Self {
            hint_started: Some(Instant::now()),
            entering: Some(EntryAnimation { elapsed: 0.0 }),
            ..Self::default()
        }
    }

    /// Presentation shown by an unattended capture: already in place, with no
    /// entry animation, so the screenshot is deterministic.
    pub(crate) fn starting_capture() -> Self {
        Self {
            hint_started: Some(Instant::now()),
            ..Self::default()
        }
    }

    pub fn hint_active(&self) -> bool {
        self.hint_started
            .is_some_and(|start| start.elapsed().as_secs_f32() < HINT_SECONDS)
    }

    pub fn is_entering(&self) -> bool {
        self.entering.is_some()
    }

    #[cfg(test)]
    pub fn entry_progress(&self) -> f32 {
        self.entering
            .as_ref()
            .map_or(1.0, EntryAnimation::overall_progress)
    }

    pub fn is_animating(&self) -> bool {
        let top_target = if self.top_open { 1.0 } else { 0.0 };
        let bottom_target = if self.bottom_open { 1.0 } else { 0.0 };
        self.entering.is_some()
            || self.camera.is_some()
            || (self.focus.is_some() && self.focus_pulse < FOCUS_PULSE_SECONDS)
            || (self.top_reveal - top_target).abs() > f32::EPSILON
            || (self.bottom_reveal - bottom_target).abs() > f32::EPSILON
    }

    fn advance(&mut self, dt: f32, view: &mut View) -> bool {
        if let Some(entry) = &mut self.entering {
            entry.elapsed = (entry.elapsed + dt).min(ENTRY_SECONDS);
            if entry.elapsed >= ENTRY_SECONDS {
                self.entering = None;
            }
        }
        let mut camera_done = false;
        if let Some(camera) = &mut self.camera {
            camera_done = camera.advance(dt, view);
        }
        if camera_done {
            self.camera = None;
        }
        if self.focus.is_some() {
            self.focus_pulse = (self.focus_pulse + dt).min(FOCUS_PULSE_SECONDS);
        }
        self.is_animating()
    }
}

fn ease_out(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    1.0 - (1.0 - value).powi(3)
}

fn ease_in_out_cubic(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value < 0.5 {
        4.0 * value * value * value
    } else {
        1.0 - (-2.0 * value + 2.0).powi(3) * 0.5
    }
}

fn move_towards(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

fn is_tour_node(node: &crate::model::Node) -> bool {
    node.kind != NodeKind::TextNote
}

fn direction_of(delta: Vec2) -> Option<NavDirection> {
    if delta.x.abs() >= delta.y.abs() {
        if delta.x > 0.0 {
            Some(NavDirection::Right)
        } else if delta.x < 0.0 {
            Some(NavDirection::Left)
        } else {
            None
        }
    } else if delta.y > 0.0 {
        Some(NavDirection::Down)
    } else if delta.y < 0.0 {
        Some(NavDirection::Up)
    } else {
        None
    }
}

/// The arrowhead direction of a route. The final segment is the one entering
/// the destination, so it is the visual direction a person follows with the
/// keyboard (for a loop-back that enters a node from below, that is ↑).
fn flow_arrow_direction(
    diagram: &Diagram,
    flow: &crate::model::Flow,
    points: &[Pos2],
) -> Option<NavDirection> {
    for pair in points.windows(2).rev() {
        let delta = pair[1] - pair[0];
        if delta.length() > 4.0 {
            if let Some(direction) = direction_of(delta) {
                return Some(direction);
            }
        }
    }
    let from = diagram.node(flow.from)?.center();
    let to = diagram.node(flow.to)?.center();
    direction_of(to - from)
}

/// The first element of a guided tour: a start event when there is one, then a
/// root with no incoming flow, then the top-left element of the diagram.
pub(crate) fn start_node(diagram: &Diagram) -> Option<Id> {
    let mut nodes: Vec<&crate::model::Node> = diagram
        .nodes
        .iter()
        .filter(|node| is_tour_node(node))
        .collect();
    if nodes.is_empty() {
        return None;
    }
    nodes.sort_by(|a, b| {
        a.y.total_cmp(&b.y)
            .then_with(|| a.x.total_cmp(&b.x))
            .then_with(|| a.id.cmp(&b.id))
    });
    if let Some(start) = nodes.iter().find(|node| node.kind == NodeKind::StartEvent) {
        return Some(start.id);
    }
    let roots: Vec<Id> = nodes
        .iter()
        .filter(|node| !diagram.flows.iter().any(|flow| flow.to == node.id))
        .map(|node| node.id)
        .collect();
    if let Some(first) = nodes.iter().find(|node| roots.contains(&node.id)) {
        return Some(first.id);
    }
    nodes.first().map(|node| node.id)
}

/// Adjacent arrows at the focused element in both directions: outgoing flows
/// advance to their target, incoming flows go back to their source.
pub fn nav_choices(diagram: &Diagram, current: Id) -> Vec<NavChoice> {
    let Some(here) = diagram.node(current) else {
        return Vec::new();
    };
    let mut choices = Vec::new();
    for flow in &diagram.flows {
        let other = if flow.from == current && flow.to != current {
            flow.to
        } else if flow.to == current && flow.from != current {
            flow.from
        } else {
            continue;
        };
        let Some(node) = diagram.node(other) else {
            continue;
        };
        if !is_tour_node(node) {
            continue;
        }
        let points = diagram.flow_points(flow);
        let Some(arrow) = flow_arrow_direction(diagram, flow, &points) else {
            continue;
        };
        let forward = flow.from == current;
        choices.push(NavChoice {
            flow: flow.id,
            other,
            direction: if forward { arrow } else { arrow.opposite() },
            forward,
            points,
            distance: (node.center() - here.center()).length(),
        });
    }
    choices
}

fn forward_rank(direction: NavDirection) -> u8 {
    match direction {
        NavDirection::Right => 0,
        NavDirection::Down => 1,
        NavDirection::Up => 2,
        NavDirection::Left => 3,
    }
}

/// Flows selected by a keyboard direction. → always tries a forward path and
/// ← always tries a path back; ↑/↓ require a matching path and never fall back
/// to an unrelated branch. If two arrows share a direction, the nearest one is
/// followed and clicking either arrow picks the exact branch.
fn candidate_flows(choices: &[NavChoice], key: NavDirection) -> Vec<Id> {
    let mut forward: Vec<&NavChoice> = choices.iter().filter(|c| c.forward).collect();
    let mut backward: Vec<&NavChoice> = choices.iter().filter(|c| !c.forward).collect();
    forward.sort_by(|a, b| {
        forward_rank(a.direction)
            .cmp(&forward_rank(b.direction))
            .then_with(|| a.distance.total_cmp(&b.distance))
            .then_with(|| a.flow.cmp(&b.flow))
    });
    backward.sort_by(|a, b| {
        a.distance
            .total_cmp(&b.distance)
            .then_with(|| a.flow.cmp(&b.flow))
    });
    let chosen: Vec<&NavChoice> = match key {
        NavDirection::Right => {
            let right: Vec<&NavChoice> = forward
                .iter()
                .copied()
                .filter(|c| c.direction == NavDirection::Right)
                .collect();
            if right.is_empty() {
                forward
            } else {
                right
            }
        }
        NavDirection::Left => {
            let back: Vec<&NavChoice> = backward
                .iter()
                .copied()
                .filter(|c| c.direction == NavDirection::Left)
                .collect();
            if !back.is_empty() {
                back
            } else {
                // A flow can also end pointing left when its return route has
                // a custom layout. If there is no left-hand way back, ← may
                // still follow that outgoing left arrow.
                forward
                    .iter()
                    .copied()
                    .filter(|c| c.direction == NavDirection::Left)
                    .collect()
            }
        }
        NavDirection::Up | NavDirection::Down => {
            let forward_match: Vec<&NavChoice> = forward
                .iter()
                .copied()
                .filter(|c| c.direction == key)
                .collect();
            if !forward_match.is_empty() {
                forward_match
            } else {
                backward
                    .iter()
                    .copied()
                    .filter(|c| c.direction == key)
                    .collect()
            }
        }
    };
    chosen.into_iter().map(|choice| choice.flow).collect()
}

fn point_segment_distance(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let length_sq = ab.length_sq();
    if length_sq <= f32::EPSILON {
        return (point - a).length();
    }
    let t = ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0);
    (point - (a + ab * t)).length()
}

/// Screen-space hit test over every adjacent arrow's whole route (plus the
/// arrowhead), so a click is forgiving without making unrelated arrows active.
pub fn hit_nav_choice(choices: &[NavChoice], view: View, rect: Rect, pointer: Pos2) -> Option<Id> {
    let mut best: Option<(f32, Id)> = None;
    for choice in choices {
        let screen: Vec<Pos2> = choice
            .points
            .iter()
            .map(|point| view.to_screen(rect, *point))
            .collect();
        let mut distance = f32::INFINITY;
        for pair in screen.windows(2) {
            distance = distance.min(point_segment_distance(pointer, pair[0], pair[1]));
        }
        if let Some(last) = screen.last() {
            distance = distance.min((pointer - *last).length() - 2.0);
        }
        if distance <= NAV_HIT_RADIUS && best.is_none_or(|(current, _)| distance < current) {
            best = Some((distance, choice.flow));
        }
    }
    best.map(|(_, flow)| flow)
}

fn point_along_polyline(points: &[Pos2], distance: f32) -> Option<(Pos2, Vec2)> {
    let mut remaining = distance.max(0.0);
    for pair in points.windows(2) {
        let delta = pair[1] - pair[0];
        let length = delta.length();
        if length < 0.01 {
            continue;
        }
        let tangent = delta / length;
        if remaining <= length {
            return Some((pair[0] + tangent * remaining, tangent));
        }
        remaining -= length;
    }
    points.windows(2).rev().find_map(|pair| {
        let delta = pair[1] - pair[0];
        (delta.length() > 0.01).then_some((pair[1], delta.normalized()))
    })
}

/// Gives every adjacent arrow a small keycap near the focused element. Forward
/// choices are badged near their departure; incoming choices (ways back) near
/// the arrowhead at the current element. Candidate positions avoid nodes and
/// already placed keycaps, so branching arrows do not hide each other.
pub fn layout_nav_badges(
    choices: &[NavChoice],
    diagram: &Diagram,
    view: View,
    rect: Rect,
    avoid: Option<Rect>,
) -> Vec<NavBadge> {
    let badge_size = vec2(30.0, 24.0);
    let mut node_rects: Vec<Rect> = Vec::new();
    for node in &diagram.nodes {
        let symbol = canvas::screen_rect(view, rect, node.rect());
        node_rects.push(symbol.expand(2.0));
        if node.kind.is_event() || node.kind.is_gateway() {
            // The legend is part of the element for legibility purposes:
            // keycaps must never be placed over its name.
            let half_width = if node.kind.is_event() {
                80.0 * view.zoom
            } else {
                85.0 * view.zoom
            };
            node_rects.push(Rect::from_min_max(
                pos2(
                    symbol.center().x - half_width,
                    symbol.bottom() + 4.0 * view.zoom,
                ),
                pos2(
                    symbol.center().x + half_width,
                    symbol.bottom() + 44.0 * view.zoom,
                ),
            ));
        }
    }
    let mut placed: Vec<Rect> = Vec::new();
    let mut badges = Vec::new();
    for choice in choices {
        let mut screen: Vec<Pos2> = choice
            .points
            .iter()
            .map(|point| view.to_screen(rect, *point))
            .collect();
        if !choice.forward {
            screen.reverse();
        }
        if screen.len() < 2 {
            continue;
        }
        let mut found: Option<Rect> = None;
        let mut fallback: Option<Rect> = None;
        'search: for distance in [30.0_f32, 46.0, 64.0, 22.0, 82.0, 100.0, 124.0, 150.0] {
            let Some((anchor, tangent)) = point_along_polyline(&screen, distance) else {
                continue;
            };
            let perpendicular = vec2(-tangent.y, tangent.x);
            for (side, offset) in [
                (1.0_f32, 20.0_f32),
                (1.0, 31.0),
                (-1.0, 20.0),
                (-1.0, 31.0),
                (1.0, 42.0),
                (-1.0, 42.0),
            ] {
                let candidate =
                    Rect::from_center_size(anchor + perpendicular * (offset * side), badge_size);
                if fallback.is_none() {
                    fallback = Some(candidate);
                }
                if !rect.shrink2(vec2(18.0, 15.0)).contains(candidate.center()) {
                    continue;
                }
                if node_rects.iter().any(|node| node.intersects(candidate)) {
                    continue;
                }
                if avoid.is_some_and(|outline| outline.expand(3.0).intersects(candidate)) {
                    continue;
                }
                if placed
                    .iter()
                    .any(|other| other.expand(4.0).intersects(candidate))
                {
                    continue;
                }
                found = Some(candidate);
                break 'search;
            }
        }
        let badge_rect = found
            .or(fallback)
            .unwrap_or_else(|| Rect::from_center_size(screen[0], badge_size));
        placed.push(badge_rect);
        badges.push(NavBadge {
            flow: choice.flow,
            direction: choice.direction,
            rect: badge_rect,
        });
    }
    badges
}

/// Bounds of the wrapped legend text drawn below an event or gateway. It
/// mirrors the font, width and row limit used by `draw_node`, so the focus
/// outline hugs the real text (one or two lines) width and height instead of a
/// guessed fixed padding.
pub fn node_legend_rect(ui: &Ui, node: &Node, screen: Rect, zoom: f32) -> Option<Rect> {
    if !node.kind.is_event() && !node.kind.is_gateway() {
        return None;
    }
    let half_width = if node.kind.is_event() {
        80.0 * zoom
    } else {
        85.0 * zoom
    };
    let label_rect = Rect::from_min_max(
        pos2(screen.center().x - half_width, screen.bottom() + 5.0 * zoom),
        pos2(
            screen.center().x + half_width,
            screen.bottom() + 44.0 * zoom,
        ),
    );
    let label = if node.name.trim().is_empty() {
        node.kind.label()
    } else {
        &node.name
    };
    let font_size = (11.5 * zoom).clamp(8.0, 13.0);
    let mut job = egui::text::LayoutJob::simple(
        label.to_string(),
        egui::FontId::proportional(font_size),
        Color32::WHITE,
        (label_rect.width() - 6.0).max(10.0),
    );
    job.wrap.max_rows = 2;
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let size = galley.size();
    Some(Rect::from_min_size(
        pos2(screen.center().x - size.x * 0.5, label_rect.top() + 3.0),
        size,
    ))
}

/// Outline that encloses both the symbol and the measured legend below
/// events and gateways. Tasks carry their name inside the symbol already.
pub fn focus_ring(
    node: &Node,
    view: View,
    rect: Rect,
    focus_pulse: f32,
    legend: Option<Rect>,
) -> Rect {
    let sr = canvas::screen_rect(view, rect, node.rect());
    let pulse = ease_out((focus_pulse / FOCUS_PULSE_SECONDS).clamp(0.0, 1.0));
    let mut bounds = sr;
    if let Some(legend) = legend {
        bounds = bounds.union(legend.expand(2.0));
    }
    let spread = 4.0 + (1.0 - pulse) * 9.0;
    Rect::from_center_size(
        bounds.center(),
        bounds.size() + vec2(spread * 2.0, spread * 2.0),
    )
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * alpha.clamp(0.0, 1.0)).round() as u8,
    )
}

impl App {
    /// Starts the unattended presentation capture with the tour already on its
    /// first element and no entry animation, so the PNG is deterministic.
    pub(crate) fn start_presentation_capture(&mut self) {
        self.presenting = true;
        self.presentation = Presentation::starting_capture();
        self.presentation.focus = start_node(&self.docs[self.active].diagram);
        self.presentation.focus_pulse = FOCUS_PULSE_SECONDS;
        self.needs_fit = true;
    }

    /// Hides the editor chrome and makes the canvas a read-only presentation view.
    pub fn enter_presentation(&mut self, ctx: &Context) {
        if self.presenting || self.image_export.is_some() || self.shot.is_some() {
            return;
        }
        // An unfinished drag is rolled back so nothing changes on the way in.
        if let Some(DragState::Move { snapshot, .. } | DragState::FlowSegment { snapshot, .. }) =
            self.drag.take()
        {
            self.docs[self.active].diagram = snapshot;
        }
        self.drag = None;
        self.presenting = true;
        self.presentation = Presentation::starting();
        let window = ctx.screen_rect();
        let diagram = &self.docs[self.active].diagram;
        self.presentation.focus = start_node(diagram);
        self.presentation.focus_pulse = 0.0;
        let target = View::fitted_presentation(window, diagram.bounds());
        self.presentation.camera = Some(CameraMove::new(self.view, target, ENTRY_CAMERA_SECONDS));
        self.needs_fit = false;
        self.tool = Tool::Select;
        self.connect_from = None;
        self.selection.clear();
        self.selected_flow = None;
        self.hover_node = None;
        self.quick_add = None;
        self.quick_next = None;
        self.quick_next_rect = Rect::NOTHING;
        self.rename = None;
        self.palette_drag = None;
        self.palette_drop_active = false;
        self.last_canvas_click = None;
        self.close_prompt = None;
        self.exit_prompt = false;
        self.show_help = false;
        self.show_about = false;
        ctx.memory_mut(|memory| memory.close_popup());
        ctx.request_repaint();
    }

    /// Returns to the editor without touching the diagram, history or selection of tools.
    pub fn exit_presentation(&mut self) {
        if !self.presenting {
            return;
        }
        self.presenting = false;
        self.presentation = Presentation::default();
        self.drag = None;
        self.hover_node = None;
        self.last_canvas_click = None;
        self.needs_fit = true;
    }

    /// One frame of presentation mode: the diagram, its guided navigation and
    /// the edge controls. The first frames animate the editor chrome away.
    pub fn presentation_frame(&mut self, ctx: &Context) {
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        self.presentation.advance(dt, &mut self.view);
        if self.presentation.is_entering() {
            self.presentation_entry_frame(ctx);
            ctx.request_repaint();
            if self.autosave && self.docs.iter().any(|d| d.dirty) {
                ctx.request_repaint_after(Duration::from_secs(4));
            }
            self.screenshot_tick(ctx);
            return;
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| canvas::show(self, ui));
        // An unattended window may still be settling to the final screen size on
        // its first frames; fitting too early would crop the bottom of the diagram.
        let settled = self.shot.as_ref().is_none_or(|shot| shot.frames >= 4);
        if self.needs_fit && settled && self.canvas_rect.width() > 60.0 {
            self.fit_presentation();
        }
        self.presentation_chrome(ctx);
        if self.presentation.is_animating() {
            ctx.request_repaint();
        }
        if self.presentation.hint_active() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if self.autosave && self.docs.iter().any(|d| d.dirty) {
            // Editing is blocked here, but a document that arrived unsaved still
            // gets the periodic recovery copy while the presentation stays open.
            ctx.request_repaint_after(Duration::from_secs(4));
        }
        self.screenshot_tick(ctx);
    }

    /// Draws the presentation canvas underneath the editor chrome and lets
    /// each panel leave through its own screen edge, like a drawer closing.
    fn presentation_entry_frame(&mut self, ctx: &Context) {
        let window = ctx.screen_rect();
        // A foreground shield keeps clicks from reaching the panels while
        // they are moving out. The presentation itself is already read-only.
        egui::Area::new(UiId::new("presentation_entry_shield"))
            .order(Order::Foreground)
            .fixed_pos(window.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.allocate_exact_size(window.size(), Sense::click_and_drag());
            });

        // Panels are painted in the normal background layer, so this full
        // screen canvas must be added first and directly to that layer.
        let mut underlay = Ui::new(
            ctx.clone(),
            UiId::new("presentation_underlay"),
            egui::UiBuilder::new()
                .max_rect(window)
                .layer_id(LayerId::background()),
        );
        underlay.set_clip_rect(window);
        canvas::show(self, &mut underlay);

        let background_shapes = |ctx: &Context| {
            ctx.graphics(|graphics| {
                graphics
                    .get(LayerId::background())
                    .map_or(0, |list| list.all_entries().len())
            })
        };
        let mut ranges = [(0usize, 0usize); 5];
        let mut start = background_shapes(ctx);
        self.top_bar(ctx);
        ranges[0] = (start, background_shapes(ctx));
        start = ranges[0].1;
        self.toolbar(ctx);
        ranges[1] = (start, background_shapes(ctx));
        start = ranges[1].1;
        self.status_bar(ctx);
        ranges[2] = (start, background_shapes(ctx));
        start = ranges[2].1;
        self.left_panel(ctx);
        ranges[3] = (start, background_shapes(ctx));
        start = ranges[3].1;
        self.right_panel(ctx);
        ranges[4] = (start, background_shapes(ctx));

        let offsets = self
            .presentation
            .entering
            .as_ref()
            .map(EntryAnimation::offsets)
            .unwrap_or([Vec2::ZERO; 5]);
        ctx.graphics_mut(|graphics| {
            if let Some(list) = graphics.get_mut(LayerId::background()) {
                for (index, (start, end)) in ranges.into_iter().enumerate() {
                    if end > start {
                        list.transform_range(
                            ShapeIdx(start),
                            ShapeIdx(end),
                            TSTransform::from_translation(offsets[index]),
                        );
                    }
                }
            }
        });
    }

    pub(crate) fn fit_presentation_animated(&mut self) {
        if self.canvas_rect.width() <= 60.0 {
            return;
        }
        let bounds = self.docs[self.active].diagram.bounds();
        let target = View::fitted_presentation(self.canvas_rect, bounds);
        self.presentation.camera = Some(CameraMove::new(self.view, target, CAMERA_SECONDS));
        self.needs_fit = false;
    }

    pub(crate) fn stop_presentation_camera(&mut self) {
        self.presentation.camera = None;
    }

    /// Destination view for a highlighted element: centred in the free area
    /// above the navigation dock, keeping a comfortable zoom level.
    fn presentation_focus_view(&self, id: Id) -> Option<View> {
        let node = self.docs[self.active].diagram.node(id)?;
        let rect = self.canvas_rect;
        if rect.width() <= 60.0 || rect.height() <= 60.0 {
            return None;
        }
        let usable = Rect::from_min_max(
            pos2(rect.left() + 70.0, rect.top() + 68.0),
            pos2(
                (rect.right() - 70.0).max(rect.left() + 140.0),
                (rect.bottom() - 104.0).max(rect.top() + 180.0),
            ),
        );
        let zoom = if self.view.zoom < 1.0 {
            1.05
        } else if self.view.zoom > 1.55 {
            1.45
        } else {
            self.view.zoom
        };
        let pan = usable.center() - rect.min - node.center().to_vec2() * zoom;
        Some(View { pan, zoom })
    }

    fn presentation_goto(&mut self, target: Id, push_history: bool) {
        let current = self.presentation.focus;
        if current == Some(target) || self.docs[self.active].diagram.node(target).is_none() {
            return;
        }
        let target_view = self.presentation_focus_view(target);
        if push_history {
            if let Some(current) = current {
                self.presentation.history.push(current);
                if self.presentation.history.len() > 512 {
                    self.presentation.history.remove(0);
                }
            }
        }
        self.presentation.focus = Some(target);
        self.presentation.focus_pulse = 0.0;
        self.presentation.nav_hover = None;
        self.presentation.nav_press = None;
        self.presentation.camera = target_view
            .map(|view| {
                let moved = (view.pan - self.view.pan).length() > 0.05
                    || (view.zoom - self.view.zoom).abs() > 0.0001;
                (moved, view)
            })
            .and_then(|(moved, view)| {
                moved.then_some(CameraMove::new(self.view, view, CAMERA_SECONDS))
            });
    }

    /// Follows one keyboard direction from the focused element. → advances,
    /// ← goes back, and ↑/↓ only act when an adjacent path visually matches.
    pub(crate) fn presentation_key(&mut self, key: NavDirection) {
        if self.presentation.is_entering() {
            return;
        }
        let Some(current) = self.presentation.focus else {
            return;
        };
        let choices = nav_choices(&self.docs[self.active].diagram, current);
        let candidates = candidate_flows(&choices, key);
        if candidates.is_empty() {
            if key == NavDirection::Left {
                let mut previous = None;
                while let Some(candidate) = self.presentation.history.pop() {
                    if candidate != current
                        && self.docs[self.active].diagram.node(candidate).is_some()
                    {
                        previous = Some(candidate);
                        break;
                    }
                }
                if let Some(previous) = previous {
                    self.presentation_goto(previous, false);
                }
            }
            return;
        }
        let flow_id = candidates[0];
        let Some(target) = choices
            .iter()
            .find(|choice| choice.flow == flow_id)
            .map(|choice| choice.other)
        else {
            return;
        };
        self.presentation_goto(target, true);
    }

    /// Activates an arrow clicked on the diagram, exact branch included.
    pub(crate) fn presentation_activate_flow(&mut self, flow_id: Id) {
        let Some(current) = self.presentation.focus else {
            return;
        };
        let choices = nav_choices(&self.docs[self.active].diagram, current);
        if let Some(choice) = choices.iter().find(|choice| choice.flow == flow_id) {
            let target = choice.other;
            self.presentation_goto(target, true);
            self.presentation.nav_press = None;
        }
    }

    fn presentation_chrome(&mut self, ctx: &Context) {
        let window = ctx.screen_rect();
        // Unattended captures must not depend on where the system pointer
        // happens to be resting, so edge bars stay closed in that mode.
        let pointer = if self.shot.is_some() {
            None
        } else {
            ctx.input(|i| i.pointer.latest_pos())
                .filter(|p| window.expand(0.5).contains(*p))
        };
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        let (top_open, bottom_open, top_reveal, bottom_reveal) = {
            let state = &mut self.presentation;
            let top_zone = if state.top_open {
                TOP_BAR_HEIGHT + STAY_ZONE
            } else {
                EDGE_ZONE
            };
            let bottom_zone = if state.bottom_open {
                BOTTOM_BAR_HEIGHT + STAY_ZONE
            } else {
                EDGE_ZONE
            };
            state.top_open = pointer.is_some_and(|p| p.y <= window.top() + top_zone);
            state.bottom_open = pointer.is_some_and(|p| p.y >= window.bottom() - bottom_zone);
            let step = dt / SLIDE_SECONDS;
            state.top_reveal = move_towards(
                state.top_reveal,
                if state.top_open { 1.0 } else { 0.0 },
                step,
            );
            state.bottom_reveal = move_towards(
                state.bottom_reveal,
                if state.bottom_open { 1.0 } else { 0.0 },
                step,
            );
            (
                state.top_open,
                state.bottom_open,
                state.top_reveal,
                state.bottom_reveal,
            )
        };
        let t = palette(ctx);
        let mut leave = false;
        let mut fit = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut zoom_100 = false;
        let mut exit_button = Rect::NOTHING;
        let mut fit_button = Rect::NOTHING;
        // Do not let a bar that is still mostly off-screen receive clicks.
        let top_interactive = top_open && top_reveal > 0.5;
        let bottom_interactive = bottom_open && bottom_reveal > 0.5;
        let mut nav_previous = false;
        let mut nav_next = false;
        if bottom_reveal < 0.05 {
            self.presentation_dock(ctx, window, &t, &mut nav_previous, &mut nav_next);
        } else {
            self.presentation.nav_dock = Rect::NOTHING;
            self.presentation.nav_prev_button = Rect::NOTHING;
            self.presentation.nav_next_button = Rect::NOTHING;
        }

        if top_reveal > 0.001 {
            let name = self.docs[self.active].title();
            let y = window.top() - TOP_BAR_HEIGHT + TOP_BAR_HEIGHT * ease_out(top_reveal);
            egui::Area::new(UiId::new("presentation_top_bar"))
                .order(Order::Foreground)
                .fixed_pos(pos2(window.left(), y))
                .constrain(false)
                .interactable(top_interactive)
                .show(ctx, |ui| {
                    ui.set_width(window.width());
                    Frame {
                        fill: t.panel,
                        stroke: Stroke::new(1.0_f32, t.border),
                        inner_margin: Margin::symmetric(14, 0),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.set_width((window.width() - 28.0).max(0.0));
                        ui.set_height(TOP_BAR_HEIGHT - 2.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(
                                RichText::new("MODO APRESENTAÇÃO")
                                    .size(10.5)
                                    .color(t.accent_text)
                                    .strong(),
                            );
                            ui.add_space(8.0);
                            ui.label(RichText::new("·").size(11.0).color(t.faint));
                            ui.add_space(8.0);
                            ui.label(RichText::new(&name).size(13.0).color(t.text).strong());
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                let exit = ui
                                    .add_enabled(
                                        top_interactive,
                                        Button::new(
                                            RichText::new("Sair da apresentação  ·  ESC")
                                                .size(12.5)
                                                .color(t.on_accent)
                                                .strong(),
                                        )
                                        .fill(t.accent)
                                        .stroke(Stroke::new(1.0_f32, t.accent_stroke))
                                        .corner_radius(7)
                                        .min_size(vec2(0.0, 30.0)),
                                    )
                                    .on_hover_text("Voltar ao editor (ESC)");
                                if exit.clicked() {
                                    leave = true;
                                }
                                if top_interactive {
                                    exit_button = exit.rect;
                                }
                                ui.add_space(10.0);
                                ui.label(RichText::new("ESC para sair").size(11.0).color(t.faint));
                            });
                        });
                    });
                });
        }

        if bottom_reveal > 0.001 {
            let y = window.bottom() - BOTTOM_BAR_HEIGHT * ease_out(bottom_reveal);
            egui::Area::new(UiId::new("presentation_bottom_bar"))
                .order(Order::Foreground)
                .fixed_pos(pos2(window.left(), y))
                .constrain(false)
                .interactable(bottom_interactive)
                .show(ctx, |ui| {
                    ui.set_width(window.width());
                    Frame {
                        fill: t.panel,
                        stroke: Stroke::new(1.0_f32, t.border),
                        inner_margin: Margin::symmetric(14, 0),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.set_width((window.width() - 28.0).max(0.0));
                        ui.set_height(BOTTOM_BAR_HEIGHT - 2.0);
                        ui.horizontal_centered(|ui| {
                            if ui
                                .add_enabled(
                                    bottom_interactive,
                                    Button::new(RichText::new("−").size(15.0)).frame(false),
                                )
                                .on_hover_text("Menos zoom (Ctrl+-)")
                                .clicked()
                            {
                                zoom_out = true;
                            }
                            if ui
                                .add_enabled(
                                    bottom_interactive,
                                    Button::new(
                                        RichText::new(format!("{:.0}%", self.view.zoom * 100.0))
                                            .size(12.0)
                                            .color(t.text),
                                    )
                                    .frame(false)
                                    .min_size(vec2(48.0, 22.0)),
                                )
                                .on_hover_text("Tamanho real (100%)")
                                .clicked()
                            {
                                zoom_100 = true;
                            }
                            if ui
                                .add_enabled(
                                    bottom_interactive,
                                    Button::new(RichText::new("+").size(15.0)).frame(false),
                                )
                                .on_hover_text("Mais zoom (Ctrl+=)")
                                .clicked()
                            {
                                zoom_in = true;
                            }
                            ui.separator();
                            let fit_btn = ui
                                .add_enabled(
                                    bottom_interactive,
                                    Button::new(RichText::new("Ajustar à tela").size(12.0))
                                        .frame(false),
                                )
                                .on_hover_text("Encaixar o diagrama na tela (Ctrl+0)");
                            if fit_btn.clicked() {
                                fit = true;
                            }
                            if bottom_interactive {
                                fit_button = fit_btn.rect;
                            }
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(
                                        "Arraste para mover · roda do mouse rola · Ctrl+roda dá zoom",
                                    )
                                    .size(11.0)
                                    .color(t.faint),
                                );
                            });
                        });
                    });
                });
        }

        if self.presentation.hint_active() {
            let elapsed = self
                .presentation
                .hint_started
                .map(|start| start.elapsed().as_secs_f32())
                .unwrap_or(HINT_SECONDS);
            let fade = ((HINT_SECONDS - elapsed) / 0.45).clamp(0.0, 1.0);
            let y = 14.0 + TOP_BAR_HEIGHT * ease_out(top_reveal);
            let fill = with_alpha(t.overlay_bg, fade);
            let border = with_alpha(t.accent_stroke, fade * 0.8);
            let text_color = with_alpha(t.text, fade);
            let accent_color = with_alpha(t.accent_text, fade);
            let key_fill = with_alpha(t.accent, fade * 0.18);
            egui::Area::new(UiId::new("presentation_hint"))
                .order(Order::Foreground)
                .interactable(false)
                .anchor(Align2::CENTER_TOP, [0.0, y])
                .show(ctx, |ui| {
                    Frame {
                        fill,
                        stroke: Stroke::new(1.0_f32, border),
                        corner_radius: CornerRadius::same(22),
                        inner_margin: Margin::symmetric(16, 8),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        let hint = ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Modo apresentação")
                                    .size(12.5)
                                    .color(accent_color)
                                    .strong(),
                            );
                            ui.label(RichText::new("·").size(12.0).color(text_color));
                            ui.label(RichText::new("Pressione").size(12.5).color(text_color));
                            Frame {
                                fill: key_fill,
                                corner_radius: CornerRadius::same(5),
                                inner_margin: Margin::symmetric(7, 2),
                                ..Default::default()
                            }
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("ESC").size(11.5).color(accent_color).strong(),
                                );
                            });
                            ui.label(RichText::new("para sair").size(12.5).color(text_color));
                        });
                        hint.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, HINT_TEXT)
                        });
                    });
                });
        }
        self.presentation_nav_tooltip(ctx, window, &t);

        let top_rect = if top_interactive {
            Rect::from_min_size(window.min, vec2(window.width(), TOP_BAR_HEIGHT))
        } else {
            Rect::NOTHING
        };
        let bottom_rect = if bottom_interactive {
            Rect::from_min_max(
                pos2(window.left(), window.bottom() - BOTTOM_BAR_HEIGHT),
                window.max,
            )
        } else {
            Rect::NOTHING
        };
        let state = &mut self.presentation;
        state.top_bar = top_rect;
        state.bottom_bar = bottom_rect;
        state.exit_button = exit_button;
        state.fit_button = fit_button;

        if leave {
            self.exit_presentation();
            return;
        }
        if nav_previous {
            self.presentation_key(NavDirection::Left);
        }
        if nav_next {
            self.presentation_key(NavDirection::Right);
        }
        if fit {
            self.fit_presentation_animated();
        }
        if zoom_in {
            self.stop_presentation_camera();
            self.zoom_by(1.2);
        }
        if zoom_out {
            self.stop_presentation_camera();
            self.zoom_by(1.0 / 1.2);
        }
        if zoom_100 {
            self.stop_presentation_camera();
            self.zoom_100();
        }
    }

    /// Discreet always-available tour controls: previous/next arrows, the
    /// focused element's name and the keys that match the available paths.
    fn presentation_dock(
        &mut self,
        ctx: &Context,
        window: Rect,
        t: &Palette,
        previous_clicked: &mut bool,
        next_clicked: &mut bool,
    ) {
        let Some(focus) = self.presentation.focus else {
            self.presentation.nav_dock = Rect::NOTHING;
            self.presentation.nav_prev_button = Rect::NOTHING;
            self.presentation.nav_next_button = Rect::NOTHING;
            return;
        };
        let Some(node) = self.docs[self.active].diagram.node(focus) else {
            return;
        };
        let name = display_name(node).to_string();
        let choices = nav_choices(&self.docs[self.active].diagram, focus);
        let outgoing: Vec<&NavChoice> = choices.iter().filter(|choice| choice.forward).collect();
        let outgoing_count = outgoing.len();
        let mut directions: Vec<NavDirection> =
            outgoing.iter().map(|choice| choice.direction).collect();
        directions.sort_by_key(|direction| forward_rank(*direction));
        directions.dedup();
        let can_go_back = !self.presentation.history.is_empty()
            || choices
                .iter()
                .any(|choice| !choice.forward && choice.direction == NavDirection::Left);
        let can_go_forward = outgoing_count > 0;
        let subtitle = if outgoing_count == 0 {
            if can_go_back {
                "Fim do fluxo · use ← para voltar".to_string()
            } else {
                "Este elemento não tem caminhos de saída".to_string()
            }
        } else if outgoing_count == 1 {
            "Siga a tecla na seta ou clique para avançar".to_string()
        } else {
            let keys = directions
                .iter()
                .map(|direction| direction.label_pt())
                .collect::<Vec<_>>()
                .join(", ");
            format!("Caminhos: {keys} · siga a tecla em cada seta ou clique")
        };
        let center_width = 390.0_f32.min((window.width() - 170.0).max(80.0));
        let mut previous_rect = Rect::NOTHING;
        let mut next_rect = Rect::NOTHING;
        let area_response = egui::Area::new(UiId::new("presentation_nav_dock"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -12.0])
            .interactable(true)
            .show(ctx, |ui| {
                Frame {
                    fill: with_alpha(t.overlay_bg, 0.96),
                    stroke: Stroke::new(1.0_f32, t.border),
                    corner_radius: CornerRadius::same(16),
                    inner_margin: Margin::symmetric(10, 8),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.set_width(42.0 * 2.0 + 6.0 + center_width + 2.0);
                    ui.horizontal(|ui| {
                        let previous = nav_arrow_button(ui, can_go_back, NavDirection::Left, t)
                            .on_hover_text("Elemento anterior (seta para a esquerda)")
                            .on_disabled_hover_text("Não há um elemento anterior por aqui");
                        if previous.clicked() {
                            *previous_clicked = true;
                        }
                        previous_rect = previous.rect;
                        ui.add_space(3.0);
                        ui.allocate_ui_with_layout(
                            vec2(center_width, 40.0),
                            Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(center_width);
                                ui.label(
                                    RichText::new("NAVEGAÇÃO GUIADA")
                                        .size(9.5)
                                        .color(t.accent_text)
                                        .strong(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&name).size(13.0).color(t.text).strong(),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&name);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&subtitle).size(10.5).color(t.faint),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        ui.add_space(3.0);
                        let next = nav_arrow_button(ui, can_go_forward, NavDirection::Right, t)
                            .on_hover_text("Próximo elemento (seta para a direita)")
                            .on_disabled_hover_text("Fim do fluxo: não há saídas");
                        if next.clicked() {
                            *next_clicked = true;
                        }
                        next_rect = next.rect;
                    });
                });
            });
        self.presentation.nav_dock = area_response.response.rect;
        self.presentation.nav_prev_button = previous_rect;
        self.presentation.nav_next_button = next_rect;
    }

    fn presentation_nav_tooltip(&self, ctx: &Context, window: Rect, t: &Palette) {
        let (Some(flow_id), Some(pointer)) = (
            self.presentation.nav_hover,
            ctx.input(|i| i.pointer.latest_pos()),
        ) else {
            return;
        };
        let Some(focus) = self.presentation.focus else {
            return;
        };
        let diagram = &self.docs[self.active].diagram;
        let Some(choice) = nav_choices(diagram, focus)
            .into_iter()
            .find(|choice| choice.flow == flow_id)
        else {
            return;
        };
        let Some(other) = diagram.node(choice.other) else {
            return;
        };
        let verb = if choice.forward {
            "Ir para"
        } else {
            "Voltar para"
        };
        let text = format!(
            "{verb} «{}»  ·  seta para {}",
            display_name(other),
            choice.direction.label_pt()
        );
        let pos = pos2(
            (pointer.x + 16.0).min((window.right() - 280.0).max(window.left() + 8.0)),
            (pointer.y + 18.0).min((window.bottom() - 54.0).max(window.top() + 8.0)),
        );
        egui::Area::new(UiId::new("presentation_nav_tooltip"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .constrain(false)
            .interactable(false)
            .show(ctx, |ui| {
                Frame {
                    fill: t.overlay_bg,
                    stroke: Stroke::new(1.0_f32, t.accent_stroke),
                    corner_radius: CornerRadius::same(8),
                    inner_margin: Margin::symmetric(10, 6),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(t.text)).wrap());
                });
            });
    }
}

fn draw_direction_arrow(
    painter: &Painter,
    center: Pos2,
    direction: NavDirection,
    color: Color32,
    half_length: f32,
) {
    let dir = match direction {
        NavDirection::Left => vec2(-1.0, 0.0),
        NavDirection::Right => vec2(1.0, 0.0),
        NavDirection::Up => vec2(0.0, -1.0),
        NavDirection::Down => vec2(0.0, 1.0),
    };
    let perp = vec2(-dir.y, dir.x);
    let tip = center + dir * half_length;
    let tail = center - dir * half_length;
    let head_length = half_length * 0.72;
    let head_width = half_length * 0.6;
    let stroke = Stroke::new((half_length * 0.28).clamp(1.75, 2.25), color);
    painter.line_segment([tail, tip], stroke);
    painter.line_segment([tip, tip - dir * head_length + perp * head_width], stroke);
    painter.line_segment([tip, tip - dir * head_length - perp * head_width], stroke);
}

/// A square arrow button drawn with primitives: the bundled fonts do not
/// contain arrow glyphs, so the icon must not depend on text rendering.
fn nav_arrow_button(
    ui: &mut Ui,
    enabled: bool,
    direction: NavDirection,
    t: &Palette,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(42.0, 40.0), sense);
    let hot = enabled && response.hovered();
    let fill = if hot { t.accent } else { t.panel_2 };
    let border = if hot { t.accent_stroke } else { t.border };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        fill,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let color = if !enabled {
        with_alpha(t.faint, 0.45)
    } else if hot {
        t.on_accent
    } else {
        t.text
    };
    draw_direction_arrow(ui.painter(), rect.center(), direction, color, 8.0);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn draw_nav_keycap(painter: &Painter, badge: &NavBadge, hot: bool, t: &Palette) {
    let rect = badge.rect;
    painter.rect_filled(
        rect.translate(vec2(0.0, 1.5)),
        CornerRadius::same(7),
        Color32::from_black_alpha(if t.is_light { 26 } else { 72 }),
    );
    let fill = if hot { t.accent } else { t.panel_2 };
    let border = if hot {
        t.accent_stroke
    } else {
        with_alpha(t.accent_stroke, 0.8)
    };
    painter.rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.2_f32, border),
        StrokeKind::Inside,
    );
    let color = if hot { t.on_accent } else { t.accent_text };
    draw_direction_arrow(painter, rect.center(), badge.direction, color, 6.3);
}

/// Paints the guided layer over the read-only canvas: the focused element's
/// expanding halo and every adjacent arrow, with the hovered arrow emphasised.
pub(crate) fn draw_canvas_guide(app: &App, ui: &Ui, painter: &Painter, rect: Rect) {
    if app.presentation.is_entering() {
        return;
    }
    let Some(focus) = app.presentation.focus else {
        return;
    };
    let diagram = &app.docs[app.active].diagram;
    let view = app.view;
    let t = palette(ui.ctx());
    let choices = nav_choices(diagram, focus);
    for choice in &choices {
        let screen: Vec<Pos2> = choice
            .points
            .iter()
            .map(|point| view.to_screen(rect, *point))
            .collect();
        if screen.len() < 2 {
            continue;
        }
        let hot = app.presentation.nav_hover == Some(choice.flow);
        let color = if hot { t.accent_stroke } else { t.accent_text };
        let width = if hot { 4.8_f32 } else { 2.8_f32 };
        let halo = if hot { 64 } else { 34 };
        painter.add(Shape::line(
            screen.clone(),
            Stroke::new(width * 2.5, with_alpha(t.accent, halo as f32 / 255.0)),
        ));
        painter.add(Shape::line(
            screen.clone(),
            Stroke::new(width, with_alpha(color, if hot { 1.0 } else { 0.9 })),
        ));
        canvas::arrow_head(painter, &screen, color, view.zoom);
        if hot {
            if let Some(end) = screen.last() {
                painter.circle_filled(*end, 13.0, with_alpha(t.accent, 0.35));
                painter.circle_stroke(
                    *end,
                    15.0,
                    Stroke::new(2.0_f32, with_alpha(t.accent_text, 0.95)),
                );
            }
        }
    }
    for badge in &app.presentation.nav_badges {
        draw_nav_keycap(
            painter,
            badge,
            app.presentation.nav_hover == Some(badge.flow),
            &t,
        );
    }
    let ring = app.presentation.focus_outline;
    if !ring.is_positive() {
        return;
    }
    let pulse = ease_out((app.presentation.focus_pulse / FOCUS_PULSE_SECONDS).clamp(0.0, 1.0));
    painter.rect_stroke(
        ring.expand(2.0),
        CornerRadius::same(12),
        Stroke::new(4.0_f32, with_alpha(t.accent, 0.07 + 0.07 * pulse)),
        StrokeKind::Outside,
    );
    rrect_stroke(
        painter,
        ring,
        11.0,
        Color32::TRANSPARENT,
        Stroke::new(2.1_f32, with_alpha(t.accent_stroke, 0.8 + 0.2 * pulse)),
    );
}
