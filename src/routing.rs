// SPDX-License-Identifier: MIT
//! Orthogonal routing, magnetic alignment and overlap detection.

use crate::model::{Diagram, Flow, Id, NodeKind, Port};
use eframe::egui::{pos2, Pos2, Rect, Vec2};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Space kept between a precision-routed arrow and the elements around it.
pub const ROUTE_CLEARANCE: f32 = 24.0;
const GRID_SNAP: f32 = 10.0;
const EPS: f32 = 0.05;
const CONTACT_EPS: f32 = 1.2;
const FLOW_ROUTE_PENALTY: f32 = 1_000_000.0;
const BEND_PENALTY: f32 = 18.0;
const PLACEMENT_GAP: f32 = 60.0;
const PLACEMENT_CLEARANCE: f32 = 24.0;
const LANE_PADDING: f32 = 12.0;
const DIRECT_BACKWARD_LIMIT: f32 = 20.0;
const LOOP_BACK_DROP: f32 = 54.0;

/// A complete editable route: which side of each element it leaves/enters and
/// the intermediate points that define its trajectory.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePlan {
    pub from_port: Port,
    pub to_port: Port,
    pub waypoints: Vec<Pos2>,
}

impl RoutePlan {
    /// True when this route draws exactly the same polyline as the classic
    /// automatic route, so no custom-route fields need to be persisted.
    pub fn matches_auto(&self, ar: Rect, br: Rect) -> bool {
        let auto = auto_route_plan(ar, br);
        self.from_port == auto.from_port
            && self.to_port == auto.to_port
            && simplify(&self.waypoints) == simplify(&auto.waypoints)
    }
}

/// One visual collision on the canvas. There is one entry for each node/flow
/// or flow/flow overlap, never just one entry per element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlapKind {
    Node { flow: Id, node: Id },
    Flow { a: Id, b: Id },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlap {
    /// World position of the middle of the overlapping region.
    pub at: Pos2,
    pub kind: OverlapKind,
}

/// Old automatic route between two elements, reproduced without waypoints.
pub fn auto_route_plan(ar: Rect, br: Rect) -> RoutePlan {
    let ac = ar.center();
    let bc = br.center();
    let dx = bc.x - ac.x;
    let dy = bc.y - ac.y;

    if bc.x < ac.x - DIRECT_BACKWARD_LIMIT {
        let y = ar.bottom().max(br.bottom()) + LOOP_BACK_DROP;
        return RoutePlan {
            from_port: Port::Bottom,
            to_port: Port::Bottom,
            waypoints: vec![pos2(ac.x, y), pos2(bc.x, y)],
        };
    }

    if dx.abs() >= dy.abs() {
        if (ac.y - bc.y).abs() < 1.5 {
            RoutePlan {
                from_port: Port::Right,
                to_port: Port::Left,
                waypoints: Vec::new(),
            }
        } else {
            let mx = (ar.right() + br.left()) * 0.5;
            RoutePlan {
                from_port: Port::Right,
                to_port: Port::Left,
                waypoints: vec![pos2(mx, ac.y), pos2(mx, bc.y)],
            }
        }
    } else {
        let (y0, y1, from_port, to_port) = if dy > 0.0 {
            (ar.bottom(), br.top(), Port::Bottom, Port::Top)
        } else {
            (ar.top(), br.bottom(), Port::Top, Port::Bottom)
        };
        let my = (y0 + y1) * 0.5;
        RoutePlan {
            from_port,
            to_port,
            waypoints: vec![pos2(ac.x, my), pos2(bc.x, my)],
        }
    }
}

/// Expands the persisted route fields into a full polyline. Even after nodes
/// move, the returned polyline is always orthogonal; elbows are added only when
/// the first/last bend is no longer on the port's axis.
pub fn expand_route(
    ar: Rect,
    br: Rect,
    from_port: Option<Port>,
    to_port: Option<Port>,
    waypoints: &[Pos2],
) -> Vec<Pos2> {
    if waypoints.is_empty() {
        let auto = auto_route_plan(ar, br);
        let fp = from_port.unwrap_or(auto.from_port);
        let tp = to_port.unwrap_or(auto.to_port);
        if from_port.is_none() && to_port.is_none() {
            return expand_plan(ar, br, fp, tp, &auto.waypoints);
        }
        return expand_without_waypoints(ar, br, fp, tp);
    }

    let fp = from_port.unwrap_or_else(|| infer_port(ar, waypoints[0]));
    let tp = to_port.unwrap_or_else(|| infer_port(br, *waypoints.last().unwrap_or(&br.center())));
    expand_plan(ar, br, fp, tp, waypoints)
}

fn expand_without_waypoints(ar: Rect, br: Rect, fp: Port, tp: Port) -> Vec<Pos2> {
    let start = fp.point(ar);
    let end = tp.point(br);
    let mut pts = vec![start];
    if (start.x - end.x).abs() < EPS || (start.y - end.y).abs() < EPS {
        push_unique(&mut pts, end);
        return simplify(&pts);
    }

    // Leave and enter through short stubs on the chosen ports. This keeps an
    // explicitly reset route valid even if its two ports are not opposite.
    let s = start + fp.normal() * ROUTE_CLEARANCE;
    let e = end + tp.normal() * ROUTE_CLEARANCE;
    push_unique(&mut pts, s);
    append_orthogonal(&mut pts, e, fp.is_horizontal());
    push_unique(&mut pts, e);
    push_unique(&mut pts, end);
    simplify(&pts)
}

fn expand_plan(ar: Rect, br: Rect, fp: Port, tp: Port, waypoints: &[Pos2]) -> Vec<Pos2> {
    let start = fp.point(ar);
    let end = tp.point(br);
    let mut pts = vec![start];
    let mut horizontal_first = fp.is_horizontal();

    for wp in waypoints {
        append_orthogonal(&mut pts, *wp, horizontal_first);
        if pts.len() >= 2 {
            let a = pts[pts.len() - 2];
            let b = pts[pts.len() - 1];
            if (a.x - b.x).abs() > EPS || (a.y - b.y).abs() > EPS {
                horizontal_first = (b.x - a.x).abs() >= (b.y - a.y).abs();
            }
        }
    }

    let last = *pts.last().unwrap_or(&start);
    if (last.x - end.x).abs() > EPS && (last.y - end.y).abs() > EPS {
        let elbow = if tp.is_horizontal() {
            pos2(last.x, end.y)
        } else {
            pos2(end.x, last.y)
        };
        push_unique(&mut pts, elbow);
    }
    push_unique(&mut pts, end);
    simplify(&pts)
}

fn append_orthogonal(pts: &mut Vec<Pos2>, target: Pos2, horizontal_first: bool) {
    let last = *pts.last().unwrap_or(&target);
    if (last.x - target.x).abs() > EPS && (last.y - target.y).abs() > EPS {
        let elbow = if horizontal_first {
            pos2(target.x, last.y)
        } else {
            pos2(last.x, target.y)
        };
        push_unique(pts, elbow);
    }
    push_unique(pts, target);
}

fn push_unique(pts: &mut Vec<Pos2>, p: Pos2) {
    if pts.last().is_none_or(|last| (*last - p).length() > EPS) {
        pts.push(p);
    }
}

