// SPDX-License-Identifier: MIT
//! Headless interface tests: the real `App::frame` is driven with synthetic input,
//! without opening a window.

use crate::app::App;
use crate::canvas::Tool;
use crate::io;
use crate::model::*;
use crate::ui;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportId};
use std::time::Duration;

struct Harness {
    ctx: egui::Context,
    app: App,
    time: f64,
    close_requested: bool,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ui::apply_style(&ctx);
        let cfg = io::Config {
            recent: Vec::new(),
            autosave: false,
            grid: true,
            snap: true,
        };
        let app = App::from_config(&ctx, cfg, None, None, false);
        let mut h = Self {
            ctx,
            app,
            time: 1.0,
            close_requested: false,
        };
        h.idle(4);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.frame_with_mods(events, Modifiers::NONE);
    }

    fn frame_with_mods(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1500.0, 940.0),
            )),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            modifiers,
            events,
            ..Default::default()
        };
        let vp = input.viewports.entry(ViewportId::ROOT).or_default();
        vp.native_pixels_per_point = Some(1.0);
        if self.close_requested {
            vp.events.push(egui::ViewportEvent::Close);
        }
        self.close_requested = false;
        let app = &mut self.app;
        let _ = self.ctx.run(input, |ctx| app.frame(ctx));
    }

    fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(Vec::new());
        }
    }

    fn move_to(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
    }

    fn press(&mut self, p: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.frame_with_mods(
            vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button,
                    pressed: true,
                    modifiers,
                },
            ],
            modifiers,
        );
    }

    fn release(&mut self, p: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.frame_with_mods(
            vec![Event::PointerButton {
                pos: p,
                button,
                pressed: false,
                modifiers,
            }],
            modifiers,
        );
    }

    fn click_at(&mut self, p: Pos2) {
        self.press(p, PointerButton::Primary, Modifiers::NONE);
        self.release(p, PointerButton::Primary, Modifiers::NONE);
        self.idle(1);
    }

    fn click(&mut self, world: Pos2) {
        let s = self.screen(world);
        self.click_at(s);
    }

    fn double_click_at(&mut self, p: Pos2) {
        self.click_at(p);
        self.click_at(p);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame_with_mods(
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            );
        }
        self.idle(1);
    }

    fn text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_string())]);
        self.idle(1);
    }

    fn screen(&self, world: Pos2) -> Pos2 {
        self.app.view.to_screen(self.app.canvas_rect, world)
    }

    fn node_id(&self, name: &str) -> Id {
        self.app.docs[self.app.active]
            .diagram
            .nodes
            .iter()
            .find(|n| n.name == name)
            .map(|n| n.id)
            .unwrap_or_else(|| panic!("nó «{name}» não encontrado"))
    }

    fn node(&self, name: &str) -> Node {
        let id = self.node_id(name);
        self.app.docs[self.app.active]
            .diagram
            .node(id)
            .unwrap()
            .clone()
    }

    fn node_count(&self) -> usize {
        self.app.docs[self.app.active].diagram.nodes.len()
    }

    fn flow_count(&self) -> usize {
        self.app.docs[self.app.active].diagram.flows.len()
    }
}

#[test]
fn first_frame_layout_and_fit() {
    let h = Harness::new();
    let r = h.app.canvas_rect;
    assert!(r.width() > 600.0 && r.height() > 500.0, "canvas {r:?}");
    assert!(
        !h.app.needs_fit,
        "the sample diagram should be fitted automatically"
    );
    assert!(
        h.app.issues.is_empty(),
        "sample starts clean: {:?}",
        h.app.issues
    );
    assert_eq!(h.node_count(), 12);
    assert_eq!(h.flow_count(), 11);
    assert_eq!(h.app.docs[h.app.active].diagram.lanes.len(), 3);
    // The whole diagram is inside the canvas after fitting.
    let d = &h.app.docs[h.app.active].diagram;
    let b = d.bounds();
    let tl = h.screen(b.min);
    let br = h.screen(b.max);
    assert!(tl.x >= r.left() && tl.y >= r.top(), "{tl:?} vs {r:?}");
    assert!(br.x <= r.right() && br.y <= r.bottom(), "{br:?} vs {r:?}");
}

