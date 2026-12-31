// SPDX-License-Identifier: MIT
//! Headless interface tests: the real `App::frame` is driven with synthetic input,
//! without opening a window.

use crate::app::App;
use crate::canvas::{DragState, Tool};
use crate::io;
use crate::model::*;
use crate::overlays;
use crate::routing;
use crate::ui;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportId};
use std::sync::Once;
use std::time::Duration;

static ISOLATE_APPDATA: Once = Once::new();
/// Theme tests write `config.json`; run them one at a time so parallel tests do
/// not overwrite each other's saved palette.
static CONFIG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// UI tests may click preference toggles. Keep those writes in a temporary
/// folder instead of changing the preferences of the person running the tests.
fn isolate_appdata() {
    ISOLATE_APPDATA.call_once(|| {
        let dir = std::env::temp_dir().join(format!(
            "gutoflow-modeler-tests-appdata-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        std::env::set_var("APPDATA", dir);
    });
}

struct Harness {
    ctx: egui::Context,
    app: App,
    time: f64,
    close_requested: bool,
    seen_commands: Vec<egui::ViewportCommand>,
}

impl Harness {
    fn new() -> Self {
        isolate_appdata();
        let ctx = egui::Context::default();
        ui::apply_style(&ctx, ui::Theme::Dark);
        let cfg = io::Config {
            recent: Vec::new(),
            autosave: false,
            grid: true,
            snap: true,
            precision: false,
            theme: ui::Theme::Dark,
            check_updates: false,
            last_update_check: 0,
        };
        let app = App::from_config(&ctx, cfg, None, None, false);
        let mut h = Self {
            ctx,
            app,
            time: 1.0,
            close_requested: false,
            seen_commands: Vec::new(),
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
        let output = self.ctx.run(input, |ctx| app.frame(ctx));
        if let Some(viewport) = output.viewport_output.get(&ViewportId::ROOT) {
            self.seen_commands.extend(viewport.commands.iter().cloned());
        }
    }

    fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(Vec::new());
        }
    }

    /// Lets the camera glide finish (0.44 s at the simulated 60 fps).
    fn settle_presentation(&mut self) {
        self.idle(36);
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

    fn set_diagram(&mut self, diagram: Diagram) {
        self.app.docs[self.app.active].diagram = diagram;
        self.app.selection.clear();
        self.app.selected_flow = None;
        self.app.needs_fit = true;
        self.idle(3);
    }

    fn diagram_snapshot(&self) -> String {
        format!("{:?}", self.app.docs[self.app.active].diagram)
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
fn autosave_bundle_saves_every_dirty_tab_and_recovers_them() {
    let mut h = Harness::new();
    isolate_appdata();
    io::clear_autosave();
    h.app.docs[0].diagram.name = "Aba um".into();
    h.app.docs[0].dirty = true;
    let mut second = Diagram::new("Aba dois");
    second.add_lane();
    h.app.docs.push(crate::app::Doc::new(second, None));
    h.app.docs[1].dirty = true;
    h.app.active = 1;
    h.app.autosave = true;
    h.app.last_autosave = std::time::Instant::now() - Duration::from_secs(21);
    h.idle(1);

    let bundle_path = io::autosave_bundle_path();
    assert!(bundle_path.exists(), "autosave bundle must be written");
    let loaded = io::load_autosave().expect("autosave bundle loads");
    assert_eq!(loaded.diagrams.len(), 2);
    assert_eq!(loaded.diagrams[0].name, "Aba um");
    assert_eq!(loaded.diagrams[1].name, "Aba dois");
    assert_eq!(loaded.active, 1);
    assert!(h.app.autosaved_label.is_some());

    // Reopening offers all dirty tabs and restores each one as its own tab.
    let ctx = egui::Context::default();
    ui::apply_style(&ctx, ui::Theme::Dark);
    let cfg = io::Config {
        recent: Vec::new(),
        autosave: false,
        grid: true,
        snap: true,
        precision: false,
        theme: ui::Theme::Dark,
        check_updates: false,
        last_update_check: 0,
    };
    let mut reopened = App::from_config(&ctx, cfg, None, None, true);
    let rec = reopened.recovery.as_ref().expect("recovery is offered");
    assert_eq!(rec.diagrams.len(), 2);
    assert_eq!(rec.when, loaded.saved_at);
    reopened.recover_pending();
    assert!(reopened.recovery.is_none());
    assert_eq!(reopened.docs.len(), 3);
    assert_eq!(reopened.docs[1].diagram.name, "Aba um");
    assert_eq!(reopened.docs[2].diagram.name, "Aba dois");
    assert_eq!(reopened.active, 2);
    assert!(reopened.docs[1].dirty && reopened.docs[2].dirty);
    assert!(reopened.docs[1].path.is_none() && reopened.docs[2].path.is_none());
    assert!(!bundle_path.exists(), "recovery consumes the autosave file");
    io::clear_autosave();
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
    ui::apply_style(&ctx, ui::Theme::Dark);
    let cfg = io::Config {
        recent: Vec::new(),
        autosave: false,
        grid: true,
        snap: true,
        precision: false,
        theme: ui::Theme::Dark,
        check_updates: false,
        last_update_check: 0,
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

#[test]
fn clicking_element_opens_creation_window_and_dragging_tile_drops_connected_node_where_released() {
    let mut h = Harness::new();
    let source = h.node("Solicitar compra");
    let nodes_before = h.node_count();
    let flows_before = h.flow_count();

    h.click(source.center());
    assert!(
        h.app.quick_next.is_some(),
        "clicking an element opens the creation window"
    );
    h.idle(2);
    let popup = h.app.quick_next_rect;
    assert!(
        popup.is_positive(),
        "popup has a visible rectangle: {popup:?}"
    );
    assert!(
        h.app.canvas_rect.contains(popup.center()),
        "popup {popup:?} should stay over the canvas {:?}",
        h.app.canvas_rect
    );
    assert_eq!(
        h.node_count(),
        nodes_before,
        "opening the window creates nothing yet"
    );

    let kinds = routing::successor_kinds();
    assert_eq!(
        kinds.len(),
        11,
        "all kinds except the start event can be created"
    );
    assert!(kinds.iter().all(|k| *k != NodeKind::StartEvent));
    let tiles = overlays::quick_next_tile_rects(popup.min, &kinds);
    let task_tile = tiles
        .iter()
        .find(|(kind, _)| *kind == NodeKind::Task)
        .expect("task tile")
        .1;

    // A plain click chooses nothing: the element only exists after a drag.
    h.click_at(task_tile.center());
    h.idle(1);
    assert_eq!(h.node_count(), nodes_before);
    assert_eq!(h.flow_count(), flows_before);
    assert!(h.app.quick_next.is_some(), "a click keeps the window open");
    assert!(h.app.drag.is_none(), "a click does not start a drag");

    let target_world = source.center() + egui::vec2(360.0, 220.0);
    let target_screen = h.screen(target_world);
    assert!(
        h.app.canvas_rect.contains(target_screen),
        "test drop point {target_screen:?} must be visible in {:?}",
        h.app.canvas_rect
    );
    let start_screen = task_tile.center();
    h.press(start_screen, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.move_to(start_screen + (target_screen - start_screen) * t);
        h.idle(1);
    }

    assert!(h.app.quick_next.is_none(), "dragging out closes the window");
    let preview = match &h.app.drag {
        Some(DragState::NewSuccessor {
            kind,
            preview: Some(preview),
            ..
        }) => {
            assert_eq!(*kind, NodeKind::Task);
            preview.clone()
        }
        _ => panic!("dragging a tile must start the live successor preview"),
    };
    assert_eq!(
        h.node_count(),
        nodes_before,
        "the preview is provisional until the pointer is released"
    );
    assert_eq!(h.flow_count(), flows_before);
    let preview_node = preview.diagram.node(preview.node_id).expect("preview node");
    let delta = preview_node.center() - target_world;
    assert!(
        delta.x.abs() <= 5.01 && delta.y.abs() <= 5.01,
        "the ghost follows the pointer with grid snap: {:?} vs {:?}",
        preview_node.center(),
        target_world
    );
    let preview_flow = preview
        .diagram
        .flow(preview.flow_id)
        .expect("preview arrow");
    assert_eq!(preview_flow.from, source.id);
    assert_eq!(preview_flow.to, preview.node_id);
    let preview_pts = preview.diagram.flow_points(preview_flow);
    assert!(preview_pts.len() >= 2);
    for seg in preview_pts.windows(2) {
        assert!(
            (seg[1].x - seg[0].x).abs() < 0.05 || (seg[1].y - seg[0].y).abs() < 0.05,
            "the live arrow must be orthogonal: {preview_pts:?}"
        );
    }

    h.release(target_screen, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    assert!(h.app.drag.is_none());
    assert!(h.app.quick_next.is_none());
    assert_eq!(h.node_count(), nodes_before + 1);
    assert_eq!(h.flow_count(), flows_before + 1);
    let d = &h.app.docs[h.app.active].diagram;
    let added_id = *h
        .app
        .selection
        .iter()
        .next()
        .expect("the new element is selected");
    let added = d.node(added_id).expect("new element").clone();
    assert_eq!(added.id, preview.node_id);
    assert_eq!(added.kind, NodeKind::Task);
    assert_eq!(added.center(), preview_node.center());
    // The drop follows the pointer instead of snapping to the old aligned slot.
    assert!((added.center().x - source.center().x).abs() > 100.0);
    assert!((added.center().y - source.center().y).abs() > 100.0);
    assert_eq!(
        d.lane_at(added.center().y).map(|lane| lane.id),
        added.lane,
        "the dropped element belongs to the lane under the pointer"
    );
    let added_flow = d.flow(preview.flow_id).expect("arrow from source to drop");
    assert_eq!(added_flow.from, source.id);
    assert_eq!(added_flow.to, added.id);
    let pts = d.flow_points(added_flow);
    assert!(pts.len() >= 2);
    for seg in pts.windows(2) {
        assert!(
            (seg[1].x - seg[0].x).abs() < 0.05 || (seg[1].y - seg[0].y).abs() < 0.05,
            "new arrow must be straight/orthogonal: {pts:?}"
        );
    }
    assert!(d.flows.iter().all(|flow| flow.id != added.id));
    assert!(h.app.docs[h.app.active].dirty);

    // Element + arrow are one undo step.
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes_before);
    assert_eq!(h.flow_count(), flows_before);
    h.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes_before + 1);
    assert_eq!(h.flow_count(), flows_before + 1);
}

#[test]
fn dragging_successor_with_precision_replans_its_arrow_live() {
    let mut h = Harness::new();
    let mut d = Diagram::new("Precisão ao arrastar");
    let lane = d.alloc_id();
    d.lanes.push(Lane {
        id: lane,
        name: "Raia".into(),
        y: 0.0,
        h: 800.0,
    });
    d.add_node(NodeKind::StartEvent, "Início", 60.0, 366.0);
    d.add_node(NodeKind::Task, "Bloqueio", 300.0, 353.0);
    h.set_diagram(d);
    h.app.set_precision(true);
    h.idle(2);

    let source = h.node("Início");
    let blocker = h.node("Bloqueio");
    let target_one = egui::pos2(780.0, 390.0);
    let target_one_screen = h.screen(target_one);
    assert!(h.app.canvas_rect.contains(target_one_screen));

    h.click(source.center());
    h.idle(2);
    let popup = h.app.quick_next_rect;
    let kinds = routing::successor_kinds();
    let task_tile = overlays::quick_next_tile_rects(popup.min, &kinds)
        .into_iter()
        .find(|(kind, _)| *kind == NodeKind::Task)
        .expect("task tile")
        .1;
    let start = task_tile.center();
    h.press(start, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.move_to(start + (target_one_screen - start) * t);
        h.idle(1);
    }
    h.idle(1);

    let first = match &h.app.drag {
        Some(DragState::NewSuccessor {
            preview: Some(preview),
            ..
        }) => preview.clone(),
        _ => panic!("the successor should still be dragged with a live preview"),
    };
    let first_node = first.diagram.node(first.node_id).unwrap().clone();
    let first_flow = first.diagram.flow(first.flow_id).unwrap().clone();
    let first_pts = first.diagram.flow_points(&first_flow);
    let automatic = routing::expand_route(source.rect(), first_node.rect(), None, None, &[]);
    assert!(
        !routing::node_overlap_groups(&automatic, blocker.rect()).is_empty(),
        "the automatic route would cross the blocker"
    );
    assert!(
        routing::node_overlap_groups(&first_pts, blocker.rect()).is_empty(),
        "Precision must detour around the blocker while the tile is still dragged: {first_pts:?}"
    );
    assert!(
        first_flow.is_custom_route(),
        "the live precision detour is stored in the preview"
    );
    assert!(
        first.overlaps.is_empty(),
        "the live preview should report the precision-cleaned diagram: {:?}",
        first.overlaps
    );

    // Moving the pointer updates the same preview immediately, before any drop.
    let target_two = egui::pos2(640.0, 120.0);
    let target_two_screen = h.screen(target_two);
    assert!(h.app.canvas_rect.contains(target_two_screen));
    let previous_screen = h.screen(first_node.center());
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        h.move_to(previous_screen + (target_two_screen - previous_screen) * t);
        h.idle(1);
    }
    let second = match &h.app.drag {
        Some(DragState::NewSuccessor {
            preview: Some(preview),
            ..
        }) => preview.clone(),
        _ => panic!("the live preview should survive moving the pointer"),
    };
    let second_node = second.diagram.node(second.node_id).unwrap().clone();
    let second_flow = second.diagram.flow(second.flow_id).unwrap();
    let second_pts = second.diagram.flow_points(second_flow);
    assert_ne!(second_node.center(), first_node.center());
    assert!(
        (second_node.center() - target_two).length() < 8.0,
        "the ghost follows the new pointer position"
    );
    assert_ne!(
        second_pts, first_pts,
        "the arrow is recalculated at the new pointer position while dragging"
    );

    h.release(target_two_screen, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    let d = &h.app.docs[h.app.active].diagram;
    let committed = d.flow(second.flow_id).expect("committed arrow");
    assert_eq!(d.flow_points(committed), second_pts);
}

#[test]
fn precision_replans_existing_arrows_live_while_an_element_is_dragged() {
    let mut h = Harness::new();
    let mut d = Diagram::new("Precisão ao mover");
    let lane = d.alloc_id();
    d.lanes.push(Lane {
        id: lane,
        name: "Raia".into(),
        y: 0.0,
        h: 900.0,
    });
    let a = d.add_node(NodeKind::Task, "A", 60.0, 200.0);
    let b = d.add_node(NodeKind::Task, "B", 650.0, 200.0);
    let c = d.add_node(NodeKind::Task, "C", 350.0, 520.0);
    let flow = d.add_flow(a, b, "").unwrap();
    h.set_diagram(d);
    h.app.set_precision(true);
    h.idle(2);

    let before = {
        let d = &h.app.docs[h.app.active].diagram;
        d.flow_points(d.flow(flow).unwrap())
    };
    let original_c = h.node("C");
    let original_a = h.node("A");
    let target_center = egui::pos2(434.0, 237.0);
    let start_screen = h.screen(original_c.center());
    let target_screen = h.screen(target_center);
    assert!(h.app.canvas_rect.contains(target_screen));
    h.press(start_screen, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.move_to(start_screen + (target_screen - start_screen) * t);
        h.idle(1);
    }
    h.idle(1);
    assert!(matches!(
        h.app.drag,
        Some(DragState::Move { moved: true, .. })
    ));
    let d = &h.app.docs[h.app.active].diagram;
    let c_now = d.node(c).unwrap().clone();
    assert!(
        (c_now.center() - target_center).length() < 6.0,
        "the element follows the pointer: {:?}",
        c_now.center()
    );
    let a_rect = d.node(original_a.id).unwrap().rect();
    let b_rect = d.node(b).unwrap().rect();
    assert!(
        a_rect.right() < c_now.rect().left() && c_now.rect().right() < b_rect.left(),
        "the dragged element sits in the middle of the A→B straight line"
    );
    let during = d.flow_points(d.flow(flow).unwrap());
    assert_ne!(
        during, before,
        "the existing arrow must already be replanned before the mouse is released"
    );
    assert!(
        routing::node_overlap_groups(&during, c_now.rect()).is_empty(),
        "live Precision keeps the existing arrow off the dragged element: {during:?}"
    );

    h.release(target_screen, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    assert!(h.app.drag.is_none());
    h.key(Key::Z, Modifiers::COMMAND);
    h.idle(1);
    let d = &h.app.docs[h.app.active].diagram;
    assert_eq!(d.node(c).unwrap().center(), original_c.center());
    assert_eq!(d.flow_points(d.flow(flow).unwrap()), before);
}

#[test]
fn creation_window_stays_inside_canvas_near_right_edge_and_closes_on_escape() {
    let mut h = Harness::new();
    let source = h.node("Concluído");
    h.click(source.center());
    h.idle(2);
    let popup = h.app.quick_next_rect;
    assert!(popup.is_positive());
    assert!(
        popup.left() >= h.app.canvas_rect.left()
            && popup.right() <= h.app.canvas_rect.right()
            && popup.top() >= h.app.canvas_rect.top()
            && popup.bottom() <= h.app.canvas_rect.bottom(),
        "popup {popup:?} escaped canvas {:?}",
        h.app.canvas_rect
    );
    h.key(Key::Escape, Modifiers::NONE);
    assert!(
        h.app.quick_next.is_none(),
        "Escape closes the creation window"
    );
    assert_eq!(h.node_count(), 12);
}

#[test]
fn dragging_element_to_palette_shows_delete_state_then_deletes_with_undo() {
    let mut h = Harness::new();
    let target = h.node("Negociar prazo");
    let nodes_before = h.node_count();
    let flows_before = h.flow_count();
    let palette = h.app.palette_rect;
    assert!(palette.is_positive(), "palette bounds are recorded");
    let start = h.screen(target.center());
    let end = palette.center();

    h.press(start, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        h.move_to(start + (end - start) * t);
        h.idle(1);
    }
    assert!(
        matches!(h.app.drag, Some(DragState::Move { moved: true, .. })),
        "the element is being dragged"
    );
    assert!(
        h.app.palette_drop_active,
        "hovering the palette with dragged elements activates the red delete target"
    );
    assert_eq!(
        h.node_count(),
        nodes_before,
        "nothing is deleted before release"
    );

    h.release(end, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    assert!(!h.app.palette_drop_active);
    assert_eq!(h.node_count(), nodes_before - 1);
    assert!(h.app.docs[h.app.active].diagram.node(target.id).is_none());
    assert!(h.flow_count() < flows_before);
    assert!(h.app.selection.is_empty());
    assert!(h.app.selected_flow.is_none());
    assert!(h.app.docs[h.app.active].dirty);
    assert!(h.app.toasts.iter().any(|t| t.text.contains("excluído")));

    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes_before);
    assert_eq!(h.flow_count(), flows_before);
    assert!(h.app.docs[h.app.active].diagram.node(target.id).is_some());
    h.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(h.node_count(), nodes_before - 1);
}

#[test]
fn dragging_an_arrow_segment_keeps_right_angles_and_is_undoable() {
    let mut h = Harness::new();
    let d = h.app.docs[h.app.active].diagram.clone();
    let flow = d
        .flows
        .iter()
        .find(|f| {
            d.node(f.from).map(|n| n.name.as_str()) == Some("Necessidade")
                && d.node(f.to).map(|n| n.name.as_str()) == Some("Solicitar compra")
        })
        .expect("sample start arrow")
        .clone();
    let original_pts = d.flow_points(&flow);
    let original_mid = original_pts[0] + (original_pts[1] - original_pts[0]) * 0.5;
    let start = h.screen(original_mid);
    let delta = egui::vec2(0.0, 46.0);
    h.press(start, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    assert_eq!(h.app.selected_flow, Some(flow.id));
    assert!(matches!(h.app.drag, Some(DragState::FlowSegment { .. })));
    for i in 1..=5 {
        h.move_to(start + delta * (i as f32 / 5.0));
    }
    h.release(start + delta, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);

    let adjusted = h.app.docs[h.app.active]
        .diagram
        .flow(flow.id)
        .unwrap()
        .clone();
    assert!(adjusted.is_custom_route(), "dragging stores a custom route");
    let pts = h.app.docs[h.app.active].diagram.flow_points(&adjusted);
    assert!(pts.len() >= 4, "dog-leg should add bends: {pts:?}");
    for (i, seg) in pts.windows(2).enumerate() {
        assert!(seg[1].x - seg[0].x != 0.0 || seg[1].y - seg[0].y != 0.0);
        assert!(
            (seg[1].x - seg[0].x).abs() < 0.05 || (seg[1].y - seg[0].y).abs() < 0.05,
            "segment {i} is diagonal: {seg:?}"
        );
    }
    assert!(
        pts.iter().any(|p| p.y > original_mid.y + 20.0),
        "the dragged segment moved down: {pts:?}"
    );
    let ar = h.app.docs[h.app.active]
        .diagram
        .node(flow.from)
        .unwrap()
        .rect();
    let br = h.app.docs[h.app.active]
        .diagram
        .node(flow.to)
        .unwrap()
        .rect();
    assert!((pts[0] - Port::Right.point(ar)).length() < 0.05);
    assert!((*pts.last().unwrap() - Port::Left.point(br)).length() < 0.05);
    assert!(h.app.docs[h.app.active].dirty);

    h.key(Key::Z, Modifiers::COMMAND);
    let restored = h.app.docs[h.app.active]
        .diagram
        .flow(flow.id)
        .unwrap()
        .clone();
    assert!(
        !restored.is_custom_route(),
        "undo restores the automatic route"
    );
    assert_eq!(
        h.app.docs[h.app.active].diagram.flow_points(&restored),
        original_pts
    );
    h.key(Key::Y, Modifiers::COMMAND);
    assert!(h.app.docs[h.app.active]
        .diagram
        .flow(flow.id)
        .unwrap()
        .is_custom_route());
}

#[test]
fn precision_toggle_disables_alerts_and_replans_existing_overlaps() {
    let mut h = Harness::new();
    let mut d = Diagram::new("Precisão");
    d.add_lane();
    let a = d.add_node(NodeKind::Task, "A", 40.0, 200.0);
    let b = d.add_node(NodeKind::Task, "B", 700.0, 200.0);
    let block1 = d.add_node(NodeKind::Task, "Bloqueio 1", 250.0, 185.0);
    let block2 = d.add_node(NodeKind::Task, "Bloqueio 2", 470.0, 185.0);
    let old_flow = d.add_flow(a, b, "").unwrap();
    let l = d.add_node(NodeKind::Task, "L", 40.0, 500.0);
    let r = d.add_node(NodeKind::Task, "R", 700.0, 500.0);
    let block3 = d.add_node(NodeKind::Task, "Bloqueio 3", 350.0, 485.0);
    h.set_diagram(d);
    let old_before = h.app.docs[0]
        .diagram
        .flow_points(h.app.docs[0].diagram.flow(old_flow).unwrap());
    h.idle(2);
    assert!(
        h.app.overlaps.is_empty(),
        "Precision off must hide every red alert: {:?}",
        h.app.overlaps
    );
    assert_eq!(
        h.app.docs[0].diagram.overlaps().len(),
        2,
        "the old arrow still crosses two nodes geometrically: {:?}",
        h.app.docs[0].diagram.overlaps()
    );
    let old_nodes: Vec<Id> = h.app.docs[0]
        .diagram
        .overlaps()
        .into_iter()
        .filter_map(|o| match o.kind {
            routing::OverlapKind::Node { node, .. } => Some(node),
            _ => None,
        })
        .collect();
    assert!(old_nodes.contains(&block1) && old_nodes.contains(&block2));

    // Turning Precision on replans the existing connection as one undo step.
    h.app.set_precision(true);
    h.idle(2);
    let old_after_toggle = h.app.docs[0]
        .diagram
        .flow_points(h.app.docs[0].diagram.flow(old_flow).unwrap());
    assert_ne!(
        old_before, old_after_toggle,
        "the old crossing arrow should be replanned when Precision turns on"
    );
    assert!(
        h.app.overlaps.is_empty(),
        "no alerts remain after replanning: {:?}",
        h.app.overlaps
    );
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(
        old_before,
        h.app.docs[0]
            .diagram
            .flow_points(h.app.docs[0].diagram.flow(old_flow).unwrap()),
        "undo restores the previous route"
    );
    h.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(
        old_after_toggle,
        h.app.docs[0]
            .diagram
            .flow_points(h.app.docs[0].diagram.flow(old_flow).unwrap()),
        "redo restores the precision route"
    );
    assert!(h.app.overlaps.is_empty());

    // A new connection gets a stored precision route that avoids the blocker
    // and all existing arrows without disturbing their routes.
    h.app.add_flow(l, r, "");
    let new_flow_id = h.app.selected_flow.expect("new flow selected");
    h.idle(2);
    let diagram = &h.app.docs[0].diagram;
    let new_flow = diagram.flow(new_flow_id).unwrap().clone();
    assert!(
        new_flow.is_custom_route(),
        "precision result is persisted as bends"
    );
    let new_pts = diagram.flow_points(&new_flow);
    for seg in new_pts.windows(2) {
        assert!(
            (seg[1].x - seg[0].x).abs() < 0.05 || (seg[1].y - seg[0].y).abs() < 0.05,
            "precision route is orthogonal: {new_pts:?}"
        );
    }
    let block3_rect = diagram.node(block3).unwrap().rect();
    let hits: usize = routing::node_overlap_groups(&new_pts, block3_rect).len();
    assert_eq!(
        hits, 0,
        "new arrow should dodge the blocking element: {new_pts:?}"
    );
    assert_eq!(
        h.app.overlaps.len(),
        0,
        "the new arrow enters clean: {:?}",
        h.app.overlaps
    );
    assert_eq!(
        old_after_toggle,
        diagram.flow_points(diagram.flow(old_flow).unwrap()),
        "old arrows stay untouched when new ones are routed"
    );

    // Turning Precision off hides alerts and new arrows return to automatic routing.
    h.app.set_precision(false);
    h.idle(2);
    assert!(h.app.overlaps.is_empty());
    assert_eq!(
        new_pts,
        h.app.docs[0]
            .diagram
            .flow_points(h.app.docs[0].diagram.flow(new_flow_id).unwrap())
    );
    h.app.add_flow(l, b, "");
    let auto_flow_id = h.app.selected_flow.expect("new flow selected");
    h.idle(2);
    let auto_flow = h.app.docs[0]
        .diagram
        .flow(auto_flow_id)
        .expect("created flow");
    assert!(
        !auto_flow.is_custom_route(),
        "Precision off uses the classic automatic route"
    );
    assert!(
        h.app.overlaps.is_empty(),
        "Precision off keeps alerts hidden: {:?}",
        h.app.overlaps
    );
}

#[test]
fn precision_toggle_cleans_bundled_sample_only_while_enabled() {
    let mut h = Harness::new();
    h.idle(2);
    assert!(
        h.app.overlaps.is_empty(),
        "sample starts with Precision off and no red alerts"
    );
    assert!(
        !h.app.docs[0].diagram.overlaps().is_empty(),
        "the sample still has geometry that needs replanning"
    );
    h.app.set_precision(true);
    h.idle(2);
    assert!(
        h.app.overlaps.is_empty(),
        "turning Precision on replans every conflicting sample arrow: {:?}",
        h.app.overlaps
    );
    h.app.set_precision(false);
    h.idle(2);
    assert!(
        h.app.overlaps.is_empty(),
        "turning Precision off hides alerts again"
    );
}

#[test]
fn startup_with_precision_enabled_replans_the_sample_before_the_first_frame() {
    isolate_appdata();
    let ctx = egui::Context::default();
    ui::apply_style(&ctx, ui::Theme::Dark);
    let cfg = io::Config {
        recent: Vec::new(),
        autosave: false,
        grid: true,
        snap: true,
        precision: true,
        theme: ui::Theme::Dark,
        check_updates: false,
        last_update_check: 0,
    };
    let mut app = App::from_config(&ctx, cfg, None, None, false);
    assert!(
        app.docs[0].diagram.overlaps().is_empty(),
        "the sample opened with Precision on should already be replanned: {:?}",
        app.docs[0].diagram.overlaps()
    );
    assert!(app.docs[0].diagram.flows.iter().any(Flow::is_custom_route));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1500.0, 940.0),
        )),
        predicted_dt: 1.0 / 60.0,
        ..Default::default()
    };
    let _ = ctx.run(input, |c| app.frame(c));
    assert!(
        app.overlaps.is_empty(),
        "no red alerts on the first frame when Precision is on: {:?}",
        app.overlaps
    );
}

#[test]
fn dragging_near_an_existing_alignment_magnetizes_and_draws_the_ruler() {
    let mut h = Harness::new();
    let mut d = Diagram::new("Ímã");
    d.add_lane();
    let a = d.add_node(NodeKind::Task, "A", 100.0, 106.0);
    let b = d.add_node(NodeKind::Task, "B", 400.0, 103.0);
    h.set_diagram(d);
    let target = h.node("B");
    let other = h.node("A");
    assert_eq!(other.id, a);
    let start = h.screen(target.center());
    let end = h.screen(target.center() + egui::vec2(0.0, 3.0));
    h.press(start, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=3 {
        h.move_to(start + (end - start) * (i as f32 / 3.0));
    }
    // The guide function used by the canvas reports the shared centre line.
    let (_, guides) =
        routing::alignment_guides(&h.app.docs[h.app.active].diagram, &[target.id], 0.6);
    assert!(
        guides.iter().any(|y| (y - other.center().y).abs() < 0.01),
        "alignment ruler should be visible at the shared centre: {guides:?}"
    );
    h.release(end, PointerButton::Primary, Modifiers::NONE);
    h.idle(1);
    let moved = h.node("B");
    let stationary = h.node("A");
    assert_eq!(moved.id, b);
    assert_eq!(moved.x, 400.0);
    assert_eq!(moved.y, stationary.y);
    assert!(
        (moved.center().y - stationary.center().y).abs() < 0.01,
        "magnetism should snap the element to the shared ruler: {} vs {}",
        moved.center().y,
        stationary.center().y
    );
    assert!(h.app.docs[h.app.active].dirty);
}

#[test]
fn theme_button_shortcut_and_restart_keep_the_chosen_palette() {
    let _config = CONFIG_LOCK.lock().unwrap();
    let mut h = Harness::new();
    assert_eq!(h.app.theme, ui::Theme::Dark);
    let toggle = h.app.theme_toggle_rect;
    assert!(toggle.is_positive(), "the theme button has a real hit area");
    assert!(
        toggle.bottom() < h.app.canvas_rect.top() && toggle.width() >= 100.0,
        "the button lives in the always-visible top bar: {toggle:?}"
    );
    let undo_before = h.app.docs[h.app.active].undo.len();
    let redo_before = h.app.docs[h.app.active].redo.len();
    let dirty_before = h.app.docs[h.app.active].dirty;

    h.click_at(toggle.center());
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Light);
    assert_eq!(ui::active_theme(&h.ctx), ui::Theme::Light);
    assert!(ui::palette(&h.ctx).is_light);
    assert!(!h.ctx.style().visuals.dark_mode);
    assert_eq!(io::load_config().theme, ui::Theme::Light);
    assert_eq!(
        h.app.docs[h.app.active].undo.len(),
        undo_before,
        "changing the theme is not a diagram edit"
    );
    assert_eq!(h.app.docs[h.app.active].redo.len(), redo_before);
    assert_eq!(h.app.docs[h.app.active].dirty, dirty_before);

    h.click_at(h.app.theme_toggle_rect.center());
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Dark);
    assert_eq!(ui::active_theme(&h.ctx), ui::Theme::Dark);
    assert!(h.ctx.style().visuals.dark_mode);
    assert_eq!(io::load_config().theme, ui::Theme::Dark);

    // The shortcut works even when a text field is focused.
    let command_shift = Modifiers {
        command: true,
        shift: true,
        ..Modifiers::NONE
    };
    h.key(Key::L, command_shift);
    assert_eq!(h.app.theme, ui::Theme::Light);
    assert_eq!(io::load_config().theme, ui::Theme::Light);

    // Selecting content in the light theme still exercises all canvas overlays.
    let target = h.node("Solicitar compra");
    h.click(target.center());
    h.idle(2);
    assert!(h.app.quick_next.is_some());
    assert_eq!(ui::active_theme(&h.ctx), ui::Theme::Light);
    h.key(Key::Escape, Modifiers::NONE);

    // A fresh session loads both the saved theme and its full palette.
    let ctx = egui::Context::default();
    let app = App::from_config(&ctx, io::load_config(), None, None, false);
    assert_eq!(app.theme, ui::Theme::Light);
    assert_eq!(ui::active_theme(&ctx), ui::Theme::Light);
    assert!(ui::palette(&ctx).is_light);
}

#[test]
fn theme_switch_uses_official_icon_and_updates_window_icon() {
    let _config = CONFIG_LOCK.lock().unwrap();
    let mut h = Harness::new();
    let dark_icon = crate::icon::window_icon(ui::Theme::Dark);
    let light_icon = crate::icon::window_icon(ui::Theme::Light);
    assert_ne!(dark_icon.rgba, light_icon.rgba);
    assert_ne!(
        h.app.icons.get(ui::Theme::Dark).id(),
        h.app.icons.get(ui::Theme::Light).id()
    );

    h.click_at(h.app.theme_toggle_rect.center());
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Light);
    assert!(
        h.seen_commands.iter().any(|command| matches!(
            command,
            egui::ViewportCommand::Icon(Some(icon)) if icon.rgba == light_icon.rgba
        )),
        "clicking the theme button must send the light-theme window icon"
    );

    h.key(
        Key::L,
        Modifiers {
            command: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Dark);
    assert!(
        h.seen_commands.iter().any(|command| matches!(
            command,
            egui::ViewportCommand::Icon(Some(icon)) if icon.rgba == dark_icon.rgba
        )),
        "Ctrl+Shift+L must send the dark-theme window icon"
    );
}

#[test]
fn presentation_mode_is_read_only_and_escape_returns_to_editor() {
    let mut h = Harness::new();
    let before = h.diagram_snapshot();
    let editor_canvas = h.app.canvas_rect;
    let undo_before = h.app.docs[h.app.active].undo.len();

    // Start from an editing state: selected element and the creation popup open.
    let start = h.node("Solicitar compra");
    h.click_at(h.screen(start.center()));
    assert!(h.app.selection.contains(&start.id));
    assert!(h.app.quick_next.is_some());

    // F5 enters; every editing state is closed, and the ESC warning is shown again.
    h.key(Key::F5, Modifiers::NONE);
    assert!(h.app.presenting);
    assert!(h.app.selection.is_empty());
    assert!(h.app.selected_flow.is_none());
    assert!(h.app.quick_next.is_none());
    assert!(h.app.quick_add.is_none());
    assert!(h.app.rename.is_none());
    assert!(h.app.presentation.hint_active());
    assert!(h.app.presentation.hint_started.is_some());
    assert!(crate::presentation::HINT_TEXT.contains("ESC"));
    assert!(!h.app.presentation.top_open);
    assert!(!h.app.presentation.bottom_open);
    assert!(
        h.app.canvas_rect.width() > editor_canvas.width() + 400.0,
        "palette, inspector and toolbars are hidden: {:?} vs {:?}",
        h.app.canvas_rect,
        editor_canvas
    );
    // The editor chrome leaves in a short drawer animation; afterwards the
    // presentation accepts view interaction.
    h.idle(40);
    assert!(!h.app.presentation.is_entering());

    // Clicking, double-clicking and dragging over the diagram never edits it.
    let center = h.screen(start.center());
    h.click_at(center);
    assert!(h.app.selection.is_empty());
    assert!(h.app.quick_next.is_none());
    assert!(h.app.rename.is_none());
    let empty_spot = h.app.canvas_rect.left_top() + egui::vec2(30.0, 170.0);
    h.double_click_at(empty_spot);
    assert!(h.app.quick_add.is_none());
    assert!(h.app.quick_next.is_none());
    let pan_before = h.app.view.pan;
    h.press(center, PointerButton::Primary, Modifiers::NONE);
    for i in 1..=4 {
        h.move_to(center + egui::vec2(20.0 * i as f32, 10.0 * i as f32));
    }
    h.release(
        center + egui::vec2(80.0, 40.0),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    h.idle(1);
    assert!((h.app.view.pan.x - pan_before.x - 80.0).abs() < 0.01);
    assert!((h.app.view.pan.y - pan_before.y - 40.0).abs() < 0.01);
    assert_eq!(h.node("Solicitar compra").x, start.x);
    assert_eq!(h.node("Solicitar compra").y, start.y);

    // Editing shortcuts are ignored; view shortcuts still work.
    let theme = h.app.theme;
    let docs = h.app.docs.len();
    h.key(Key::A, Modifiers::COMMAND);
    h.key(Key::D, Modifiers::COMMAND);
    h.key(Key::Delete, Modifiers::NONE);
    h.key(Key::F2, Modifiers::NONE);
    h.key(Key::V, Modifiers::NONE);
    h.key(Key::C, Modifiers::NONE);
    h.key(Key::N, Modifiers::COMMAND);
    h.key(Key::ArrowRight, Modifiers::NONE);
    h.key(Key::Z, Modifiers::COMMAND);
    h.key(
        Key::L,
        Modifiers {
            command: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    assert!(h.app.selection.is_empty());
    assert_eq!(h.app.tool, Tool::Select);
    assert_eq!(h.app.docs.len(), docs);
    assert_eq!(h.app.theme, theme);
    assert!(h.app.quick_next.is_none());
    assert!(!h.app.docs[h.app.active].dirty);
    assert_eq!(h.diagram_snapshot(), before);
    assert_eq!(h.app.docs[h.app.active].undo.len(), undo_before);

    let fitted_zoom = h.app.view.zoom;
    h.key(Key::Equals, Modifiers::COMMAND);
    assert!(h.app.view.zoom > fitted_zoom + 0.01);
    h.key(Key::Num0, Modifiers::COMMAND);
    h.idle(35);
    assert!((h.app.view.zoom - fitted_zoom).abs() < 0.001);
    h.key(Key::Minus, Modifiers::COMMAND);
    assert!(h.app.view.zoom < fitted_zoom - 0.01);
    h.key(Key::Num0, Modifiers::COMMAND);
    h.idle(35);

    // Leave with ESC; the editor comes back with the same diagram and history.
    h.key(Key::Escape, Modifiers::NONE);
    assert!(!h.app.presenting);
    assert!(!h.app.presentation.hint_active());
    h.idle(2);
    assert!((h.app.canvas_rect.width() - editor_canvas.width()).abs() < 1.0);
    assert_eq!(h.diagram_snapshot(), before);
    assert!(!h.app.docs[h.app.active].dirty);
    assert_eq!(h.app.docs[h.app.active].undo.len(), undo_before);

    // The warning expires, but entering again through the toolbar always shows it.
    h.app.presentation.hint_started = Some(std::time::Instant::now() - Duration::from_secs(30));
    assert!(!h.app.presentation.hint_active());
    let present_button = h.app.present_button_rect;
    assert!(
        present_button.is_positive(),
        "the toolbar exposes the presentation entry"
    );
    h.click_at(present_button.center());
    h.idle(40);
    assert!(h.app.presenting);
    assert!(h.app.presentation.hint_active());

    // Reaching the top edge reveals the exit control; clicking it returns to the editor.
    h.move_to(egui::pos2(750.0, 1.0));
    h.idle(20);
    assert!(h.app.presentation.top_open);
    let exit_rect = h.app.presentation.exit_button;
    assert!(exit_rect.is_positive());
    assert!(h.app.presentation.top_bar.contains(exit_rect.center()));
    h.click_at(exit_rect.center());
    h.idle(2);
    assert!(!h.app.presenting);
    assert!((h.app.canvas_rect.width() - editor_canvas.width()).abs() < 1.0);
}

#[test]
fn presentation_edge_bars_reveal_and_hide_dynamically() {
    let mut h = Harness::new();
    h.move_to(egui::pos2(750.0, 470.0));
    h.key(Key::F5, Modifiers::NONE);
    h.move_to(egui::pos2(750.0, 470.0));
    h.idle(40);
    assert!(!h.app.presentation.top_open);
    assert!(!h.app.presentation.bottom_open);
    assert_eq!(h.app.presentation.top_reveal, 0.0);
    assert_eq!(h.app.presentation.top_bar, Rect::NOTHING);

    // Pointer at the top edge starts the slide; staying there completes it.
    h.move_to(egui::pos2(750.0, 2.0));
    assert!(h.app.presentation.top_open);
    let reveal_first = h.app.presentation.top_reveal;
    assert!(reveal_first > 0.0 && reveal_first < 1.0);
    h.idle(2);
    assert!(h.app.presentation.top_reveal > reveal_first);
    h.idle(20);
    assert_eq!(h.app.presentation.top_reveal, 1.0);
    assert!(h.app.presentation.top_bar.is_positive());
    assert!(h.app.presentation.exit_button.is_positive());
    assert!(!h.app.presentation.bottom_open);

    // Moving away hides the bar again; closed bars expose no clickable rectangles.
    h.move_to(egui::pos2(750.0, 470.0));
    assert!(!h.app.presentation.top_open);
    h.idle(20);
    assert_eq!(h.app.presentation.top_reveal, 0.0);
    assert_eq!(h.app.presentation.top_bar, Rect::NOTHING);
    assert_eq!(h.app.presentation.exit_button, Rect::NOTHING);

    // The bottom edge reveals the view bar, whose Fit control works without editing.
    h.move_to(egui::pos2(750.0, 939.0));
    h.idle(20);
    assert!(h.app.presentation.bottom_open);
    assert_eq!(h.app.presentation.bottom_reveal, 1.0);
    assert!(h.app.presentation.bottom_bar.is_positive());
    assert!(h.app.presentation.fit_button.is_positive());
    assert!(h
        .app
        .presentation
        .bottom_bar
        .contains(h.app.presentation.fit_button.center()));
    let fitted_zoom = h.app.view.zoom;
    h.app.zoom_by(1.5);
    h.idle(1);
    let fit_button = h.app.presentation.fit_button;
    h.click_at(fit_button.center());
    h.idle(1);
    assert!(
        h.app.presentation.camera.is_some(),
        "Fit glides to the overview instead of jumping"
    );
    h.idle(35);
    assert!((h.app.view.zoom - fitted_zoom).abs() < 0.001);
    assert!(
        h.app.presenting,
        "view controls never leave presentation mode"
    );

    h.move_to(egui::pos2(750.0, 470.0));
    h.idle(20);
    assert!(!h.app.presentation.bottom_open);
    assert_eq!(h.app.presentation.bottom_bar, Rect::NOTHING);
    assert_eq!(h.app.presentation.fit_button, Rect::NOTHING);
    // F5 is the documented toggle for entering and leaving the presentation.
    h.key(Key::F5, Modifiers::NONE);
    assert!(!h.app.presenting);
}

#[test]
fn presentation_blocks_editing_shortcuts_and_asks_before_losing_work() {
    let mut h = Harness::new();
    let start = h.node("Solicitar compra");
    h.click_at(h.screen(start.center()));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert!(h.app.docs[h.app.active].dirty);
    let edited = h.node("Solicitar compra");
    assert_ne!(edited.x, start.x);
    let snapshot = h.diagram_snapshot();
    let undo_len = h.app.docs[h.app.active].undo.len();
    assert!(undo_len > 0);

    h.key(Key::F5, Modifiers::NONE);
    assert!(h.app.presenting);
    h.key(Key::Z, Modifiers::COMMAND);
    h.key(Key::Y, Modifiers::COMMAND);
    h.key(Key::N, Modifiers::COMMAND);
    assert_eq!(h.app.docs.len(), 1);
    assert_eq!(h.app.docs[h.app.active].undo.len(), undo_len);
    assert_eq!(h.diagram_snapshot(), snapshot);
    assert!(h.app.docs[h.app.active].dirty);

    // Asking to close with unsaved work returns to the editor and shows the save prompt.
    h.close_requested = true;
    h.idle(1);
    assert!(!h.app.presenting);
    assert!(h.app.exit_prompt);
    assert!(!h.app.allow_close);
    assert_eq!(h.app.docs.len(), 1);
    assert_eq!(h.diagram_snapshot(), snapshot);
    assert!(h.app.docs[h.app.active].dirty);
    assert_eq!(h.app.docs[h.app.active].undo.len(), undo_len);
    h.app.exit_prompt = false;

    // ESC leaves the presentation without reverting an edit made earlier in the editor.
    h.key(Key::F5, Modifiers::NONE);
    assert!(h.app.presenting);
    h.key(Key::Escape, Modifiers::NONE);
    assert!(!h.app.presenting);
    assert_eq!(h.diagram_snapshot(), snapshot);
    assert!(h.app.docs[h.app.active].dirty);
    assert_eq!(h.app.docs[h.app.active].undo.len(), undo_len);
}

#[test]
fn entering_presentation_mid_drag_rolls_the_drag_back() {
    let mut h = Harness::new();
    let start = h.node("Solicitar compra");
    let center = h.screen(start.center());
    h.press(center, PointerButton::Primary, Modifiers::NONE);
    h.move_to(center + egui::vec2(40.0, 20.0));
    h.move_to(center + egui::vec2(80.0, 40.0));
    assert_ne!(h.node("Solicitar compra").x, start.x);

    h.key(Key::F5, Modifiers::NONE);
    assert!(h.app.presenting);
    assert_eq!(h.node("Solicitar compra").x, start.x);
    assert_eq!(h.node("Solicitar compra").y, start.y);
    assert!(!h.app.docs[h.app.active].dirty);
    assert!(h.app.docs[h.app.active].undo.is_empty());
    h.release(
        center + egui::vec2(80.0, 40.0),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    h.idle(2);
    assert_eq!(h.node("Solicitar compra").x, start.x);
    assert_eq!(h.node("Solicitar compra").y, start.y);
    assert!(!h.app.docs[h.app.active].dirty);
}

#[test]
fn presentation_follows_visual_arrows_and_only_uses_directions_that_exist() {
    use crate::presentation::NavDirection;

    let mut h = Harness::new();
    h.key(Key::F5, Modifiers::NONE);
    h.idle(40);
    let start = h.node_id("Necessidade");
    let solicitar = h.node_id("Solicitar compra");
    let valor = h.node_id("Valor > 5 mil?");
    let direta = h.node_id("Compra direta");
    let cotar = h.node_id("Cotar fornecedores");
    let negociar = h.node_id("Negociar prazo");
    let aprovado = h.node_id("Aprovado?");
    let emitir = h.node_id("Emitir pedido");
    let registrar = h.node_id("Registrar nota");
    let fim = h.node_id("Concluído");

    // The tour starts on the start event, with the whole diagram overview.
    assert_eq!(h.app.presentation.focus, Some(start));
    assert!(h.app.presentation.nav_dock.is_positive());
    assert!(h.app.presentation.nav_next_button.is_positive());
    assert!(h.app.presentation.camera.is_none());

    // → advances and the camera glides instead of jumping to the next element.
    let pan_before = h.app.view.pan;
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(solicitar));
    assert!(h.app.presentation.camera.is_some());
    let early = (h.app.view.pan - pan_before).length();
    h.idle(6);
    let midway = (h.app.view.pan - pan_before).length();
    assert!(
        midway > early && h.app.presentation.camera.is_some(),
        "the view is still animating: early={early}, midway={midway}"
    );
    h.settle_presentation();
    assert!(h.app.presentation.camera.is_none());
    let centered = h.screen(h.node("Solicitar compra").center());
    assert!((centered.x - 750.0).abs() < 1.5, "centered x: {centered:?}");
    assert!((centered.y - 452.0).abs() < 1.5, "centered y: {centered:?}");

    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(valor));
    // → follows the right-hand branch; ↓ follows the downward branch.
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(direta));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        h.app.presentation.focus,
        Some(direta),
        "there is no downward path from Compra direta"
    );
    h.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(valor));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(cotar));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        h.app.presentation.focus,
        Some(cotar),
        "↓ does not guess an unrelated path"
    );
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(negociar));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(aprovado));

    // Both branches below the decision end pointing upward (the automatic
    // loop-back enters through the bottom). ↑ chooses the nearest, Emitir.
    h.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(emitir));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        h.app.presentation.focus,
        Some(aprovado),
        "↓ walks the same upward arrow in reverse"
    );
    h.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(emitir));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(registrar));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(fim));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(
        h.app.presentation.focus,
        Some(fim),
        "→ does nothing at the end event"
    );
    h.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(registrar));
    h.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(emitir));
    // Here the only incoming arrow points up, so ← falls back to the visited
    // history instead of inventing a left-hand path.
    h.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(registrar));

    // The pure direction helper agrees with the route's arrowhead.
    let d = &h.app.docs[h.app.active].diagram;
    let backward = d
        .flows
        .iter()
        .find(|flow| flow.from == aprovado && flow.to == solicitar)
        .expect("loop-back flow");
    let choices = crate::presentation::nav_choices(d, aprovado);
    let choice = choices
        .iter()
        .find(|choice| choice.flow == backward.id)
        .expect("loop-back is a choice at Aprovado?");
    assert!(choice.forward);
    assert_eq!(choice.direction, NavDirection::Up);
    assert_eq!(choice.other, solicitar);
}

