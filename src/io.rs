// SPDX-License-Identifier: MIT
//! Reading, writing and exporting diagrams.

use crate::model::{Diagram, Flow, Lane, Node, NodeKind, LANE_WIDTH};
use crate::routing;
use crate::ui::Theme;
use eframe::egui;
use eframe::egui::{pos2, Pos2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Identificador do formato gravado pelo GutoFlow Modeler.
pub const PROJECT_FORMAT: &str = "gutoflow-modeler";
/// Identificador gravado pela versão anterior (Fluxo Modeler). Continua aceito na leitura.
pub const LEGACY_PROJECT_FORMAT: &str = "fluxo-modeler";
pub const PROJECT_VERSION: u32 = 1;
/// Extensão do projeto nativo.
pub const PROJECT_EXT: &str = "gflow";
/// Extensão usada pela versão anterior; arquivos com ela continuam abrindo.
pub const LEGACY_PROJECT_EXT: &str = "fluxo";

#[derive(Serialize, Deserialize)]
pub struct Project {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub saved_at: String,
    pub diagram: Diagram,
}

pub fn now_label() -> String {
    chrono::Local::now().format("%d/%m/%Y %H:%M").to_string()
}

pub fn now_short() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Não foi possível criar a pasta: {e}"))?;
        }
    }
    if path.exists() {
        let backup = path.with_extension(format!(
            "{}bak",
            path.extension()
                .map(|e| format!("{}.", e.to_string_lossy()))
                .unwrap_or_default()
        ));
        let _ = fs::copy(path, backup);
    }
    let tmp = path.with_extension(format!(
        "{}tmp",
        path.extension()
            .map(|e| format!("{}.", e.to_string_lossy()))
            .unwrap_or_default()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("Não foi possível gravar: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Não foi possível concluir a gravação: {e}")
    })
}

pub fn save_project(path: &Path, diagram: &Diagram) -> Result<(), String> {
    let project = Project {
        format: PROJECT_FORMAT.to_string(),
        version: PROJECT_VERSION,
        saved_at: now_label(),
        diagram: diagram.clone(),
    };
    let text = serde_json::to_string_pretty(&project)
        .map_err(|e| format!("Não foi possível preparar o arquivo: {e}"))?;
    write_atomic(path, text.as_bytes())
}

pub fn load_project(path: &Path) -> Result<Diagram, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Não foi possível abrir: {e}"))?;
    let project: Project =
        serde_json::from_str(&text).map_err(|e| format!("Arquivo de projeto inválido: {e}"))?;
    if project.format != PROJECT_FORMAT && project.format != LEGACY_PROJECT_FORMAT {
        return Err("Este arquivo não é um projeto do GutoFlow Modeler.".to_string());
    }
    Ok(project.diagram)
}

pub fn open_any(path: &Path) -> Result<Diagram, String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "bpmn" | "xml" => import_bpmn(path),
        "gflow" | "fluxo" | "json" => load_project(path),
        _ => load_project(path).or_else(|_| import_bpmn(path)),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn num(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 0.05 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}")
    }
}

fn bpmn_node_id(n: &Node) -> String {
    format!("{}_{}", n.kind.bpmn_prefix(), n.id)
}

fn bpmn_flow_id(f: &Flow) -> String {
    format!("Flow_{}", f.id)
}