#[test]
fn quick_add_places_element_and_undo_redo_work() {
    let mut h = Harness::new();
    let before = h.node_count();
    let expected_name = h.app.docs[h.app.active]
        .diagram
        .default_name(NodeKind::Task);
    let spot = h.screen(egui::pos2(150.0, 600.0));
    assert!(
        h.app.canvas_rect.contains(spot),
        "spot {spot:?} outside {:?}",
        h.app.canvas_rect
    );

    h.double_click_at(spot);
    assert!(
        h.app.quick_add.is_some(),
        "double click on empty canvas opens quick add"
    );
    h.idle(2);
    h.text("tarefa");
    assert_eq!(
        h.app.quick_add.as_ref().map(|q| q.filter.as_str()),
        Some("tarefa"),
        "typing goes into the quick-add search box"
    );
    h.key(Key::Enter, Modifiers::NONE);

    assert!(
        h.app.quick_add.is_none(),
        "choosing an element closes the popup"
    );
    assert_eq!(h.node_count(), before + 1);
    let added = h.app.docs[h.app.active]
        .diagram
        .nodes
        .last()
        .unwrap()
        .clone();
    assert_eq!(added.kind, NodeKind::Task);
    assert_eq!(added.name, expected_name);
    assert!(
        added.lane.is_some(),
        "new element lands in the lane under the cursor"
    );
    assert_eq!(h.app.selection.len(), 1);
    assert!(h.app.selection.contains(&added.id));
    assert!(h.app.docs[h.app.active].dirty);
    assert_eq!(h.app.tool, Tool::Select);

    // Undo / redo through the keyboard.
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.node_count(), before);
    h.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(h.node_count(), before + 1);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.node_count(), before);
}

