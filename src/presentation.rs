// SPDX-License-Identifier: MIT
//! Presentation mode: a read-only view of the diagram with auto-hiding edge controls.

use crate::app::App;
use crate::canvas::{self, DragState, Tool};
use crate::ui::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, Context, CornerRadius, Frame, Id, Layout, Margin,
    Order, Rect, RichText, Stroke,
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
        }
    }
}

impl Presentation {
    pub(crate) fn starting() -> Self {
        Self {
            hint_started: Some(Instant::now()),
            ..Self::default()
        }
    }

    pub fn hint_active(&self) -> bool {
        self.hint_started
            .is_some_and(|start| start.elapsed().as_secs_f32() < HINT_SECONDS)
    }

    fn is_animating(&self) -> bool {
        let top_target = if self.top_open { 1.0 } else { 0.0 };
        let bottom_target = if self.bottom_open { 1.0 } else { 0.0 };
        (self.top_reveal - top_target).abs() > f32::EPSILON
            || (self.bottom_reveal - bottom_target).abs() > f32::EPSILON
    }
}

fn ease_out(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    1.0 - (1.0 - value).powi(3)
}

fn move_towards(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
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
        self.needs_fit = true;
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

    /// One frame of presentation mode: only the diagram, the edge bars and the start hint.
    pub fn presentation_frame(&mut self, ctx: &Context) {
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

        if top_reveal > 0.001 {
            let name = self.docs[self.active].title();
            let y = window.top() - TOP_BAR_HEIGHT + TOP_BAR_HEIGHT * ease_out(top_reveal);
            egui::Area::new(Id::new("presentation_top_bar"))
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
            egui::Area::new(Id::new("presentation_bottom_bar"))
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
            egui::Area::new(Id::new("presentation_hint"))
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
        if fit {
            self.fit_presentation();
        }
        if zoom_in {
            self.zoom_by(1.2);
        }
        if zoom_out {
            self.zoom_by(1.0 / 1.2);
        }
        if zoom_100 {
            self.zoom_100();
        }
    }
}