/// Removes repeated points and intermediate points on the same straight line.
/// U-turns are kept because they are visually meaningful.
pub fn simplify(points: &[Pos2]) -> Vec<Pos2> {
    let mut pts: Vec<Pos2> = Vec::with_capacity(points.len());
    for p in points {
        push_unique(&mut pts, *p);
    }
    let mut i = 1;
    while pts.len() >= 3 && i + 1 < pts.len() {
        let a = pts[i - 1];
        let b = pts[i];
        let c = pts[i + 1];
        let ab = b - a;
        let bc = c - b;
        let cross = ab.x * bc.y - ab.y * bc.x;
        let collinear = cross.abs() <= 0.01;
        let same_direction = ab.dot(bc) > 0.0;
        let axis_aligned =
            (ab.x.abs() < EPS || ab.y.abs() < EPS) && (bc.x.abs() < EPS || bc.y.abs() < EPS);
        if collinear && same_direction && axis_aligned {
            pts.remove(i);
            if i > 1 {
                i -= 1;
            }
        } else {
            i += 1;
        }
    }
    pts
}

/// Side of `rect` a nearby or enclosed point should connect to.
pub fn infer_port(rect: Rect, point: Pos2) -> Port {
    let c = rect.center();
    let dx = point.x - c.x;
    let dy = point.y - c.y;
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            Port::Right
        } else {
            Port::Left
        }
    } else if dy >= 0.0 {
        Port::Bottom
    } else {
        Port::Top
    }
}

pub fn nearest_port(rect: Rect, point: Pos2) -> Port {
    Port::ALL
        .into_iter()
        .min_by(|a, b| {
            let da = (a.point(rect) - point).length_sq();
            let db = (b.point(rect) - point).length_sq();
            da.total_cmp(&db)
        })
        .unwrap_or(Port::Right)
}

/// Materializes an existing flow for manual editing: full polyline, current
/// port sides and its interior waypoints.
pub fn materialize_flow(d: &Diagram, flow: &Flow) -> Option<(Vec<Pos2>, Port, Port)> {
    let a = d.node(flow.from)?;
    let b = d.node(flow.to)?;
    let pts = d.flow_points(flow);
    if pts.len() < 2 {
        return None;
    }
    let fp = flow
        .from_port
        .unwrap_or_else(|| nearest_port(a.rect(), pts[0]));
    let end = *pts.last()?;
    let tp = flow.to_port.unwrap_or_else(|| nearest_port(b.rect(), end));
    Some((pts, fp, tp))
}

/// Moves one straight segment perpendicularly, keeping adjacent segments at
/// right angles and inserting dog-legs when an endpoint port must stay fixed.
pub fn move_segment(points: &[Pos2], segment: usize, coordinate: f32) -> Vec<Pos2> {
    if points.len() < 2 || segment + 1 >= points.len() {
        return points.to_vec();
    }
    let mut pts = points.to_vec();
    let a = pts[segment];
    let b = pts[segment + 1];
    let horizontal = (b.y - a.y).abs() <= (b.x - a.x).abs();

    if horizontal {
        let target = coordinate;
        let insert_after_start = segment == 0 && (pts[0].y - target).abs() > EPS;
        let insert_before_end =
            segment + 2 == pts.len() && (pts[segment + 1].y - target).abs() > EPS;
        if segment != 0 {
            pts[segment].y = target;
        }
        if segment + 2 != pts.len() {
            pts[segment + 1].y = target;
        }
        if insert_before_end {
            let end = pts[segment + 1];
            pts.insert(segment + 1, pos2(end.x, target));
        }
        if insert_after_start {
            let start = pts[0];
            pts.insert(1, pos2(start.x, target));
        }
    } else {
        let target = coordinate;
        let insert_after_start = segment == 0 && (pts[0].x - target).abs() > EPS;
        let insert_before_end =
            segment + 2 == pts.len() && (pts[segment + 1].x - target).abs() > EPS;
        if segment != 0 {
            pts[segment].x = target;
        }
        if segment + 2 != pts.len() {
            pts[segment + 1].x = target;
        }
        if insert_before_end {
            let end = pts[segment + 1];
            pts.insert(segment + 1, pos2(target, end.y));
        }
        if insert_after_start {
            let start = pts[0];
            pts.insert(1, pos2(target, start.y));
        }
    }
    simplify(&pts)
}

/// Writes a full polyline back into the persistable `Flow` fields.
pub fn assign_route(flow: &mut Flow, points: &[Pos2], ar: Rect, br: Rect) {
    let pts = simplify(points);
    if pts.len() < 2 {
        return;
    }
    flow.from_port = Some(nearest_port(ar, pts[0]));
    flow.to_port = Some(nearest_port(br, *pts.last().unwrap_or(&pts[0])));
    flow.waypoints = pts[1..pts.len() - 1]
        .iter()
        .copied()
        .map(crate::model::RoutePoint::from_pos)
        .collect();
}

// ---------------------------------------------------------------------------
// Precision routing
// ---------------------------------------------------------------------------

/// Plans a new orthogonal route from `from` to `to`, avoiding element bodies
/// and preferring not to cross/overlap existing arrows. `ignore_flow` lets a
/// caller reroute an existing flow without treating it as its own obstacle.
pub fn precision_route(
    d: &Diagram,
    from: Id,
    to: Id,
    ignore_flow: Option<Id>,
) -> Option<RoutePlan> {
    let a = d.node(from)?;
    let b = d.node(to)?;
    if from == to {
        return None;
    }
    let flow_paths: Vec<Vec<Pos2>> = d
        .flows
        .iter()
        .filter(|f| Some(f.id) != ignore_flow)
        .map(|f| d.flow_points(f))
        .collect();
    let nodes: Vec<(Id, Rect)> = d.nodes.iter().map(|n| (n.id, n.rect())).collect();
    Some(plan_route(
        a.rect(),
        b.rect(),
        from,
        to,
        &nodes,
        &flow_paths,
    ))
}

fn plan_route(
    ar: Rect,
    br: Rect,
    from: Id,
    to: Id,
    nodes: &[(Id, Rect)],
    flow_paths: &[Vec<Pos2>],
) -> RoutePlan {
    let auto = auto_route_plan(ar, br);
    let auto_pts = expand_plan(ar, br, auto.from_port, auto.to_port, &auto.waypoints);
    let auto_score = route_score(&auto_pts, nodes, flow_paths);
    if auto_score.0 == 0 && auto_score.1 == 0 {
        return auto;
    }

    let graph_solution = astar_route(ar, br, from, to, nodes, flow_paths);
    let Some(plan) = graph_solution else {
        return auto;
    };
    let pts = expand_plan(ar, br, plan.from_port, plan.to_port, &plan.waypoints);
    let graph_score = route_score(&pts, nodes, flow_paths);
    let auto_key = (auto_score.0 + auto_score.1, auto_score.0, auto_score.1);
    let graph_key = (graph_score.0 + graph_score.1, graph_score.0, graph_score.1);
    if graph_key <= auto_key {
        plan
    } else {
        auto
    }
}

fn route_score(pts: &[Pos2], nodes: &[(Id, Rect)], flows: &[Vec<Pos2>]) -> (usize, usize) {
    let node_hits: usize = nodes
        .iter()
        .map(|(_, rect)| node_overlap_groups(pts, *rect).len())
        .sum();
    let flow_hits: usize = flows
        .iter()
        .map(|path| flow_collisions(pts, path).len())
        .sum();
    (node_hits, flow_hits)
}

#[derive(Clone, Copy, Debug)]
struct HeapItem {
    f: f32,
    g: f32,
    ix: usize,
    iy: usize,
    axis: u8,
}

impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.f.total_cmp(&other.f).is_eq()
            && self.ix == other.ix
            && self.iy == other.iy
            && self.axis == other.axis
    }
}
impl Eq for HeapItem {}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order: BinaryHeap is a max-heap and A* needs the lowest f first.
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.g.total_cmp(&self.g))
            .then_with(|| other.ix.cmp(&self.ix))
            .then_with(|| other.iy.cmp(&self.iy))
            .then_with(|| other.axis.cmp(&self.axis))
    }
}