#[test]
fn click_drag_and_keyboard_nudge_move_elements() {
    let mut h = Harness::new();
    let start = h.node("Solicitar compra");
    let center = h.screen(start.center());
    h.click_at(center);
    assert_eq!(h.app.selection.len(), 1);
    assert!(h.app.selection.contains(&start.id));
    assert!(
        !h.app.docs[h.app.active].dirty,
        "a plain click must not dirty the document"
    );

    // A plain click must leave the element exactly where it was, even off the grid.
    assert_eq!(
        (h.node("Solicitar compra").x, h.node("Solicitar compra").y),
        (start.x, start.y)
    );

    // Drag by 60 x 30 screen pixels.
    let delta = egui::vec2(60.0, 30.0);
    h.press(center, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=4 {
        let p = center + delta * (i as f32 / 4.0);
        h.move_to(p);
    }
    h.release(center + delta, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    let moved = h.node("Solicitar compra");
    // Positions snap to the 10 px grid in world space, so compare against snapped targets.
    let snap10 = |v: f32| (v / 10.0).round() * 10.0;
    let expected_x = snap10(start.x + delta.x / h.app.view.zoom);
    let expected_y = snap10(start.y + delta.y / h.app.view.zoom);
    assert!(
        (moved.x - expected_x).abs() < 0.01,
        "x {} vs {expected_x}",
        moved.x
    );
    assert!(
        (moved.y - expected_y).abs() < 0.01,
        "y {} vs {expected_y}",
        moved.y
    );
    assert!((moved.x - start.x).abs() > 50.0 && (moved.y - start.y).abs() > 30.0);
    assert!(h.app.docs[h.app.active].dirty);

    // Undo puts it back exactly.
    h.key(Key::Z, Modifiers::COMMAND);
    let undone = h.node("Solicitar compra");
    assert!((undone.x - start.x).abs() < 0.01 && (undone.y - start.y).abs() < 0.01);

    // Arrow keys nudge the selection by one pixel, Shift+arrow by ten.
    h.click_at(center);
    h.key(Key::ArrowRight, Modifiers::NONE);
    let nudged = h.node("Solicitar compra");
    assert!(
        (nudged.x - start.x - 1.0).abs() < 0.01,
        "nudged x {}",
        nudged.x
    );
    h.key(Key::ArrowDown, Modifiers::SHIFT);
    let nudged = h.node("Solicitar compra");
    assert!(
        (nudged.y - start.y - 10.0).abs() < 0.01,
        "nudged y {}",
        nudged.y
    );
}

#[test]
fn marquee_selects_several_and_delete_removes_them() {
    let mut h = Harness::new();
    // Drag a marquee around "Cotar fornecedores" and "Negociar prazo".
    let a = h.node("Cotar fornecedores");
    let b = h.node("Negociar prazo");
    let p1 = h.screen(a.rect().min) - egui::vec2(14.0, 14.0);
    let p2 = h.screen(b.rect().max) + egui::vec2(14.0, 14.0);
    h.press(p1, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        h.move_to(p1 + (p2 - p1) * t);
    }
    h.release(p2, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    assert!(
        h.app.selection.contains(&a.id),
        "selection {:?}",
        h.app.selection
    );
    assert!(
        h.app.selection.contains(&b.id),
        "selection {:?}",
        h.app.selection
    );
    assert_eq!(h.app.selection.len(), 2);

    let nodes_before = h.node_count();
    let flows_before = h.flow_count();
    h.key(Key::Delete, Modifiers::NONE);
    assert_eq!(h.node_count(), nodes_before - 2);
    assert!(
        h.flow_count() < flows_before,
        "flows touching removed nodes are removed too"
    );
    assert!(
        h.app.issues.iter().any(|i| i.level == IssueLevel::Warning),
        "the verification panel should notice the gap: {:?}",
        h.app.issues
    );
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes_before);
    assert_eq!(h.flow_count(), flows_before);
}

#[test]
fn connect_tool_creates_and_deletes_flows() {
    let mut h = Harness::new();
    let from = h.node_id("Necessidade");
    let to = h.node_id("Negociar prazo");
    let flows = h.flow_count();
    h.app.tool = Tool::Connect;
    h.click(h.node("Necessidade").center());
    assert_eq!(h.app.connect_from, Some(from));
    assert_eq!(h.flow_count(), flows, "first click only picks the source");
    // Clicking a second element right away must not be mistaken for a double click.
    h.click(h.node("Negociar prazo").center());
    assert!(
        h.app.rename.is_none(),
        "fast clicks on different elements must not open rename"
    );
    assert!(h.app.quick_add.is_none());
    assert!(h.app.connect_from.is_none());
    assert_eq!(h.flow_count(), flows + 1);
    let added = h.app.docs[h.app.active]
        .diagram
        .flows
        .last()
        .unwrap()
        .clone();
    assert_eq!((added.from, added.to), (from, to));
    assert_eq!(h.app.selected_flow, Some(added.id));
    assert_eq!(
        h.app.tool,
        Tool::Connect,
        "the tool stays armed for more connections"
    );

    // Connecting the same pair again is refused with a friendly message.
    h.click(h.node("Necessidade").center());
    h.click(h.node("Negociar prazo").center());
    assert_eq!(h.flow_count(), flows + 1);
    assert!(h
        .app
        .toasts
        .iter()
        .any(|t| t.text.contains("já estão conectados")));

    // Delete removes the selected flow; undo brings it back.
    h.key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app.tool, Tool::Select);
    h.click_at(h.screen(egui::pos2(700.0, 600.0)));
    h.app.selected_flow = Some(added.id);
    h.app.selection.clear();
    h.key(Key::Delete, Modifiers::NONE);
    assert_eq!(h.flow_count(), flows);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.flow_count(), flows + 1);
}

