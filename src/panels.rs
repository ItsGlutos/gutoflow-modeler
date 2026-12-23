// SPDX-License-Identifier: MIT
//! Top bar, toolbar, status bar, palette and inspector shell.

use crate::app::*;
use crate::canvas::{self, Tool};
use crate::model::*;
use crate::ui::*;
use eframe::egui::{
    self, pos2, vec2, Button, Color32, Context, CornerRadius, FontId, Frame, Layout, Margin, Pos2,
    Rect, Response, RichText, ScrollArea, Sense, Stroke, Ui, Vec2,
};
use std::time::Instant;

pub fn toggle_btn(ui: &mut Ui, label: &str, active: bool) -> Response {
    let t = palette(ui.ctx());
    ui.add(
        Button::new(
            RichText::new(label)
                .size(12.0)
                .color(if active { t.text } else { t.muted })
                .strong(),
        )
        .fill(if active {
            t.accent_soft
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::new(
            1.0_f32,
            if active {
                t.accent_stroke
            } else {
                Color32::TRANSPARENT
            },
        ))
        .corner_radius(6)
        .min_size(vec2(0.0, 26.0)),
    )
}

fn draw_logo(p: &egui::Painter, rect: Rect, t: &Palette) {
    rrect_stroke(
        p,
        rect,
        8.0,
        t.logo_bg,
        Stroke::new(1.0_f32, t.accent_stroke),
    );
    let a = rect.left_top() + vec2(8.0, 9.0);
    let b = rect.left_top() + vec2(20.0, 9.0);
    let c = rect.left_top() + vec2(14.0, 20.0);
    p.line_segment([a, b], Stroke::new(1.6_f32, t.accent_stroke));
    p.line_segment([b, c], Stroke::new(1.6_f32, t.accent_stroke));
    p.line_segment([a, c], Stroke::new(1.6_f32, t.accent_stroke));
    p.circle_filled(a, 3.2, t.green);
    p.circle_filled(b, 3.2, t.accent);
    p.circle_filled(c, 3.2, t.amber);
}

/// Sun for "go light", crescent for "go dark". Both are drawn by code so the
/// button stays crisp at every scale and needs no icon font.
fn draw_theme_icon(p: &egui::Painter, center: Pos2, target: Theme, color: Color32, bg: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    if target == Theme::Light {
        p.circle_stroke(center, 3.1, stroke);
        for i in 0..8 {
            let angle = std::f32::consts::TAU * i as f32 / 8.0;
            let dir = vec2(angle.cos(), angle.sin());
            p.line_segment([center + dir * 5.2, center + dir * 6.9], stroke);
        }
    } else {
        p.circle_stroke(center, 5.8, stroke);
        p.circle_filled(center + vec2(2.9, -2.7), 5.15, bg);
    }
}

fn theme_toggle_button(ui: &mut Ui, current: Theme) -> Response {
    let target = current.toggled();
    let label = if target == Theme::Light {
        "Tema claro"
    } else {
        "Tema escuro"
    };
    let t = palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(116.0, 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let hot = response.hovered() || response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    let bg = if pressed {
        t.accent_soft
    } else if hot {
        t.control_hover
    } else {
        t.control
    };
    let border = if hot {
        t.accent_stroke
    } else {
        t.control_stroke
    };
    let p = ui.painter();
    rrect_stroke(
        p,
        rect,
        8.0,
        bg,
        Stroke::new(
            if response.has_focus() {
                2.0_f32
            } else {
                1.0_f32
            },
            border,
        ),
    );
    let icon = if hot || pressed {
        t.accent_text
    } else {
        t.text
    };
    draw_theme_icon(
        p,
        pos2(rect.left() + 19.0, rect.center().y),
        target,
        icon,
        bg,
    );
    text_left(
        ui,
        p,
        Rect::from_min_max(
            pos2(rect.left() + 36.0, rect.top()),
            pos2(rect.right() - 6.0, rect.bottom()),
        ),
        label,
        12.0,
        t.text,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(format!(
        "Alternar para o tema {} (Ctrl+Shift+L)",
        if target == Theme::Light {
            "claro"
        } else {
            "escuro"
        }
    ))
}

fn tab_widget(
    ui: &mut Ui,
    title: &str,
    dirty: bool,
    active: bool,
    index: usize,
) -> (Response, bool) {
    let t = palette(ui.ctx());
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(title.to_string(), FontId::proportional(12.5), t.text)
            .size()
            .x
    });
    let w = (text_w + 48.0).clamp(100.0, 214.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let p = ui.painter().clone();
    let bg = if active {
        t.tab_active
    } else if resp.hovered() {
        t.tab_hover
    } else {
        Color32::TRANSPARENT
    };
    rrect_stroke(
        &p,
        rect,
        8.0,
        bg,
        Stroke::new(
            1.0_f32,
            if active {
                t.border
            } else {
                Color32::TRANSPARENT
            },
        ),
    );
    if active {
        rrect(
            &p,
            Rect::from_min_size(
                pos2(rect.left() + 10.0, rect.bottom() - 2.5),
                vec2(rect.width() - 20.0, 2.5),
            ),
            1.0,
            t.accent_stroke,
        );
    }
    text_left(
        ui,
        &p,
        Rect::from_min_max(
            pos2(rect.left() + 10.0, rect.top()),
            pos2(rect.right() - 28.0, rect.bottom()),
        ),
        title,
        12.5,
        if active { t.text } else { t.muted },
    );
    if dirty {
        p.circle_filled(pos2(rect.right() - 25.0, rect.center().y), 3.0, t.amber);
    }
    let close_rect = Rect::from_center_size(
        pos2(rect.right() - 13.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let close_resp = ui.interact(
        close_rect,
        ui.id().with(("tabclose", index)),
        Sense::click(),
    );
    let xcol = if close_resp.hovered() {
        t.close_hover_text
    } else {
        t.faint
    };
    if close_resp.hovered() {
        rrect(&p, close_rect, 5.0, t.close_hover);
    }
    let c = close_rect.center();
    let s = 3.6;
    p.line_segment(
        [c + vec2(-s, -s), c + vec2(s, s)],
        Stroke::new(1.4_f32, xcol),
    );
    p.line_segment(
        [c + vec2(-s, s), c + vec2(s, -s)],
        Stroke::new(1.4_f32, xcol),
    );
    (resp, close_resp.clicked())
}

fn palette_item(ui: &mut Ui, kind: NodeKind, armed: bool, dragging: bool) -> Response {
    let t = palette(ui.ctx());
    let theme = active_theme(ui.ctx());
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 33.0), Sense::click_and_drag());
    let p = ui.painter().clone();
    let bg = if armed || dragging {
        t.accent_soft
    } else if resp.hovered() {
        t.palette_hover
    } else {
        Color32::TRANSPARENT
    };
    rrect_stroke(
        &p,
        rect,
        7.0,
        bg,
        Stroke::new(
            1.0_f32,
            if armed || dragging {
                t.accent_stroke
            } else if resp.hovered() {
                t.border
            } else {
                Color32::TRANSPARENT
            },
        ),
    );
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(19.0));
    kind_icon(&p, kind, icon_rect, kind_accent(kind, theme), 1.5);
    text_left(
        ui,
        &p,
        Rect::from_min_max(
            pos2(rect.left() + 38.0, rect.top()),
            pos2(rect.right() - 4.0, rect.bottom()),
        ),
        kind.label(),
        12.5,
        t.text,
    );
    resp.on_hover_text(format!(
        "{} — arraste até o diagrama ou clique para escolher",
        kind.hint()
    ))
}

impl App {
    // ---------- Top bar ----------

    pub fn top_bar(&mut self, ctx: &Context) {
        let t = palette(ctx);
        let frame = Frame {
            fill: t.panel,
            inner_margin: Margin::symmetric(12, 0),
            ..Default::default()
        };
        let mut toggle_theme = false;
        egui::TopBottomPanel::top("topbar")
            .exact_height(50.0)
            .frame(frame)
            .show(ctx, |ui| {
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Salvar")
                        .on_hover_text("Salvar o projeto (Ctrl+S)")
                        .clicked()
                    {
                        self.save_active(false);
                    }
                    let theme_button = theme_toggle_button(ui, self.theme);
                    self.theme_toggle_rect = theme_button.rect;
                    if theme_button.clicked() {
                        toggle_theme = true;
                    }
                    if soft_button(ui, "Salvar como")
                        .on_hover_text("Escolher outro nome ou pasta (Ctrl+Shift+S)")
                        .clicked()
                    {
                        self.save_active(true);
                    }
                    ui.menu_button("Exportar", |ui| self.menu_exportar(ui))
                        .response
                        .on_hover_text("Salvar uma cópia em BPMN, SVG, PNG ou CSV");
                    ui.add_space(2.0);
                    ui.separator();
                    ui.add_space(2.0);

                    let can_undo = !self.docs[self.active].undo.is_empty();
                    let can_redo = !self.docs[self.active].redo.is_empty();
                    ui.add_enabled_ui(can_redo, |ui| {
                        if ui
                            .add(Button::new(RichText::new("Refazer").size(12.0)).frame(false))
                            .on_hover_text("Refazer (Ctrl+Y)")
                            .clicked()
                        {
                            self.redo();
                        }
                    });
                    ui.add_enabled_ui(can_undo, |ui| {
                        if ui
                            .add(Button::new(RichText::new("Desfazer").size(12.0)).frame(false))
                            .on_hover_text("Desfazer (Ctrl+Z)")
                            .clicked()
                        {
                            self.undo();
                        }
                    });

                    ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                        draw_logo(ui.painter(), r, &t);
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.add_space(5.0);
                            ui.label(RichText::new("GutoFlow").size(15.0).strong().color(t.text));
                            ui.add_space(-4.0);
                            ui.label(
                                RichText::new("MODELADOR BPMN")
                                    .size(8.5)
                                    .color(t.faint)
                                    .strong(),
                            );
                        });
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let mut switch: Option<usize> = None;
                        let mut close: Option<usize> = None;
                        let mut add_new = false;
                        ScrollArea::horizontal()
                            .id_salt("tabs")
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal_centered(|ui| {
                                    for i in 0..self.docs.len() {
                                        let title = self.docs[i].title();
                                        let dirty = self.docs[i].dirty;
                                        let (resp, closed) =
                                            tab_widget(ui, &title, dirty, i == self.active, i);
                                        if resp.clicked() {
                                            switch = Some(i);
                                        }
                                        if closed {
                                            close = Some(i);
                                        }
                                    }
                                    let add = ui
                                        .add(
                                            Button::new(RichText::new("+").size(17.0))
                                                .frame(false)
                                                .min_size(vec2(26.0, 26.0)),
                                        )
                                        .on_hover_text("Novo diagrama (Ctrl+N)");
                                    if add.clicked() {
                                        add_new = true;
                                    }
                                });
                            });
                        if let Some(i) = switch {
                            self.active = i;
                            self.selection.clear();
                            self.selected_flow = None;
                            self.tool = Tool::Select;
                            self.connect_from = None;
                            self.quick_next = None;
                            self.quick_next_rect = egui::Rect::NOTHING;
                            self.needs_fit = true;
                        }
                        if let Some(i) = close {
                            self.request_close(i);
                        }
                        if add_new {
                            self.new_doc();
                        }
                    });
                });
            });
        if toggle_theme {
            self.toggle_theme(ctx);
        }
    }

    // ---------- Toolbar ----------

    pub fn toolbar(&mut self, ctx: &Context) {
        let t = palette(ctx);
        let frame = Frame {
            fill: t.panel_2,
            inner_margin: Margin::symmetric(10, 0),
            ..Default::default()
        };
        egui::TopBottomPanel::top("toolbar")
            .exact_height(38.0)
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.menu_button(RichText::new("Arquivo").size(12.5), |ui| {
                        self.menu_arquivo(ui)
                    });
                    ui.menu_button(RichText::new("Editar").size(12.5), |ui| {
                        self.menu_editar(ui)
                    });
                    ui.menu_button(RichText::new("Exibir").size(12.5), |ui| {
                        self.menu_exibir(ui)
                    });
                    ui.menu_button(RichText::new("Ajuda").size(12.5), |ui| self.menu_ajuda(ui));
                    ui.separator();
                    let present = soft_button(ui, "Apresentar")
                        .on_hover_text("Modo apresentação: só o diagrama, sem edição (F5)");
                    self.present_button_rect = present.rect;
                    if present.clicked() {
                        self.enter_presentation(ctx);
                    }
                    ui.separator();

                    if toggle_btn(ui, "Selecionar", self.tool == Tool::Select)
                        .on_hover_text("Selecionar e mover elementos (V)")
                        .clicked()
                    {
                        self.tool = Tool::Select;
                        self.connect_from = None;
                    }
                    if toggle_btn(ui, "Conectar", self.tool == Tool::Connect)
                        .on_hover_text("Clique em dois elementos para ligá-los (C)")
                        .clicked()
                    {
                        self.tool = if self.tool == Tool::Connect {
                            Tool::Select
                        } else {
                            Tool::Connect
                        };
                        self.connect_from = None;
                    }
                    ui.separator();
                    if toggle_btn(ui, "Grade", self.grid)
                        .on_hover_text("Mostrar a grade de fundo")
                        .clicked()
                    {
                        self.grid = !self.grid;
                        self.persist_config();
                    }
                    if toggle_btn(ui, "Encaixar", self.snap)
                        .on_hover_text("Alinhar elementos à grade ao mover")
                        .clicked()
                    {
                        self.snap = !self.snap;
                        self.persist_config();
                    }
                    if toggle_btn(ui, "Precisão", self.precision)
                        .on_hover_text(
                            "Quando ligada, replaneja as setas para desviar de elementos e de cruzamentos com outras setas; quando desligada, oculta os alertas vermelhos e usa a rota automática",
                        )
                        .clicked()
                    {
                        let enabled = !self.precision;
                        self.set_precision(enabled);
                        self.persist_config();
                    }
                    if toggle_btn(ui, "Modo turbo", self.turbo)
                        .on_hover_text("Desenho simplificado: mais velocidade em fluxos grandes")
                        .clicked()
                    {
                        self.turbo = !self.turbo;
                    }

                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if soft_button(ui, "Ajustar")
                            .on_hover_text("Encaixar o diagrama na tela (Ctrl+0)")
                            .clicked()
                        {
                            self.fit_view();
                        }
                        if ui
                            .add(Button::new(RichText::new("+").size(15.0)).frame(false))
                            .on_hover_text("Mais zoom (Ctrl+=)")
                            .clicked()
                        {
                            self.zoom_by(1.2);
                        }
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(format!("{:.0}%", self.view.zoom * 100.0))
                                        .size(12.0)
                                        .color(t.text),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Tamanho real (100%)")
                            .clicked()
                        {
                            self.zoom_100();
                        }
                        if ui
                            .add(Button::new(RichText::new("-").size(15.0)).frame(false))
                            .on_hover_text("Menos zoom (Ctrl+-)")
                            .clicked()
                        {
                            self.zoom_by(1.0 / 1.2);
                        }
                    });
                });
            });
    }

    // ---------- Status bar ----------

    pub fn status_bar(&mut self, ctx: &Context) {
        let idx = self.active;
        let dirty = self.docs[idx].dirty;
        let path_label = self.docs[idx]
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Projeto ainda não salvo".to_string());
        let saved_at = self.docs[idx].saved_at.clone();
        let n_nodes = self.docs[idx].diagram.nodes.len();
        let n_flows = self.docs[idx].diagram.flows.len();
        let n_lanes = self.docs[idx].diagram.lanes.len();
        let errors = self
            .issues
            .iter()
            .filter(|i| i.level == IssueLevel::Error)
            .count();
        let warnings = self
            .issues
            .iter()
            .filter(|i| i.level == IssueLevel::Warning)
            .count();
        let fps = if self.frame_ms > 0.01 {
            (1000.0 / self.frame_ms).round() as i32
        } else {
            0
        };
        let zoom = self.view.zoom;
        let autosaved = self.autosaved_label.clone();
        let autosave_on = self.autosave;
        let t = palette(ctx);
        let frame = Frame {
            fill: t.panel,
            inner_margin: Margin::symmetric(12, 0),
            ..Default::default()
        };
        egui::TopBottomPanel::bottom("status")
            .exact_height(27.0)
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let p = ui.painter().clone();
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                    p.circle_filled(
                        pos2(r.left() + 4.0, r.center().y),
                        3.5,
                        if dirty { t.amber } else { t.green },
                    );
                    ui.label(
                        RichText::new(if dirty {
                            "Alterações não salvas"
                        } else {
                            "Tudo salvo"
                        })
                        .size(11.5)
                        .color(if dirty { t.amber } else { t.green }),
                    );
                    ui.label(
                        RichText::new(format!("· {path_label}"))
                            .size(11.5)
                            .color(t.faint),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "{n_nodes} elementos · {n_flows} conexões · {n_lanes} raias"
                        ))
                        .size(11.5)
                        .color(t.muted),
                    );
                    ui.separator();
                    if errors == 0 && warnings == 0 {
                        ui.label(
                            RichText::new("Modelo sem pendências")
                                .size(11.5)
                                .color(t.green),
                        );
                    } else {
                        let txt = if errors > 0 && warnings > 0 {
                            format!("{errors} erro(s) · {warnings} aviso(s)")
                        } else if errors > 0 {
                            format!("{errors} erro(s)")
                        } else {
                            format!("{warnings} aviso(s)")
                        };
                        let resp = ui
                            .add(
                                Button::new(RichText::new(txt).size(11.5).color(if errors > 0 {
                                    t.red
                                } else {
                                    t.amber
                                }))
                                .frame(false),
                            )
                            .on_hover_text("Abrir a verificação do modelo");
                        if resp.clicked() {
                            self.right_tab = RightTab::Check;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{fps} fps · {:.0}%", zoom * 100.0))
                                .size(11.5)
                                .color(t.faint),
                        );
                        ui.separator();
                        let auto_txt = if !autosave_on {
                            "Autosave desligado".to_string()
                        } else if let Some(stamp) = &autosaved {
                            format!("Autosave {stamp}")
                        } else {
                            "Autosave ligado".to_string()
                        };
                        ui.label(RichText::new(auto_txt).size(11.5).color(t.faint));
                        if let Some(stamp) = &saved_at {
                            ui.label(
                                RichText::new(format!("Salvo às {stamp}"))
                                    .size(11.5)
                                    .color(t.faint),
                            );
                        }
                    });
                });
            });
    }

    // ---------- Palette ----------

    pub fn left_panel(&mut self, ctx: &Context) {
        let t = palette(ctx);
        let frame = Frame {
            fill: t.panel,
            inner_margin: Margin::symmetric(12, 10),
            ..Default::default()
        };
        let panel = egui::SidePanel::left("palette")
            .exact_width(228.0)
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Elementos").size(14.0).strong().color(t.text));
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("BPMN 2.0").size(10.5).color(t.faint));
                    });
                });
                ui.add_space(2.0);
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.left_filter)
                        .hint_text("Buscar elemento…")
                        .desired_width(f32::INFINITY),
                );
                let _ = search;
                ui.add_space(4.0);

                let filter = self.left_filter.trim().to_lowercase();
                let mut clicked_kind: Option<NodeKind> = None;
                ScrollArea::vertical()
                    .id_salt("palette_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for cat in ["Eventos", "Atividades", "Decisões", "Anotações"] {
                            let kinds: Vec<NodeKind> = NodeKind::ALL
                                .iter()
                                .copied()
                                .filter(|k| k.category() == cat)
                                .filter(|k| {
                                    filter.is_empty()
                                        || k.label().to_lowercase().contains(&filter)
                                        || k.short_label().to_lowercase().contains(&filter)
                                        || k.hint().to_lowercase().contains(&filter)
                                })
                                .collect();
                            if kinds.is_empty() {
                                continue;
                            }
                            section_title(ui, cat);
                            for k in kinds {
                                let armed = self.tool == Tool::Place(k);
                                let dragging = self.palette_drag == Some(k);
                                let resp = palette_item(ui, k, armed, dragging);
                                if resp.clicked() {
                                    clicked_kind = Some(k);
                                }
                                if resp.drag_started() {
                                    self.palette_drag = Some(k);
                                    self.tool = Tool::Place(k);
                                    self.connect_from = None;
                                }
                            }
                            ui.add_space(4.0);
                        }

                        if filter.is_empty() {
                            section_title(ui, "Estrutura");
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 33.0),
                                Sense::click(),
                            );
                            let p = ui.painter().clone();
                            rrect_stroke(
                                &p,
                                rect,
                                7.0,
                                if resp.hovered() {
                                    t.palette_hover
                                } else {
                                    Color32::TRANSPARENT
                                },
                                Stroke::new(
                                    1.0_f32,
                                    if resp.hovered() {
                                        t.border
                                    } else {
                                        Color32::TRANSPARENT
                                    },
                                ),
                            );
                            let icon_rect = Rect::from_center_size(
                                pos2(rect.left() + 20.0, rect.center().y),
                                vec2(18.0, 14.0),
                            );
                            outline(
                                &p,
                                icon_rect,
                                3.0,
                                Stroke::new(1.5_f32, t.accent_stroke),
                            );
                            p.line_segment(
                                [
                                    pos2(icon_rect.left(), icon_rect.center().y),
                                    pos2(icon_rect.right(), icon_rect.center().y),
                                ],
                                Stroke::new(1.2_f32, t.accent_stroke),
                            );
                            text_left(
                                ui,
                                &p,
                                Rect::from_min_max(
                                    pos2(rect.left() + 38.0, rect.top()),
                                    pos2(rect.right() - 4.0, rect.bottom()),
                                ),
                                "Adicionar raia",
                                12.5,
                                t.text,
                            );
                            if resp.on_hover_text("Cria uma nova faixa horizontal no diagrama").clicked() {
                                self.add_lane();
                            }
                        }
                    });

                if let Some(k) = clicked_kind {
                    apply_palette_click(self, k);
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Arraste para o quadro ou clique para escolher. Duplo clique no quadro abre a busca rápida. Arraste um elemento do quadro até aqui para excluir.")
                        .size(10.5)
                        .color(t.faint),
                );
            });
        self.palette_rect = panel.response.rect;
    }

    // ---------- Inspector shell ----------

    pub fn right_panel(&mut self, ctx: &Context) {
        let t = palette(ctx);
        let frame = Frame {
            fill: t.panel,
            inner_margin: Margin::symmetric(12, 10),
            ..Default::default()
        };
        egui::SidePanel::right("inspector")
            .exact_width(308.0)
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (RightTab::Props, "Propriedades"),
                        (RightTab::Check, "Verificar"),
                        (RightTab::History, "Histórico"),
                    ] {
                        let active = self.right_tab == tab;
                        let btn = Button::new(
                            RichText::new(label)
                                .size(11.8)
                                .color(if active { t.text } else { t.muted })
                                .strong(),
                        )
                        .fill(if active {
                            t.tab_active
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active {
                                t.border
                            } else {
                                Color32::TRANSPARENT
                            },
                        ))
                        .corner_radius(6);
                        if ui.add(btn).clicked() {
                            self.right_tab = tab;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                ScrollArea::vertical()
                    .id_salt("inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.right_tab {
                        RightTab::Props => self.props_tab(ui),
                        RightTab::Check => self.check_tab(ui),
                        RightTab::History => self.history_tab(ui),
                    });
            });
    }

    // ---------- Central ----------

    pub fn central(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                canvas::show(self, ui);
            });
        if self.needs_fit && self.canvas_rect.width() > 60.0 {
            self.fit_view();
        }
    }

    // ---------- Menus ----------

    pub fn menu_exportar(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        ui.set_min_width(260.0);
        ui.label(
            RichText::new("SALVAR UMA CÓPIA EM OUTRO FORMATO")
                .size(10.0)
                .color(t.faint)
                .strong(),
        );
        ui.add_space(2.0);
        if ui
            .button("Projeto GutoFlow   ·   .gflow")
            .on_hover_text("Cópia editável do projeto, compatível com versões anteriores")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Gflow, ui.ctx());
        }
        if ui
            .button("BPMN 2.0   ·   .bpmn")
            .on_hover_text("Abre em qualquer ferramenta BPMN")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Bpmn, ui.ctx());
        }
        if ui
            .button("Imagem vetorial   ·   .svg")
            .on_hover_text("Para documentos, sites e impressão")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Svg, ui.ctx());
        }
        if ui
            .button("Imagem PNG   ·   .png")
            .on_hover_text("Foto do diagrama pronta para colar")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Png, ui.ctx());
        }
        if ui
            .button("Imagem JPG   ·   .jpg")
            .on_hover_text("Foto leve do diagrama para compartilhar")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Jpg, ui.ctx());
        }
        if ui
            .button("Documento PDF   ·   .pdf")
            .on_hover_text("Uma página vetorial para imprimir e enviar")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Pdf, ui.ctx());
        }
        if ui
            .button("Planilha de elementos   ·   .csv")
            .on_hover_text("Abre no Excel com todos os elementos")
            .clicked()
        {
            ui.close_menu();
            self.export(ExportKind::Csv, ui.ctx());
        }
    }

    pub fn menu_arquivo(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        ui.set_min_width(260.0);
        if ui
            .add(Button::new("Novo diagrama").shortcut_text("Ctrl+N"))
            .clicked()
        {
            ui.close_menu();
            self.new_doc();
        }
        if ui
            .add(Button::new("Abrir…").shortcut_text("Ctrl+O"))
            .clicked()
        {
            ui.close_menu();
            self.open_dialog();
        }
        let recent = self.recent.clone();
        ui.menu_button("Abrir recente", |ui| {
            if recent.is_empty() {
                ui.label(
                    RichText::new("Nenhum arquivo recente")
                        .size(12.0)
                        .color(t.faint),
                );
            }
            for r in &recent {
                let name = r
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if ui
                    .button(name)
                    .on_hover_text(r.to_string_lossy().to_string())
                    .clicked()
                {
                    ui.close_menu();
                    self.open_path(r.clone());
                }
            }
        });
        ui.separator();
        if ui
            .add(Button::new("Salvar").shortcut_text("Ctrl+S"))
            .clicked()
        {
            ui.close_menu();
            self.save_active(false);
        }
        if ui
            .add(Button::new("Salvar como…").shortcut_text("Ctrl+Shift+S"))
            .clicked()
        {
            ui.close_menu();
            self.save_active(true);
        }
        if ui.button("Salvar uma cópia…").clicked() {
            ui.close_menu();
            self.save_copy();
        }
        if ui.button("Guardar versão no histórico").clicked() {
            ui.close_menu();
            self.push_version(self.active, "Versão manual");
            self.toast("Versão guardada no histórico.", ToastKind::Ok);
        }
        ui.separator();
        ui.menu_button("Exportar", |ui| self.menu_exportar(ui));
        ui.separator();
        let auto_label = if self.autosave {
            "Autosave automático: ligado"
        } else {
            "Autosave automático: desligado"
        };
        if ui.button(auto_label).clicked() {
            self.autosave = !self.autosave;
            self.persist_config();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Fechar este diagrama").clicked() {
            ui.close_menu();
            self.request_close(self.active);
        }
    }

    pub fn menu_editar(&mut self, ui: &mut Ui) {
        ui.set_min_width(220.0);
        if ui
            .add(Button::new("Desfazer").shortcut_text("Ctrl+Z"))
            .clicked()
        {
            ui.close_menu();
            self.undo();
        }
        if ui
            .add(Button::new("Refazer").shortcut_text("Ctrl+Y"))
            .clicked()
        {
            ui.close_menu();
            self.redo();
        }
        ui.separator();
        if ui
            .add(Button::new("Duplicar seleção").shortcut_text("Ctrl+D"))
            .clicked()
        {
            ui.close_menu();
            self.duplicate_selection();
        }
        if ui
            .add(Button::new("Excluir seleção").shortcut_text("Delete"))
            .clicked()
        {
            ui.close_menu();
            self.delete_selection();
        }
        if ui
            .add(Button::new("Selecionar tudo").shortcut_text("Ctrl+A"))
            .clicked()
        {
            ui.close_menu();
            self.selection = self.docs[self.active]
                .diagram
                .nodes
                .iter()
                .map(|n| n.id)
                .collect();
            self.selected_flow = None;
        }
        ui.separator();
        if ui
            .add(Button::new("Renomear elemento").shortcut_text("F2"))
            .clicked()
        {
            ui.close_menu();
            if let Some(id) = self.selection.iter().next().copied() {
                self.start_rename(id);
            }
        }
    }

    pub fn menu_exibir(&mut self, ui: &mut Ui) {
        ui.set_min_width(240.0);
        if ui
            .add(Button::new("Modo apresentação").shortcut_text("F5"))
            .on_hover_text("Mostra só o diagrama, sem menus nem edição; pressione ESC para sair")
            .clicked()
        {
            ui.close_menu();
            self.enter_presentation(ui.ctx());
        }
        ui.separator();
        if ui
            .add(Button::new("Ajustar à tela").shortcut_text("Ctrl+0"))
            .clicked()
        {
            ui.close_menu();
            self.fit_view();
        }
        if ui.button("Tamanho real (100%)").clicked() {
            ui.close_menu();
            self.zoom_100();
        }
        if ui
            .add(Button::new("Mais zoom").shortcut_text("Ctrl+="))
            .clicked()
        {
            ui.close_menu();
            self.zoom_by(1.2);
        }
        if ui
            .add(Button::new("Menos zoom").shortcut_text("Ctrl+-"))
            .clicked()
        {
            ui.close_menu();
            self.zoom_by(1.0 / 1.2);
        }
        ui.separator();
        let theme_action = if self.theme == Theme::Dark {
            "Tema claro"
        } else {
            "Tema escuro"
        };
        if ui
            .add(Button::new(theme_action).shortcut_text("Ctrl+Shift+L"))
            .clicked()
        {
            ui.close_menu();
            self.toggle_theme(ui.ctx());
        }
        ui.separator();
        if ui
            .add(Button::new(if self.grid {
                "Grade: ligada"
            } else {
                "Grade: desligada"
            }))
            .clicked()
        {
            self.grid = !self.grid;
            self.persist_config();
            ui.close_menu();
        }
        if ui
            .add(Button::new(if self.snap {
                "Encaixar na grade: ligado"
            } else {
                "Encaixar na grade: desligado"
            }))
            .clicked()
        {
            self.snap = !self.snap;
            self.persist_config();
            ui.close_menu();
        }
        if ui
            .add(Button::new(if self.precision {
                "Precisão: ligada"
            } else {
                "Precisão: desligada"
            }))
            .on_hover_text(
                "Quando ligada, replaneja as setas para desviar de elementos e de cruzamentos com outras setas; quando desligada, oculta os alertas vermelhos e usa a rota automática",
            )
            .clicked()
        {
            let enabled = !self.precision;
            self.set_precision(enabled);
            self.persist_config();
            ui.close_menu();
        }
        if ui
            .add(Button::new(if self.turbo {
                "Modo turbo: ligado"
            } else {
                "Modo turbo: desligado"
            }))
            .on_hover_text("Desenho simplificado para fluxos muito grandes")
            .clicked()
        {
            self.turbo = !self.turbo;
            ui.close_menu();
        }
    }

    pub fn menu_ajuda(&mut self, ui: &mut Ui) {
        ui.set_min_width(210.0);
        if ui.button("Verificar atualizações...").clicked() {
            ui.close_menu();
            self.updater.start_check(true, ui.ctx());
        }
        ui.separator();
        if ui.button("Atalhos e dicas").clicked() {
            ui.close_menu();
            self.show_help = true;
        }
        if ui.button("Sobre o GutoFlow Modeler").clicked() {
            ui.close_menu();
            self.show_about = true;
        }
    }
}

/// Keeps the compiler honest about unused imports that are part of the public helpers.
#[allow(dead_code)]
pub fn _unused(_: Option<Instant>, _: Option<Color32>, _: Option<CornerRadius>, _: Option<Pos2>) {}
