// SPDX-License-Identifier: MIT
//! Floating canvas overlays, popups, toasts and dialog windows.

use crate::app::*;
use crate::canvas::{self, Tool};
use crate::model::{display_name, NodeKind, LANE_WIDTH};
use crate::routing;
use crate::ui::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, Context, CornerRadius, FontId, Frame, Id as EguiId,
    Key, Margin, Order, RichText, Sense, Stroke, StrokeKind, TextEdit, Vec2,
};
use std::time::{Duration, Instant};

const NEXT_WIDTH: f32 = 392.0;
const NEXT_PAD: f32 = 12.0;
const NEXT_HEADER: f32 = 48.0;
const NEXT_TILE_HEIGHT: f32 = 32.0;
const NEXT_GAP: f32 = 6.0;

/// Overall size of the "create from this element" popup for the given rows.
pub fn quick_next_size(kinds: &[NodeKind]) -> Vec2 {
    let rows = kinds.len().div_ceil(2).max(1) as f32;
    vec2(
        NEXT_WIDTH,
        NEXT_PAD * 2.0 + NEXT_HEADER + rows * NEXT_TILE_HEIGHT + (rows - 1.0) * NEXT_GAP,
    )
}

/// Screen rectangles of the creation tiles, shared by painting and UI tests.
pub fn quick_next_tile_rects(
    origin: egui::Pos2,
    kinds: &[NodeKind],
) -> Vec<(NodeKind, egui::Rect)> {
    let tile_w = (NEXT_WIDTH - NEXT_PAD * 2.0 - NEXT_GAP) * 0.5;
    let top = origin.y + NEXT_PAD + NEXT_HEADER;
    kinds
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let min = pos2(
                origin.x + NEXT_PAD + col * (tile_w + NEXT_GAP),
                top + row * (NEXT_TILE_HEIGHT + NEXT_GAP),
            );
            (
                *kind,
                egui::Rect::from_min_size(min, vec2(tile_w, NEXT_TILE_HEIGHT)),
            )
        })
        .collect()
}

impl App {
    pub fn overlays(&mut self, ctx: &Context) {
        self.breadcrumb(ctx);
        self.zoom_bar(ctx);
        self.minimap(ctx);
        self.recovery_banner(ctx);
        self.quick_add_popup(ctx);
        self.quick_next_popup(ctx);
        self.rename_overlay(ctx);
        self.palette_delete_overlay(ctx);
        self.toasts(ctx);
    }