#[test]
fn presentation_arrows_and_dock_choose_exact_paths() {
    let mut h = Harness::new();
    h.key(Key::F5, Modifiers::NONE);
    h.idle(40);

    // The always-visible dock arrows use the same forward/back logic as the keys.
    let next = h.app.presentation.nav_next_button;
    h.click_at(next.center());
    assert_eq!(
        h.app.presentation.focus,
        Some(h.node_id("Solicitar compra"))
    );
    h.settle_presentation();
    let previous = h.app.presentation.nav_prev_button;
    h.click_at(previous.center());
    assert_eq!(h.app.presentation.focus, Some(h.node_id("Necessidade")));
    h.settle_presentation();

    // Walk to the decision where the loop-back chooses a second direction.
    for key in [
        Key::ArrowRight,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowRight,
    ] {
        h.key(key, Modifiers::NONE);
    }
    let aprovado = h.node_id("Aprovado?");
    let solicitar = h.node_id("Solicitar compra");
    assert_eq!(h.app.presentation.focus, Some(aprovado));
    h.settle_presentation();

    // Click the horizontal part of the loop-back arrow, away from the vertical
    // flow that also leaves the bottom of "Aprovado?".
    let (click_point, back_click_point) = {
        let d = &h.app.docs[h.app.active].diagram;
        let backward = d
            .flows
            .iter()
            .find(|flow| flow.from == aprovado && flow.to == solicitar)
            .expect("loop-back flow");
        let points = d.flow_points(backward);
        let (a, b) = points
            .windows(2)
            .find(|pair| {
                (pair[0].y - pair[1].y).abs() < 0.1
                    && (pair[0].x - pair[1].x).abs() > 40.0
                    && (pair[0].y - d.node(aprovado).unwrap().center().y).abs() > 20.0
            })
            .map(|pair| (pair[0], pair[1]))
            .expect("horizontal loop-back segment");
        let along = (b - a).normalized() * 26.0;
        let tip = points[points.len() - 1];
        let before_tip = points[points.len() - 2];
        (a + along, before_tip + (tip - before_tip) * 0.5)
    };
    h.click_at(h.screen(click_point));
    assert_eq!(
        h.app.presentation.focus,
        Some(solicitar),
        "clicking an arrow follows its target exactly"
    );
    assert!(h.app.presentation.camera.is_some());
    h.settle_presentation();

    // The arrowhead at the focused element is also a clickable way back.
    h.click_at(h.screen(back_click_point));
    assert_eq!(h.app.presentation.focus, Some(aprovado));
    h.settle_presentation();

    // Dock arrows act on the focused step: ← goes to the predecessor by the
    // left incoming arrow, and → returns along the right-hand branch.
    let previous = h.app.presentation.nav_prev_button;
    h.click_at(previous.center());
    assert_eq!(h.app.presentation.focus, Some(h.node_id("Negociar prazo")));
    h.settle_presentation();
    let next = h.app.presentation.nav_next_button;
    h.click_at(next.center());
    assert_eq!(h.app.presentation.focus, Some(aprovado));
}