pub fn export_bpmn(path: &Path, d: &Diagram) -> Result<(), String> {
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<bpmn:definitions xmlns:bpmn=\"http://www.omg.org/spec/BPMN/20100524/MODEL\" xmlns:bpmndi=\"http://www.omg.org/spec/BPMN/20100524/DI\" xmlns:dc=\"http://www.omg.org/spec/DD/20100524/DC\" xmlns:di=\"http://www.omg.org/spec/DD/20100524/DI\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" id=\"Definitions_1\" targetNamespace=\"http://gutoflow.local/bpmn\">\n");
    s.push_str(&format!(
        "  <bpmn:collaboration id=\"Collaboration_1\">\n    <bpmn:participant id=\"Participant_1\" name=\"{}\" processRef=\"Process_1\" />\n  </bpmn:collaboration>\n",
        esc(&d.name)
    ));
    s.push_str(&format!(
        "  <bpmn:process id=\"Process_1\" name=\"{}\" isExecutable=\"false\">\n",
        esc(&d.name)
    ));

    if !d.lanes.is_empty() {
        s.push_str("    <bpmn:laneSet id=\"LaneSet_1\">\n");
        for lane in &d.lanes {
            s.push_str(&format!(
                "      <bpmn:lane id=\"Lane_{}\" name=\"{}\">\n",
                lane.id,
                esc(&lane.name)
            ));
            for n in d.nodes.iter().filter(|n| n.lane == Some(lane.id)) {
                s.push_str(&format!(
                    "        <bpmn:flowNodeRef>{}</bpmn:flowNodeRef>\n",
                    bpmn_node_id(n)
                ));
            }
            s.push_str("      </bpmn:lane>\n");
        }
        s.push_str("    </bpmn:laneSet>\n");
    }

    for n in &d.nodes {
        let id = bpmn_node_id(n);
        if n.kind == NodeKind::TextNote {
            s.push_str(&format!(
                "    <bpmn:textAnnotation id=\"{}\"><bpmn:text>{}</bpmn:text></bpmn:textAnnotation>\n",
                id,
                esc(&n.name)
            ));
            continue;
        }
        let incoming: Vec<&Flow> = d.flows.iter().filter(|f| f.to == n.id).collect();
        let outgoing: Vec<&Flow> = d.flows.iter().filter(|f| f.from == n.id).collect();
        let self_closing = incoming.is_empty() && outgoing.is_empty();
        s.push_str(&format!(
            "    <bpmn:{} id=\"{}\" name=\"{}\"",
            n.kind.bpmn_tag(),
            id,
            esc(&n.name)
        ));
        if self_closing {
            s.push_str(" />\n");
            continue;
        }
        s.push_str(">\n");
        if !n.desc.trim().is_empty() {
            s.push_str(&format!(
                "      <bpmn:documentation>{}</bpmn:documentation>\n",
                esc(&n.desc)
            ));
        }
        for f in &incoming {
            s.push_str(&format!(
                "      <bpmn:incoming>{}</bpmn:incoming>\n",
                bpmn_flow_id(f)
            ));
        }
        for f in &outgoing {
            s.push_str(&format!(
                "      <bpmn:outgoing>{}</bpmn:outgoing>\n",
                bpmn_flow_id(f)
            ));
        }
        s.push_str(&format!("    </bpmn:{}>\n", n.kind.bpmn_tag()));
    }

    for f in &d.flows {
        let from_id = d
            .node(f.from)
            .map(bpmn_node_id)
            .unwrap_or_else(|| format!("Task_{}", f.from));
        let to_id = d
            .node(f.to)
            .map(bpmn_node_id)
            .unwrap_or_else(|| format!("Task_{}", f.to));
        s.push_str(&format!(
            "    <bpmn:sequenceFlow id=\"{}\" sourceRef=\"{}\" targetRef=\"{}\"",
            bpmn_flow_id(f),
            from_id,
            to_id
        ));
        if f.label.trim().is_empty() {
            s.push_str(" />\n");
        } else {
            s.push_str(&format!(" name=\"{}\" />\n", esc(&f.label)));
        }
    }
    s.push_str("  </bpmn:process>\n");

    // Diagram interchange: real coordinates so other tools open it in place.
    s.push_str("  <bpmndi:BPMNDiagram id=\"BPMNDiagram_1\">\n    <bpmndi:BPMNPlane id=\"BPMNPlane_1\" bpmnElement=\"Collaboration_1\">\n");
    let bounds = d.bounds();
    s.push_str(&format!(
        "      <bpmndi:BPMNShape id=\"Participant_1_di\" bpmnElement=\"Participant_1\"><dc:Bounds x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" /></bpmndi:BPMNShape>\n",
        num(bounds.left() - 20.0),
        num(bounds.top() - 20.0),
        num(bounds.width() + 40.0),
        num(bounds.height() + 40.0)
    ));
    for lane in &d.lanes {
        s.push_str(&format!(
            "      <bpmndi:BPMNShape id=\"Lane_{}_di\" bpmnElement=\"Lane_{}\"><dc:Bounds x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" /></bpmndi:BPMNShape>\n",
            lane.id,
            lane.id,
            num(lane.y),
            num(LANE_WIDTH),
            num(lane.h)
        ));
    }
    for n in &d.nodes {
        let extra = if n.kind.is_gateway() {
            " isMarkerVisible=\"true\""
        } else {
            ""
        };
        s.push_str(&format!(
            "      <bpmndi:BPMNShape id=\"{}_di\" bpmnElement=\"{}\"{}><dc:Bounds x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" /></bpmndi:BPMNShape>\n",
            bpmn_node_id(n),
            bpmn_node_id(n),
            extra,
            num(n.x),
            num(n.y),
            num(n.w),
            num(n.h)
        ));
    }
    for f in &d.flows {
        let pts = d.flow_points(f);
        if pts.len() < 2 {
            continue;
        }
        s.push_str(&format!(
            "      <bpmndi:BPMNEdge id=\"{}_di\" bpmnElement=\"{}\">\n",
            bpmn_flow_id(f),
            bpmn_flow_id(f)
        ));
        for p in pts {
            s.push_str(&format!(
                "        <di:waypoint x=\"{}\" y=\"{}\" />\n",
                num(p.x),
                num(p.y)
            ));
        }
        s.push_str("      </bpmndi:BPMNEdge>\n");
    }
    s.push_str("    </bpmndi:BPMNPlane>\n  </bpmndi:BPMNDiagram>\n</bpmn:definitions>\n");

    write_atomic(path, s.as_bytes())
}