    fn breadcrumb(&mut self, ctx: &Context) {
        if self.canvas_rect.width() < 100.0 {
            return;
        }
        let idx = self.active;
        let name = truncate(self.docs[idx].diagram.name.trim(), 36);
        let name = if name.is_empty() {
            "Sem título".to_string()
        } else {
            name
        };
        let turbo = self.turbo;
        let precision = self.precision;
        let tool = self.tool;
        let pos = self.canvas_rect.left_top() + vec2(14.0, 12.0);
        egui::Area::new(EguiId::new("crumb"))
            .order(Order::Foreground)
            .interactable(false)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame {
                    fill: Color32::from_rgba_unmultiplied(19, 23, 30, 226),
                    stroke: Stroke::new(1.0_f32, BORDER_SOFT),
                    corner_radius: CornerRadius::same(8),
                    inner_margin: Margin::symmetric(10, 5),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Diagrama").size(11.0).color(FAINT));
                        ui.label(RichText::new("/").size(11.0).color(FAINT));
                        ui.label(RichText::new(&name).size(12.0).color(TEXT).strong());
                        ui.label(RichText::new("· BPMN 2.0").size(11.0).color(FAINT));
                        if turbo {
                            chip(ui, "Modo turbo", AMBER);
                        }
                        if precision {
                            chip(ui, "Precisão", ACCENT_HOVER);
                        }
                        match tool {
                            Tool::Connect => {
                                chip(ui, "Conectar: clique em dois elementos", ACCENT);
                            }
                            Tool::Place(k) => {
                                chip(
                                    ui,
                                    &format!("Inserir {} · clique no quadro", k.short_label()),
                                    ACCENT,
                                );
                            }
                            Tool::Select => {}
                        }
                    });
                });
            });
    }

    fn zoom_bar(&mut self, ctx: &Context) {
        if self.canvas_rect.width() < 200.0 {
            return;
        }
        let pos = self.canvas_rect.left_bottom() + vec2(14.0, -14.0);
        egui::Area::new(EguiId::new("zoombar"))
            .order(Order::Foreground)
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame {
                    fill: Color32::from_rgba_unmultiplied(19, 23, 30, 232),
                    stroke: Stroke::new(1.0_f32, BORDER),
                    corner_radius: CornerRadius::same(9),
                    inner_margin: Margin::symmetric(6, 4),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add(Button::new(RichText::new("-").size(14.0)).frame(false))
                            .on_hover_text("Menos zoom")
                            .clicked()
                        {
                            self.zoom_by(1.0 / 1.2);
                        }
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(format!("{:.0}%", self.view.zoom * 100.0))
                                        .size(12.0)
                                        .color(TEXT),
                                )
                                .frame(false)
                                .min_size(vec2(46.0, 22.0)),
                            )
                            .on_hover_text("Tamanho real (100%)")
                            .clicked()
                        {
                            self.zoom_100();
                        }
                        if ui
                            .add(Button::new(RichText::new("+").size(14.0)).frame(false))
                            .on_hover_text("Mais zoom")
                            .clicked()
                        {
                            self.zoom_by(1.2);
                        }
                        ui.separator();
                        if ui
                            .add(Button::new(RichText::new("Ajustar").size(12.0)).frame(false))
                            .on_hover_text("Encaixar o diagrama na tela (Ctrl+0)")
                            .clicked()
                        {
                            self.fit_view();
                        }
                    });
                });
            });
    }

    fn minimap(&mut self, ctx: &Context) {
        if self.canvas_rect.width() < 420.0 || self.canvas_rect.height() < 260.0 {
            return;
        }
        let idx = self.active;
        let bounds = self.docs[idx].diagram.bounds().expand(40.0);
        let size = vec2(176.0, 110.0);
        let pos = self.canvas_rect.right_bottom() + vec2(-14.0, -14.0);
        egui::Area::new(EguiId::new("minimap"))
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame {
                    fill: Color32::from_rgba_unmultiplied(19, 23, 30, 236),
                    stroke: Stroke::new(1.0_f32, BORDER),
                    corner_radius: CornerRadius::same(9),
                    inner_margin: Margin::same(6),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                    let p = ui.painter().clone();
                    rrect(&p, rect, 5.0, Color32::from_rgb(12, 15, 20));
                    let sc = (rect.width() / bounds.width())
                        .min(rect.height() / bounds.height())
                        .max(0.0001);
                    let off = rect.center() - bounds.center().to_vec2() * sc;
                    let map = |q: egui::Pos2| off + q.to_vec2() * sc;
                    let d = &self.docs[idx].diagram;
                    for lane in &d.lanes {
                        let r = egui::Rect::from_min_max(
                            map(pos2(0.0, lane.y)),
                            map(pos2(LANE_WIDTH, lane.y + lane.h)),
                        );
                        p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(25, 31, 41));
                        p.rect_stroke(
                            r,
                            CornerRadius::ZERO,
                            Stroke::new(1.0_f32, Color32::from_rgb(40, 48, 62)),
                            StrokeKind::Inside,
                        );
                    }
                    for f in &d.flows {
                        let pts: Vec<egui::Pos2> = d.flow_points(f).into_iter().map(map).collect();
                        if pts.len() >= 2 {
                            p.add(egui::Shape::line(
                                pts,
                                Stroke::new(1.0_f32, Color32::from_rgb(74, 86, 106)),
                            ));
                        }
                    }
                    for n in &d.nodes {
                        let r = egui::Rect::from_min_max(map(n.rect().min), map(n.rect().max));
                        let col = if self.selection.contains(&n.id) {
                            ACCENT_HOVER
                        } else {
                            n.kind.accent().gamma_multiply(0.85)
                        };
                        p.rect_filled(r, CornerRadius::same(1), col);
                    }
                    let tl = self.view.to_world(self.canvas_rect, self.canvas_rect.min);
                    let br = self.view.to_world(self.canvas_rect, self.canvas_rect.max);
                    let vr = egui::Rect::from_min_max(map(tl), map(br)).intersect(rect);
                    p.rect_stroke(
                        vr,
                        CornerRadius::ZERO,
                        Stroke::new(1.3_f32, ACCENT),
                        StrokeKind::Inside,
                    );
                    if resp.clicked() || resp.dragged() {
                        if let Some(pointer) = resp.interact_pointer_pos() {
                            let world = bounds.min + ((pointer - off) / sc);
                            self.view.pan =
                                self.canvas_rect.size() * 0.5 - world.to_vec2() * self.view.zoom;
                        }
                    }
                    resp.on_hover_text("Mapa do diagrama: clique para ir até o ponto");
                });
            });
    }

    fn recovery_banner(&mut self, ctx: &Context) {
        let Some(rec) = self.recovery.clone() else {
            return;
        };
        let mut action = 0;
        egui::Area::new(EguiId::new("recovery"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, [0.0, 62.0])
            .show(ctx, |ui| {
                Frame {
                    fill: Color32::from_rgb(52, 42, 22),
                    stroke: Stroke::new(1.0_f32, Color32::from_rgb(124, 98, 42)),
                    corner_radius: CornerRadius::same(10),
                    inner_margin: Margin::symmetric(14, 10),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Encontramos um trabalho não salvo de {}.",
                                rec.when
                            ))
                            .size(12.5)
                            .color(Color32::from_rgb(250, 225, 160)),
                        );
                        if primary_button(ui, "Recuperar").clicked() {
                            action = 1;
                        }
                        if soft_button(ui, "Descartar").clicked() {
                            action = 2;
                        }
                    });
                });
            });
        match action {
            1 => {
                let _ = std::fs::remove_file(&rec.path);
                let mut doc = Doc::new(rec.diagram, None);
                doc.dirty = true;
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.recovery = None;
                self.needs_fit = true;
                self.selection.clear();
                self.selected_flow = None;
                self.toast("Trabalho recuperado. Salve para guardar.", ToastKind::Ok);
            }
            2 => {
                let _ = std::fs::remove_file(&rec.path);
                self.recovery = None;
            }
            _ => {}
        }
    }

    fn quick_add_popup(&mut self, ctx: &Context) {
        let Some(mut qa) = self.quick_add.take() else {
            return;
        };
        let first = qa.just_opened;
        let mut keep = true;
        let mut add: Option<NodeKind> = None;
        let area = egui::Area::new(EguiId::new("quickadd"))
            .order(Order::Tooltip)
            .fixed_pos(qa.screen + vec2(10.0, 12.0))
            .show(ctx, |ui| {
                Frame {
                    fill: PANEL_2,
                    stroke: Stroke::new(1.0_f32, BORDER),
                    corner_radius: CornerRadius::same(10),
                    inner_margin: Margin::same(10),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    ui.set_width(238.0);
                    ui.label(
                        RichText::new("ADICIONAR ELEMENTO")
                            .size(10.0)
                            .color(FAINT)
                            .strong(),
                    );
                    let resp = ui.add(
                        TextEdit::singleline(&mut qa.filter)
                            .hint_text("Buscar: tarefa, decisão, fim…")
                            .desired_width(f32::INFINITY),
                    );
                    if qa.just_opened {
                        resp.request_focus();
                        qa.just_opened = false;
                    }
                    ui.add_space(4.0);
                    let matches = canvas::quick_add_matches(&qa.filter);
                    if matches.is_empty() {
                        ui.label(
                            RichText::new("Nenhum elemento encontrado.")
                                .size(12.0)
                                .color(FAINT),
                        );
                    }
                    for (i, k) in matches.iter().enumerate() {
                        let highlighted = i == 0;
                        let (rect, r) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::click());
                        let p = ui.painter().clone();
                        rrect(
                            &p,
                            rect,
                            6.0,
                            if highlighted {
                                ACCENT_SOFT
                            } else if r.hovered() {
                                CARD
                            } else {
                                Color32::TRANSPARENT
                            },
                        );
                        kind_icon(
                            &p,
                            *k,
                            egui::Rect::from_center_size(
                                pos2(rect.left() + 16.0, rect.center().y),
                                Vec2::splat(16.0),
                            ),
                            k.accent(),
                            1.4,
                        );
                        text_left(
                            ui,
                            &p,
                            egui::Rect::from_min_max(
                                pos2(rect.left() + 32.0, rect.top()),
                                pos2(rect.right() - 4.0, rect.bottom()),
                            ),
                            k.label(),
                            12.5,
                            TEXT,
                        );
                        if r.clicked() {
                            add = Some(*k);
                        }
                    }
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        if let Some(k) = matches.first() {
                            add = Some(*k);
                        }
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        keep = false;
                    }
                });
            });
        let popup_rect = area.response.rect;
        if !first {
            let pressed_outside = ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .map(|p| !popup_rect.contains(p))
                        .unwrap_or(false)
            });
            if pressed_outside {
                keep = false;
            }
        }
        if let Some(k) = add {
            self.place_node(k, qa.world);
            keep = false;
        }
        if keep {
            self.quick_add = Some(qa);
        }
    }

    fn quick_next_popup(&mut self, ctx: &Context) {
        let Some(mut state) = self.quick_next.take() else {
            self.quick_next_rect = egui::Rect::NOTHING;
            return;
        };
        let idx = self.active;
        let Some(node) = self.docs[idx].diagram.node(state.source).cloned() else {
            self.quick_next_rect = egui::Rect::NOTHING;
            return;
        };
        let kinds = routing::successor_kinds();
        let size = quick_next_size(&kinds);
        let canvas = self.canvas_rect;
        let source_rect = canvas::screen_rect(self.view, canvas, node.rect());
        let mut x = source_rect.right() + 12.0;
        if x + size.x > canvas.right() - 8.0 {
            x = source_rect.left() - 12.0 - size.x;
        }
        let max_x = (canvas.right() - 8.0 - size.x).max(canvas.left() + 8.0);
        x = x.clamp(canvas.left() + 8.0, max_x);
        let max_y = (canvas.bottom() - 8.0 - size.y).max(canvas.top() + 8.0);
        let y = (source_rect.center().y - 34.0).clamp(canvas.top() + 8.0, max_y);
        let origin = pos2(x, y);
        let title = format!("«{}»", truncate(&display_name(&node), 34));

        let mut keep = true;
        let mut add: Option<NodeKind> = None;
        let area = egui::Area::new(EguiId::new("quicknext"))
            .order(Order::Tooltip)
            .fixed_pos(origin)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                rrect_stroke(&p, rect, 11.0, PANEL_2, Stroke::new(1.0_f32, BORDER));
                rrect(
                    &p,
                    egui::Rect::from_min_size(
                        rect.min + vec2(NEXT_PAD, 0.0),
                        vec2(rect.width() - NEXT_PAD * 2.0, 2.0),
                    ),
                    1.0,
                    ACCENT,
                );
                text_in_rect(
                    ui,
                    &p,
                    egui::Rect::from_min_max(
                        pos2(rect.left() + NEXT_PAD, rect.top() + 9.0),
                        pos2(rect.right() - 40.0, rect.top() + 23.0),
                    ),
                    "CRIAR A PARTIR DE",
                    9.5,
                    FAINT,
                    Align2::LEFT_CENTER,
                    1,
                );
                text_in_rect(
                    ui,
                    &p,
                    egui::Rect::from_min_max(
                        pos2(rect.left() + NEXT_PAD, rect.top() + 22.0),
                        pos2(rect.right() - 40.0, rect.top() + 46.0),
                    ),
                    &title,
                    13.5,
                    TEXT,
                    Align2::LEFT_CENTER,
                    1,
                );

                let close_rect = egui::Rect::from_min_size(
                    pos2(rect.right() - 36.0, rect.top() + 9.0),
                    vec2(24.0, 24.0),
                );
                let close_resp =
                    ui.interact(close_rect, ui.id().with("next_close"), Sense::click());
                if close_resp.hovered() {
                    rrect(&p, close_rect, 6.0, CARD);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let cc = close_rect.center();
                let x_col = if close_resp.hovered() {
                    Color32::WHITE
                } else {
                    MUTED
                };
                p.line_segment(
                    [cc + vec2(-4.0, -4.0), cc + vec2(4.0, 4.0)],
                    Stroke::new(1.5_f32, x_col),
                );
                p.line_segment(
                    [cc + vec2(-4.0, 4.0), cc + vec2(4.0, -4.0)],
                    Stroke::new(1.5_f32, x_col),
                );
                if close_resp.clicked() {
                    keep = false;
                }

                for (kind, tile) in quick_next_tile_rects(origin, &kinds) {
                    let resp = ui.interact(
                        tile,
                        ui.id().with(("next_tile", kind.label())),
                        Sense::click(),
                    );
                    let hot = resp.hovered();
                    let bg = if hot {
                        Color32::from_rgb(42, 50, 63)
                    } else {
                        Color32::from_rgb(32, 38, 48)
                    };
                    rrect_stroke(
                        &p,
                        tile,
                        7.0,
                        bg,
                        Stroke::new(1.0_f32, if hot { ACCENT } else { BORDER_SOFT }),
                    );
                    kind_icon(
                        &p,
                        kind,
                        egui::Rect::from_center_size(
                            pos2(tile.left() + 18.0, tile.center().y),
                            Vec2::splat(17.0),
                        ),
                        if hot { ACCENT_HOVER } else { kind.accent() },
                        1.45,
                    );
                    text_left(
                        ui,
                        &p,
                        egui::Rect::from_min_max(
                            pos2(tile.left() + 32.0, tile.top()),
                            pos2(tile.right() - 4.0, tile.bottom()),
                        ),
                        kind.label(),
                        11.8,
                        if hot { Color32::WHITE } else { TEXT },
                    );
                    if hot {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        add = Some(kind);
                        keep = false;
                    }
                }
            });
        let popup_rect = area.response.rect;
        if !state.just_opened {
            let pressed_outside = ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .map(|p| !popup_rect.contains(p))
                        .unwrap_or(false)
            });
            if pressed_outside {
                keep = false;
            }
        }
        if let Some(kind) = add {
            self.create_successor(node.id, kind);
            self.quick_next_rect = egui::Rect::NOTHING;
            return;
        }
        if keep {
            state.just_opened = false;
            self.quick_next = Some(state);
            self.quick_next_rect = popup_rect;
        } else {
            self.quick_next_rect = egui::Rect::NOTHING;
        }
    }

    fn palette_delete_overlay(&mut self, ctx: &Context) {
        if !self.palette_drop_active || !self.palette_rect.is_positive() || self.chrome_hidden {
            return;
        }
        let panel_rect = self.palette_rect;
        let count = match &self.drag {
            Some(crate::canvas::DragState::Move { orig, .. }) => orig.len(),
            _ => 0,
        };
        let blur = self.backdrop_blur.clone();
        let has_blur = blur.is_some();
        egui::Area::new(EguiId::new("palette_delete_overlay"))
            .order(Order::Tooltip)
            .interactable(false)
            .fixed_pos(panel_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(panel_rect.size(), Sense::hover());
                let p = ui.painter().clone();
                let time = ui.input(|i| i.time);
                if let Some(blur) = &blur {
                    p.add(blur.shape(rect, 4.2));
                }
                // Frosted veil over the palette.
                p.rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(27, 22, 29, if has_blur { 94 } else { 236 }),
                );
                if !has_blur {
                    // Soft colour smears give the headless / fallback veil a
                    // frosted feel even without a framebuffer to blur.
                    for (offset, color) in [
                        (
                            vec2(-40.0, 120.0),
                            Color32::from_rgba_unmultiplied(82, 145, 245, 26),
                        ),
                        (
                            vec2(30.0, 310.0),
                            Color32::from_rgba_unmultiplied(235, 96, 96, 25),
                        ),
                        (
                            vec2(-20.0, 520.0),
                            Color32::from_rgba_unmultiplied(70, 190, 120, 20),
                        ),
                    ] {
                        let smear =
                            egui::Rect::from_center_size(rect.center() + offset, vec2(180.0, 46.0));
                        p.add(
                            egui::epaint::RectShape::filled(smear, CornerRadius::same(23), color)
                                .with_blur_width(30.0),
                        );
                    }
                }

                let pulse = 0.72 + 0.28 * ((time * 4.4).sin() * 0.5 + 0.5) as f32;
                outline(
                    &p,
                    rect.shrink(3.0),
                    11.0,
                    Stroke::new(
                        1.7_f32,
                        Color32::from_rgba_unmultiplied(235, 96, 96, (170.0 * pulse) as u8),
                    ),
                );
                let card = egui::Rect::from_center_size(
                    rect.center() + vec2(0.0, -6.0),
                    vec2(rect.width() - 26.0, 128.0),
                );
                rrect_stroke(
                    &p,
                    card,
                    14.0,
                    Color32::from_rgba_unmultiplied(43, 20, 26, 238),
                    Stroke::new(
                        1.2_f32,
                        Color32::from_rgba_unmultiplied(235, 96, 96, (160.0 + 60.0 * pulse) as u8),
                    ),
                );
                let icon_c = pos2(card.center().x, card.top() + 31.0);
                p.circle_filled(
                    icon_c,
                    18.0 + pulse * 1.2,
                    Color32::from_rgba_unmultiplied(235, 96, 96, 35),
                );
                p.circle_stroke(
                    icon_c,
                    17.0,
                    Stroke::new(1.8_f32, Color32::from_rgb(255, 118, 118)),
                );
                p.line_segment(
                    [icon_c + vec2(0.0, -8.0), icon_c + vec2(0.0, 2.0)],
                    Stroke::new(3.2_f32, Color32::from_rgb(255, 128, 128)),
                );
                p.circle_filled(
                    icon_c + vec2(0.0, 7.6),
                    2.0,
                    Color32::from_rgb(255, 128, 128),
                );
                text_in_rect(
                    ui,
                    &p,
                    egui::Rect::from_min_max(
                        pos2(card.left() + 6.0, card.top() + 55.0),
                        pos2(card.right() - 6.0, card.bottom() - 21.0),
                    ),
                    "Solte aqui para deletar",
                    15.5,
                    Color32::from_rgb(255, 108, 108),
                    Align2::CENTER_CENTER,
                    2,
                );
                let detail = if count == 1 {
                    "1 elemento será removido".to_string()
                } else if count > 1 {
                    format!("{count} elementos serão removidos")
                } else {
                    String::new()
                };
                if !detail.is_empty() {
                    text_in_rect(
                        ui,
                        &p,
                        egui::Rect::from_min_max(
                            pos2(card.left() + 6.0, card.bottom() - 24.0),
                            pos2(card.right() - 6.0, card.bottom() - 6.0),
                        ),
                        &detail,
                        10.8,
                        Color32::from_rgb(236, 165, 167),
                        Align2::CENTER_CENTER,
                        1,
                    );
                }
            });
    }

    fn rename_overlay(&mut self, ctx: &Context) {
        let Some(mut rn) = self.rename.take() else {
            return;
        };
        let idx = self.active;
        let Some(node) = self.docs[idx].diagram.node(rn.id).cloned() else {
            return;
        };
        let sr = canvas::screen_rect(self.view, self.canvas_rect, node.rect());
        let w = (sr.width() + 40.0).clamp(200.0, 380.0);
        let pos = pos2(sr.center().x - w * 0.5, sr.center().y - 16.0);
        let mut commit = false;
        let mut cancel = false;
        egui::Area::new(EguiId::new("rename"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame {
                    fill: PANEL_2,
                    stroke: Stroke::new(1.5_f32, ACCENT),
                    corner_radius: CornerRadius::same(8),
                    inner_margin: Margin::same(4),
                    ..Default::default()
                }
                .show(ui, |ui| {
                    let resp = ui.add_sized(
                        [w - 8.0, 28.0],
                        TextEdit::singleline(&mut rn.text)
                            .font(FontId::proportional(13.5))
                            .desired_width(f32::INFINITY),
                    );
                    if rn.just_opened {
                        resp.request_focus();
                        rn.just_opened = false;
                    }
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    if enter || resp.lost_focus() {
                        commit = true;
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        cancel = true;
                    }
                });
            });
        if cancel {
            return;
        }
        if commit {
            let current = self.docs[idx].diagram.node(rn.id).map(|n| n.name.clone());
            if current.as_deref() != Some(rn.text.as_str()) {
                let before = self.docs[idx].diagram.clone();
                if let Some(n) = self.docs[idx].diagram.node_mut(rn.id) {
                    n.name = rn.text;
                }
                self.commit_edit(before);
                self.last_undo_time = None;
            }
        } else {
            self.rename = Some(rn);
        }
    }

    fn toasts(&mut self, ctx: &Context) {
        let now = Instant::now();
        self.toasts
            .retain(|t| now.duration_since(t.born).as_secs_f32() < 4.5);
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(EguiId::new("toasts"))
            .order(Order::Foreground)
            .interactable(false)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -44.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    for t in &self.toasts {
                        let (fill, stroke_c, text_c) = match t.kind {
                            ToastKind::Ok => (
                                Color32::from_rgb(22, 48, 38),
                                Color32::from_rgb(52, 120, 86),
                                Color32::from_rgb(190, 240, 212),
                            ),
                            ToastKind::Info => (PANEL_2, BORDER, TEXT),
                            ToastKind::Error => (
                                Color32::from_rgb(62, 30, 34),
                                Color32::from_rgb(140, 62, 68),
                                Color32::from_rgb(255, 205, 205),
                            ),
                        };
                        Frame {
                            fill,
                            stroke: Stroke::new(1.0_f32, stroke_c),
                            corner_radius: CornerRadius::same(9),
                            inner_margin: Margin::symmetric(14, 8),
                            ..Default::default()
                        }
                        .show(ui, |ui| {
                            ui.label(RichText::new(&t.text).size(12.5).color(text_c));
                        });
                        ui.add_space(4.0);
                    }
                });
            });
        let _ = Duration::from_millis(100);
    }

    // ---------- Windows ----------

    pub fn windows(&mut self, ctx: &Context) {
        if self.show_help {
            let mut open = true;
            egui::Window::new("Atalhos e dicas")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(470.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Para desenhar mais rápido")
                            .size(13.5)
                            .color(TEXT)
                            .strong(),
                    );
                    ui.add_space(6.0);
                    egui::Grid::new("help_grid")
                        .num_columns(2)
                        .spacing([18.0, 7.0])
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, d) in [
                                ("Ctrl+N", "Novo diagrama em uma nova aba"),
                                ("Ctrl+O", "Abrir um projeto .gflow (ou .fluxo antigo) ou um arquivo .bpmn"),
                                ("Ctrl+S", "Salvar o projeto e guardar uma versão"),
                                ("Ctrl+Shift+S", "Salvar como: escolher outro nome ou pasta"),
                                ("Ctrl+Z / Ctrl+Y", "Desfazer / Refazer"),
                                ("Ctrl+D", "Duplicar os elementos selecionados"),
                                ("Delete", "Excluir a seleção"),
                                ("F2", "Renomear o elemento selecionado"),
                                ("Ctrl+A", "Selecionar todos os elementos"),
                                ("Ctrl+0", "Ajustar o diagrama à tela"),
                                ("Ctrl+ = / -", "Aumentar / diminuir o zoom"),
                                ("Roda do mouse", "Rolar; com Ctrl, dar zoom"),
                                ("Botão do meio", "Arrastar para mover a tela (ou Espaço + arrastar)"),
                                ("Duplo clique", "No quadro: adicionar elemento; no elemento: renomear"),
                                ("Clique em um elemento", "Abrir a janela para criar o próximo, já alinhado e conectado"),
                                ("Arrastar para a paleta", "Excluir os elementos arrastados ao soltar no aviso vermelho"),
                                ("Arrastar um trecho da seta", "Ajustar a trajetória mantendo segmentos retos e ângulos de 90°"),
                                ("Precisão", "Novas setas desviam de elementos e de outras setas; cada sobreposição avisa com um ! vermelho"),
                                ("Arrastar bolinhas azuis", "Criar conexões entre elementos"),
                                ("Shift + clique", "Selecionar vários elementos"),
                                ("Setas do teclado", "Mover a seleção (com Shift, mais rápido)"),
                                ("Esc", "Cancelar a ferramenta atual"),
                            ] {
                                ui.label(RichText::new(k).size(12.0).color(ACCENT).strong());
                                ui.label(RichText::new(d).size(12.0).color(TEXT));
                                ui.end_row();
                            }
                        });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Salvando com segurança")
                            .size(13.5)
                            .color(TEXT)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Salvar (Ctrl+S) grava o projeto .gflow e guarda uma versão no histórico.\nSalvar como escolhe outro nome ou pasta; Salvar uma cópia cria um arquivo extra.\nExportar gera BPMN 2.0, SVG, PNG ou planilha CSV sem alterar o projeto.\nO autosave grava a cada 20 segundos. Se o programa fechar sem salvar, o trabalho é oferecido ao reabrir.",
                        )
                        .size(12.0)
                        .color(MUTED),
                    );
                });
            self.show_help = open;
        }

        if self.show_about {
            let mut open = true;
            egui::Window::new("Sobre o GutoFlow Modeler")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(380.0)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(crate::APP_NAME)
                            .size(17.0)
                            .color(TEXT)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Versão {} · Modelagem de processos leve e rápida, feita em Rust.",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(12.5)
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Desenhe fluxos com raias, eventos, atividades e decisões no padrão BPMN 2.0. Salve em projeto (.gflow), BPMN, SVG, PNG ou CSV, com autosave, histórico de versões e desfazer ilimitado na prática. Projetos .fluxo da versão anterior continuam abrindo.")
                            .size(12.5)
                            .color(TEXT),
                    );
                });
            self.show_about = open;
        }

        if self.exit_prompt {
            let dirty: Vec<usize> = self
                .docs
                .iter()
                .enumerate()
                .filter(|(_, d)| d.dirty)
                .map(|(i, _)| i)
                .collect();
            let mut action = 0;
            egui::Window::new("Sair do GutoFlow Modeler")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .fixed_size([430.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Você tem {} diagrama(s) com alterações que ainda não foram salvas.",
                            dirty.len()
                        ))
                        .size(13.5)
                        .color(TEXT),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Salve antes de sair para não perder o trabalho. Se preferir, o autosave mantém uma cópia de recuperação.")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Salvar tudo e sair").clicked() {
                            action = 1;
                        }
                        if danger_button(ui, "Sair sem salvar").clicked() {
                            action = 2;
                        }
                        if soft_button(ui, "Cancelar").clicked() {
                            action = 3;
                        }
                    });
                });
            match action {
                1 => {
                    let previous = self.active;
                    let mut all_saved = true;
                    for i in dirty {
                        if i >= self.docs.len() || !self.docs[i].dirty {
                            continue;
                        }
                        self.active = i;
                        self.save_active(false);
                        if self.docs.get(i).map(|d| d.dirty).unwrap_or(false) {
                            all_saved = false;
                            break;
                        }
                    }
                    if all_saved {
                        self.allow_close = true;
                        self.exit_prompt = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.exit_prompt = false;
                        if previous < self.docs.len() && !self.docs[previous].dirty {
                            self.active = previous;
                        }
                        self.needs_fit = true;
                    }
                }
                2 => {
                    self.allow_close = true;
                    self.exit_prompt = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                3 => {
                    self.exit_prompt = false;
                }
                _ => {}
            }
        }

        if let Some(idx) = self.close_prompt {
            if idx >= self.docs.len() {
                self.close_prompt = None;
            } else {
                let name = self.docs[idx].diagram.name.clone();
                let mut action = 0;
                egui::Window::new("Fechar diagrama")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .fixed_size([400.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Salvar as alterações em «{}» antes de fechar?",
                                name
                            ))
                            .size(13.5)
                            .color(TEXT),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Se descartar, as mudanças desde o último salvamento serão perdidas.")
                                .size(12.0)
                                .color(MUTED),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if primary_button(ui, "Salvar e fechar").clicked() {
                                action = 1;
                            }
                            if soft_button(ui, "Descartar").clicked() {
                                action = 2;
                            }
                            if soft_button(ui, "Cancelar").clicked() {
                                action = 3;
                            }
                        });
                    });
                match action {
                    1 => {
                        self.active = idx;
                        self.save_active(false);
                        let still_dirty = self.docs.get(idx).map(|d| d.dirty).unwrap_or(false);
                        if !still_dirty {
                            self.close_prompt = None;
                            self.close_now(idx);
                        }
                    }
                    2 => {
                        self.close_prompt = None;
                        self.close_now(idx);
                    }
                    3 => self.close_prompt = None,
                    _ => {}
                }
            }
        }
    }
}