#[test]
fn presentation_right_advances_on_a_vertical_flow_and_left_backtracks() {
    let mut h = Harness::new();
    let mut diagram = Diagram::new("Fluxo vertical");
    let start = diagram.add_node(NodeKind::StartEvent, "Início", 40.0, 20.0);
    let first = diagram.add_node(NodeKind::Task, "Etapa A", 40.0, 190.0);
    let second = diagram.add_node(NodeKind::Task, "Etapa B", 40.0, 370.0);
    diagram.add_flow(start, first, "");
    diagram.add_flow(first, second, "");
    h.app.docs[h.app.active].diagram = diagram;

    h.key(Key::F5, Modifiers::NONE);
    h.idle(40);
    assert_eq!(h.app.presentation.focus, Some(start));
    // Even when the only arrow points down, → still means "advance".
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(first));
    // The vertical branches respond to their own visual keys.
    h.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(start));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(first));
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(second));
    // No left-pointing arrow enters Etapa B; ← falls back to the visited step.
    h.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(first));
}

#[test]
fn presentation_keycaps_show_each_path_and_pick_the_exact_branch() {
    use crate::presentation::NavDirection;

    let mut h = Harness::new();
    h.key(Key::F5, Modifiers::NONE);
    h.idle(40);
    let start = h.node_id("Necessidade");
    let solicitar = h.node_id("Solicitar compra");
    let valor = h.node_id("Valor > 5 mil?");
    let direta = h.node_id("Compra direta");
    let cotar = h.node_id("Cotar fornecedores");
    let aprovado = h.node_id("Aprovado?");
    let emitir = h.node_id("Emitir pedido");
    let flow = |h: &Harness, from: Id, to: Id| {
        h.app.docs[h.app.active]
            .diagram
            .flows
            .iter()
            .find(|flow| flow.from == from && flow.to == to)
            .map(|flow| flow.id)
            .expect("flow between the test nodes")
    };
    let badge_for = |h: &Harness, flow_id: Id| {
        h.app
            .presentation
            .nav_badges
            .iter()
            .find(|badge| badge.flow == flow_id)
            .cloned()
            .expect("keycap for every adjacent path")
    };

    // From the start event there is one keycap, pointing right with its arrow.
    let first_flow = flow(&h, start, solicitar);
    let first = badge_for(&h, first_flow);
    assert_eq!(first.direction, NavDirection::Right);
    assert!(h.app.canvas_rect.contains(first.rect.center()));
    assert!(
        !first.rect.intersects(h.app.presentation.focus_outline),
        "the keycap must sit outside the highlighted element and its legend"
    );
    // Keycaps are click targets too and choose that exact flow.
    h.click_at(first.rect.center());
    assert_eq!(h.app.presentation.focus, Some(solicitar));
    h.settle_presentation();
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(valor));
    h.settle_presentation();

    // At the decision the three adjacent arrows have distinct direction keys:
    // right branch, downward branch and the left-hand way back.
    let to_direta = flow(&h, valor, direta);
    let to_cotar = flow(&h, valor, cotar);
    let from_solicitar = flow(&h, solicitar, valor);
    let right = badge_for(&h, to_direta);
    let down = badge_for(&h, to_cotar);
    let back = badge_for(&h, from_solicitar);
    assert_eq!(right.direction, NavDirection::Right);
    assert_eq!(down.direction, NavDirection::Down);
    assert_eq!(back.direction, NavDirection::Left);
    let badges = [&right, &down, &back];
    for (index, badge) in badges.iter().enumerate() {
        assert!(h.app.canvas_rect.contains(badge.rect.center()));
        assert!(
            !badge.rect.intersects(h.app.presentation.focus_outline),
            "badge {index} overlaps the focused symbol/legend"
        );
        for other in badges.iter().skip(index + 1) {
            assert!(
                !badge.rect.intersects(other.rect),
                "two keycaps were stacked on top of each other"
            );
        }
    }
    h.click_at(down.rect.center());
    assert_eq!(
        h.app.presentation.focus,
        Some(cotar),
        "clicking a path's keycap chooses that path"
    );

    // Both return arrows at "Aprovado?" point upward. Clicking the keycap of
    // the far loop-back still chooses it exactly, without taking the nearest.
    h.key(Key::ArrowRight, Modifiers::NONE);
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(aprovado));
    h.settle_presentation();
    let to_emitir = flow(&h, aprovado, emitir);
    let loop_back = flow(&h, aprovado, solicitar);
    let emitir_badge = badge_for(&h, to_emitir);
    let loop_badge = badge_for(&h, loop_back);
    assert_eq!(emitir_badge.direction, NavDirection::Up);
    assert_eq!(loop_badge.direction, NavDirection::Up);
    assert!(!emitir_badge.rect.intersects(loop_badge.rect));
    assert!(
        !loop_badge.rect.intersects(h.app.presentation.focus_outline),
        "badge {:?} intersects outline {:?} at zoom {}",
        loop_badge.rect,
        h.app.presentation.focus_outline,
        h.app.view.zoom
    );
    h.click_at(loop_badge.rect.center());
    assert_eq!(h.app.presentation.focus, Some(solicitar));
}

