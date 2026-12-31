// SPDX-License-Identifier: MIT
//! Application state, document management, saving and global shortcuts.

use crate::canvas::{self, DragState, QuickAddState, RenameState, Tool, View, SNAP};
use crate::icon;
use crate::io;
use crate::model::*;
use crate::routing;
use crate::ui::*;
use crate::updater;
use eframe::egui::{self, vec2, Color32, Context, Frame, Key, Pos2, Ui};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Version {
    pub when: String,
    pub label: String,
    pub diagram: Diagram,
}

pub struct Doc {
    pub diagram: Diagram,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub undo: Vec<Diagram>,
    pub redo: Vec<Diagram>,
    pub versions: Vec<Version>,
    pub saved_at: Option<String>,
}

impl Doc {
    pub fn new(diagram: Diagram, path: Option<PathBuf>) -> Self {
        Self {
            diagram,
            path,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            versions: Vec::new(),
            saved_at: None,
        }
    }

    pub fn title(&self) -> String {
        let n = self.diagram.name.trim();
        if n.is_empty() {
            "Sem título".to_string()
        } else {
            truncate(n, 26)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Props,
    Check,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Ok,
    Info,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub born: Instant,
}

#[derive(Clone)]
pub struct Recovery {
    pub path: PathBuf,
    pub diagrams: Vec<Diagram>,
    pub active: usize,
    pub when: String,
}

/// Contextual creation popup opened by clicking an element on the canvas.
pub struct QuickNextState {
    pub source: Id,
    pub just_opened: bool,
}

/// Live result of dragging a successor tile from the creation window.
/// The diagram clone contains the provisional element, its arrow and any
/// existing arrows that Precision replanned for the current pointer position.
#[derive(Clone)]
pub struct SuccessorPreview {
    pub diagram: Diagram,
    pub node_id: Id,
    pub flow_id: Id,
    pub overlaps: Vec<routing::Overlap>,
}

/// Builds the provisional diagram for a successor being dragged. Nothing is
/// persisted until the pointer is released over the canvas.
pub fn successor_preview(
    base: &Diagram,
    source: Id,
    kind: NodeKind,
    cursor: Pos2,
    snap: bool,
    precision: bool,
) -> Option<SuccessorPreview> {
    base.node(source)?;
    let size = kind.default_size();
    let mut x = cursor.x - size.x * 0.5;
    let mut y = cursor.y - size.y * 0.5;
    if snap {
        x = (x / SNAP).round() * SNAP;
        y = (y / SNAP).round() * SNAP;
    }
    let rect = egui::Rect::from_min_size(egui::pos2(x, y), size);
    let mut preview = base.clone();
    let name = preview.default_name(kind);
    let lane = preview.lane_at(rect.center().y).map(|lane| lane.id);
    let node_id = preview.alloc_id();
    preview.nodes.push(Node {
        id: node_id,
        kind,
        name,
        desc: String::new(),
        x,
        y,
        w: size.x,
        h: size.y,
        lane,
        fill: None,
    });
    let plan = precision
        .then(|| preview.precision_route(source, node_id, None))
        .flatten();
    let flow_id = preview.alloc_id();
    let mut flow = Flow::new(flow_id, source, node_id, "");
    if let (Some(plan), Some(source_rect)) = (plan, preview.node(source).map(Node::rect)) {
        if !plan.matches_auto(source_rect, rect) {
            flow.set_route(&plan);
        }
    }
    preview.flows.push(flow);
    if precision {
        preview.apply_precision_routes();
    }
    let overlaps = if precision {
        preview.overlaps()
    } else {
        Vec::new()
    };
    Some(SuccessorPreview {
        diagram: preview,
        node_id,
        flow_id,
        overlaps,
    })
}

pub struct ShotState {
    pub path: PathBuf,
    pub frames: u32,
    pub requested: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RasterFormat {
    Png,
    Jpg,
}

/// A clean viewport capture waiting for the window to settle before saving.
pub struct ImageExport {
    pub path: PathBuf,
    pub format: RasterFormat,
    pub stage: u8,
    pub frames: u32,
    pub restore_sel: BTreeSet<Id>,
    pub restore_flow: Option<Id>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Gflow,
    Bpmn,
    Svg,
    Png,
    Jpg,
    Pdf,
    Csv,
}

pub struct App {
    pub docs: Vec<Doc>,
    pub active: usize,
    pub view: View,
    pub tool: Tool,
    pub drag: Option<DragState>,
    pub selection: BTreeSet<Id>,
    pub selected_flow: Option<Id>,
    pub hover_node: Option<Id>,
    pub connect_from: Option<Id>,
    pub snap: bool,
    pub grid: bool,
    pub turbo: bool,
    pub precision: bool,
    pub rename: Option<RenameState>,
    pub quick_add: Option<QuickAddState>,
    pub quick_next: Option<QuickNextState>,
    pub quick_next_rect: egui::Rect,
    pub palette_drag: Option<NodeKind>,
    pub palette_rect: egui::Rect,
    pub palette_drop_active: bool,
    pub right_tab: RightTab,
    pub left_filter: String,
    pub issues: Vec<Issue>,
    pub overlaps: Vec<crate::routing::Overlap>,
    pub toasts: Vec<Toast>,
    pub show_help: bool,
    pub show_about: bool,
    /// GitHub Releases check/download state and the in-app update window.
    pub updater: updater::Updater,
    /// False in tests, batch modes and screenshots; the real app enables it on startup.
    pub allow_update_checks: bool,
    pub autosave: bool,
    pub last_autosave: Instant,
    pub autosaved_label: Option<String>,
    pub recent: Vec<PathBuf>,
    pub theme: Theme,
    pub theme_toggle_rect: egui::Rect,
    pub icons: icon::IconTextures,
    pub recovery: Option<Recovery>,
    pub canvas_rect: egui::Rect,
    pub frame_ms: f32,
    pub backdrop_blur: Option<Arc<crate::backdrop::BackdropBlur>>,
    pub shot: Option<ShotState>,
    pub image_export: Option<ImageExport>,
    pub light_export: bool,
    pub chrome_hidden: bool,
    pub close_prompt: Option<usize>,
    pub needs_fit: bool,
    pub last_undo_time: Option<Instant>,
    pub image_export_quit: bool,
    pub exit_prompt: bool,
    pub allow_close: bool,
    /// Presentation mode hides the editor chrome and makes the canvas read-only.
    pub presenting: bool,
    pub presentation: crate::presentation::Presentation,
    /// Screen rectangle of the toolbar's "Apresentar" button.
    pub present_button_rect: egui::Rect,
    /// Time and position of the last click on the canvas, used to require that a
    /// double click really happens twice on the same spot.
    pub last_canvas_click: Option<(f64, Pos2)>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        shot_path: Option<PathBuf>,
        export_image: Option<(PathBuf, RasterFormat)>,
        start_in_presentation: bool,
        initial_file: Option<PathBuf>,
    ) -> Self {
        let cfg = io::load_config();
        let mut app = Self::from_config(&cc.egui_ctx, cfg, shot_path, export_image, true);
        if let Some(path) = initial_file {
            app.open_path(path);
        }
        if start_in_presentation && app.shot.is_some() {
            app.start_presentation_capture();
        }
        app.backdrop_blur = cc.gl.as_ref().and_then(|gl| {
            crate::backdrop::BackdropBlur::new(Arc::clone(gl))
                .ok()
                .map(Arc::new)
        });
        app
    }

    pub(crate) fn from_config(
        ctx: &Context,
        cfg: io::Config,
        shot_path: Option<PathBuf>,
        export_image: Option<(PathBuf, RasterFormat)>,
        allow_recovery: bool,
    ) -> Self {
        apply_style(ctx, cfg.theme);
        let is_shot = shot_path.is_some() || export_image.is_some();
        let mut app = Self {
            docs: Vec::new(),
            active: 0,
            view: View::default(),
            tool: Tool::Select,
            drag: None,
            selection: BTreeSet::new(),
            selected_flow: None,
            hover_node: None,
            connect_from: None,
            snap: cfg.snap,
            grid: cfg.grid,
            turbo: false,
            precision: cfg.precision,
            rename: None,
            quick_add: None,
            quick_next: None,
            quick_next_rect: egui::Rect::NOTHING,
            palette_drag: None,
            palette_rect: egui::Rect::NOTHING,
            palette_drop_active: false,
            right_tab: RightTab::Props,
            left_filter: String::new(),
            issues: Vec::new(),
            overlaps: Vec::new(),
            toasts: Vec::new(),
            show_help: false,
            show_about: false,
            updater: updater::Updater::new(cfg.check_updates, cfg.last_update_check),
            allow_update_checks: allow_recovery && !is_shot,
            autosave: cfg.autosave && !is_shot,
            last_autosave: Instant::now(),
            autosaved_label: None,
            recent: cfg
                .recent
                .iter()
                .map(PathBuf::from)
                .filter(|p| p.exists())
                .collect(),
            theme: cfg.theme,
            theme_toggle_rect: egui::Rect::NOTHING,
            icons: icon::load_textures(ctx),
            recovery: None,
            canvas_rect: egui::Rect::NOTHING,
            frame_ms: 16.0,
            backdrop_blur: None,
            shot: shot_path.map(|path| ShotState {
                path,
                frames: 0,
                requested: false,
            }),
            image_export: None,
            light_export: false,
            chrome_hidden: false,
            close_prompt: None,
            needs_fit: true,
            last_undo_time: None,
            image_export_quit: false,
            exit_prompt: false,
            allow_close: false,
            presenting: false,
            presentation: crate::presentation::Presentation::default(),
            present_button_rect: egui::Rect::NOTHING,
            last_canvas_click: None,
        };
        app.docs.push(Doc::new(sample(), None));
        if app.precision {
            app.docs[0].diagram.apply_precision_routes();
        }

        if let Some((path, format)) = export_image {
            app.image_export = Some(ImageExport {
                path,
                format,
                stage: 1,
                frames: 0,
                restore_sel: BTreeSet::new(),
                restore_flow: None,
            });
            app.image_export_quit = true;
            app.chrome_hidden = true;
            app.light_export = true;
            app.needs_fit = false;
            app.autosave = false;
        }

        if !is_shot && allow_recovery {
            // Checks the multi-tab bundle first, then older single-tab paths.
            if let Some(saved) = io::load_autosave() {
                app.recovery = Some(Recovery {
                    path: saved.path,
                    diagrams: saved.diagrams,
                    active: saved.active,
                    when: saved.saved_at,
                });
            }
        }
        app
    }

    pub fn persist_config(&self) {
        let cfg = io::Config {
            recent: self
                .recent
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            autosave: self.autosave,
            grid: self.grid,
            snap: self.snap,
            precision: self.precision,
            theme: self.theme,
            check_updates: self.updater.auto_check,
            last_update_check: self.updater.last_check,
        };
        io::save_config(&cfg);
    }

    /// Changes the Precision preference. Turning it on replans existing
    /// connections that collide with elements or cross other arrows; the
    /// replanning is one undoable edit. Turning it off hides the alerts and
    /// returns new connections to the classic automatic route.
    pub fn set_precision(&mut self, enabled: bool) {
        if self.precision == enabled {
            return;
        }
        self.precision = enabled;
        if enabled {
            let idx = self.active;
            let before = self.docs[idx].diagram.clone();
            if self.docs[idx].diagram.apply_precision_routes() {
                let d = &mut self.docs[idx];
                d.undo.push(before);
                if d.undo.len() > 100 {
                    d.undo.remove(0);
                }
                d.redo.clear();
                d.dirty = true;
                self.last_undo_time = None;
            }
        }
        self.overlaps = if self.precision {
            self.docs[self.active].diagram.overlaps()
        } else {
            Vec::new()
        };
    }

    /// Switches the complete editor palette, refreshes the egui visuals and
    /// stores the preference immediately so it survives closing the app.
    pub fn toggle_theme(&mut self, ctx: &Context) {
        self.theme = self.theme.toggled();
        apply_style(ctx, self.theme);
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(
            icon::window_icon(self.theme),
        ))));
        self.persist_config();
        ctx.request_repaint();
    }

    pub fn toast(&mut self, text: &str, kind: ToastKind) {
        self.toasts.push(Toast {
            text: text.to_string(),
            kind,
            born: Instant::now(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    // ---------- Editing ----------

    pub fn push_undo(&mut self) {
        let idx = self.active;
        let d = &mut self.docs[idx];
        let snap = d.diagram.clone();
        d.undo.push(snap);
        if d.undo.len() > 100 {
            d.undo.remove(0);
        }
        d.redo.clear();
        d.dirty = true;
        self.last_undo_time = Some(Instant::now());
    }

    /// Records an undo step for a property edit, merging rapid consecutive edits.
    pub fn commit_edit(&mut self, before: Diagram) {
        let now = Instant::now();
        let merge = self
            .last_undo_time
            .map(|t| now.duration_since(t) < Duration::from_millis(700))
            .unwrap_or(false);
        let idx = self.active;
        let d = &mut self.docs[idx];
        if !merge {
            d.undo.push(before);
            if d.undo.len() > 100 {
                d.undo.remove(0);
            }
        }
        d.redo.clear();
        d.dirty = true;
        self.last_undo_time = Some(now);
    }

    pub fn undo(&mut self) {
        let idx = self.active;
        let d = &mut self.docs[idx];
        if let Some(prev) = d.undo.pop() {
            let cur = std::mem::replace(&mut d.diagram, prev);
            d.redo.push(cur);
            d.dirty = true;
            self.selection.clear();
            self.selected_flow = None;
            self.last_undo_time = None;
        } else {
            self.toast("Nada para desfazer.", ToastKind::Info);
        }
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
    }

    pub fn redo(&mut self) {
        let idx = self.active;
        let d = &mut self.docs[idx];
        if let Some(next) = d.redo.pop() {
            let cur = std::mem::replace(&mut d.diagram, next);
            d.undo.push(cur);
            d.dirty = true;
            self.selection.clear();
            self.selected_flow = None;
            self.last_undo_time = None;
        } else {
            self.toast("Nada para refazer.", ToastKind::Info);
        }
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
    }

    pub fn place_node(&mut self, kind: NodeKind, world: Pos2) {
        self.push_undo();
        let idx = self.active;
        let name = self.docs[idx].diagram.default_name(kind);
        let size = kind.default_size();
        let mut x = world.x - size.x * 0.5;
        let mut y = world.y - size.y * 0.5;
        if self.snap {
            x = (x / SNAP).round() * SNAP;
            y = (y / SNAP).round() * SNAP;
        }
        let id = self.docs[idx].diagram.add_node(kind, &name, x, y);
        if self.precision {
            self.docs[idx].diagram.apply_precision_routes();
        }
        self.selection.clear();
        self.selection.insert(id);
        self.selected_flow = None;
        self.tool = Tool::Select;
        self.palette_drag = None;
    }

    pub fn add_flow(&mut self, from: Id, to: Id, label: &str) {
        let idx = self.active;
        if self.docs[idx]
            .diagram
            .flows
            .iter()
            .any(|f| f.from == from && f.to == to)
        {
            self.toast("Esses dois elementos já estão conectados.", ToastKind::Info);
            return;
        }
        if self.docs[idx].diagram.node(from).is_none() || self.docs[idx].diagram.node(to).is_none()
        {
            return;
        }
        self.push_undo();
        if let Some(fid) = self.docs[idx]
            .diagram
            .add_routed_flow(from, to, label, self.precision)
        {
            self.selected_flow = Some(fid);
            self.selection.clear();
        }
    }

    /// Commits the preview produced while a successor was dragged from the
    /// creation window. Element, arrow and any Precision detours are one undo step.
    pub fn commit_successor_preview(&mut self, preview: SuccessorPreview) {
        let idx = self.active;
        if preview.diagram.node(preview.node_id).is_none() {
            return;
        }
        self.push_undo();
        self.docs[idx].diagram = preview.diagram;
        self.selection.clear();
        self.selection.insert(preview.node_id);
        self.selected_flow = None;
        self.tool = Tool::Select;
        self.connect_from = None;
        self.quick_add = None;
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
        self.palette_drag = None;
        self.rename = None;
        self.last_undo_time = None;
    }

    pub fn start_rename(&mut self, id: Id) {
        let idx = self.active;
        if let Some(n) = self.docs[idx].diagram.node(id) {
            self.rename = Some(RenameState {
                id,
                text: n.name.clone(),
                just_opened: true,
            });
            self.selection.clear();
            self.selection.insert(id);
            self.selected_flow = None;
            self.quick_next = None;
            self.quick_next_rect = egui::Rect::NOTHING;
        }
    }

    pub fn delete_selection(&mut self) {
        let has_flow = self.selected_flow.is_some();
        if self.selection.is_empty() && !has_flow {
            return;
        }
        self.push_undo();
        let idx = self.active;
        let ids: Vec<Id> = self.selection.iter().copied().collect();
        for id in ids {
            self.docs[idx].diagram.remove_node(id);
        }
        if let Some(fid) = self.selected_flow.take() {
            self.docs[idx].diagram.remove_flow(fid);
        }
        self.selection.clear();
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
    }

    pub fn duplicate_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let idx = self.active;
        let ids: Vec<Id> = self.selection.iter().copied().collect();
        let mut map: Vec<(Id, Id)> = Vec::new();
        for id in &ids {
            if let Some(orig) = self.docs[idx].diagram.node(*id).cloned() {
                let nid = self.docs[idx].diagram.alloc_id();
                let mut n = orig;
                n.id = nid;
                n.x += 24.0;
                n.y += 24.0;
                self.docs[idx].diagram.nodes.push(n);
                map.push((*id, nid));
            }
        }
        let flows: Vec<Flow> = self.docs[idx].diagram.flows.clone();
        let shift = vec2(24.0, 24.0);
        for f in flows {
            let a = map.iter().find(|(o, _)| *o == f.from).map(|(_, n)| *n);
            let b = map.iter().find(|(o, _)| *o == f.to).map(|(_, n)| *n);
            if let (Some(a), Some(b)) = (a, b) {
                let fid = self.docs[idx].diagram.alloc_id();
                let mut copy = Flow::new(fid, a, b, &f.label);
                copy.from_port = f.from_port;
                copy.to_port = f.to_port;
                copy.waypoints = f
                    .waypoints
                    .iter()
                    .map(|p| RoutePoint {
                        x: p.x + shift.x,
                        y: p.y + shift.y,
                    })
                    .collect();
                self.docs[idx].diagram.flows.push(copy);
            }
        }
        if self.precision {
            self.docs[idx].diagram.apply_precision_routes();
        }
        self.selection = map.iter().map(|(_, n)| *n).collect();
        self.selected_flow = None;
        self.toast("Elementos duplicados.", ToastKind::Info);
    }

    pub fn add_lane(&mut self) {
        self.push_undo();
        let idx = self.active;
        let id = self.docs[idx].diagram.add_lane();
        self.docs[idx].diagram.relayout_lanes();
        let _ = id;
    }

    pub fn remove_lane(&mut self, id: Id) {
        self.push_undo();
        let idx = self.active;
        self.docs[idx].diagram.lanes.retain(|l| l.id != id);
        self.docs[idx].diagram.relayout_lanes();
    }

    // ---------- View ----------

    pub fn fit_view(&mut self) {
        if self.canvas_rect.width() > 60.0 {
            let b = self.docs[self.active].diagram.bounds();
            self.view.fit(self.canvas_rect, b);
            self.needs_fit = false;
        } else {
            self.needs_fit = true;
        }
    }

    pub fn fit_clean(&mut self) {
        if self.canvas_rect.width() > 60.0 {
            let b = self.docs[self.active].diagram.bounds();
            self.view.fit_clean(self.canvas_rect, b);
            self.needs_fit = false;
        }
    }

    pub fn fit_presentation(&mut self) {
        if self.canvas_rect.width() > 60.0 {
            let b = self.docs[self.active].diagram.bounds();
            self.view.fit_presentation(self.canvas_rect, b);
            self.needs_fit = false;
        }
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if self.canvas_rect.width() > 10.0 {
            self.view
                .zoom_around(self.canvas_rect, self.canvas_rect.center(), factor);
        }
    }

    pub fn zoom_100(&mut self) {
        if self.canvas_rect.width() > 10.0 {
            let c = self.canvas_rect.center();
            let before = self.view.to_world(self.canvas_rect, c);
            self.view.zoom = 1.0;
            let after = self.view.to_world(self.canvas_rect, c);
            self.view.pan += (before - after) * self.view.zoom;
        }
    }

    pub fn center_on(&mut self, world: Pos2) {
        if self.canvas_rect.width() > 10.0 {
            self.view.pan = self.canvas_rect.size() * 0.5 - world.to_vec2() * self.view.zoom;
        }
    }

    // ---------- Documents ----------

    pub fn new_doc(&mut self) {
        let mut d = Diagram::new("Novo processo");
        d.add_lane();
        self.docs.push(Doc::new(d, None));
        self.active = self.docs.len() - 1;
        self.selection.clear();
        self.selected_flow = None;
        self.tool = Tool::Select;
        self.connect_from = None;
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
        self.needs_fit = true;
        self.right_tab = RightTab::Props;
    }

    pub fn add_recent(&mut self, path: &Path) {
        let s = path.to_string_lossy().to_string();
        self.recent.retain(|p| p.to_string_lossy() != s);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(8);
        self.persist_config();
    }

    pub fn open_dialog(&mut self) {
        let dir = self
            .docs
            .get(self.active)
            .and_then(|d| d.path.as_ref())
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let mut dlg = rfd::FileDialog::new()
            .add_filter(
                "Diagramas (*.bpm, *.gflow, *.fluxo, *.bpmn)",
                &[
                    io::PROJECT_EXT,
                    io::GFLOW_EXT,
                    io::LEGACY_PROJECT_EXT,
                    "bpmn",
                    "xml",
                ],
            )
            .add_filter("Projeto GutoFlow (*.bpm)", &[io::PROJECT_EXT])
            .add_filter("Projeto GutoFlow 0.2 (*.gflow)", &[io::GFLOW_EXT])
            .add_filter("Projeto antigo Fluxo (*.fluxo)", &[io::LEGACY_PROJECT_EXT])
            .add_filter("BPMN 2.0 (*.bpmn)", &["bpmn"]);
        if let Some(d) = dir {
            dlg = dlg.set_directory(d);
        }
        if let Some(p) = dlg.pick_file() {
            self.open_path(p);
        }
    }

    pub fn open_path(&mut self, path: PathBuf) {
        if let Some(i) = self
            .docs
            .iter()
            .position(|d| d.path.as_deref() == Some(path.as_path()))
        {
            self.active = i;
            self.selection.clear();
            self.selected_flow = None;
            self.quick_next = None;
            self.quick_next_rect = egui::Rect::NOTHING;
            self.needs_fit = true;
            return;
        }
        match io::open_any_kind(&path) {
            Ok((diagram, source)) => {
                let title = diagram.name.clone();
                // Imported files stay unsaved so Ctrl+S never overwrites the
                // original BPMN/Bizagi archive with a native JSON project.
                let stored = if source == io::SourceKind::Native {
                    Some(path.clone())
                } else {
                    None
                };
                self.docs.push(Doc::new(diagram, stored));
                self.active = self.docs.len() - 1;
                if self.precision {
                    self.docs[self.active].diagram.apply_precision_routes();
                    self.overlaps = self.docs[self.active].diagram.overlaps();
                }
                self.selection.clear();
                self.selected_flow = None;
                self.tool = Tool::Select;
                self.connect_from = None;
                self.quick_next = None;
                self.quick_next_rect = egui::Rect::NOTHING;
                self.needs_fit = true;
                self.right_tab = RightTab::Props;
                self.add_recent(&path);
                match source {
                    io::SourceKind::Native => {
                        self.toast(&format!("«{title}» aberto."), ToastKind::Ok);
                    }
                    io::SourceKind::Bpmn => {
                        self.toast(
                            &format!(
                                "«{title}» importado do BPMN. Use Salvar para guardar como projeto."
                            ),
                            ToastKind::Ok,
                        );
                    }
                    io::SourceKind::Bizagi => {
                        self.toast(
                            &format!(
                                "«{title}» importado do Bizagi. Use Salvar para guardar como projeto."
                            ),
                            ToastKind::Ok,
                        );
                    }
                }
            }
            Err(e) => self.toast(&e, ToastKind::Error),
        }
    }

    pub fn request_close(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        if self.docs[idx].dirty {
            self.close_prompt = Some(idx);
        } else {
            self.close_now(idx);
        }
    }

    pub fn close_now(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        self.docs.remove(idx);
        if self.docs.is_empty() {
            self.new_doc();
        } else if self.active >= self.docs.len() {
            self.active = self.docs.len() - 1;
        } else if self.active > idx {
            self.active -= 1;
        }
        self.selection.clear();
        self.selected_flow = None;
        self.quick_next = None;
        self.quick_next_rect = egui::Rect::NOTHING;
        self.needs_fit = true;
    }

    pub fn push_version(&mut self, idx: usize, label: &str) {
        if idx >= self.docs.len() {
            return;
        }
        let snap = self.docs[idx].diagram.clone();
        let d = &mut self.docs[idx];
        d.versions.insert(
            0,
            Version {
                when: io::now_label(),
                label: label.to_string(),
                diagram: snap,
            },
        );
        d.versions.truncate(12);
    }

    // ---------- Saving ----------

    fn with_ext(mut p: PathBuf, ext: &str) -> PathBuf {
        let has = p
            .extension()
            .map(|e| e.to_string_lossy().eq_ignore_ascii_case(ext))
            .unwrap_or(false);
        if !has {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Processo".to_string());
            p.set_file_name(format!("{name}.{ext}"));
        }
        p
    }

    /// Builds a safe default file name from a document title. It never adds a
    /// directory component and avoids characters Windows forbids or reserves.
    fn safe_file_stem(name: &str, fallback: &str) -> String {
        let mut stem: String = name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
            .take(120)
            .collect();
        while stem.ends_with(['.', ' ']) {
            stem.pop();
        }
        let upper = stem.to_ascii_uppercase();
        let reserved = matches!(
            upper.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        );
        if stem.is_empty() || upper == "." || upper == ".." || reserved {
            fallback.to_string()
        } else {
            stem
        }
    }

    pub fn save_active(&mut self, save_as: bool) {
        let idx = self.active;
        let current = self.docs[idx].path.clone();
        let path = match (save_as, current) {
            (false, Some(existing)) => existing,
            (_, current) => {
                let name = self.docs[idx].diagram.name.clone();
                let safe = Self::safe_file_stem(&name, "Processo");
                let default = format!("{safe}.{}", io::PROJECT_EXT);
                let mut dlg = rfd::FileDialog::new()
                    .add_filter("Projeto GutoFlow (*.bpm)", &[io::PROJECT_EXT])
                    .set_file_name(&default);
                if let Some(dir) = current.as_ref().and_then(|p| p.parent()) {
                    dlg = dlg.set_directory(dir);
                }
                match dlg.save_file() {
                    Some(p) => Self::with_ext(p, io::PROJECT_EXT),
                    None => return,
                }
            }
        };
        let adopt = save_as || self.docs[idx].path.is_none();
        self.write_project(idx, &path, adopt);
    }

    pub fn save_copy(&mut self) {
        let idx = self.active;
        let name = self.docs[idx].diagram.name.clone();
        let default = format!(
            "{} - cópia.{}",
            Self::safe_file_stem(&name, "Processo"),
            io::PROJECT_EXT
        );
        let mut dlg = rfd::FileDialog::new()
            .add_filter("Projeto GutoFlow (*.bpm)", &[io::PROJECT_EXT])
            .set_file_name(&default);
        if let Some(dir) = self.docs[idx].path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(p) = dlg.save_file() {
            let p = Self::with_ext(p, io::PROJECT_EXT);
            match io::save_project(&p, &self.docs[idx].diagram) {
                Ok(()) => {
                    self.add_recent(&p);
                    self.toast("Cópia salva em outro arquivo.", ToastKind::Ok);
                }
                Err(e) => self.toast(&e, ToastKind::Error),
            }
        }
    }

    pub fn write_project(&mut self, idx: usize, path: &Path, adopt: bool) {
        match io::save_project(path, &self.docs[idx].diagram) {
            Ok(()) => {
                if adopt {
                    self.docs[idx].path = Some(path.to_path_buf());
                }
                self.docs[idx].dirty = false;
                self.docs[idx].saved_at = Some(io::now_short());
                self.push_version(idx, "Salvo");
                self.add_recent(path);
                // Keep the crash-recovery file while any other tab still has unsaved work.
                if self.docs.iter().all(|d| !d.dirty) {
                    io::clear_autosave();
                    self.autosaved_label = None;
                }
                let file = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.toast(&format!("Salvo em {file}"), ToastKind::Ok);
            }
            Err(e) => self.toast(&e, ToastKind::Error),
        }
    }

    pub fn export(&mut self, kind: ExportKind, ctx: &Context) {
        let idx = self.active;
        let name = self.docs[idx].diagram.name.clone();
        let base = Self::safe_file_stem(&name, "Processo");
        let dir = self.docs[idx]
            .path
            .as_ref()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let (filter, exts, default) = match kind {
            ExportKind::Gflow => (
                "Projeto GutoFlow (*.gflow)",
                &[io::GFLOW_EXT][..],
                format!("{base}.gflow"),
            ),
            ExportKind::Bpmn => ("BPMN 2.0 (*.bpmn)", &["bpmn"][..], format!("{base}.bpmn")),
            ExportKind::Svg => (
                "Imagem vetorial SVG (*.svg)",
                &["svg"][..],
                format!("{base}.svg"),
            ),
            ExportKind::Png => ("Imagem PNG (*.png)", &["png"][..], format!("{base}.png")),
            ExportKind::Jpg => ("Imagem JPEG (*.jpg)", &["jpg"][..], format!("{base}.jpg")),
            ExportKind::Pdf => ("Documento PDF (*.pdf)", &["pdf"][..], format!("{base}.pdf")),
            ExportKind::Csv => ("Planilha CSV (*.csv)", &["csv"][..], format!("{base}.csv")),
        };
        let mut dlg = rfd::FileDialog::new()
            .add_filter(filter, exts)
            .set_file_name(&default);
        if let Some(d) = dir {
            dlg = dlg.set_directory(d);
        }
        let Some(p) = dlg.save_file() else { return };
        let p = Self::with_ext(p, exts[0]);
        match kind {
            ExportKind::Png | ExportKind::Jpg => {
                self.image_export = Some(ImageExport {
                    path: p,
                    format: if kind == ExportKind::Png {
                        RasterFormat::Png
                    } else {
                        RasterFormat::Jpg
                    },
                    stage: 1,
                    frames: 0,
                    restore_sel: self.selection.clone(),
                    restore_flow: self.selected_flow,
                });
                self.selection.clear();
                self.selected_flow = None;
                self.hover_node = None;
                self.quick_add = None;
                self.rename = None;
                self.chrome_hidden = true;
                self.light_export = true;
                self.tool = Tool::Select;
                self.drag = None;
                self.connect_from = None;
                self.fit_clean();
                ctx.request_repaint();
            }
            _ => {
                let res = {
                    let d = &self.docs[idx].diagram;
                    match kind {
                        ExportKind::Gflow => io::save_project(&p, d),
                        ExportKind::Bpmn => io::export_bpmn(&p, d),
                        ExportKind::Svg => io::export_svg(&p, d),
                        ExportKind::Pdf => io::export_pdf(&p, d),
                        ExportKind::Csv => io::export_csv(&p, d),
                        ExportKind::Png | ExportKind::Jpg => unreachable!(),
                    }
                };
                match res {
                    Ok(()) => {
                        let file = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.toast(&format!("Exportado: {file}"), ToastKind::Ok);
                    }
                    Err(e) => self.toast(&e, ToastKind::Error),
                }
            }
        }
    }

    // ---------- Autosave ----------

    fn autosave_tick(&mut self) {
        if !self.autosave || self.shot.is_some() {
            return;
        }
        if self.last_autosave.elapsed() < Duration::from_secs(20) {
            return;
        }
        let mut diagrams: Vec<&Diagram> = Vec::new();
        let mut active = 0;
        for (idx, doc) in self.docs.iter().enumerate() {
            if doc.dirty {
                if idx == self.active {
                    active = diagrams.len();
                }
                diagrams.push(&doc.diagram);
            }
        }
        if diagrams.is_empty() {
            return;
        }
        self.last_autosave = Instant::now();
        if io::save_autosave(&diagrams, active).is_ok() {
            self.autosaved_label = Some(io::now_short());
        }
    }

    /// Opens every diagram from the pending recovery as its own dirty tab.
    pub(crate) fn recover_pending(&mut self) {
        let Some(rec) = self.recovery.take() else {
            return;
        };
        let _ = std::fs::remove_file(&rec.path);
        let count = rec.diagrams.len();
        let first_new = self.docs.len();
        for mut diagram in rec.diagrams {
            if self.precision {
                diagram.apply_precision_routes();
            }
            let mut doc = Doc::new(diagram, None);
            doc.dirty = true;
            self.docs.push(doc);
        }
        if count > 0 {
            self.active = first_new + rec.active.min(count - 1);
        }
        self.needs_fit = true;
        self.selection.clear();
        self.selected_flow = None;
        if self.precision {
            self.overlaps = self.docs[self.active].diagram.overlaps();
        }
        let message = if count == 1 {
            "Trabalho recuperado. Salve para guardar.".to_string()
        } else {
            format!("{count} trabalhos recuperados. Salve para guardar.")
        };
        self.toast(&message, ToastKind::Ok);
    }

    /// Discards the pending recovery without opening its diagrams.
    pub(crate) fn discard_pending(&mut self) {
        if let Some(rec) = self.recovery.take() {
            let _ = std::fs::remove_file(&rec.path);
        }
    }

    // ---------- Screenshots ----------

    pub(crate) fn screenshot_tick(&mut self, ctx: &Context) {
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            ctx.request_repaint();
            if shot.frames >= 120 && !shot.requested {
                shot.requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            if shot.frames > 900 {
                std::process::exit(2);
            }
        }
    }

    fn handle_screenshot(&mut self, ctx: &Context) {
        let mut captured: Option<egui::ColorImage> = None;
        ctx.input(|i| {
            for ev in &i.raw.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    captured = Some((**image).clone());
                }
            }
        });
        let Some(img) = captured else { return };

        if let Some(shot) = &mut self.shot {
            if shot.requested {
                if let Some(parent) = shot.path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let _ = io::save_png(&shot.path, &img);
                std::process::exit(0);
            }
        }
        if let Some(exp) = self.image_export.take() {
            if exp.stage >= 3 {
                let saved = match exp.format {
                    RasterFormat::Png => io::save_png(&exp.path, &img),
                    RasterFormat::Jpg => io::save_jpg(&exp.path, &img),
                };
                if self.image_export_quit {
                    std::process::exit(if saved.is_ok() { 0 } else { 3 });
                }
                match saved {
                    Ok(()) => {
                        let file = exp
                            .path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.toast(&format!("Imagem exportada: {file}"), ToastKind::Ok);
                    }
                    Err(e) => self.toast(&e, ToastKind::Error),
                }
                self.selection = exp.restore_sel;
                self.selected_flow = exp.restore_flow;
                self.chrome_hidden = false;
                self.light_export = false;
                self.needs_fit = true;
            } else {
                self.image_export = Some(exp);
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for p in dropped {
            self.open_path(p);
        }
    }

    // ---------- Shortcuts ----------

    fn handle_shortcuts(&mut self, ctx: &Context) {
        // Presentation mode is a viewer: only leaving and changing the view are
        // accepted, so editing shortcuts never reach the document.
        if self.presenting {
            let mut leave = false;
            let mut fit = false;
            let mut zoom_in = false;
            let mut zoom_out = false;
            let mut navigation = Vec::new();
            ctx.input(|i| {
                if i.key_pressed(Key::Escape) || i.key_pressed(Key::F5) {
                    leave = true;
                }
                let cmd = i.modifiers.command;
                if cmd && i.key_pressed(Key::Num0) {
                    fit = true;
                }
                if cmd && (i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus)) {
                    zoom_in = true;
                }
                if cmd && i.key_pressed(Key::Minus) {
                    zoom_out = true;
                }
                if !cmd && !i.modifiers.alt {
                    for key in [
                        Key::ArrowLeft,
                        Key::ArrowUp,
                        Key::ArrowRight,
                        Key::ArrowDown,
                    ] {
                        if i.key_pressed(key) {
                            if let Some(direction) =
                                crate::presentation::NavDirection::from_key(key)
                            {
                                navigation.push(direction);
                            }
                        }
                    }
                }
            });
            if leave {
                self.exit_presentation();
                ctx.request_repaint();
                return;
            }
            if fit {
                self.fit_presentation_animated();
            }
            for direction in navigation {
                self.presentation_key(direction);
            }
            if zoom_in {
                self.stop_presentation_camera();
                self.zoom_by(1.2);
            }
            if zoom_out {
                self.stop_presentation_camera();
                self.zoom_by(1.0 / 1.2);
            }
            return;
        }
        // Only a focused text field should swallow single-key shortcuts; egui also gives
        // plain focus to buttons and the canvas, which must not disable Delete, Ctrl+Z, etc.
        let typing = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
        let mut act_new = false;
        let mut act_open = false;
        let mut act_save = false;
        let mut act_save_as = false;
        let mut act_undo = false;
        let mut act_redo = false;
        let mut act_dup = false;
        let mut act_del = false;
        let mut act_all = false;
        let mut act_fit = false;
        let mut act_rename = false;
        let mut act_zin = false;
        let mut act_zout = false;
        let mut act_esc = false;
        let mut act_select_tool = false;
        let mut act_connect_tool = false;
        let mut act_theme = false;
        let mut act_present = false;
        let mut nudge = egui::Vec2::ZERO;

        ctx.input(|i| {
            let cmd = i.modifiers.command;
            if cmd && i.key_pressed(Key::N) {
                act_new = true;
            }
            if cmd && i.key_pressed(Key::O) {
                act_open = true;
            }
            if cmd && i.key_pressed(Key::S) {
                if i.modifiers.shift {
                    act_save_as = true;
                } else {
                    act_save = true;
                }
            }
            if !typing && cmd && i.key_pressed(Key::Z) {
                if i.modifiers.shift {
                    act_redo = true;
                } else {
                    act_undo = true;
                }
            }
            if !typing && cmd && i.key_pressed(Key::Y) {
                act_redo = true;
            }
            if !typing && cmd && i.key_pressed(Key::D) {
                act_dup = true;
            }
            if !typing && cmd && i.key_pressed(Key::A) {
                act_all = true;
            }
            if cmd && i.key_pressed(Key::Num0) {
                act_fit = true;
            }
            if i.key_pressed(Key::F5) {
                act_present = true;
            }
            if cmd && i.modifiers.shift && i.key_pressed(Key::L) {
                act_theme = true;
            }
            if cmd && (i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus)) {
                act_zin = true;
            }
            if cmd && i.key_pressed(Key::Minus) {
                act_zout = true;
            }
            if !typing && !cmd {
                if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                    act_del = true;
                }
                if i.key_pressed(Key::F2) {
                    act_rename = true;
                }
                if i.key_pressed(Key::Escape) {
                    act_esc = true;
                }
                if i.key_pressed(Key::V) {
                    act_select_tool = true;
                }
                if i.key_pressed(Key::C) {
                    act_connect_tool = true;
                }
                let step = if i.modifiers.shift { 10.0 } else { 1.0 };
                if i.key_pressed(Key::ArrowLeft) {
                    nudge.x -= step;
                }
                if i.key_pressed(Key::ArrowRight) {
                    nudge.x += step;
                }
                if i.key_pressed(Key::ArrowUp) {
                    nudge.y -= step;
                }
                if i.key_pressed(Key::ArrowDown) {
                    nudge.y += step;
                }
            }
        });

        if act_new {
            self.new_doc();
        }
        if act_open {
            self.open_dialog();
        }
        if act_save_as {
            self.save_active(true);
        } else if act_save {
            self.save_active(false);
        }
        if act_undo {
            self.undo();
        }
        if act_redo {
            self.redo();
        }
        if act_dup {
            self.duplicate_selection();
        }
        if act_del {
            self.delete_selection();
        }
        if act_all {
            self.selection = self.docs[self.active]
                .diagram
                .nodes
                .iter()
                .map(|n| n.id)
                .collect();
            self.selected_flow = None;
        }
        if act_fit {
            self.fit_view();
        }
        if act_zin {
            self.zoom_by(1.2);
        }
        if act_zout {
            self.zoom_by(1.0 / 1.2);
        }
        if act_rename {
            if let Some(id) = self.selection.iter().next().copied() {
                self.start_rename(id);
            }
        }
        if act_select_tool {
            self.tool = Tool::Select;
            self.connect_from = None;
        }
        if act_connect_tool {
            self.tool = if self.tool == Tool::Connect {
                Tool::Select
            } else {
                Tool::Connect
            };
        }
        if act_theme {
            self.toggle_theme(ctx);
        }
        if act_esc {
            self.tool = Tool::Select;
            self.connect_from = None;
            if let Some(
                DragState::Move { snapshot, .. } | DragState::FlowSegment { snapshot, .. },
            ) = self.drag.take()
            {
                self.docs[self.active].diagram = snapshot;
            }
            self.quick_add = None;
            self.quick_next = None;
            self.quick_next_rect = egui::Rect::NOTHING;
            self.palette_drag = None;
            self.palette_drop_active = false;
            self.rename = None;
        }
        if nudge != egui::Vec2::ZERO && !self.selection.is_empty() && self.rename.is_none() {
            let before = self.docs[self.active].diagram.clone();
            let idx = self.active;
            for id in self.selection.clone() {
                if let Some(n) = self.docs[idx].diagram.node_mut(id) {
                    n.x += nudge.x;
                    n.y += nudge.y;
                }
            }
            if self.precision {
                self.docs[idx].diagram.apply_precision_routes();
            }
            self.commit_edit(before);
        }
        if act_present {
            self.enter_presentation(ctx);
        }
    }

    fn handle_update_action(&mut self, ctx: &Context, action: updater::UpdateAction) {
        match action {
            updater::UpdateAction::None => {}
            updater::UpdateAction::Check => self.updater.start_check(true, ctx),
            updater::UpdateAction::Download => self.updater.start_download(ctx),
            updater::UpdateAction::OpenRelease(url) => {
                if let Err(error) = updater::open_release_page(&url) {
                    self.toast(&error, ToastKind::Error);
                }
            }
            updater::UpdateAction::Install(path, sha256) => {
                self.install_update(ctx, &path, &sha256, false)
            }
            updater::UpdateAction::SaveAndInstall(path, sha256) => {
                self.install_update(ctx, &path, &sha256, true)
            }
            updater::UpdateAction::Close => self.updater.close(),
            updater::UpdateAction::PreferencesChanged => self.persist_config(),
        }
    }

    fn install_update(
        &mut self,
        ctx: &Context,
        path: &Path,
        expected_sha256: &str,
        save_first: bool,
    ) {
        if save_first {
            let dirty: Vec<usize> = self
                .docs
                .iter()
                .enumerate()
                .filter(|(_, d)| d.dirty)
                .map(|(i, _)| i)
                .collect();
            for index in dirty {
                if index >= self.docs.len() || !self.docs[index].dirty {
                    continue;
                }
                self.active = index;
                self.save_active(false);
                // Cancelling a Save As dialog leaves the document dirty: do not install.
                if self.docs.get(index).map(|d| d.dirty).unwrap_or(true) {
                    return;
                }
            }
        }
        if self.docs.iter().any(|d| d.dirty) {
            return;
        }
        match updater::run_installer(path, expected_sha256) {
            Ok(()) => {
                self.updater.installing();
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                self.updater.fail_install(error);
            }
        }
    }
}