#[test]
fn rename_in_place_and_typing_does_not_trigger_shortcuts() {
    let mut h = Harness::new();
    let id = h.node_id("Negociar prazo");
    let center = h.screen(h.node("Negociar prazo").center());
    h.double_click_at(center);
    assert!(
        h.app.rename.is_some(),
        "double click on an element starts renaming"
    );
    h.idle(2);

    // Ctrl+A inside the field must select the text, not every node on the canvas.
    h.key(Key::A, Modifiers::COMMAND);
    assert_eq!(
        h.app.selection.len(),
        1,
        "Ctrl+A while typing must not select all nodes"
    );
    h.text("Nova etapa");
    h.key(Key::Enter, Modifiers::NONE);
    assert!(h.app.rename.is_none(), "Enter commits the rename");
    let n = h.app.docs[h.app.active].diagram.node(id).unwrap().clone();
    assert_eq!(n.name, "Nova etapa");
    assert!(h.app.docs[h.app.active].dirty);

    // F2 renames the selected element and Escape cancels without changes.
    h.key(Key::F2, Modifiers::NONE);
    assert!(h.app.rename.is_some());
    h.idle(2);
    h.text("Descartar");
    h.key(Key::Escape, Modifiers::NONE);
    assert!(h.app.rename.is_none());
    let n = h.app.docs[h.app.active].diagram.node(id).unwrap().clone();
    assert_eq!(n.name, "Nova etapa", "Escape leaves the previous name");

    // Undo restores the original name.
    h.key(Key::Z, Modifiers::COMMAND);
    let n = h.app.docs[h.app.active].diagram.node(id).unwrap().clone();
    assert_eq!(n.name, "Negociar prazo");
}

#[test]
fn tabs_duplicate_and_validation_panel() {
    let mut h = Harness::new();
    let id = h.node_id("Solicitar compra");
    h.click(h.node("Solicitar compra").center());
    let nodes = h.node_count();
    let flows = h.flow_count();

    // Duplicate creates a copy plus copies of flows between duplicated nodes.
    h.key(Key::D, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes + 1);
    assert_eq!(h.flow_count(), flows);
    assert_eq!(h.app.selection.len(), 1);
    let dup_id = *h.app.selection.iter().next().unwrap();
    assert_ne!(dup_id, id);
    let orig = h.app.docs[h.app.active].diagram.node(id).unwrap().clone();
    let dup = h.app.docs[h.app.active]
        .diagram
        .node(dup_id)
        .unwrap()
        .clone();
    assert!((dup.x - orig.x - 24.0).abs() < 0.01 && (dup.y - orig.y - 24.0).abs() < 0.01);

    // The duplicate is unconnected, so the verification panel flags it and points at it.
    let issue = h.app.issues[0].clone();
    assert_eq!(issue.level, IssueLevel::Warning);
    assert_eq!(
        issue.node,
        Some(dup_id),
        "issue points at the duplicated element"
    );
    assert!(
        issue.text.contains("conexão") || issue.text.contains("continua"),
        "{}",
        issue.text
    );
    // Focusing an element brings it into view.
    h.app.center_on(
        h.app.docs[h.app.active]
            .diagram
            .node(dup_id)
            .unwrap()
            .center(),
    );
    h.idle(1);
    let screen = h.screen(
        h.app.docs[h.app.active]
            .diagram
            .node(dup_id)
            .unwrap()
            .center(),
    );
    assert!(h.app.canvas_rect.contains(screen));

    // A new tab starts empty with one lane, and closing returns to the first tab.
    h.key(Key::N, Modifiers::COMMAND);
    assert_eq!(h.app.docs.len(), 2);
    assert_eq!(h.app.active, 1);
    assert_eq!(h.node_count(), 0);
    assert_eq!(h.app.docs[h.app.active].diagram.lanes.len(), 1);
    h.key(Key::W, Modifiers::COMMAND); // not bound: stays on the same tab
    assert_eq!(h.app.docs.len(), 2);
    h.app.request_close(1);
    assert!(
        h.app.close_prompt.is_none(),
        "an untouched tab closes without asking"
    );
    assert_eq!(h.app.docs.len(), 1);
    assert_eq!(h.app.active, 0);

    // Closing a dirty tab asks first.
    h.app.push_undo();
    h.app.request_close(0);
    assert_eq!(h.app.close_prompt, Some(0));
}