pub fn import_bpmn(path: &Path) -> Result<Diagram, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Não foi possível abrir: {e}"))?;
    let doc = roxmltree::Document::parse(&text)
        .map_err(|e| format!("O arquivo BPMN não pôde ser lido: {e}"))?;

    let mut bounds: std::collections::HashMap<String, (f32, f32, f32, f32)> =
        std::collections::HashMap::new();
    for shape in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "BPMNShape")
    {
        let Some(el) = shape.attribute("bpmnElement") else {
            continue;
        };
        if let Some(b) = shape.children().find(|c| c.tag_name().name() == "Bounds") {
            let x = b.attribute("x").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let y = b.attribute("y").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let w = b
                .attribute("width")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
            let h = b
                .attribute("height")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
            bounds.insert(el.to_string(), (x, y, w, h));
        }
    }

    let process = doc
        .descendants()
        .find(|n| n.tag_name().name() == "process")
        .ok_or_else(|| "Não encontramos um processo BPMN neste arquivo.".to_string())?;

    let mut d = Diagram::new(
        process
            .attribute("name")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Processo importado"),
    );

    let mut map: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut auto_y = 60.0f32;
    let mut auto_x = 80.0f32;

    for child in process.children().filter(|c| c.is_element()) {
        let tag = child.tag_name().name();
        let Some(kind) = NodeKind::from_bpmn_tag(tag) else {
            continue;
        };
        let Some(xml_id) = child.attribute("id") else {
            continue;
        };
        let mut name = child.attribute("name").unwrap_or("").to_string();
        if name.trim().is_empty() && kind == NodeKind::TextNote {
            name = child
                .children()
                .find(|c| c.tag_name().name() == "text")
                .and_then(|c| c.text())
                .unwrap_or("")
                .to_string();
        }
        let desc = child
            .children()
            .find(|c| c.tag_name().name() == "documentation")
            .and_then(|c| c.text())
            .unwrap_or("")
            .trim()
            .to_string();
        let size = kind.default_size();
        let (x, y, w, h) = bounds
            .get(xml_id)
            .copied()
            .unwrap_or((auto_x, auto_y, size.x, size.y));
        if !bounds.contains_key(xml_id) {
            auto_x += 230.0;
            if auto_x > 900.0 {
                auto_x = 80.0;
                auto_y += 150.0;
            }
        }
        let id = d.alloc_id();
        map.insert(xml_id.to_string(), id);
        d.nodes.push(Node {
            id,
            kind,
            name,
            desc,
            x,
            y,
            w: if w > 4.0 { w } else { size.x },
            h: if h > 4.0 { h } else { size.y },
            lane: None,
            fill: None,
        });
    }

    if d.nodes.is_empty() {
        return Err("O processo não tem elementos para importar.".to_string());
    }

    for lane in doc.descendants().filter(|n| n.tag_name().name() == "lane") {
        let id = d.alloc_id();
        let (x, y, _, h) = lane
            .attribute("id")
            .and_then(|i| bounds.get(i))
            .copied()
            .unwrap_or((0.0, 0.0, LANE_WIDTH, 200.0));
        let _ = x;
        d.lanes.push(Lane {
            id,
            name: lane.attribute("name").unwrap_or("Raia").to_string(),
            y,
            h: if h > 40.0 { h } else { 200.0 },
        });
    }
    d.lanes.sort_by(|a, b| a.y.total_cmp(&b.y));
    if d.lanes.is_empty() {
        // No lanes in the source: build one band that holds the imported elements.
        let bottom = d.nodes.iter().map(|n| n.y + n.h).fold(200.0f32, f32::max) + 80.0;
        let lane_id = d.alloc_id();
        d.lanes.push(Lane {
            id: lane_id,
            name: "Processo".to_string(),
            y: 0.0,
            h: bottom,
        });
    } else {
        let mut y = 0.0;
        for lane in &mut d.lanes {
            lane.y = y;
            y += lane.h;
        }
    }
    for n in &mut d.nodes {
        let cy = n.y + n.h * 0.5;
        n.lane = d
            .lanes
            .iter()
            .find(|l| cy >= l.y && cy < l.y + l.h)
            .map(|l| l.id);
    }

    // Diagram-interchange waypoints let routed arrows survive a BPMN roundtrip.
    let mut edge_points: std::collections::HashMap<String, Vec<Pos2>> =
        std::collections::HashMap::new();
    for edge in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "BPMNEdge")
    {
        let Some(element) = edge.attribute("bpmnElement") else {
            continue;
        };
        let points: Vec<Pos2> = edge
            .children()
            .filter(|c| c.tag_name().name() == "waypoint")
            .filter_map(|wp| {
                let x = wp.attribute("x")?.parse::<f32>().ok()?;
                let y = wp.attribute("y")?.parse::<f32>().ok()?;
                Some(pos2(x, y))
            })
            .collect();
        if points.len() >= 2 {
            edge_points.insert(element.to_string(), points);
        }
    }

    for f in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "sequenceFlow")
    {
        let (Some(src), Some(dst)) = (f.attribute("sourceRef"), f.attribute("targetRef")) else {
            continue;
        };
        let (Some(&a), Some(&b)) = (map.get(src), map.get(dst)) else {
            continue;
        };
        let id = d.alloc_id();
        let xml_id = f.attribute("id").unwrap_or("");
        let mut flow = Flow::new(id, a, b, f.attribute("name").unwrap_or(""));
        if let Some(points) = edge_points.get(xml_id) {
            if let (Some(ar), Some(br)) = (d.node(a).map(|n| n.rect()), d.node(b).map(|n| n.rect()))
            {
                let simplified = routing::simplify(points);
                routing::assign_route(&mut flow, &simplified, ar, br);
            }
        }
        d.flows.push(flow);
    }

    Ok(d)
}

