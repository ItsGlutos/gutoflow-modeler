// SPDX-License-Identifier: MIT
//! Floating canvas overlays, popups, toasts and dialog windows.

use crate::app::*;
use crate::canvas::{self, Tool};
use crate::model::{NodeKind, LANE_WIDTH};
use crate::ui::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, Context, CornerRadius, FontId, Frame, Id as EguiId,
    Key, Margin, Order, RichText, Sense, Stroke, StrokeKind, TextEdit, Vec2,
};
use std::time::{Duration, Instant};

impl App {
    pub fn overlays(&mut self, ctx: &Context) {
        self.breadcrumb(ctx);
        self.zoom_bar(ctx);
        self.minimap(ctx);
        self.recovery_banner(ctx);
        self.quick_add_popup(ctx);
        self.rename_overlay(ctx);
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