impl App {
    /// One frame of the whole application. Kept separate from `eframe::App` so the
    /// interface can also be driven headlessly by tests.
    pub fn frame(&mut self, ctx: &Context) {
        self.frame_ms = ctx.input(|i| i.stable_dt) * 1000.0;
        if active_theme(ctx) != self.theme {
            apply_style(ctx, self.theme);
        }
        // Ask before closing the window when any tab has unsaved changes. In
        // presentation mode the question waits until the editor is visible again.
        if !self.allow_close
            && ctx.input(|i| i.viewport().close_requested())
            && self.docs.iter().any(|d| d.dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.presenting {
                self.exit_presentation();
            }
            self.exit_prompt = true;
        }
        self.handle_screenshot(ctx);
        if !self.presenting {
            // Files dropped on the window do not open or replace diagrams while presenting.
            self.handle_dropped_files(ctx);
        }
        self.handle_shortcuts(ctx);
        self.autosave_tick();
        if self.updater.poll(ctx) {
            self.persist_config();
        }
        self.updater
            .auto_tick(ctx, self.allow_update_checks && !self.presenting);

        if self.presenting {
            self.presentation_frame(ctx);
            return;
        }

        self.issues = self.docs[self.active].diagram.validate();
        self.overlaps = if self.precision {
            self.docs[self.active].diagram.overlaps()
        } else {
            Vec::new()
        };

        if self.chrome_hidden {
            egui::CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    canvas::show(self, ui);
                });
            if let Some(exp) = &mut self.image_export {
                exp.frames += 1;
            }
            let stage = self.image_export.as_ref().map(|e| e.stage).unwrap_or(0);
            let frames = self.image_export.as_ref().map(|e| e.frames).unwrap_or(0);
            if stage == 1 {
                // The window may still be settling to the final screen size on the first
                // frames; fitting too early would crop the exported image.
                if frames >= 4 {
                    self.fit_clean();
                    if let Some(exp) = &mut self.image_export {
                        exp.stage = 2;
                    }
                }
                ctx.request_repaint();
            } else if stage == 2 {
                // This frame is drawn with the clean, fitted view; capture it now.
                if let Some(exp) = &mut self.image_export {
                    exp.stage = 3;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                ctx.request_repaint();
            }
            return;
        }