#[test]
fn presentation_focus_outline_wraps_two_line_legends() {
    let mut h = Harness::new();
    let start = h.node_id("Necessidade");
    let gateway = h.node_id("Valor > 5 mil?");
    let long_start = "Solicitação de compras com aprovação obrigatória";
    let long_gateway = "Valor acima de cinco mil reais exige cotação e aprovação da diretoria?";
    {
        let diagram = &mut h.app.docs[h.app.active].diagram;
        diagram.node_mut(start).unwrap().name = long_start.to_string();
        diagram.node_mut(gateway).unwrap().name = long_gateway.to_string();
    }

    h.key(Key::F5, Modifiers::NONE);
    h.idle(40);
    let checks = |h: &Harness, id: Id, name: &str| {
        let diagram = &h.app.docs[h.app.active].diagram;
        let node = diagram.node(id).unwrap();
        assert_eq!(node.name, name);
        let zoom = h.app.view.zoom;
        let symbol = crate::canvas::screen_rect(h.app.view, h.app.canvas_rect, node.rect());
        let outline = h.app.presentation.focus_outline;
        let legend = h.app.presentation.focus_legend;
        assert!(outline.is_positive());
        assert!(
            legend.is_positive() && legend.top() >= symbol.bottom(),
            "a legend should be measured below its event/gateway: {legend:?} / {symbol:?}"
        );
        let font_size = (11.5 * zoom).clamp(8.0, 13.0);
        assert!(
            legend.height() >= font_size * 1.75,
            "the long test name should wrap into two lines: {legend:?}, font {font_size}"
        );
        // The outline must enclose the whole symbol and the whole two-line
        // legend, including the horizontal area where the text wraps wider
        // than the event circle or gateway diamond.
        for part in [symbol, legend] {
            assert!(
                outline.left() <= part.left()
                    && outline.right() >= part.right()
                    && outline.top() <= part.top()
                    && outline.bottom() >= part.bottom(),
                "outline {outline:?} does not enclose {part:?}"
            );
        }
    };
    checks(&h, start, long_start);
    h.key(Key::ArrowRight, Modifiers::NONE);
    h.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(h.app.presentation.focus, Some(gateway));
    h.settle_presentation();
    checks(&h, gateway, long_gateway);
}