fn quantize(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn strict_inside(p: Pos2, r: Rect) -> bool {
    let inner = r.shrink(EPS);
    p.x > inner.left() && p.x < inner.right() && p.y > inner.top() && p.y < inner.bottom()
}

fn segment_clear_of_obstacles(a: Pos2, b: Pos2, obstacles: &[Rect]) -> bool {
    let lo = pos2(a.x.min(b.x), a.y.min(b.y));
    let hi = pos2(a.x.max(b.x), a.y.max(b.y));
    for obstacle in obstacles {
        let inner = obstacle.shrink(EPS);
        // Fast reject, then slab test against the open rectangle.
        if hi.x <= inner.left()
            || lo.x >= inner.right()
            || hi.y <= inner.top()
            || lo.y >= inner.bottom()
        {
            continue;
        }
        if let Some((t0, t1)) = segment_rect_interval(lo, hi, inner) {
            if t1 - t0 > 1e-4 {
                return false;
            }
        }
    }
    true
}

fn edge_flow_penalty(a: Pos2, b: Pos2, flows: &[Vec<Pos2>]) -> f32 {
    let mut hits = 0usize;
    for path in flows {
        let collides = path
            .windows(2)
            .any(|seg| perpendicular_crossing(a, b, seg[0], seg[1]).is_some());
        if collides {
            hits += 1;
        }
    }
    hits as f32 * FLOW_ROUTE_PENALTY
}

/// A* on the rectilinear Hanan grid formed by the clearance-expanded element
/// edges and the port stubs. Unlike a corners-only graph, the grid has
/// intersection points, so it can always turn toward a port even when no
/// obstacle corner shares that coordinate.
fn astar_route(
    ar: Rect,
    br: Rect,
    from: Id,
    to: Id,
    nodes: &[(Id, Rect)],
    flow_paths: &[Vec<Pos2>],
) -> Option<RoutePlan> {
    let obstacles: Vec<Rect> = nodes
        .iter()
        .map(|(_, r)| r.expand(ROUTE_CLEARANCE))
        .collect();
    let a_index = nodes.iter().position(|(id, _)| *id == from)?;
    let b_index = nodes.iter().position(|(id, _)| *id == to)?;

    // All valid start/end stubs on the four ports of both endpoint elements.
    let mut start_ports: [Option<Pos2>; 4] = [None; 4];
    let mut end_ports: [Option<Pos2>; 4] = [None; 4];
    for (i, port) in Port::ALL.into_iter().enumerate() {
        let s = port.point(ar) + port.normal() * ROUTE_CLEARANCE;
        if obstacles
            .iter()
            .enumerate()
            .all(|(j, r)| j == a_index || !strict_inside(s, *r))
        {
            start_ports[i] = Some(s);
        }
        let e = port.point(br) + port.normal() * ROUTE_CLEARANCE;
        if obstacles
            .iter()
            .enumerate()
            .all(|(j, r)| j == b_index || !strict_inside(e, *r))
        {
            end_ports[i] = Some(e);
        }
    }
    if start_ports.iter().all(Option::is_none) || end_ports.iter().all(Option::is_none) {
        return None;
    }

    let mut xs: Vec<f32> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    for r in &obstacles {
        xs.push(quantize(r.left()));
        xs.push(quantize(r.right()));
        ys.push(quantize(r.top()));
        ys.push(quantize(r.bottom()));
    }
    for p in start_ports.iter().chain(end_ports.iter()).flatten() {
        xs.push(quantize(p.x));
        ys.push(quantize(p.y));
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    if xs.len() < 2 || ys.len() < 2 {
        return None;
    }

    let coord = |ix: usize, iy: usize| pos2(xs[ix], ys[iy]);
    let mut end_lookup: HashMap<(usize, usize), Port> = HashMap::new();
    for (i, port) in Port::ALL.into_iter().enumerate() {
        let Some(p) = end_ports[i] else {
            continue;
        };
        let Some(xi) = xs.iter().position(|x| (*x - quantize(p.x)).abs() < 0.05) else {
            continue;
        };
        let Some(yi) = ys.iter().position(|y| (*y - quantize(p.y)).abs() < 0.05) else {
            continue;
        };
        end_lookup.entry((xi, yi)).or_insert(port);
    }
    if end_lookup.is_empty() {
        return None;
    }
    let heuristic = |p: Pos2| -> f32 {
        end_ports
            .iter()
            .flatten()
            .map(|e| (e.x - p.x).abs() + (e.y - p.y).abs())
            .fold(f32::INFINITY, f32::min)
    };
    let is_valid_point = |p: Pos2| !obstacles.iter().any(|r| strict_inside(p, *r));

    type State = (usize, usize, u8);
    let mut dist: HashMap<State, f32> = HashMap::new();
    let mut prev: HashMap<State, State> = HashMap::new();
    let mut origin: HashMap<State, Port> = HashMap::new();
    let mut heap: BinaryHeap<HeapItem> = BinaryHeap::new();
    for (i, port) in Port::ALL.into_iter().enumerate() {
        let Some(p) = start_ports[i] else {
            continue;
        };
        if !is_valid_point(p) {
            continue;
        }
        let (Some(xi), Some(yi)) = (
            xs.iter().position(|x| (*x - quantize(p.x)).abs() < 0.05),
            ys.iter().position(|y| (*y - quantize(p.y)).abs() < 0.05),
        ) else {
            continue;
        };
        let axis = u8::from(!port.is_horizontal());
        let state = (xi, yi, axis);
        if dist.get(&state).is_none_or(|d| *d > 0.0) {
            dist.insert(state, 0.0);
            origin.insert(state, port);
            heap.push(HeapItem {
                f: heuristic(p),
                g: 0.0,
                ix: xi,
                iy: yi,
                axis,
            });
        }
    }

    let mut goal: Option<State> = None;
    while let Some(item) = heap.pop() {
        let state = (item.ix, item.iy, item.axis);
        let Some(&best_g) = dist.get(&state) else {
            continue;
        };
        if item.g > best_g + 0.001 {
            continue;
        }
        if end_lookup.contains_key(&(item.ix, item.iy)) {
            goal = Some(state);
            break;
        }
        let p = coord(item.ix, item.iy);
        for (dx, dy, next_axis) in [(1isize, 0isize, 0u8), (-1, 0, 0), (0, 1, 1), (0, -1, 1)] {
            let nix = item.ix as isize + dx;
            let niy = item.iy as isize + dy;
            if nix < 0 || niy < 0 || nix >= xs.len() as isize || niy >= ys.len() as isize {
                continue;
            }
            let (nix, niy) = (nix as usize, niy as usize);
            let q = coord(nix, niy);
            if !is_valid_point(q) || !segment_clear_of_obstacles(p, q, &obstacles) {
                continue;
            }
            let length = (q - p).length();
            if length < 0.05 {
                continue;
            }
            let turn = if next_axis == item.axis {
                0.0
            } else {
                BEND_PENALTY
            };
            let step = length + turn + edge_flow_penalty(p, q, flow_paths);
            let next_g = item.g + step;
            let next_state = (nix, niy, next_axis);
            if dist
                .get(&next_state)
                .map(|d| next_g + 0.001 < *d)
                .unwrap_or(true)
            {
                dist.insert(next_state, next_g);
                prev.insert(next_state, state);
                if let Some(&first_port) = origin.get(&state) {
                    origin.insert(next_state, first_port);
                }
                heap.push(HeapItem {
                    f: next_g + heuristic(q),
                    g: next_g,
                    ix: nix,
                    iy: niy,
                    axis: next_axis,
                });
            }
        }
    }

    let goal = goal?;
    let from_port = *origin.get(&goal)?;
    let to_port = *end_lookup.get(&(goal.0, goal.1))?;
    let mut chain = vec![coord(goal.0, goal.1)];
    let mut cursor = goal;
    while let Some(&previous) = prev.get(&cursor) {
        cursor = previous;
        chain.push(coord(cursor.0, cursor.1));
    }
    chain.reverse();

    let mut full = Vec::with_capacity(chain.len() + 2);
    push_unique(&mut full, from_port.point(ar));
    for p in chain {
        push_unique(&mut full, p);
    }
    push_unique(&mut full, to_port.point(br));
    let pts = simplify(&full);
    if pts.len() < 2 {
        return None;
    }
    Some(RoutePlan {
        from_port,
        to_port,
        waypoints: pts[1..pts.len() - 1].to_vec(),
    })
}

fn segment_rect_interval(a: Pos2, b: Pos2, r: Rect) -> Option<(f32, f32)> {
    if r.width() < 0.0 || r.height() < 0.0 {
        return None;
    }
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (origin, delta, lo, hi) in [
        (a.x, d.x, r.left(), r.right()),
        (a.y, d.y, r.top(), r.bottom()),
    ] {
        if delta.abs() < 1e-7 {
            if origin < lo || origin > hi {
                return None;
            }
            continue;
        }
        let mut enter = (lo - origin) / delta;
        let mut exit = (hi - origin) / delta;
        if enter > exit {
            std::mem::swap(&mut enter, &mut exit);
        }
        t0 = t0.max(enter);
        t1 = t1.min(exit);
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, t1))
}

/// One continuous collision between an orthogonal polyline and a node body.
/// Consecutive segments that meet inside the same node are merged.
pub fn node_overlap_groups(pts: &[Pos2], rect: Rect) -> Vec<(Pos2, Pos2)> {
    let inner = rect.shrink(1.0);
    if inner.width() <= 0.0 || inner.height() <= 0.0 {
        return Vec::new();
    }
    let mut groups: Vec<(Pos2, Pos2)> = Vec::new();
    let mut last_segment: Option<usize> = None;
    for i in 0..pts.len().saturating_sub(1) {
        let a = pts[i];
        let b = pts[i + 1];
        let dir = b - a;
        let Some((t0, t1)) = segment_rect_interval(a, b, inner) else {
            last_segment = None;
            continue;
        };
        if t1 - t0 <= 1e-4 {
            last_segment = None;
            continue;
        }
        let entry = a + dir * t0;
        let exit = a + dir * t1;
        if last_segment == Some(i.wrapping_sub(1)) {
            if let Some(last) = groups.last_mut() {
                last.1 = exit;
            } else {
                groups.push((entry, exit));
            }
        } else {
            groups.push((entry, exit));
        }
        last_segment = Some(i);
    }
    groups
}

fn axis_of_segment(a: Pos2, b: Pos2) -> Option<(u8, f32, f32, f32)> {
    // Returns (axis, constant coordinate, low, high) for axis-aligned segments.
    if (a.y - b.y).abs() < 0.01 {
        Some((0, (a.y + b.y) * 0.5, a.x.min(b.x), a.x.max(b.x)))
    } else if (a.x - b.x).abs() < 0.01 {
        Some((1, (a.x + b.x) * 0.5, a.y.min(b.y), a.y.max(b.y)))
    } else {
        None
    }
}

/// Point where two orthogonal segments cross in opposite directions
/// (horizontal x vertical or vertical x horizontal). Collinear overlaps and
/// parallel contacts are deliberately ignored, as are bends that merely touch
/// another segment at an endpoint: only a true X crossing counts.
fn perpendicular_crossing(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> Option<Pos2> {
    let s1 = axis_of_segment(a, b)?;
    let s2 = axis_of_segment(c, d)?;
    if s1.0 == s2.0 {
        return None;
    }
    let (h, v) = if s1.0 == 0 { (s1, s2) } else { (s2, s1) };
    let x = v.1;
    let y = h.1;
    if x > h.2 + 0.1 && x < h.3 - 0.1 && y > v.2 + 0.1 && y < v.3 - 0.1 {
        Some(pos2(x, y))
    } else {
        None
    }
}

fn near_any_end(p: Pos2, path: &[Pos2]) -> bool {
    let first = path[0];
    let last = path[path.len() - 1];
    (p - first).length() <= 1.5 || (p - last).length() <= 1.5
}

fn find_root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Perpendicular crossings between two polylines: vertical x horizontal or
/// horizontal x vertical. Collinear overlaps (horizontal x horizontal or
/// vertical x vertical), parallel touches and contacts at a shared start/end
/// port are ignored. Crossings at the same bend are united into one event, so
/// each real crossing yields exactly one marker.
pub fn flow_collisions(a: &[Pos2], b: &[Pos2]) -> Vec<Pos2> {
    if a.len() < 2 || b.len() < 2 {
        return Vec::new();
    }
    let mut points: Vec<Pos2> = Vec::new();
    for sa in a.windows(2) {
        for sb in b.windows(2) {
            if let Some(p) = perpendicular_crossing(sa[0], sa[1], sb[0], sb[1]) {
                if near_any_end(p, a) && near_any_end(p, b) {
                    continue;
                }
                points.push(p);
            }
        }
    }
    if points.is_empty() {
        return Vec::new();
    }
    let mut parent: Vec<usize> = (0..points.len()).collect();
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            if (points[i] - points[j]).length() <= CONTACT_EPS {
                let ri = find_root(&mut parent, i);
                let rj = find_root(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }

    let mut groups: HashMap<usize, (Vec2, usize)> = HashMap::new();
    for (i, point) in points.iter().enumerate() {
        let root = find_root(&mut parent, i);
        let entry = groups.entry(root).or_insert((Vec2::ZERO, 0));
        entry.0 += point.to_vec2();
        entry.1 += 1;
    }
    let mut out: Vec<Pos2> = Vec::new();
    for i in 0..points.len() {
        if find_root(&mut parent, i) != i {
            continue;
        }
        let Some((sum, count)) = groups.get(&i) else {
            continue;
        };
        let at = *sum / (*count).max(1) as f32;
        if out
            .iter()
            .all(|existing| (existing.to_vec2() - at).length() > CONTACT_EPS)
        {
            out.push(at.to_pos2());
        }
    }
    out
}

/// Every overlap in the diagram: one entry per node/flow collision region and
/// one per perpendicular flow/flow crossing — not one per affected element.
/// Collinear arrow overlaps (horizontal x horizontal or vertical x vertical)
/// are intentionally not reported.
pub fn find_overlaps(d: &Diagram) -> Vec<Overlap> {
    let paths: Vec<(Id, Vec<Pos2>)> = d.flows.iter().map(|f| (f.id, d.flow_points(f))).collect();
    let mut out = Vec::new();
    for (fid, pts) in &paths {
        if pts.len() < 2 {
            continue;
        }
        for n in &d.nodes {
            for (entry, exit) in node_overlap_groups(pts, n.rect()) {
                out.push(Overlap {
                    at: pos2((entry.x + exit.x) * 0.5, (entry.y + exit.y) * 0.5),
                    kind: OverlapKind::Node {
                        flow: *fid,
                        node: n.id,
                    },
                });
            }
        }
    }
    for i in 0..paths.len() {
        for j in (i + 1)..paths.len() {
            for at in flow_collisions(&paths[i].1, &paths[j].1) {
                out.push(Overlap {
                    at,
                    kind: OverlapKind::Flow {
                        a: paths[i].0,
                        b: paths[j].0,
                    },
                });
            }
        }
    }
    out
}

/// Replans every connection involved in a node collision or a perpendicular
/// crossing between arrows while Precision is active. Each flow only changes
/// when the new orthogonal route strictly improves its collision score, so
/// clean or already-better manual routes stay untouched. The limited passes
/// let a detour chosen for one crossing settle against later detours.
pub fn reroute_for_precision(d: &mut Diagram) -> bool {
    let mut changed_any = false;
    let passes = d.flows.len().clamp(1, 6);
    for _ in 0..passes {
        let overlaps = find_overlaps(d);
        if overlaps.is_empty() {
            break;
        }
        let mut involved: Vec<Id> = Vec::new();
        for overlap in &overlaps {
            match overlap.kind {
                OverlapKind::Node { flow, .. } => involved.push(flow),
                OverlapKind::Flow { a, b } => {
                    involved.push(a);
                    involved.push(b);
                }
            }
        }
        involved.sort_unstable();
        involved.dedup();

        let mut changed_pass = false;
        for fid in involved {
            let Some(flow) = d.flow(fid).cloned() else {
                continue;
            };
            let (ar, br) = match (d.node(flow.from), d.node(flow.to)) {
                (Some(a), Some(b)) => (a.rect(), b.rect()),
                _ => continue,
            };
            let nodes: Vec<(Id, Rect)> = d.nodes.iter().map(|n| (n.id, n.rect())).collect();
            let flows: Vec<Vec<Pos2>> = d
                .flows
                .iter()
                .filter(|f| f.id != fid)
                .map(|f| d.flow_points(f))
                .collect();
            let current_pts = d.flow_points(&flow);
            let current_score = route_score(&current_pts, &nodes, &flows);
            let plan = plan_route(ar, br, flow.from, flow.to, &nodes, &flows);
            let new_pts = expand_plan(ar, br, plan.from_port, plan.to_port, &plan.waypoints);
            let new_score = route_score(&new_pts, &nodes, &flows);
            let current_key = (
                current_score.0 + current_score.1,
                current_score.0,
                current_score.1,
            );
            let new_key = (new_score.0 + new_score.1, new_score.0, new_score.1);
            if new_key < current_key {
                if let Some(f) = d.flow_mut(fid) {
                    if plan.matches_auto(ar, br) {
                        f.clear_route();
                    } else {
                        f.set_route(&plan);
                    }
                }
                changed_pass = true;
                changed_any = true;
            }
        }
        if !changed_pass {
            break;
        }
    }
    changed_any
}

// ---------------------------------------------------------------------------
// Alignment ruler and smart placement
// ---------------------------------------------------------------------------

fn selection_bounds_for(nodes: &[crate::model::Node], ids: &HashSet<Id>) -> Option<Rect> {
    let mut bounds: Option<Rect> = None;
    for n in nodes.iter().filter(|n| ids.contains(&n.id)) {
        bounds = Some(match bounds {
            Some(b) => b.union(n.rect()),
            None => n.rect(),
        });
    }
    bounds
}

/// Magnetic correction for a drag. Compares the moving selection's centre and
/// edges with the centre and edges of every stationary element and returns the
/// small delta that makes the closest alignment exact.
pub fn magnetic_alignment(d: &Diagram, moving: &[Id], tolerance: f32) -> (f32, f32) {
    let ids: HashSet<Id> = moving.iter().copied().collect();
    let Some(bounds) = selection_bounds_for(&d.nodes, &ids) else {
        return (0.0, 0.0);
    };
    let bc = bounds.center();
    let mut best_x: Option<(f32, f32)> = None;
    let mut best_y: Option<(f32, f32)> = None;
    for other in d.nodes.iter().filter(|n| !ids.contains(&n.id)) {
        let r = other.rect();
        let oc = r.center();
        for (delta, target) in [
            (oc.x - bc.x, oc.x),
            (r.left() - bounds.left(), r.left()),
            (r.right() - bounds.right(), r.right()),
        ] {
            if delta.abs() <= tolerance
                && best_x.map(|(b, _)| delta.abs() < b.abs()).unwrap_or(true)
            {
                best_x = Some((delta, target));
            }
        }
        for (delta, target) in [
            (oc.y - bc.y, oc.y),
            (r.top() - bounds.top(), r.top()),
            (r.bottom() - bounds.bottom(), r.bottom()),
        ] {
            if delta.abs() <= tolerance
                && best_y.map(|(b, _)| delta.abs() < b.abs()).unwrap_or(true)
            {
                best_y = Some((delta, target));
            }
        }
    }
    (
        best_x.map(|(d, _)| d).unwrap_or(0.0),
        best_y.map(|(d, _)| d).unwrap_or(0.0),
    )
}

/// World-space vertical and horizontal guide lines for the current alignment.
pub fn alignment_guides(d: &Diagram, moving: &[Id], tolerance: f32) -> (Vec<f32>, Vec<f32>) {
    let ids: HashSet<Id> = moving.iter().copied().collect();
    let Some(bounds) = selection_bounds_for(&d.nodes, &ids) else {
        return (Vec::new(), Vec::new());
    };
    let mut xs: Vec<f32> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    for other in d.nodes.iter().filter(|n| !ids.contains(&n.id)) {
        let r = other.rect();
        let oc = r.center();
        for target in [
            (oc.x, bounds.center().x),
            (r.left(), bounds.left()),
            (r.right(), bounds.right()),
        ] {
            if (target.0 - target.1).abs() <= tolerance
                && xs.iter().all(|x| (x - target.0).abs() > 0.5)
            {
                xs.push(target.0);
            }
        }
        for target in [
            (oc.y, bounds.center().y),
            (r.top(), bounds.top()),
            (r.bottom(), bounds.bottom()),
        ] {
            if (target.0 - target.1).abs() <= tolerance
                && ys.iter().all(|y| (y - target.0).abs() > 0.5)
            {
                ys.push(target.0);
            }
        }
    }
    (xs, ys)
}

fn round_grid(v: f32) -> f32 {
    (v / GRID_SNAP).round() * GRID_SNAP
}
fn ceil_grid(v: f32) -> f32 {
    (v / GRID_SNAP).ceil() * GRID_SNAP
}
fn floor_grid(v: f32) -> f32 {
    (v / GRID_SNAP).floor() * GRID_SNAP
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlacementDirection {
    Right,
    Down,
    Up,
    Left,
}

impl PlacementDirection {
    fn rank(self) -> u8 {
        match self {
            Self::Right => 0,
            Self::Down => 1,
            Self::Up => 2,
            Self::Left => 3,
        }
    }
}

fn initial_placement(src: Rect, size: Vec2, dir: PlacementDirection) -> Rect {
    let c = src.center();
    match dir {
        PlacementDirection::Right => {
            let x = round_grid(src.right() + PLACEMENT_GAP);
            Rect::from_min_size(pos2(x, c.y - size.y * 0.5), size)
        }
        PlacementDirection::Left => {
            let x = round_grid(src.left() - PLACEMENT_GAP - size.x);
            Rect::from_min_size(pos2(x, c.y - size.y * 0.5), size)
        }
        PlacementDirection::Down => {
            let y = round_grid(src.bottom() + PLACEMENT_GAP);
            Rect::from_min_size(pos2(c.x - size.x * 0.5, y), size)
        }
        PlacementDirection::Up => {
            let y = round_grid(src.top() - PLACEMENT_GAP - size.y);
            Rect::from_min_size(pos2(c.x - size.x * 0.5, y), size)
        }
    }
}

fn push_past(rect: Rect, blocker: Rect, dir: PlacementDirection) -> Rect {
    match dir {
        PlacementDirection::Right => {
            let x = ceil_grid(blocker.right() + PLACEMENT_CLEARANCE);
            Rect::from_min_size(pos2(x, rect.top()), rect.size())
        }
        PlacementDirection::Left => {
            let right = floor_grid(blocker.left() - PLACEMENT_CLEARANCE);
            Rect::from_min_size(pos2(right - rect.width(), rect.top()), rect.size())
        }
        PlacementDirection::Down => {
            let y = ceil_grid(blocker.bottom() + PLACEMENT_CLEARANCE);
            Rect::from_min_size(pos2(rect.left(), y), rect.size())
        }
        PlacementDirection::Up => {
            let bottom = floor_grid(blocker.top() - PLACEMENT_CLEARANCE);
            Rect::from_min_size(pos2(rect.left(), bottom - rect.height()), rect.size())
        }
    }
}

fn candidate_is_free(rect: Rect, d: &Diagram) -> Option<Rect> {
    let expanded = rect.expand(PLACEMENT_CLEARANCE * 0.5);
    d.nodes
        .iter()
        .map(|n| n.rect())
        .find(|other| expanded.intersects(other.expand(PLACEMENT_CLEARANCE * 0.5)))
}

/// Result of the "create from this element" placement: the aligned, free
/// top-left corner and the clean orthogonal route that connects it to its
/// source.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct SuccessorPlacement {
    pub top_left: Pos2,
    pub route: RoutePlan,
}

fn scan_free_candidate(d: &Diagram, start: Rect, dir: PlacementDirection) -> Option<Rect> {
    let mut rect = start;
    for _ in 0..512 {
        if let Some(blocker) = candidate_is_free(rect, d) {
            let pushed = push_past(rect, blocker, dir);
            if (pushed.min - rect.min).length() < 0.5 {
                return None;
            }
            rect = pushed;
        } else {
            return Some(rect);
        }
    }
    None
}

/// Chooses a free position aligned to `source` (same centre line on X or Y),
/// preferring positions fully inside an existing lane. It considers right,
/// left and up to three lanes above and below, then picks the candidate whose
/// connection has the fewest collisions and, on a tie, the best direction.
/// With `precision` on, the returned route is planned with the precision
/// router so an automatically created successor enters cleanly; with it off,
/// the classic automatic route is returned and no precision detour is stored.
/// Kept as a tested positioning heuristic; the creation window now drops the
/// new element at the pointer, so the interactive UI no longer calls it.
#[allow(dead_code)]
pub fn best_aligned_placement(
    d: &Diagram,
    source_id: Id,
    size: Vec2,
    precision: bool,
) -> Option<SuccessorPlacement> {
    let source = d.node(source_id)?;
    let src = source.rect();
    let mut options: Vec<(PlacementDirection, Rect)> = Vec::new();

    let inside_lane = |rect: Rect| {
        d.lanes.is_empty()
            || d.lanes
                .iter()
                .any(|lane| rect.top() >= lane.y && rect.bottom() <= lane.y + lane.h)
    };

    // Horizontal alignments keep the source's centre Y, so they stay in the
    // same lane as long as the new element fits vertically inside it.
    for dir in [PlacementDirection::Right, PlacementDirection::Left] {
        let start = initial_placement(src, size, dir);
        if let Some(rect) = scan_free_candidate(d, start, dir) {
            if inside_lane(rect) {
                options.push((dir, rect));
            }
        }
    }

    let horizontal_x = src.center().x - size.x * 0.5;
    if d.lanes.is_empty() {
        for dir in [PlacementDirection::Down, PlacementDirection::Up] {
            let start = initial_placement(src, size, dir);
            if let Some(rect) = scan_free_candidate(d, start, dir) {
                options.push((dir, rect));
            }
        }
    } else {
        // Vertical alignments centre on the source's X. For each nearest lane
        // that can hold the element plus padding, start just below/above the
        // source inside that lane and push past any blocking element.
        for dir in [PlacementDirection::Down, PlacementDirection::Up] {
            let mut lanes: Vec<&crate::model::Lane> = d
                .lanes
                .iter()
                .filter(|lane| lane.h >= size.y + LANE_PADDING * 2.0)
                .collect();
            lanes.sort_by(|a, b| {
                if dir == PlacementDirection::Down {
                    a.y.total_cmp(&b.y)
                } else {
                    b.y.total_cmp(&a.y)
                }
            });
            let mut added = 0usize;
            for lane in lanes {
                if added >= 3 {
                    break;
                }
                let min_y = lane.y + LANE_PADDING;
                let max_y = lane.y + lane.h - LANE_PADDING - size.y;
                if max_y < min_y {
                    continue;
                }
                let y = match dir {
                    PlacementDirection::Down => {
                        ceil_grid((src.bottom() + PLACEMENT_GAP).max(min_y))
                    }
                    PlacementDirection::Up => {
                        floor_grid((src.top() - PLACEMENT_GAP - size.y).min(max_y))
                    }
                    PlacementDirection::Right | PlacementDirection::Left => continue,
                };
                if y < min_y - 0.01 || y > max_y + 0.01 {
                    continue;
                }
                let start = Rect::from_min_size(pos2(horizontal_x, y), size);
                let Some(rect) = scan_free_candidate(d, start, dir) else {
                    continue;
                };
                if rect.top() >= min_y - 0.01
                    && rect.bottom() <= lane.y + lane.h - LANE_PADDING + 0.01
                {
                    options.push((dir, rect));
                    added += 1;
                }
            }
        }
    }

    let nodes: Vec<(Id, Rect)> = d.nodes.iter().map(|n| (n.id, n.rect())).collect();
    let flows: Vec<Vec<Pos2>> = d.flows.iter().map(|f| d.flow_points(f)).collect();
    let candidate_id = Id::MAX;
    type PlacementKey = (usize, usize, usize, u8, f32);
    let mut best: Option<(PlacementKey, SuccessorPlacement)> = None;
    for (dir, rect) in options {
        let mut nodes_with_candidate = nodes.clone();
        nodes_with_candidate.push((candidate_id, rect));
        let scoring_plan = plan_route(
            src,
            rect,
            source_id,
            candidate_id,
            &nodes_with_candidate,
            &flows,
        );
        let pts = expand_plan(
            src,
            rect,
            scoring_plan.from_port,
            scoring_plan.to_port,
            &scoring_plan.waypoints,
        );
        let score = route_score(&pts, &nodes_with_candidate, &flows);
        // Existing arrows should not run through the new element either.
        let body_hits: usize = flows
            .iter()
            .map(|path| node_overlap_groups(path, rect).len())
            .sum();
        let distance = (rect.center() - src.center()).length();
        let key = (
            score.0 + score.1 + body_hits,
            score.0,
            score.1,
            dir.rank(),
            distance,
        );
        if best.as_ref().map(|(b, _)| key < *b).unwrap_or(true) {
            best = Some((
                key,
                SuccessorPlacement {
                    top_left: rect.min,
                    route: if precision {
                        scoring_plan
                    } else {
                        auto_route_plan(src, rect)
                    },
                },
            ));
        }
    }
    best.map(|(_, placement)| placement)
}

/// Candidate kinds shown by the "create from this element" popup. A start
/// event is never offered as a target because it cannot have incoming arrows.
pub fn successor_kinds() -> Vec<NodeKind> {
    // Most frequent continuations come first; a start event is never a target.
    vec![
        NodeKind::Task,
        NodeKind::UserTask,
        NodeKind::ServiceTask,
        NodeKind::ScriptTask,
        NodeKind::SubProcess,
        NodeKind::ExclusiveGateway,
        NodeKind::ParallelGateway,
        NodeKind::InclusiveGateway,
        NodeKind::IntermediateEvent,
        NodeKind::EndEvent,
        NodeKind::TextNote,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, Lane};
    use eframe::egui::vec2;

    fn assert_orthogonal(pts: &[Pos2]) {
        assert!(pts.len() >= 2, "route needs at least two points: {pts:?}");
        for seg in pts.windows(2) {
            let d = seg[1] - seg[0];
            assert!(d.length() > 0.05, "zero-length segment in {pts:?}");
            assert!(
                d.x.abs() < 0.05 || d.y.abs() < 0.05,
                "diagonal segment {seg:?} in {pts:?}"
            );
        }
    }

    fn bare_diagram() -> Diagram {
        let mut d = Diagram::new("Rotas");
        let lane_id = d.alloc_id();
        d.lanes.push(Lane {
            id: lane_id,
            name: "Raia".into(),
            y: 0.0,
            h: 800.0,
        });
        d
    }

    #[test]
    fn moving_a_route_segment_keeps_right_angles_and_endpoints() {
        let a = Rect::from_min_size(pos2(100.0, 100.0), vec2(168.0, 74.0));
        let b = Rect::from_min_size(pos2(400.0, 100.0), vec2(168.0, 74.0));
        let pts = expand_route(a, b, None, None, &[]);
        assert_orthogonal(&pts);
        let moved = move_segment(&pts, 0, 190.0);
        assert_orthogonal(&moved);
        assert!((moved[0] - pts[0]).length() < 0.05);
        assert!((*moved.last().unwrap() - *pts.last().unwrap()).length() < 0.05);
        assert!(moved.iter().any(|p| (p.y - 190.0).abs() < 0.05));
        assert!(
            moved.len() >= 4,
            "dog-leg should keep ports attached: {moved:?}"
        );
    }

    #[test]
    fn explicit_route_survives_node_movement_while_remaining_orthogonal() {
        let ar = Rect::from_min_size(pos2(100.0, 100.0), vec2(100.0, 60.0));
        let br = Rect::from_min_size(pos2(400.0, 100.0), vec2(100.0, 60.0));
        let wps = vec![pos2(140.0, 200.0), pos2(360.0, 200.0)];
        let pts = expand_route(ar, br, Some(Port::Right), Some(Port::Left), &wps);
        assert_orthogonal(&pts);
        let moved_a = ar.translate(vec2(0.0, 170.0));
        let moved_b = br.translate(vec2(35.0, -40.0));
        let after = expand_route(moved_a, moved_b, Some(Port::Right), Some(Port::Left), &wps);
        assert_orthogonal(&after);
        assert!((after[0] - Port::Right.point(moved_a)).length() < 0.05);
        assert!((*after.last().unwrap() - Port::Left.point(moved_b)).length() < 0.05);
    }

    #[test]
    fn precision_route_avoids_nodes_and_existing_flows() {
        let mut d = bare_diagram();
        let start = d.add_node(NodeKind::StartEvent, "Início", 60.0, 240.0);
        let blocker = d.add_node(NodeKind::Task, "Bloqueio", 300.0, 226.0);
        let finish = d.add_node(NodeKind::EndEvent, "Fim", 650.0, 240.0);
        let top = d.add_node(NodeKind::Task, "Cima", 60.0, 50.0);
        let bottom = d.add_node(NodeKind::Task, "Baixo", 60.0, 500.0);
        d.add_flow(top, bottom, "");

        let ar = d.node(start).unwrap().rect();
        let br = d.node(finish).unwrap().rect();
        let auto = expand_route(ar, br, None, None, &[]);
        assert!(
            auto.windows(2).any(|s| !node_overlap_groups(
                &[s[0], s[1]],
                d.node(blocker).unwrap().rect()
            )
            .is_empty()),
            "the normal route should cross the blocker for this test"
        );

        let plan = precision_route(&d, start, finish, None).unwrap();
        let pts = expand_route(
            ar,
            br,
            Some(plan.from_port),
            Some(plan.to_port),
            &plan.waypoints,
        );
        assert_orthogonal(&pts);
        for n in &d.nodes {
            let hits = node_overlap_groups(&pts, n.rect());
            assert!(
                hits.is_empty(),
                "precision route crossed {}: {pts:?}",
                n.name
            );
        }
        let existing = d.flow_points(&d.flows[0]);
        assert!(
            flow_collisions(&pts, &existing).is_empty(),
            "precision route crossed an existing flow: {pts:?} vs {existing:?}"
        );
        assert!(plan.waypoints.len() >= 2);
    }

    #[test]
    fn precision_route_prefers_other_arrow_avoidance_when_possible() {
        let mut d = bare_diagram();
        let a = d.add_node(NodeKind::Task, "A", 40.0, 200.0);
        let b = d.add_node(NodeKind::Task, "B", 600.0, 200.0);
        let top = d.add_node(NodeKind::Task, "Topo", 300.0, 40.0);
        let bottom = d.add_node(NodeKind::Task, "Base", 300.0, 440.0);
        d.add_flow(top, bottom, ""); // vertical arrow between A and B
        let plan = precision_route(&d, a, b, None).unwrap();
        let ar = d.node(a).unwrap().rect();
        let br = d.node(b).unwrap().rect();
        let pts = expand_route(
            ar,
            br,
            Some(plan.from_port),
            Some(plan.to_port),
            &plan.waypoints,
        );
        assert_orthogonal(&pts);
        let node_hits: usize = d
            .nodes
            .iter()
            .map(|n| node_overlap_groups(&pts, n.rect()).len())
            .sum();
        let flow_hits: usize = d
            .flows
            .iter()
            .map(|f| flow_collisions(&pts, &d.flow_points(f)).len())
            .sum();
        assert_eq!((node_hits, flow_hits), (0, 0));
    }

    #[test]
    fn one_marker_is_reported_per_overlap_not_per_element() {
        let mut d = bare_diagram();
        let a = d.add_node(NodeKind::Task, "A", 40.0, 200.0);
        let b = d.add_node(NodeKind::Task, "B", 700.0, 200.0);
        let o1 = d.add_node(NodeKind::Task, "Obstáculo 1", 220.0, 180.0);
        let o2 = d.add_node(NodeKind::Task, "Obstáculo 2", 440.0, 180.0);
        let f = d.add_flow(a, b, "").unwrap();
        // The straight auto route crosses both obstacles, so it must give two
        // separate markers (same flow, two overlaps).
        let overlaps = find_overlaps(&d);
        let node_hits: Vec<&Overlap> = overlaps
            .iter()
            .filter(|o| matches!(o.kind, OverlapKind::Node { flow: fid, .. } if fid == f))
            .collect();
        assert_eq!(node_hits.len(), 2, "one per blocked element: {node_hits:?}");
        assert!(node_hits
            .iter()
            .any(|o| matches!(o.kind, OverlapKind::Node { node, .. } if node == o1)));
        assert!(node_hits
            .iter()
            .any(|o| matches!(o.kind, OverlapKind::Node { node, .. } if node == o2)));

        // A second, crossing flow avoids both obstacle nodes and adds exactly
        // one flow/flow marker; there is no blanket "one warning per element".
        let c = d.add_node(NodeKind::Task, "C", 326.0, 20.0);
        let e = d.add_node(NodeKind::Task, "E", 326.0, 500.0);
        d.add_flow(c, e, "");
        let overlaps = find_overlaps(&d);
        assert!(
            overlaps
                .iter()
                .filter(|o| matches!(o.kind, OverlapKind::Flow { .. }))
                .count()
                == 1,
            "the vertical arrow crosses the horizontal one once: {overlaps:?}"
        );
        assert_eq!(
            overlaps
                .iter()
                .filter(|o| matches!(o.kind, OverlapKind::Node { flow: fid, .. } if fid == f))
                .count(),
            2
        );
    }

    #[test]
    fn aligned_placement_keeps_centres_and_avoids_existing_elements() {
        let mut d = bare_diagram();
        let src = d.add_node(NodeKind::StartEvent, "Início", 80.0, 200.0);
        let _block = d.add_node(NodeKind::Task, "Bloqueio", 200.0, 180.0);
        let size = NodeKind::Task.default_size();
        let placement = best_aligned_placement(&d, src, size, true).unwrap();
        let top_left = placement.top_left;
        let placed = Rect::from_min_size(top_left, size);
        let source = d.node(src).unwrap().rect();
        let pts = expand_plan(
            source,
            placed,
            placement.route.from_port,
            placement.route.to_port,
            &placement.route.waypoints,
        );
        assert_orthogonal(&pts);
        assert!(
            (placed.center().x - source.center().x).abs() < 0.01
                || (placed.center().y - source.center().y).abs() < 0.01,
            "placed {placed:?} vs source {source:?}"
        );
        for n in &d.nodes {
            assert!(
                !placed.expand(0.5).intersects(n.rect().expand(0.5)),
                "new element {placed:?} overlaps {}",
                n.name
            );
        }
    }

    #[test]
    fn magnetic_alignment_snaps_center_and_edges() {
        let mut d = bare_diagram();
        let a = d.add_node(NodeKind::Task, "A", 100.0, 100.0);
        let b = d.add_node(NodeKind::Task, "B", 103.0, 400.0);
        let acy = d.node(a).unwrap().rect().center().y;
        let bh = d.node(b).unwrap().rect().height();
        if let Some(n) = d.node_mut(b) {
            n.y = acy - bh * 0.5 + 3.0;
        }
        let (dx, dy) = magnetic_alignment(&d, &[b], 6.0);
        assert!(
            (dx + 3.0).abs() < 0.01,
            "left edge should snap by -3, got {dx}"
        );
        assert!(
            (dy + 3.0).abs() < 0.01,
            "centre Y should snap by -3, got {dy}"
        );
        if let Some(n) = d.node_mut(b) {
            n.x += dx;
            n.y += dy;
        }
        let (dx2, dy2) = magnetic_alignment(&d, &[b], 6.0);
        assert!(dx2.abs() < 0.01, "x is now exactly aligned: {dx2}");
        assert!(dy2.abs() < 0.01, "y is now exactly aligned: {dy2}");
        let moved = d.node(b).unwrap().rect();
        let stationary = d.node(a).unwrap().rect();
        assert!((moved.left() - stationary.left()).abs() < 0.01);
        assert!((moved.center().y - stationary.center().y).abs() < 0.01);

        // Centre alignment also snaps when the edges are not close.
        if let Some(n) = d.node_mut(b) {
            n.x = 400.0;
            n.y = 140.0; // centre Y is 177, 40 px below A's centre
        }
        let (_, dy) = magnetic_alignment(&d, &[b], 6.0);
        assert!(dy.abs() < 0.01, "not close enough to align: {dy}");
        if let Some(n) = d.node_mut(b) {
            n.x = 300.0;
            n.y = 103.0; // centre 140 vs A centre 137
        }
        let (dx3, dy3) = magnetic_alignment(&d, &[b], 6.0);
        assert!(dx3.abs() < 0.01);
        assert!((dy3 + 3.0).abs() < 0.01, "centre should snap by -3: {dy3}");
    }

    #[test]
    fn overlap_groups_merge_a_bend_inside_one_node() {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(100.0, 100.0));
        let pts = vec![pos2(40.0, 150.0), pos2(150.0, 150.0), pos2(150.0, 260.0)];
        let groups = node_overlap_groups(&pts, rect);
        assert_eq!(groups.len(), 1, "{groups:?}");
        // Two separate passes through the same node are two overlaps.
        let twice = vec![
            pos2(40.0, 130.0),
            pos2(250.0, 130.0),
            pos2(250.0, 190.0),
            pos2(40.0, 190.0),
        ];
        assert_eq!(node_overlap_groups(&twice, rect).len(), 2);
    }

    #[test]
    fn only_perpendicular_crossings_are_flow_markers() {
        let a = vec![
            pos2(0.0, 0.0),
            pos2(0.0, 100.0),
            pos2(100.0, 100.0),
            pos2(100.0, 200.0),
        ];
        let b = vec![
            pos2(0.0, 0.0),
            pos2(0.0, 100.0),
            pos2(-100.0, 100.0),
            pos2(-100.0, 200.0),
        ];
        let hits = flow_collisions(&a, &b);
        assert!(
            hits.is_empty(),
            "collinear vertical stretch and touching bend must not warn: {hits:?}"
        );

        let horizontal = vec![pos2(0.0, 0.0), pos2(100.0, 0.0)];
        let parallel_horizontal = vec![pos2(20.0, 0.0), pos2(120.0, 0.0)];
        assert!(
            flow_collisions(&horizontal, &parallel_horizontal).is_empty(),
            "horizontal x horizontal overlap must not warn"
        );
        let vertical = vec![pos2(50.0, -50.0), pos2(50.0, 50.0)];
        let crossing = flow_collisions(&horizontal, &vertical);
        assert_eq!(
            crossing.len(),
            1,
            "one perpendicular crossing: {crossing:?}"
        );
        assert!(
            (crossing[0].x - 50.0).abs() < 0.1 && crossing[0].y.abs() < 0.1,
            "marker on the crossing point: {crossing:?}"
        );
        let parallel_vertical = vec![pos2(50.0, -20.0), pos2(50.0, 80.0)];
        assert!(
            flow_collisions(&vertical, &parallel_vertical).is_empty(),
            "vertical x vertical overlap must not warn"
        );

        // Two separate perpendicular crossings a short distance apart remain two markers.
        let long_horizontal = vec![pos2(-100.0, 0.0), pos2(100.0, 0.0)];
        let zigzag = vec![
            pos2(-40.0, -50.0),
            pos2(-40.0, 50.0),
            pos2(-30.0, 50.0),
            pos2(-30.0, -50.0),
        ];
        assert_eq!(flow_collisions(&long_horizontal, &zigzag).len(), 2);
    }

    #[test]
    fn precision_replans_existing_arrows_that_cross_another_arrow() {
        let mut d = bare_diagram();
        let a = d.add_node(NodeKind::Task, "A", 40.0, 200.0);
        let b = d.add_node(NodeKind::Task, "B", 700.0, 200.0);
        let top = d.add_node(NodeKind::Task, "Topo", 300.0, 40.0);
        let bottom = d.add_node(NodeKind::Task, "Base", 300.0, 440.0);
        let crossing_id = d.add_flow(a, b, "").unwrap();
        let other_id = d.add_flow(top, bottom, "").unwrap();
        let crossing_before = d.flow_points(d.flow(crossing_id).unwrap());
        let other_before = d.flow_points(d.flow(other_id).unwrap());
        assert_eq!(flow_collisions(&crossing_before, &other_before).len(), 1);
        assert!(!find_overlaps(&d).is_empty());

        assert!(
            reroute_for_precision(&mut d),
            "existing crossing arrow should be replanned"
        );
        assert!(
            find_overlaps(&d).is_empty(),
            "precision replanning should leave no alerts: {:?}",
            find_overlaps(&d)
        );
        assert_ne!(crossing_before, d.flow_points(d.flow(crossing_id).unwrap()));
        assert_orthogonal(&d.flow_points(d.flow(crossing_id).unwrap()));
    }
}