#[test]
fn closing_the_window_with_unsaved_work_asks_first() {
    let mut h = Harness::new();
    h.close_requested = true;
    h.idle(1);
    assert!(!h.app.exit_prompt, "clean document closes normally");

    h.app.push_undo();
    assert!(h.app.docs[h.app.active].dirty);
    h.close_requested = true;
    h.idle(1);
    assert!(
        h.app.exit_prompt,
        "dirty document must show the exit prompt"
    );
    assert!(!h.app.allow_close);

    // Cancelling keeps the app open.
    h.app.exit_prompt = false;
    h.idle(1);
    assert!(!h.app.allow_close);
}

#[test]
fn large_diagram_stays_responsive_and_consistent() {
    // Build a 600-element, ~600-flow diagram and make sure routing, validation and
    // rendering a frame stay fast enough for interactive use.
    let mut d = Diagram::new("Teste de carga");
    let lane_id = d.alloc_id();
    d.lanes.push(Lane {
        id: lane_id,
        name: "Raia única".into(),
        y: 0.0,
        h: 6000.0,
    });
    let mut prev: Option<Id> = None;
    for i in 0..600 {
        let col = i % 30;
        let row = i / 30;
        let kind = match i % 7 {
            0 => NodeKind::Task,
            1 => NodeKind::UserTask,
            2 => NodeKind::ServiceTask,
            3 => NodeKind::ExclusiveGateway,
            4 => NodeKind::ScriptTask,
            5 => NodeKind::SubProcess,
            _ => NodeKind::Task,
        };
        let x = 80.0 + col as f32 * 260.0;
        let y = 60.0 + row as f32 * 150.0;
        let id = d.add_node(kind, &format!("Etapa {i}"), x, y);
        if let Some(p) = prev {
            d.add_flow(p, id, "");
        }
        prev = Some(id);
    }
    assert_eq!(d.nodes.len(), 600);
    assert_eq!(d.flows.len(), 599);

    let t0 = std::time::Instant::now();
    for f in &d.flows {
        let pts = d.flow_points(f);
        assert!(pts.len() >= 2);
    }
    let routing = t0.elapsed();
    let t1 = std::time::Instant::now();
    let issues = d.validate();
    let validation = t1.elapsed();
    // The chain ends on a plain task, so validation should flag exactly that dead end.
    assert!(
        issues
            .iter()
            .any(|i| i.node == prev && i.level == IssueLevel::Warning),
        "the dangling last task should be flagged: {:?}",
        issues.iter().map(|i| &i.text).collect::<Vec<_>>()
    );
    let b = d.bounds();
    assert!(b.width() > 7000.0 && b.height() > 2500.0);
    // Generous limits; in an optimised build these are well under a millisecond.
    assert!(
        routing < Duration::from_millis(250),
        "routing took {routing:?}"
    );
    assert!(
        validation < Duration::from_millis(250),
        "validation took {validation:?}"
    );

    // Rendering a frame of the big diagram headlessly also completes quickly.
    let ctx = egui::Context::default();
    ui::apply_style(&ctx);
    let cfg = io::Config {
        recent: Vec::new(),
        autosave: false,
        grid: true,
        snap: true,
    };
    let mut app = App::from_config(&ctx, cfg, None, None, false);
    app.docs[0].diagram = d;
    app.needs_fit = true;
    let mut time = 1.0;
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1500.0, 940.0),
        )),
        predicted_dt: 1.0 / 60.0,
        ..Default::default()
    };
    input
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(1.0);
    let _ = ctx.run(input.clone(), |c| app.frame(c));
    let t2 = std::time::Instant::now();
    for _ in 0..10 {
        time += 1.0 / 60.0;
        input.time = Some(time);
        let _ = ctx.run(input.clone(), |c| app.frame(c));
    }
    let per_frame = t2.elapsed() / 10;
    assert!(
        per_frame < Duration::from_millis(120),
        "frame took {per_frame:?}"
    );
}