pub fn export_csv(path: &Path, d: &Diagram) -> Result<(), String> {
    let mut s = String::from("id;tipo;nome;raia;x;y;largura;altura;descricao;saidas\n");
    for n in &d.nodes {
        let outs: Vec<String> = d
            .flows
            .iter()
            .filter(|f| f.from == n.id)
            .filter_map(|f| d.node(f.to))
            .map(|t| {
                let name = if t.name.trim().is_empty() {
                    t.kind.label()
                } else {
                    &t.name
                };
                name.replace('"', "'")
            })
            .collect();
        s.push_str(&format!(
            "{};{};\"{}\";\"{}\";{:.0};{:.0};{:.0};{:.0};\"{}\";\"{}\"\n",
            n.id,
            n.kind.label(),
            n.name.replace('"', "'"),
            d.lane_name(n.lane),
            n.x,
            n.y,
            n.w,
            n.h,
            n.desc.replace('"', "'").replace('\n', " "),
            outs.join(", ")
        ));
    }
    let bytes = format!("\u{feff}{s}");
    write_atomic(path, bytes.as_bytes())
}

fn wrap_lines(text: &str, width: f32, font: f32) -> Vec<String> {
    let per_line = ((width / (font * 0.54)).floor() as usize).max(6);
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        let mut current = String::new();
        for word in raw.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= per_line {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }
        lines.push(current);
    }
    lines
}

pub fn export_svg(path: &Path, d: &Diagram) -> Result<(), String> {
    let b = d.bounds();
    let pad = 48.0;
    let width = b.width() + pad * 2.0;
    let height = b.height() + pad * 2.0;
    let ox = -b.left() + pad;
    let oy = -b.top() + pad;

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        num(width),
        num(height),
        num(width),
        num(height)
    ));
    s.push_str("<defs><marker id=\"arrow\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#475569\"/></marker></defs>\n");
    s.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
    s.push_str(&format!(
        "<g transform=\"translate({} {})\">\n",
        num(ox),
        num(oy)
    ));

    for (i, lane) in d.lanes.iter().enumerate() {
        s.push_str(&format!(
            "<rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#cbd5e1\" stroke-width=\"1\"/>\n",
            num(lane.y),
            num(LANE_WIDTH),
            num(lane.h),
            if i % 2 == 0 { "#f8fafc" } else { "#f1f5f9" }
        ));
        s.push_str(&format!(
            "<rect x=\"0\" y=\"{}\" width=\"34\" height=\"{}\" fill=\"#e2e8f0\" stroke=\"#cbd5e1\"/>\n",
            num(lane.y),
            num(lane.h)
        ));
        let lx = 17.0;
        let ly = lane.y + lane.h * 0.5;
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" transform=\"rotate(-90 {} {})\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"12\" font-weight=\"600\" fill=\"#334155\">{}</text>\n",
            num(lx),
            num(ly),
            num(lx),
            num(ly),
            esc(&lane.name)
        ));
    }

    for f in &d.flows {
        let pts = d.flow_points(f);
        if pts.len() < 2 {
            continue;
        }
        let path: Vec<String> = pts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i == 0 {
                    format!("M {} {}", num(p.x), num(p.y))
                } else {
                    format!("L {} {}", num(p.x), num(p.y))
                }
            })
            .collect();
        s.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#475569\" stroke-width=\"1.6\" marker-end=\"url(#arrow)\"/>\n",
            path.join(" ")
        ));
        if !f.label.trim().is_empty() {
            let mid = pts[pts.len() / 2];
            let prev = pts[pts.len() / 2 - 1];
            let cx = (mid.x + prev.x) * 0.5;
            let cy = (mid.y + prev.y) * 0.5;
            let chip_w = (f.label.chars().count() as f32 * 7.0 + 16.0).max(34.0);
            s.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"20\" rx=\"5\" fill=\"#ffffff\" stroke=\"#e2e8f0\"/>\n",
                num(cx - chip_w * 0.5),
                num(cy - 10.0),
                num(chip_w)
            ));
            s.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"11\" fill=\"#334155\">{}</text>\n",
                num(cx),
                num(cy),
                esc(&f.label)
            ));
        }
    }

    for n in &d.nodes {
        let cx = n.x + n.w * 0.5;
        let cy = n.y + n.h * 0.5;
        match n.kind {
            NodeKind::TextNote => {
                s.push_str(&format!(
                    "<path d=\"M {} {} h -6 v {} h 6\" fill=\"none\" stroke=\"#94a3b8\" stroke-width=\"2\"/>\n",
                    num(n.x + 6.0),
                    num(n.y + 4.0),
                    num(n.h - 8.0)
                ));
                let lines = wrap_lines(&n.name, n.w - 16.0, 12.0);
                for (i, line) in lines.iter().enumerate() {
                    if i > 4 {
                        break;
                    }
                    s.push_str(&format!(
                        "<text x=\"{}\" y=\"{}\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"12\" fill=\"#475569\">{}</text>\n",
                        num(n.x + 14.0),
                        num(n.y + 18.0 + i as f32 * 16.0),
                        esc(line)
                    ));
                }
            }
            k if k.is_event() => {
                let r = n.w.min(n.h) * 0.5;
                let stroke = if k == NodeKind::EndEvent { 3.0 } else { 1.6 };
                let color = match k {
                    NodeKind::StartEvent => "#16a34a",
                    NodeKind::EndEvent => "#dc2626",
                    _ => "#d97706",
                };
                s.push_str(&format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#ffffff\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                    num(cx),
                    num(cy),
                    num(r - 1.0),
                    color,
                    num(stroke)
                ));
                if k == NodeKind::IntermediateEvent {
                    s.push_str(&format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.4\"/>\n",
                        num(cx),
                        num(cy),
                        num(r - 5.0),
                        color
                    ));
                }
                if !n.name.trim().is_empty() {
                    s.push_str(&format!(
                        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"11\" fill=\"#334155\">{}</text>\n",
                        num(cx),
                        num(n.y + n.h + 15.0),
                        esc(&n.name)
                    ));
                }
            }
            k if k.is_gateway() => {
                let r = n.w.min(n.h) * 0.5 - 1.0;
                s.push_str(&format!(
                    "<path d=\"M {} {} L {} {} L {} {} L {} {} Z\" fill=\"#fffbeb\" stroke=\"#d97706\" stroke-width=\"1.6\"/>\n",
                    num(cx),
                    num(cy - r),
                    num(cx + r),
                    num(cy),
                    num(cx),
                    num(cy + r),
                    num(cx - r),
                    num(cy)
                ));
                match k {
                    NodeKind::ExclusiveGateway => {
                        let q = r * 0.4;
                        s.push_str(&format!(
                            "<path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"#b45309\" stroke-width=\"2\"/>\n",
                            num(cx - q),
                            num(cy - q),
                            num(cx + q),
                            num(cy + q),
                            num(cx - q),
                            num(cy + q),
                            num(cx + q),
                            num(cy - q)
                        ));
                    }
                    NodeKind::ParallelGateway => {
                        let q = r * 0.45;
                        s.push_str(&format!(
                            "<path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"#b45309\" stroke-width=\"2\"/>\n",
                            num(cx - q),
                            num(cy),
                            num(cx + q),
                            num(cy),
                            num(cx),
                            num(cy - q),
                            num(cx),
                            num(cy + q)
                        ));
                    }
                    _ => {
                        s.push_str(&format!(
                            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"#b45309\" stroke-width=\"2\"/>\n",
                            num(cx),
                            num(cy),
                            num(r * 0.42)
                        ));
                    }
                }
            }
            _ => {
                s.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"#ffffff\" stroke=\"#94a3b8\" stroke-width=\"1.4\"/>\n",
                    num(n.x),
                    num(n.y),
                    num(n.w),
                    num(n.h)
                ));
                s.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"4\" height=\"{}\" rx=\"2\" fill=\"{}\"/>\n",
                    num(n.x),
                    num(n.y + 8.0),
                    num(n.h - 16.0),
                    "#64748b"
                ));
                let lines = wrap_lines(&n.name, n.w - 26.0, 13.0);
                let line_h = 17.0;
                let start_y = cy - (lines.len() as f32 - 1.0) * line_h * 0.5 + 4.0;
                for (i, line) in lines.iter().enumerate().take(3) {
                    s.push_str(&format!(
                        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"13\" fill=\"#1e293b\">{}</text>\n",
                        num(cx),
                        num(start_y + i as f32 * line_h),
                        esc(line)
                    ));
                }
            }
        }
    }
    s.push_str("</g>\n</svg>\n");
    write_atomic(path, s.as_bytes())
}