#[test]
fn presentation_entry_animation_blocks_old_chrome_until_drawers_leave() {
    let mut h = Harness::new();
    let before = h.diagram_snapshot();
    let present_rect = h.app.present_button_rect;
    assert!(present_rect.is_positive());
    h.key(Key::F5, Modifiers::NONE);
    assert!(h.app.presenting);
    assert!(h.app.presentation.is_entering());
    assert!(h.app.presentation.entry_progress() < 0.3);
    assert_eq!(h.app.presentation.nav_dock, Rect::NOTHING);
    assert!(h.app.canvas_rect.width() >= 1499.0);

    // A click aimed at the toolbar while its drawer is still leaving must not
    // reach the old button and restart or exit the presentation.
    h.click_at(present_rect.center());
    assert!(h.app.presenting && h.app.presentation.is_entering());
    assert_eq!(h.diagram_snapshot(), before);

    h.idle(8);
    let progress = h.app.presentation.entry_progress();
    assert!(progress > 0.0 && progress < 1.0);
    // Edge bars do not compete with the entrance animation.
    h.move_to(egui::pos2(750.0, 1.0));
    h.frame(Vec::new());
    assert!(!h.app.presentation.top_open);
    assert_eq!(h.app.presentation.top_reveal, 0.0);
    h.move_to(egui::pos2(750.0, 470.0));
    h.idle(30);
    assert!(!h.app.presentation.is_entering());
    assert_eq!(h.app.presentation.entry_progress(), 1.0);
    assert!(h.app.presentation.nav_dock.is_positive());
    assert!(h.app.presentation.nav_next_button.is_positive());
    // After the drawers are gone, the top edge reveals the exit bar normally.
    h.move_to(egui::pos2(750.0, 1.0));
    h.idle(20);
    assert!(h.app.presentation.top_open);
    assert!(h.app.presentation.exit_button.is_positive());
}

