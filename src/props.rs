// SPDX-License-Identifier: MIT
//! Inspector tabs: properties, model settings, validation and history.

use crate::app::*;
use crate::io;
use crate::model::*;
use crate::ui::*;
use eframe::egui::{
    self, pos2, vec2, ComboBox, CornerRadius, DragValue, FontId, Frame, Grid, Label, Margin,
    RichText, Sense, TextEdit, Ui,
};

const SWATCHES: [Option<[u8; 3]>; 8] = [
    None,
    Some([35, 42, 54]),
    Some([30, 58, 96]),
    Some([28, 76, 64]),
    Some([82, 60, 28]),
    Some([82, 38, 50]),
    Some([58, 42, 96]),
    Some([62, 70, 86]),
];

fn field_label(ui: &mut Ui, text: &str) {
    let t = palette(ui.ctx());
    ui.label(RichText::new(text).size(11.5).color(t.muted));
    ui.add_space(-3.0);
}

impl App {
    pub fn props_tab(&mut self, ui: &mut Ui) {
        let idx = self.active;
        if self.selection.len() == 1 {
            let id = *self.selection.iter().next().unwrap();
            if self.docs[idx].diagram.node(id).is_some() {
                self.node_props(ui, id);
                return;
            }
        }
        if let Some(fid) = self.selected_flow {
            if self.docs[idx].diagram.flow(fid).is_some() {
                self.flow_props(ui, fid);
                return;
            }
        }
        if self.selection.len() > 1 {
            self.multi_props(ui);
            return;
        }
        self.model_props(ui);
    }