pub fn save_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = image.size;
    let mut buf = Vec::with_capacity(w * h * 4);
    for px in &image.pixels {
        buf.extend_from_slice(&[px.r(), px.g(), px.b(), px.a()]);
    }
    image::save_buffer(path, &buf, w as u32, h as u32, image::ColorType::Rgba8)
        .map_err(|e| format!("Não foi possível salvar a imagem: {e}"))
}

fn data_base() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Pasta de dados do GutoFlow Modeler (%APPDATA%\GutoFlowModeler no Windows).
pub fn appdata_dir() -> PathBuf {
    data_base().join("GutoFlowModeler")
}

/// Pasta da versão anterior (Fluxo Modeler). Consultada apenas para migrar
/// preferências e recuperar autosaves antigos; nada novo é gravado nela.
pub fn legacy_appdata_dir() -> PathBuf {
    data_base().join("FluxoModeler")
}

pub fn autosave_path() -> PathBuf {
    appdata_dir().join("autosave.gflow")
}

pub fn legacy_autosave_path() -> PathBuf {
    legacy_appdata_dir().join("autosave.fluxo")
}

pub fn config_path() -> PathBuf {
    appdata_dir().join("config.json")
}

pub fn legacy_config_path() -> PathBuf {
    legacy_appdata_dir().join("config.json")
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default = "default_true")]
    pub autosave: bool,
    #[serde(default = "default_true")]
    pub grid: bool,
    #[serde(default = "default_true")]
    pub snap: bool,
    #[serde(default)]
    pub precision: bool,
    /// Missing in configs from older versions, which therefore open in the
    /// original dark theme.
    #[serde(default)]
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            autosave: true,
            grid: true,
            snap: true,
            precision: false,
            theme: Theme::Dark,
        }
    }
}

fn default_true() -> bool {
    true
}

fn read_config_file(path: &Path) -> Option<Config> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

fn write_config_to(path: &Path, cfg: &Config) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, text);
    }
}

/// Carrega as preferências. Se ainda não existirem na pasta nova, migra as da
/// versão anterior (mesmo formato JSON) e grava uma cópia na pasta atual.
pub fn load_config() -> Config {
    if let Some(cfg) = read_config_file(&config_path()) {
        return cfg;
    }
    if let Some(cfg) = read_config_file(&legacy_config_path()) {
        write_config_to(&config_path(), &cfg);
        return cfg;
    }
    Config::default()
}