        self.top_bar(ctx);
        self.toolbar(ctx);
        self.status_bar(ctx);
        self.left_panel(ctx);
        self.right_panel(ctx);
        self.central(ctx);

        if self.palette_drag.is_some() && ctx.input(|i| i.pointer.any_released()) {
            self.palette_drag = None;
        }

        self.overlays(ctx);
        self.windows(ctx);
        let dirty_docs = self.docs.iter().filter(|d| d.dirty).count();
        let update_action = self.updater.ui(ctx, dirty_docs);
        self.handle_update_action(ctx, update_action);

        // Repaint continuously only while a drag is in progress (for live
        // alignment guides, route handles and the palette-drop blur). Idle
        // editing keeps the low-CPU repaint-on-demand behaviour.
        if self.drag.is_some() || self.palette_drop_active {
            ctx.request_repaint();
        }

        if self
            .toasts
            .iter()
            .any(|t| t.born.elapsed().as_secs_f32() < 4.6)
        {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if self.autosave && self.docs.iter().any(|d| d.dirty) {
            ctx.request_repaint_after(Duration::from_secs(4));
        }
        if self.image_export.is_some() {
            ctx.request_repaint();
        }
        self.screenshot_tick(ctx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

/// Helper used by the palette drag preview and the toolbar.
pub fn apply_palette_click(app: &mut App, kind: NodeKind) {
    if app.tool == Tool::Place(kind) {
        app.tool = Tool::Select;
    } else {
        app.tool = Tool::Place(kind);
        app.connect_from = None;
        app.quick_add = None;
    }
}

pub fn swatch_clicked(ui: &mut Ui, color: Option<[u8; 3]>, selected: bool) -> bool {
    let t = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::click());
    let p = ui.painter().clone();
    rrect_stroke(
        &p,
        rect,
        6.0,
        color
            .map(|v| Color32::from_rgb(v[0], v[1], v[2]))
            .unwrap_or(t.node_fill),
        egui::Stroke::new(
            if selected { 2.0 } else { 1.0_f32 },
            if selected { t.accent_stroke } else { t.border },
        ),
    );
    if color.is_none() {
        p.line_segment(
            [
                rect.left_bottom() + vec2(4.0, -4.0),
                rect.right_top() + vec2(-4.0, 4.0),
            ],
            egui::Stroke::new(1.3_f32, t.faint),
        );
    }
    resp.on_hover_text("Cor de fundo").clicked()
}

#[cfg(test)]
mod filename_tests {
    use super::*;

    #[test]
    fn suggested_names_cannot_escape_the_save_dialog() {
        let sanitized = App::safe_file_stem("../evil:name*?<>|\u{1}", "Processo");
        assert!(!sanitized.contains(['/', '\\', ':', '*', '?', '<', '>', '|']));
        assert!(!sanitized.contains('\u{1}'));
        assert_eq!(App::safe_file_stem("CON", "Processo"), "Processo");
        assert_eq!(App::safe_file_stem("  ", "Processo"), "Processo");
        assert_eq!(App::safe_file_stem("Projeto. ", "Processo"), "Projeto");
        assert_eq!(App::safe_file_stem("a\u{1}b", "Processo"), "ab");
        let long = "x".repeat(300);
        assert_eq!(App::safe_file_stem(&long, "Processo").chars().count(), 120);
    }
}