    fn node_props(&mut self, ui: &mut Ui, id: Id) {
        let t = palette(ui.ctx());
        let idx = self.active;
        let before = self.docs[idx].diagram.clone();
        let lanes: Vec<(Id, String, f32, f32)> = self.docs[idx]
            .diagram
            .lanes
            .iter()
            .map(|l| (l.id, l.name.clone(), l.y, l.h))
            .collect();
        let mut edited = false;
        {
            let Some(n) = self.docs[idx].diagram.node_mut(id) else {
                return;
            };
            ui.horizontal(|ui| {
                chip(
                    ui,
                    n.kind.category(),
                    kind_accent(n.kind, active_theme(ui.ctx())),
                );
                ui.label(
                    RichText::new(format!("Elemento #{}", n.id))
                        .size(11.0)
                        .color(t.faint),
                );
            });
            ui.add_space(6.0);

            field_label(ui, "Nome");
            let r = ui.add(
                TextEdit::singleline(&mut n.name)
                    .hint_text(n.kind.label())
                    .desired_width(f32::INFINITY)
                    .font(FontId::proportional(13.5)),
            );
            edited |= r.changed();

            ui.add_space(4.0);
            field_label(ui, "Tipo");
            let old_kind = n.kind;
            ComboBox::from_id_salt("prop_kind")
                .width(ui.available_width())
                .selected_text(n.kind.label())
                .show_ui(ui, |ui| {
                    for k in NodeKind::ALL {
                        if ui.selectable_value(&mut n.kind, k, k.label()).changed() {
                            edited = true;
                        }
                    }
                });
            if n.kind != old_kind {
                let old_def = old_kind.default_size();
                let new_def = n.kind.default_size();
                let c = n.center();
                if (n.w - old_def.x).abs() < 1.0 && (n.h - old_def.y).abs() < 1.0 {
                    n.w = new_def.x;
                    n.h = new_def.y;
                    n.set_center(c);
                }
                edited = true;
            }

            ui.add_space(4.0);
            field_label(ui, "Descrição");
            let r = ui.add(
                TextEdit::multiline(&mut n.desc)
                    .hint_text("Detalhes, regras, responsáveis…")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            edited |= r.changed();

            ui.add_space(4.0);
            field_label(ui, "Raia");
            let cur_lane = n
                .lane
                .and_then(|lid| lanes.iter().find(|(i, _, _, _)| *i == lid))
                .map(|(_, name, _, _)| name.clone())
                .unwrap_or_else(|| "Sem raia".to_string());
            ComboBox::from_id_salt("prop_lane")
                .width(ui.available_width())
                .selected_text(cur_lane)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(n.lane.is_none(), "Sem raia").clicked() {
                        n.lane = None;
                        edited = true;
                    }
                    for (lid, lname, ly, lh) in &lanes {
                        if ui.selectable_label(n.lane == Some(*lid), lname).clicked() {
                            n.lane = Some(*lid);
                            n.y = ly + (lh - n.h) * 0.5;
                            edited = true;
                        }
                    }
                });

            ui.add_space(4.0);
            field_label(ui, "Cor de fundo");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                for c in SWATCHES {
                    if swatch_clicked(ui, c, n.fill == c) {
                        n.fill = c;
                        edited = true;
                    }
                }
            });

            ui.add_space(4.0);
            section_title(ui, "Posição e tamanho");
            Grid::new("geom_grid")
                .num_columns(4)
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("X").size(11.5).color(t.muted));
                    edited |= ui
                        .add(
                            DragValue::new(&mut n.x)
                                .speed(1.0)
                                .range(-10000.0..=10000.0),
                        )
                        .changed();
                    ui.label(RichText::new("Y").size(11.5).color(t.muted));
                    edited |= ui
                        .add(
                            DragValue::new(&mut n.y)
                                .speed(1.0)
                                .range(-10000.0..=10000.0),
                        )
                        .changed();
                    ui.end_row();
                    ui.label(RichText::new("L").size(11.5).color(t.muted));
                    edited |= ui
                        .add(DragValue::new(&mut n.w).speed(1.0).range(20.0..=4000.0))
                        .changed();
                    ui.label(RichText::new("A").size(11.5).color(t.muted));
                    edited |= ui
                        .add(DragValue::new(&mut n.h).speed(1.0).range(20.0..=4000.0))
                        .changed();
                    ui.end_row();
                });
        }
        if edited {
            if self.precision {
                self.docs[idx].diagram.apply_precision_routes();
            }
            self.commit_edit(before);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if soft_button(ui, "Duplicar").clicked() {
                self.duplicate_selection();
            }
            if danger_button(ui, "Excluir").clicked() {
                self.delete_selection();
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Dica: clique no elemento para criar o próximo já conectado. Duplo clique renomeia; as bolinhas de conexão criam setas.")
                .size(11.0)
                .color(t.faint),
        );
    }

    fn flow_props(&mut self, ui: &mut Ui, fid: Id) {
        let t = palette(ui.ctx());
        let idx = self.active;
        let before = self.docs[idx].diagram.clone();
        let (from_name, to_name) = {
            let d = &self.docs[idx].diagram;
            match d.flow(fid) {
                Some(f) => (
                    d.node(f.from).map(display_name).unwrap_or_default(),
                    d.node(f.to).map(display_name).unwrap_or_default(),
                ),
                None => return,
            }
        };
        let mut edited = false;
        let mut reset_route = false;
        let custom_route = self.docs[idx]
            .diagram
            .flow(fid)
            .is_some_and(Flow::is_custom_route);
        {
            let Some(f) = self.docs[idx].diagram.flow_mut(fid) else {
                return;
            };
            ui.horizontal(|ui| {
                chip(ui, "Conexão", t.accent_text);
                ui.label(
                    RichText::new(format!("Conexão #{}", f.id))
                        .size(11.0)
                        .color(t.faint),
                );
            });
            ui.add_space(6.0);
            Frame {
                fill: t.card,
                corner_radius: CornerRadius::same(7),
                inner_margin: Margin::same(8),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{from_name}  ->  {to_name}"))
                        .size(12.0)
                        .color(t.text),
                );
            });
            ui.add_space(6.0);
            field_label(ui, "Rótulo da conexão");
            let r = ui.add(
                TextEdit::singleline(&mut f.label)
                    .hint_text("Ex.: Sim, Não, Aprovado")
                    .desired_width(f32::INFINITY),
            );
            edited |= r.changed();
            ui.add_space(4.0);
            ui.label(
                RichText::new("O rótulo aparece sobre a linha. Em decisões, use «Sim» e «Não» para indicar cada caminho.")
                    .size(11.0)
                    .color(t.faint),
            );
            ui.add_space(8.0);
            section_title(ui, "Trajeto");
            ui.label(
                RichText::new(if custom_route {
                    "Trajeto ajustado, com segmentos retos e ângulos de 90°."
                } else {
                    "Trajeto automático entre os elementos."
                })
                .size(11.5)
                .color(t.muted),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new("Selecione a seta e arraste um trecho (ou a alça no meio dele) para mudar a trajetória. As pontas continuam presas aos elementos.")
                    .size(11.0)
                    .color(t.faint),
            );
            if custom_route {
                ui.add_space(4.0);
                if soft_button(ui, "Redefinir trajeto").clicked() {
                    reset_route = true;
                }
            }
        }
        if reset_route {
            self.push_undo();
            if let Some(f) = self.docs[idx].diagram.flow_mut(fid) {
                f.clear_route();
            }
            if self.precision {
                self.docs[idx].diagram.apply_precision_routes();
            }
            self.last_undo_time = None;
            self.toast("Trajeto automático restaurado.", ToastKind::Info);
        } else if edited {
            self.commit_edit(before);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if danger_button(ui, "Excluir conexão").clicked() {
                self.delete_selection();
            }
        });
    }

    fn multi_props(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        let idx = self.active;
        let ids: Vec<Id> = self.selection.iter().copied().collect();
        ui.horizontal(|ui| {
            chip(ui, "Seleção múltipla", t.accent_text);
            ui.label(
                RichText::new(format!("{} elementos", ids.len()))
                    .size(11.0)
                    .color(t.faint),
            );
        });
        ui.add_space(6.0);

        section_title(ui, "Alinhar");
        let before = self.docs[idx].diagram.clone();
        let mut align: Option<u8> = None;
        ui.horizontal(|ui| {
            if tiny_button(ui, "Esquerda").clicked() {
                align = Some(0);
            }
            if tiny_button(ui, "Centro").clicked() {
                align = Some(1);
            }
            if tiny_button(ui, "Direita").clicked() {
                align = Some(2);
            }
        });
        ui.horizontal(|ui| {
            if tiny_button(ui, "Topo").clicked() {
                align = Some(3);
            }
            if tiny_button(ui, "Meio").clicked() {
                align = Some(4);
            }
            if tiny_button(ui, "Base").clicked() {
                align = Some(5);
            }
        });
        if let Some(a) = align {
            let rects: Vec<(Id, egui::Rect)> = self.docs[idx]
                .diagram
                .nodes
                .iter()
                .filter(|n| self.selection.contains(&n.id))
                .map(|n| (n.id, n.rect()))
                .collect();
            if rects.len() > 1 {
                let mut min_x = f32::MAX;
                let mut max_x = f32::MIN;
                let mut min_y = f32::MAX;
                let mut max_y = f32::MIN;
                for (_, r) in &rects {
                    min_x = min_x.min(r.left());
                    max_x = max_x.max(r.right());
                    min_y = min_y.min(r.top());
                    max_y = max_y.max(r.bottom());
                }
                let cx = (min_x + max_x) * 0.5;
                let cy = (min_y + max_y) * 0.5;
                for (nid, r) in &rects {
                    if let Some(n) = self.docs[idx].diagram.node_mut(*nid) {
                        match a {
                            0 => n.x = min_x,
                            1 => n.x = cx - r.width() * 0.5,
                            2 => n.x = max_x - r.width(),
                            3 => n.y = min_y,
                            4 => n.y = cy - r.height() * 0.5,
                            _ => n.y = max_y - r.height(),
                        }
                    }
                }
                if self.precision {
                    self.docs[idx].diagram.apply_precision_routes();
                }
                self.commit_edit(before);
            }
        }

        ui.add_space(8.0);
        section_title(ui, "Cor de fundo");
        let before_color = self.docs[idx].diagram.clone();
        let mut color_pick: Option<Option<[u8; 3]>> = None;
        let current = self.docs[idx].diagram.node(ids[0]).and_then(|n| n.fill);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for c in SWATCHES {
                if swatch_clicked(ui, c, current == c) {
                    color_pick = Some(c);
                }
            }
        });
        if let Some(c) = color_pick {
            for nid in &ids {
                if let Some(n) = self.docs[idx].diagram.node_mut(*nid) {
                    n.fill = c;
                }
            }
            self.commit_edit(before_color);
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if soft_button(ui, "Duplicar").clicked() {
                self.duplicate_selection();
            }
            if danger_button(ui, "Excluir").clicked() {
                self.delete_selection();
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Shift + clique adiciona ou remove elementos da seleção. Arraste para mover todos juntos.")
                .size(11.0)
                .color(t.faint),
        );
    }

    fn model_props(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        let idx = self.active;
        let before = self.docs[idx].diagram.clone();
        let mut edited = false;
        {
            let d = &mut self.docs[idx].diagram;
            section_title(ui, "Processo");
            field_label(ui, "Nome do processo");
            edited |= ui
                .add(
                    TextEdit::singleline(&mut d.name)
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(13.5)),
                )
                .changed();
            ui.add_space(4.0);
            field_label(ui, "Autor");
            edited |= ui
                .add(
                    TextEdit::singleline(&mut d.author)
                        .hint_text("Seu nome ou equipe")
                        .desired_width(f32::INFINITY),
                )
                .changed();
            ui.add_space(4.0);
            field_label(ui, "Descrição");
            edited |= ui
                .add(
                    TextEdit::multiline(&mut d.notes)
                        .hint_text("Para que serve este processo?")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        }
        if edited {
            self.commit_edit(before);
        }

        ui.add_space(10.0);
        section_title(ui, "Raias");
        let lanes: Vec<(Id, String, f32)> = self.docs[idx]
            .diagram
            .lanes
            .iter()
            .map(|l| (l.id, l.name.clone(), l.h))
            .collect();
        if lanes.is_empty() {
            ui.label(
                RichText::new("Sem raias. O diagrama usa a área livre.")
                    .size(11.5)
                    .color(t.faint),
            );
        }
        let before_lanes = self.docs[idx].diagram.clone();
        let mut lanes_edited = false;
        let mut remove: Option<Id> = None;
        for (lid, _, _) in &lanes {
            ui.horizontal(|ui| {
                let d = &mut self.docs[idx].diagram;
                let Some(lane) = d.lanes.iter_mut().find(|l| l.id == *lid) else {
                    return;
                };
                lanes_edited |= ui
                    .add(TextEdit::singleline(&mut lane.name).desired_width(150.0))
                    .changed();
                lanes_edited |= ui
                    .add(
                        DragValue::new(&mut lane.h)
                            .speed(2.0)
                            .range(80.0..=1600.0)
                            .suffix(" px"),
                    )
                    .changed();
                if ui
                    .add(
                        egui::Button::new(RichText::new("x").size(12.0).color(t.muted))
                            .frame(false)
                            .min_size(vec2(22.0, 22.0)),
                    )
                    .on_hover_text("Remover raia (os elementos permanecem)")
                    .clicked()
                {
                    remove = Some(*lid);
                }
            });
        }
        if lanes_edited {
            let d = &mut self.docs[idx].diagram;
            d.relayout_lanes();
            self.commit_edit(before_lanes);
        }
        ui.add_space(4.0);
        if soft_button(ui, "Adicionar raia").clicked() {
            self.add_lane();
        }
        if let Some(lid) = remove {
            self.remove_lane(lid);
        }

        ui.add_space(10.0);
        section_title(ui, "Resumo");
        let d = &self.docs[idx].diagram;
        let tasks = d
            .nodes
            .iter()
            .filter(|n| !n.kind.is_event() && !n.kind.is_gateway() && n.kind != NodeKind::TextNote)
            .count();
        let events = d.nodes.iter().filter(|n| n.kind.is_event()).count();
        let gateways = d.nodes.iter().filter(|n| n.kind.is_gateway()).count();
        Frame {
            fill: t.card,
            corner_radius: CornerRadius::same(8),
            inner_margin: Margin::same(10),
            ..Default::default()
        }
        .show(ui, |ui| {
            Grid::new("summary_grid")
                .num_columns(2)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for (label, value) in [
                        ("Atividades", tasks),
                        ("Eventos", events),
                        ("Decisões", gateways),
                        ("Conexões", d.flows.len()),
                        ("Raias", d.lanes.len()),
                    ] {
                        ui.label(RichText::new(label).size(12.0).color(t.muted));
                        ui.label(
                            RichText::new(value.to_string())
                                .size(12.0)
                                .color(t.text)
                                .strong(),
                        );
                        ui.end_row();
                    }
                });
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Selecione um elemento no diagrama para editar nome, tipo, cor e posição.",
            )
            .size(11.0)
            .color(t.faint),
        );
    }

    pub fn check_tab(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        let issues = self.issues.clone();
        let errors = issues
            .iter()
            .filter(|i| i.level == IssueLevel::Error)
            .count();
        let warnings = issues.len() - errors;
        let mut focus: Option<(Option<Id>, Option<Id>)> = None;

        Frame {
            fill: if issues.is_empty() {
                t.success_bg
            } else if errors > 0 {
                t.danger_bg
            } else {
                t.warning_bg
            },
            corner_radius: CornerRadius::same(9),
            inner_margin: Margin::same(11),
            ..Default::default()
        }
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if issues.is_empty() {
                ui.label(
                    RichText::new("Modelo sem pendências")
                        .size(13.5)
                        .color(t.green)
                        .strong(),
                );
                ui.label(
                    RichText::new("O fluxo tem início, fim e todos os elementos estão conectados.")
                        .size(11.5)
                        .color(t.muted),
                );
            } else {
                let title = match (errors, warnings) {
                    (e, w) if e > 0 && w > 0 => format!("{e} erro(s) e {w} aviso(s)"),
                    (e, _) if e > 0 => format!("{e} erro(s) para corrigir"),
                    (_, w) => format!("{w} aviso(s) para revisar"),
                };
                ui.label(
                    RichText::new(title)
                        .size(13.5)
                        .color(if errors > 0 { t.red } else { t.amber })
                        .strong(),
                );
                ui.label(
                    RichText::new("Clique em um item para localizar o elemento no diagrama.")
                        .size(11.5)
                        .color(t.muted),
                );
            }
        });
        ui.add_space(8.0);

        for issue in &issues {
            let color = match issue.level {
                IssueLevel::Error => t.red,
                IssueLevel::Warning => t.amber,
            };
            let frame_resp = Frame {
                fill: t.subtle_bg,
                corner_radius: CornerRadius::same(7),
                inner_margin: Margin::symmetric(8, 6),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let p = ui.painter().clone();
                    let (r, _) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::hover());
                    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 3.4, color);
                    ui.add(
                        Label::new(RichText::new(&issue.text).size(12.0).color(t.text))
                            .wrap()
                            .sense(Sense::click()),
                    );
                });
            });
            let rect = frame_resp.response.rect;
            let clickable = ui.interact(
                rect,
                ui.id().with(("issue", issue.text.clone())),
                Sense::click(),
            );
            if clickable.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if clickable.clicked() {
                focus = Some((issue.node, issue.flow));
            }
            ui.add_space(5.0);
        }

        if let Some((node, flow)) = focus {
            self.selection.clear();
            self.selected_flow = None;
            if let Some(nid) = node {
                if let Some(n) = self.docs[self.active].diagram.node(nid) {
                    let c = n.center();
                    self.selection.insert(nid);
                    self.center_on(c);
                }
            } else if let Some(fid) = flow {
                self.selected_flow = Some(fid);
            }
            self.right_tab = RightTab::Props;
        }

        ui.add_space(6.0);
        ui.label(
            RichText::new("Regras verificadas automaticamente: evento de início e fim, elementos soltos, decisões com duas saídas e conexões repetidas.")
                .size(11.0)
                .color(t.faint),
        );
    }

    pub fn history_tab(&mut self, ui: &mut Ui) {
        let t = palette(ui.ctx());
        let idx = self.active;
        let undo_len = self.docs[idx].undo.len();
        let redo_len = self.docs[idx].redo.len();
        ui.horizontal(|ui| {
            if soft_button(ui, "Guardar versão agora").clicked() {
                self.push_version(idx, "Versão manual");
                self.toast("Versão guardada no histórico.", ToastKind::Ok);
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Cada salvamento guarda uma versão aqui. Restaure se precisar voltar atrás.",
            )
            .size(11.0)
            .color(t.faint),
        );
        ui.add_space(8.0);

        let versions = self.docs[idx].versions.clone();
        if versions.is_empty() {
            Frame {
                fill: t.subtle_bg,
                corner_radius: CornerRadius::same(8),
                inner_margin: Margin::same(10),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Nenhuma versão guardada ainda.")
                        .size(12.0)
                        .color(t.muted),
                );
                ui.label(
                    RichText::new("Salve o projeto ou use «Guardar versão agora».")
                        .size(11.0)
                        .color(t.faint),
                );
            });
        }
        let mut restore: Option<usize> = None;
        for (i, v) in versions.iter().enumerate() {
            Frame {
                fill: t.subtle_bg,
                corner_radius: CornerRadius::same(8),
                inner_margin: Margin::same(9),
                ..Default::default()
            }
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&v.label).size(12.5).color(t.text).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if tiny_button(ui, "Restaurar").clicked() {
                            restore = Some(i);
                        }
                    });
                });
                ui.label(
                    RichText::new(format!(
                        "{} · {} elementos · {} conexões",
                        v.when,
                        v.diagram.nodes.len(),
                        v.diagram.flows.len()
                    ))
                    .size(11.0)
                    .color(t.faint),
                );
            });
            ui.add_space(5.0);
        }
        if let Some(i) = restore {
            if let Some(v) = self.docs[idx].versions.get(i).cloned() {
                let before = self.docs[idx].diagram.clone();
                self.docs[idx].diagram = v.diagram;
                self.commit_edit(before);
                self.selection.clear();
                self.selected_flow = None;
                self.needs_fit = true;
                self.last_undo_time = None;
                self.toast(
                    "Versão restaurada. Use Desfazer para voltar.",
                    ToastKind::Ok,
                );
            }
        }

        ui.add_space(6.0);
        section_title(ui, "Desfazer e refazer");
        Frame {
            fill: t.card,
            corner_radius: CornerRadius::same(8),
            inner_margin: Margin::same(10),
            ..Default::default()
        }
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "{undo_len} passos para desfazer · {redo_len} para refazer"
                ))
                .size(12.0)
                .color(t.muted),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(undo_len > 0, |ui| {
                    if soft_button(ui, "Desfazer").clicked() {
                        self.undo();
                    }
                });
                ui.add_enabled_ui(redo_len > 0, |ui| {
                    if soft_button(ui, "Refazer").clicked() {
                        self.redo();
                    }
                });
            });
        });
        let _ = io::now_short;
    }
}