pub fn save_config(cfg: &Config) {
    write_config_to(&config_path(), cfg);
}

/// Procura uma cópia de recuperação válida, primeiro na pasta atual e depois
/// na pasta da versão anterior. Aceita os dois identificadores de formato.
fn load_autosave_from(candidates: &[PathBuf]) -> Option<(PathBuf, Project)> {
    for path in candidates {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(project) = serde_json::from_str::<Project>(&text) else {
            continue;
        };
        if project.format == PROJECT_FORMAT || project.format == LEGACY_PROJECT_FORMAT {
            return Some((path.clone(), project));
        }
    }
    None
}

pub fn load_autosave() -> Option<(PathBuf, Project)> {
    load_autosave_from(&[autosave_path(), legacy_autosave_path()])
}

/// Remove as cópias de recuperação (inclusive a da versão anterior) quando
/// todos os diagramas abertos já foram salvos.
pub fn clear_autosave() {
    let _ = fs::remove_file(autosave_path());
    let _ = fs::remove_file(legacy_autosave_path());
}

pub fn flow_label_pos(points: &[Pos2]) -> Pos2 {
    if points.len() < 2 {
        return pos2(0.0, 0.0);
    }
    let i = points.len() / 2;
    let a = points[i - 1];
    let b = points[i];
    pos2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gutoflow-modeler-tests-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn kinds(d: &Diagram) -> Vec<(NodeKind, String, String, Option<u32>)> {
        d.nodes
            .iter()
            .map(|n| (n.kind, n.name.clone(), n.desc.clone(), n.lane))
            .collect()
    }

    #[test]
    fn project_roundtrip_preserves_everything() {
        let dir = temp_dir("project");
        let path = dir.join("compra.gflow");
        let mut d = crate::model::sample();
        let adjusted = d.flows[0].id;
        if let Some(flow) = d.flow_mut(adjusted) {
            flow.from_port = Some(crate::model::Port::Right);
            flow.to_port = Some(crate::model::Port::Bottom);
            flow.waypoints = vec![
                crate::model::RoutePoint { x: 140.0, y: 130.0 },
                crate::model::RoutePoint { x: 154.0, y: 130.0 },
            ];
        }
        save_project(&path, &d).unwrap();
        // The saved file is identified as a GutoFlow project.
        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["format"], PROJECT_FORMAT);
        let back = load_project(&path).unwrap();
        assert_eq!(back.name, d.name);
        assert_eq!(back.author, d.author);
        assert_eq!(back.notes, d.notes);
        assert_eq!(back.nodes.len(), d.nodes.len());
        assert_eq!(back.flows.len(), d.flows.len());
        assert_eq!(back.lanes.len(), d.lanes.len());
        assert_eq!(kinds(&back), kinds(&d));
        for (a, b) in back.nodes.iter().zip(d.nodes.iter()) {
            assert_eq!((a.x, a.y, a.w, a.h, a.fill), (b.x, b.y, b.w, b.h, b.fill));
        }
        for (a, b) in back.flows.iter().zip(d.flows.iter()) {
            assert_eq!(
                (
                    a.id,
                    a.from,
                    a.to,
                    &a.label,
                    a.from_port,
                    a.to_port,
                    &a.waypoints
                ),
                (
                    b.id,
                    b.from,
                    b.to,
                    &b.label,
                    b.from_port,
                    b.to_port,
                    &b.waypoints
                )
            );
        }
        assert!(back.flows[0].is_custom_route());
        assert_eq!(back.flow_points(&back.flows[0]), d.flow_points(&d.flows[0]));
        // Saving again keeps a .bak of the previous file.
        save_project(&path, &back).unwrap();
        assert!(dir.join("compra.gflow.bak").exists());
        // open_any accepts the extension and the generic fallback.
        assert_eq!(open_any(&path).unwrap().nodes.len(), d.nodes.len());
        let generic = dir.join("sem_extensao");
        fs::copy(&path, &generic).unwrap();
        assert_eq!(open_any(&generic).unwrap().nodes.len(), d.nodes.len());
    }

    #[test]
    fn legacy_fluxo_projects_config_and_autosave_still_work() {
        let dir = temp_dir("legacy");
        let d = crate::model::sample();

        // A project written by the previous version ("fluxo-modeler" + .fluxo).
        let legacy = dir.join("antigo.fluxo");
        let json = serde_json::json!({
            "format": LEGACY_PROJECT_FORMAT,
            "version": 1,
            "saved_at": "20/12/2026 09:30",
            "diagram": &d,
        });
        fs::write(&legacy, serde_json::to_string_pretty(&json).unwrap()).unwrap();
        let back = open_any(&legacy).unwrap();
        assert_eq!(back.name, d.name);
        assert_eq!(back.nodes.len(), d.nodes.len());
        assert_eq!(back.flows.len(), d.flows.len());
        assert!(
            back.flows.iter().all(|f| !f.is_custom_route()),
            "old files without route fields open with automatic routes"
        );
        assert_eq!(load_project(&legacy).unwrap().lanes.len(), d.lanes.len());

        // Unknown formats are still rejected.
        let foreign = dir.join("outro.gflow");
        fs::write(
            &foreign,
            r#"{"format":"outro-app","version":1,"diagram":{}}"#,
        )
        .unwrap();
        assert!(open_any(&foreign).is_err());

        // Recovery looks in the new folder first, then falls back to the old one.
        let new_auto = dir.join("autosave.gflow");
        let old_auto = dir.join("autosave.fluxo");
        fs::write(&old_auto, serde_json::to_string(&json).unwrap()).unwrap();
        let (found, project) = load_autosave_from(&[new_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(found, old_auto);
        assert_eq!(project.format, LEGACY_PROJECT_FORMAT);
        assert_eq!(project.diagram.name, d.name);

        let newer = serde_json::json!({
            "format": PROJECT_FORMAT,
            "version": PROJECT_VERSION,
            "saved_at": "21/12/2026 10:00",
            "diagram": &d,
        });
        fs::write(&new_auto, serde_json::to_string(&newer).unwrap()).unwrap();
        let (found, project) = load_autosave_from(&[new_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(found, new_auto);
        assert_eq!(project.format, PROJECT_FORMAT);

        // A corrupt autosave is skipped in favour of the next candidate.
        fs::write(&new_auto, "lixo").unwrap();
        let (found, _) = load_autosave_from(&[new_auto, old_auto.clone()]).unwrap();
        assert_eq!(found, old_auto);

        // Preferences saved by the previous version load with the same meaning.
        let cfg_path = dir.join("config.json");
        fs::write(
            &cfg_path,
            r#"{"recent":["C:/fluxos/vendas.gflow"],"autosave":false,"grid":false,"snap":true}"#,
        )
        .unwrap();
        let cfg = read_config_file(&cfg_path).unwrap();
        assert_eq!(cfg.recent, vec!["C:/fluxos/vendas.gflow".to_string()]);
        assert!(!cfg.autosave);
        assert!(!cfg.grid);
        assert!(cfg.snap);
        assert!(!cfg.precision, "old config defaults Precision to off");
        assert_eq!(
            cfg.theme,
            Theme::Dark,
            "old configs without a theme keep the original dark look"
        );
        fs::write(&cfg_path, r#"{"precision":true}"#).unwrap();
        let cfg = read_config_file(&cfg_path).unwrap();
        assert!(cfg.precision);
        assert_eq!(cfg.theme, Theme::Dark);
        fs::write(&cfg_path, r#"{"theme":"light"}"#).unwrap();
        assert_eq!(read_config_file(&cfg_path).unwrap().theme, Theme::Light);
        fs::write(&cfg_path, "não é json").unwrap();
        assert!(read_config_file(&cfg_path).is_none());
    }

    #[test]
    fn bpmn_export_is_valid_xml_and_roundtrips() {
        let dir = temp_dir("bpmn");
        let path = dir.join("compra.bpmn");
        let d = crate::model::sample();
        export_bpmn(&path, &d).unwrap();
        let xml = fs::read_to_string(&path).unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        assert_eq!(
            doc.descendants()
                .filter(|n| n.tag_name().name() == "sequenceFlow")
                .count(),
            d.flows.len()
        );
        assert_eq!(
            doc.descendants()
                .filter(|n| n.tag_name().name() == "BPMNEdge")
                .count(),
            d.flows.len()
        );
        let back = import_bpmn(&path).unwrap();
        assert_eq!(back.name, d.name);
        assert_eq!(back.nodes.len(), d.nodes.len());
        assert_eq!(back.flows.len(), d.flows.len());
        assert_eq!(back.lanes.len(), d.lanes.len());
        assert_eq!(
            back.lanes
                .iter()
                .map(|l| l.name.clone())
                .collect::<Vec<_>>(),
            d.lanes.iter().map(|l| l.name.clone()).collect::<Vec<_>>()
        );
        let bk = kinds(&back);
        let dk = kinds(&d);
        for (i, (a, b)) in bk.iter().zip(dk.iter()).enumerate() {
            assert_eq!(a.0, b.0, "kind of node {i}");
            assert_eq!(a.1, b.1, "name of node {i}");
            assert_eq!(a.2, b.2, "description of node {i}");
        }
        let mut fa: Vec<(String, String, String)> = back
            .flows
            .iter()
            .map(|f| {
                (
                    back.node(f.from).unwrap().name.clone(),
                    back.node(f.to).unwrap().name.clone(),
                    f.label.clone(),
                )
            })
            .collect();
        let mut fb: Vec<(String, String, String)> = d
            .flows
            .iter()
            .map(|f| {
                (
                    d.node(f.from).unwrap().name.clone(),
                    d.node(f.to).unwrap().name.clone(),
                    f.label.clone(),
                )
            })
            .collect();
        fa.sort();
        fb.sort();
        assert_eq!(fa, fb);
        // Geometry survives the trip.
        for (a, b) in back.nodes.iter().zip(d.nodes.iter()) {
            assert!((a.x - b.x).abs() < 0.2 && (a.y - b.y).abs() < 0.2);
            assert!((a.w - b.w).abs() < 0.2 && (a.h - b.h).abs() < 0.2);
        }
    }

    #[test]
    fn svg_csv_and_foreign_bpmn() {
        let dir = temp_dir("exports");
        let d = crate::model::sample();
        let svg_path = dir.join("compra.svg");
        export_svg(&svg_path, &d).unwrap();
        let svg = fs::read_to_string(&svg_path).unwrap();
        roxmltree::Document::parse(&svg).unwrap();
        assert!(svg.contains("Solicitar compra"));
        assert!(svg.contains("<marker"));
        assert!(svg.contains("font-family"));

        let csv_path = dir.join("compra.csv");
        export_csv(&csv_path, &d).unwrap();
        let csv = fs::read_to_string(&csv_path).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), d.nodes.len() + 1);

        // A small hand-written BPMN from another tool, without diagram interchange.
        let foreign = dir.join("externo.bpmn");
        fs::write(
            &foreign,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" id="Defs">
  <process id="P1" name="Processo Externo">
    <startEvent id="s" name="Início" />
    <userTask id="t" name="Analisar" />
    <exclusiveGateway id="g" name="Ok?" />
    <endEvent id="e" name="Fim" />
    <sequenceFlow id="f1" sourceRef="s" targetRef="t" />
    <sequenceFlow id="f2" sourceRef="t" targetRef="g" />
    <sequenceFlow id="f3" sourceRef="g" targetRef="e" name="Sim" />
  </process>
</definitions>"#,
        )
        .unwrap();
        let ext = open_any(&foreign).unwrap();
        assert_eq!(ext.name, "Processo Externo");
        assert_eq!(ext.nodes.len(), 4);
        assert_eq!(ext.flows.len(), 3);
        assert_eq!(ext.flows[2].label, "Sim");
        assert_eq!(ext.lanes.len(), 1);
        assert_eq!(ext.nodes[1].kind, NodeKind::UserTask);
        // Elements without DI get distinct automatic positions.
        assert_ne!(ext.nodes[0].x, ext.nodes[1].x);

        // Garbage files are rejected with a readable message.
        let bad = dir.join("ruim.bpmn");
        fs::write(&bad, "isso não é xml").unwrap();
        assert!(open_any(&bad).is_err());
        let wrong = dir.join("outro.json");
        fs::write(&wrong, "{\"format\":\"x\",\"version\":1,\"diagram\":{}}").unwrap();
        assert!(open_any(&wrong).is_err());
    }

    #[test]
    fn validation_flags_problems() {
        let mut d = Diagram::new("Teste");
        let a = d.add_node(NodeKind::StartEvent, "Início", 0.0, 0.0);
        let b = d.add_node(NodeKind::ExclusiveGateway, "Decidir", 200.0, 0.0);
        d.add_flow(a, b, "");
        let issues = d.validate();
        let texts: Vec<String> = issues.iter().map(|i| i.text.clone()).collect();
        assert!(
            texts.iter().any(|t| t.contains("evento de fim")),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t.contains("duas saídas")), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("não continua")),
            "{texts:?}"
        );
        // A clean sample has no issues at all.
        let clean = crate::model::sample().validate();
        assert!(
            clean.is_empty(),
            "{:?}",
            clean.iter().map(|i| &i.text).collect::<Vec<_>>()
        );
    }

    #[test]
    fn adjusted_routes_roundtrip_through_gflow_and_bpmn_di() {
        let dir = temp_dir("routes");
        let mut d = Diagram::new("Rotas ajustadas");
        d.add_lane();
        let a = d.add_node(NodeKind::Task, "A", 40.0, 200.0);
        let blocker = d.add_node(NodeKind::Task, "Bloqueio", 300.0, 185.0);
        let b = d.add_node(NodeKind::Task, "B", 650.0, 200.0);
        let flow_id = d.add_flow(a, b, "").unwrap();
        let plan = d.precision_route(a, b, None).unwrap();
        if let Some(flow) = d.flow_mut(flow_id) {
            flow.set_route(&plan);
        }
        let original_pts = d.flow_points(d.flow(flow_id).unwrap());
        assert!(
            original_pts.len() >= 4,
            "blocker forces a detour: {original_pts:?}"
        );
        assert!(
            node_overlap_groups_for_io(&original_pts, d.node(blocker).unwrap().rect()).is_empty()
        );

        let native = dir.join("rotas.gflow");
        save_project(&native, &d).unwrap();
        let back = load_project(&native).unwrap();
        let back_flow = back.flow(flow_id).unwrap();
        assert_eq!(back_flow.waypoints, d.flow(flow_id).unwrap().waypoints);
        assert_eq!(back_flow.from_port, d.flow(flow_id).unwrap().from_port);
        assert_eq!(back_flow.to_port, d.flow(flow_id).unwrap().to_port);
        assert_eq!(back.flow_points(back_flow), original_pts);

        let bpmn = dir.join("rotas.bpmn");
        export_bpmn(&bpmn, &d).unwrap();
        let imported = import_bpmn(&bpmn).unwrap();
        let imported_flow = imported
            .flows
            .iter()
            .find(|f| {
                imported.node(f.from).map(|n| n.name.as_str()) == Some("A")
                    && imported.node(f.to).map(|n| n.name.as_str()) == Some("B")
            })
            .expect("imported sequence flow");
        assert!(
            imported_flow.is_custom_route(),
            "BPMN DI waypoints should restore the adjusted route"
        );
        let imported_pts = imported.flow_points(imported_flow);
        assert_eq!(imported_pts.len(), original_pts.len());
        for (a, b) in imported_pts.iter().zip(original_pts.iter()) {
            assert!(
                (*a - *b).length() < 0.25,
                "DI route moved: {imported_pts:?} vs {original_pts:?}"
            );
        }
    }

    fn node_overlap_groups_for_io(pts: &[Pos2], rect: egui::Rect) -> Vec<(Pos2, Pos2)> {
        routing::node_overlap_groups(pts, rect)
    }
}