fn luminance(color: egui::Color32) -> f32 {
    let linear = |channel: u8| {
        let value = channel as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

fn contrast_ratio(first: egui::Color32, second: egui::Color32) -> f32 {
    let a = luminance(first);
    let b = luminance(second);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn light_node_tint_covers_every_node_kind_and_keeps_text_readable() {
    let light = ui::Theme::Light.palette();
    let mut fills = Vec::new();
    for kind in NodeKind::ALL {
        if kind == NodeKind::TextNote {
            // Notes are free annotations, not flow nodes; their treatment stays unchanged.
            continue;
        }
        let accent = ui::kind_accent(kind, ui::Theme::Light);
        let fill = ui::light_node_fill(accent);
        assert_ne!(fill, light.card, "{kind:?} needs a visible tint");
        let ratio = contrast_ratio(light.node_text, fill);
        assert!(
            ratio >= 7.0,
            "{kind:?} text contrast {ratio:.2} is below 7:1 on its flat light fill"
        );
        fills.push((kind, fill));
    }

    // Event, activity and gateway families remain distinguishable without the border.
    let fill_for = |kind: NodeKind| {
        fills
            .iter()
            .find(|(candidate, _)| *candidate == kind)
            .map(|(_, fill)| *fill)
            .unwrap()
    };
    assert_ne!(fill_for(NodeKind::StartEvent), fill_for(NodeKind::Task));
    assert_ne!(
        fill_for(NodeKind::Task),
        fill_for(NodeKind::ExclusiveGateway)
    );
    assert_ne!(fill_for(NodeKind::Task), fill_for(NodeKind::ServiceTask));

    // The flat tint is light-theme-only and never overwrites a fill chosen by the person.
    assert!(ui::light_node_tint_applies(ui::Theme::Light, None));
    assert!(!ui::light_node_tint_applies(ui::Theme::Dark, None));
    assert!(!ui::light_node_tint_applies(
        ui::Theme::Light,
        Some([35, 42, 54])
    ));
    assert_eq!(
        ui::blend_rgb(
            egui::Color32::from_rgb(10, 20, 30),
            egui::Color32::from_rgb(250, 250, 250),
            0.5
        ),
        egui::Color32::from_rgb(130, 135, 140)
    );
}
