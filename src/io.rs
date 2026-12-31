// SPDX-License-Identifier: MIT
//! Reading, writing and exporting diagrams.

use crate::model::{Diagram, Flow, Lane, Node, NodeKind, LANE_WIDTH};
use crate::routing;
use crate::ui::Theme;
use eframe::egui;
use eframe::egui::{pos2, Pos2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Identificador do formato gravado pelo GutoFlow Modeler.
pub const PROJECT_FORMAT: &str = "gutoflow-modeler";
/// Identificador gravado pela versão anterior (Fluxo Modeler). Continua aceito na leitura.
pub const LEGACY_PROJECT_FORMAT: &str = "fluxo-modeler";
pub const PROJECT_VERSION: u32 = 1;
/// Extensão do projeto nativo, criado e modificado pelo GutoFlow Modeler.
pub const PROJECT_EXT: &str = "bpm";
/// Extensão usada pela versão 0.2 nos projetos nativos. Continua abrindo e
/// também pode ser escolhida em Exportar.
pub const GFLOW_EXT: &str = "gflow";
/// Extensão usada pela versão anterior; arquivos com ela continuam abrindo.
pub const LEGACY_PROJECT_EXT: &str = "fluxo";

/// Byte and element limits applied to every untrusted document read from disk.
/// They keep malformed or hostile files from exhausting memory or freezing the
/// editor while still leaving ample room for real BPMN processes.
pub const MAX_PROJECT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_CONFIG_BYTES: usize = 1024 * 1024;
pub const MAX_BPMN_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_DIAGRAM_NODES: usize = 2_000;
pub const MAX_DIAGRAM_FLOWS: usize = 3_000;
pub const MAX_DIAGRAM_LANES: usize = 500;
pub const MAX_FLOW_WAYPOINTS: usize = 512;
pub(crate) const MAX_ABS_COORD: f32 = 1_000_000.0;
const MAX_TEXT_BYTES: usize = 200_000;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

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

fn random_token() -> u64 {
    use std::hash::{BuildHasher, Hash, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    std::process::id().hash(&mut hasher);
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .hash(&mut hasher);
    TEMP_COUNTER
        .fetch_add(1, Ordering::Relaxed)
        .hash(&mut hasher);
    hasher.finish()
}

fn temp_sibling(path: &Path, tag: &str) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "arquivo".to_string());
    let token = random_token();
    let temp_name = format!(".{name}.{}.{token:016x}.{tag}", std::process::id());
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(temp_name),
        _ => PathBuf::from(temp_name),
    }
}

fn write_temp(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    for _ in 0..16 {
        let tmp = temp_sibling(path, "tmp");
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes).and_then(|_| file.flush()) {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!("Não foi possível gravar: {error}"));
                }
                return Ok(tmp);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Não foi possível gravar: {error}")),
        }
    }
    Err("Não foi possível criar um arquivo temporário seguro para gravar.".to_string())
}

fn backup_existing(path: &Path) {
    let backup = path.with_extension(format!(
        "{}bak",
        path.extension()
            .map(|e| format!("{}.", e.to_string_lossy()))
            .unwrap_or_default()
    ));
    let tmp = temp_sibling(path, "bak.tmp");
    // Copy into a fresh temporary file and rename it over the backup: a
    // pre-created symlink at `name.ext.bak` is replaced, not followed.
    if fs::copy(path, &tmp).is_ok() {
        let _ = fs::rename(&tmp, &backup);
    }
    let _ = fs::remove_file(&tmp);
}

fn write_atomic_impl(path: &Path, bytes: &[u8], backup: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Não foi possível criar a pasta: {e}"))?;
        }
    }
    if backup && path.exists() {
        backup_existing(path);
    }
    let tmp = write_temp(path, bytes)?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Não foi possível concluir a gravação: {e}")
    })
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_atomic_impl(path, bytes, true)
}

/// Atomic write without rotating the previous file into `.bak`; used for
/// preferences and autosave, which are disposable state rather than documents.
pub(crate) fn write_atomic_no_backup(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_atomic_impl(path, bytes, false)
}

pub(crate) fn read_bytes_limited(
    path: &Path,
    limit: usize,
    too_big: &str,
) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| format!("Não foi possível abrir: {e}"))?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Não foi possível abrir: {e}"))?;
    if bytes.len() > limit {
        return Err(too_big.to_string());
    }
    Ok(bytes)
}

fn valid_coord(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAX_ABS_COORD
}

fn valid_size(value: f32) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_ABS_COORD
}

fn check_text(value: &str, field: &str) -> Result<(), String> {
    if value.len() > MAX_TEXT_BYTES {
        return Err(format!("O texto de {field} é grande demais para abrir."));
    }
    Ok(())
}

/// Validates and normalizes diagrams coming from any file format. It rejects
/// non-finite geometry, duplicate IDs and oversized graphs, and recomputes
/// `next_id` so a tampered file cannot overflow the allocator.
pub(crate) fn validate_diagram(d: &mut Diagram) -> Result<(), String> {
    if d.nodes.len() > MAX_DIAGRAM_NODES {
        return Err("O diagrama tem elementos demais para abrir.".to_string());
    }
    if d.flows.len() > MAX_DIAGRAM_FLOWS {
        return Err("O diagrama tem conexões demais para abrir.".to_string());
    }
    if d.lanes.len() > MAX_DIAGRAM_LANES {
        return Err("O diagrama tem raias demais para abrir.".to_string());
    }
    check_text(&d.name, "nome do processo")?;
    check_text(&d.author, "autor")?;
    check_text(&d.notes, "observações")?;

    let mut ids = HashSet::new();
    let mut max_id = 0u32;
    for node in &d.nodes {
        check_text(&node.name, "nome do elemento")?;
        check_text(&node.desc, "descrição do elemento")?;
        if !valid_coord(node.x)
            || !valid_coord(node.y)
            || !valid_size(node.w)
            || !valid_size(node.h)
        {
            return Err("O diagrama contém posições ou tamanhos inválidos.".to_string());
        }
        if !ids.insert(node.id) {
            return Err("O diagrama contém identificadores duplicados.".to_string());
        }
        max_id = max_id.max(node.id);
    }
    for lane in &d.lanes {
        check_text(&lane.name, "nome da raia")?;
        if !valid_coord(lane.y) || !valid_size(lane.h) {
            return Err("O diagrama contém uma raia com geometria inválida.".to_string());
        }
        if !ids.insert(lane.id) {
            return Err("O diagrama contém identificadores duplicados.".to_string());
        }
        max_id = max_id.max(lane.id);
    }
    for flow in &d.flows {
        check_text(&flow.label, "rótulo da conexão")?;
        if flow.waypoints.len() > MAX_FLOW_WAYPOINTS {
            return Err("O diagrama contém uma conexão com pontos demais.".to_string());
        }
        for point in &flow.waypoints {
            if !valid_coord(point.x) || !valid_coord(point.y) {
                return Err("O diagrama contém pontos de conexão inválidos.".to_string());
            }
        }
        if !ids.insert(flow.id) {
            return Err("O diagrama contém identificadores duplicados.".to_string());
        }
        max_id = max_id.max(flow.id);
    }
    d.next_id = max_id
        .checked_add(1)
        .ok_or_else(|| "O diagrama contém identificadores inválidos.".to_string())?;
    if let Some(width) = d.lane_width {
        if !width.is_finite() {
            return Err("A largura das raias é inválida.".to_string());
        }
        d.lane_width = Some(width.clamp(LANE_WIDTH, 100_000.0));
    }
    Ok(())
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
    let bytes = read_bytes_limited(
        path,
        MAX_PROJECT_BYTES,
        "O arquivo de projeto é grande demais para abrir.",
    )?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "Arquivo de projeto inválido: o texto não está em UTF-8.".to_string())?;
    let mut project: Project =
        serde_json::from_str(&text).map_err(|e| format!("Arquivo de projeto inválido: {e}"))?;
    if project.format != PROJECT_FORMAT && project.format != LEGACY_PROJECT_FORMAT {
        return Err("Este arquivo não é um projeto do GutoFlow Modeler.".to_string());
    }
    if project.version != PROJECT_VERSION {
        return Err("Este arquivo usa uma versão de projeto não suportada.".to_string());
    }
    validate_diagram(&mut project.diagram)?;
    Ok(project.diagram)
}

/// Source format detected when opening a diagram. Only native projects keep
/// their path for Ctrl+S; imported formats ask for a new GutoFlow destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Native,
    Bpmn,
    Bizagi,
}

fn has_zip_magic(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).is_ok()
        && (magic == *b"PK\x03\x04" || magic == *b"PK\x05\x06" || magic == *b"PK\x07\x08")
}

/// Opens a diagram and says which family it belongs to. Bizagi Modeler also
/// uses `.bpm`, so the ZIP signature takes precedence over the extension.
pub fn open_any_kind(path: &Path) -> Result<(Diagram, SourceKind), String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "bpmn" || ext == "xml" {
        return import_bpmn(path).map(|diagram| (diagram, SourceKind::Bpmn));
    }
    if ext == "bpm" && has_zip_magic(path) {
        return crate::bizagi::import(path).map(|diagram| (diagram, SourceKind::Bizagi));
    }
    match load_project(path) {
        Ok(diagram) => Ok((diagram, SourceKind::Native)),
        Err(native_error) => {
            if let Ok(diagram) = import_bpmn(path) {
                return Ok((diagram, SourceKind::Bpmn));
            }
            if has_zip_magic(path) {
                if let Ok(diagram) = crate::bizagi::import(path) {
                    return Ok((diagram, SourceKind::Bizagi));
                }
            }
            Err(native_error)
        }
    }
}

#[cfg(test)]
pub fn open_any(path: &Path) -> Result<Diagram, String> {
    open_any_kind(path).map(|(diagram, _)| diagram)
}

fn xml_char_ok(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r')
        || ('\u{20}'..='\u{D7FF}').contains(&ch)
        || ('\u{E000}'..='\u{FFFD}').contains(&ch)
        || ch >= '\u{10000}'
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if xml_char_ok(c) => out.push(c),
            // XML 1.0 forbids most C0 controls and non-characters; replacing
            // them keeps exported BPMN/SVG files well-formed.
            _ => out.push('\u{FFFD}'),
        }
    }
    out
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
            num(d.lane_width()),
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

fn parse_coord_attr(node: roxmltree::Node<'_, '_>, name: &str) -> Option<f32> {
    node.attribute(name)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(-MAX_ABS_COORD, MAX_ABS_COORD))
}

pub fn import_bpmn(path: &Path) -> Result<Diagram, String> {
    let bytes = read_bytes_limited(
        path,
        MAX_BPMN_BYTES,
        "O arquivo BPMN é grande demais para importar.",
    )?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "O arquivo BPMN não está em UTF-8 válido.".to_string())?;
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: 200_000,
    };
    let doc = roxmltree::Document::parse_with_options(&text, options)
        .map_err(|e| format!("O arquivo BPMN não pôde ser lido: {e}"))?;

    let mut bounds: std::collections::HashMap<String, (f32, f32, f32, f32)> =
        std::collections::HashMap::new();
    for shape in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "BPMNShape")
    {
        if bounds.len() >= MAX_DIAGRAM_NODES + MAX_DIAGRAM_LANES {
            return Err("O arquivo BPMN tem formas demais para importar.".to_string());
        }
        let Some(el) = shape.attribute("bpmnElement") else {
            continue;
        };
        if let Some(b) = shape.children().find(|c| c.tag_name().name() == "Bounds") {
            let x = parse_coord_attr(b, "x").unwrap_or(0.0);
            let y = parse_coord_attr(b, "y").unwrap_or(0.0);
            let w = parse_coord_attr(b, "width").unwrap_or(0.0);
            let h = parse_coord_attr(b, "height").unwrap_or(0.0);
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
        if d.nodes.len() >= MAX_DIAGRAM_NODES {
            return Err("O arquivo BPMN tem elementos demais para importar.".to_string());
        }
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
            w: if w > 4.0 {
                w.min(MAX_ABS_COORD)
            } else {
                size.x
            },
            h: if h > 4.0 {
                h.min(MAX_ABS_COORD)
            } else {
                size.y
            },
            lane: None,
            fill: None,
        });
    }

    if d.nodes.is_empty() {
        return Err("O processo não tem elementos para importar.".to_string());
    }

    let mut lane_span = 0.0f32;
    for lane in doc.descendants().filter(|n| n.tag_name().name() == "lane") {
        if d.lanes.len() >= MAX_DIAGRAM_LANES {
            return Err("O arquivo BPMN tem raias demais para importar.".to_string());
        }
        let id = d.alloc_id();
        let (x, y, w, h) = lane
            .attribute("id")
            .and_then(|i| bounds.get(i))
            .copied()
            .unwrap_or((0.0, 0.0, LANE_WIDTH, 200.0));
        let _ = x;
        lane_span = lane_span.max(w);
        d.lanes.push(Lane {
            id,
            name: lane.attribute("name").unwrap_or("Raia").to_string(),
            y,
            h: if h > 40.0 {
                h.min(MAX_ABS_COORD)
            } else {
                200.0
            },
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
    let right = d.nodes.iter().map(|n| n.x + n.w).fold(0.0f32, f32::max);
    let span = lane_span.max(right + 40.0).max(LANE_WIDTH);
    if span > LANE_WIDTH {
        d.lane_width = Some(span);
    }

    // Diagram-interchange waypoints let routed arrows survive a BPMN roundtrip.
    let mut edge_points: std::collections::HashMap<String, Vec<Pos2>> =
        std::collections::HashMap::new();
    for edge in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "BPMNEdge")
    {
        if edge_points.len() >= MAX_DIAGRAM_FLOWS {
            return Err("O arquivo BPMN tem conexões demais para importar.".to_string());
        }
        let Some(element) = edge.attribute("bpmnElement") else {
            continue;
        };
        let points: Vec<Pos2> = edge
            .children()
            .filter(|c| c.tag_name().name() == "waypoint")
            .take(MAX_FLOW_WAYPOINTS)
            .filter_map(|wp| {
                let x = parse_coord_attr(wp, "x")?;
                let y = parse_coord_attr(wp, "y")?;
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
        if d.flows.len() >= MAX_DIAGRAM_FLOWS {
            return Err("O arquivo BPMN tem conexões demais para importar.".to_string());
        }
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

    validate_diagram(&mut d)?;
    Ok(d)
}

/// Escapes a CSV cell and neutralizes spreadsheet formulas: a document name
/// such as `=HYPERLINK(...)` must stay text when the file is opened in Excel.
fn csv_cell(raw: &str) -> String {
    let mut cell: String = raw
        .chars()
        .map(|c| if matches!(c, '\r' | '\n') { ' ' } else { c })
        .collect();
    let trimmed = cell.trim_start();
    if trimmed.starts_with(['=', '+', '-', '@']) || cell.starts_with(['\t', '\r', '\n']) {
        cell.insert(0, '\'');
    }
    format!("\"{}\"", cell.replace('"', "\"\""))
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
                name.to_string()
            })
            .collect();
        s.push_str(&format!(
            "{};{};{};{};{:.0};{:.0};{:.0};{:.0};{};{}\n",
            n.id,
            csv_cell(n.kind.label()),
            csv_cell(&n.name),
            csv_cell(&d.lane_name(n.lane)),
            n.x,
            n.y,
            n.w,
            n.h,
            csv_cell(&n.desc),
            csv_cell(&outs.join(", "))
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
            num(d.lane_width()),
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
                if !n.name.trim().is_empty() {
                    let lines = wrap_lines(&n.name, 170.0, 11.0);
                    for (i, line) in lines.iter().enumerate().take(2) {
                        s.push_str(&format!(
                            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"11\" fill=\"#334155\">{}</text>\n",
                            num(cx),
                            num(n.y + n.h + 15.0 + i as f32 * 13.0),
                            esc(line)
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

/// Saves a viewport capture as a real JPEG. Transparent pixels are flattened
/// over white because JPEG has no alpha channel.
pub fn save_jpg(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = image.size;
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in &image.pixels {
        let [r, g, b, a] = px.to_array();
        let blend = |c: u8| (((c as u16 * a as u16) + 255 * (255 - a as u16) + 127) / 255) as u8;
        rgb.extend_from_slice(&[blend(r), blend(g), blend(b)]);
    }
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92);
    encoder
        .encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Não foi possível preparar a imagem JPEG: {e}"))?;
    write_atomic(path, &jpeg)
}

fn pdf_num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if (r - r.round()).abs() < 0.0005 {
        format!("{}", r.round() as i64)
    } else {
        let s = format!("{r:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn pdf_rgb(hex: &str) -> (f32, f32, f32) {
    let byte = |i: usize| -> f32 {
        u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32 / 255.0
    };
    (byte(1), byte(3), byte(5))
}

// Standard Helvetica widths (1/1000 em) for printable ASCII. PDF viewers have
// these built in, so the file stays vectorial and needs no embedded font.
const HELVETICA_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 556, 556, 500, 556, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELVETICA_BOLD_WIDTHS: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

fn pdf_base_letter(ch: char) -> char {
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'ç' => 'c',
        'Ç' => 'C',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'ý' | 'ÿ' => 'y',
        'Ý' => 'Y',
        other => other,
    }
}

fn pdf_char_width(ch: char, bold: bool) -> f32 {
    let special = match ch {
        '—' | '…' => Some(1000.0),
        '–' => Some(556.0),
        '€' => Some(556.0),
        '“' | '”' => Some(if bold { 500.0 } else { 333.0 }),
        '‘' | '’' => Some(if bold { 278.0 } else { 222.0 }),
        '•' => Some(350.0),
        _ => None,
    };
    if let Some(w) = special {
        return w / 1000.0;
    }
    let base = pdf_base_letter(ch);
    let code = if base.is_ascii_graphic() || base == ' ' {
        base as usize
    } else {
        '?' as usize
    };
    let table = if bold {
        &HELVETICA_BOLD_WIDTHS
    } else {
        &HELVETICA_WIDTHS
    };
    table[code - 32] as f32 / 1000.0
}

fn pdf_text_width(text: &str, size: f32, bold: bool) -> f32 {
    text.chars().map(|c| pdf_char_width(c, bold)).sum::<f32>() * size
}

fn pdf_winansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let b = match ch {
            '\u{20AC}' => 0x80,
            '\u{201A}' => 0x82,
            '\u{0192}' => 0x83,
            '\u{201E}' => 0x84,
            '\u{2026}' => 0x85,
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{02C6}' => 0x88,
            '\u{2030}' => 0x89,
            '\u{0160}' => 0x8A,
            '\u{2039}' => 0x8B,
            '\u{0152}' => 0x8C,
            '\u{017D}' => 0x8E,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{02DC}' => 0x98,
            '\u{2122}' => 0x99,
            '\u{0161}' => 0x9A,
            '\u{203A}' => 0x9B,
            '\u{0153}' => 0x9C,
            '\u{017E}' => 0x9E,
            '\u{0178}' => 0x9F,
            '\t' | '\n' | '\r' => b' ',
            c if (c as u32) >= 0x20 && (c as u32) <= 0x7E => c as u8,
            c if (c as u32) >= 0xA0 && (c as u32) <= 0xFF => c as u8,
            _ => b'?',
        };
        out.push(b);
    }
    out
}

struct PdfPage {
    width: f32,
    height: f32,
    ops: Vec<u8>,
}

impl PdfPage {
    fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            ops: Vec::new(),
        }
    }

    fn y(&self, top_y: f32) -> f32 {
        self.height - top_y
    }

    fn op(&mut self, text: &str) {
        self.ops.extend_from_slice(text.as_bytes());
        self.ops.push(b'\n');
    }

    fn set_fill(&mut self, hex: &str) {
        let (r, g, b) = pdf_rgb(hex);
        self.op(&format!("{} {} {} rg", pdf_num(r), pdf_num(g), pdf_num(b)));
    }

    fn set_stroke(&mut self, hex: &str) {
        let (r, g, b) = pdf_rgb(hex);
        self.op(&format!("{} {} {} RG", pdf_num(r), pdf_num(g), pdf_num(b)));
    }

    fn paint(&mut self, fill: bool, stroke: bool) {
        self.op(match (fill, stroke) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            (false, false) => "n",
        });
    }

    fn prepare_paint(
        &mut self,
        fill: Option<&str>,
        stroke: Option<&str>,
        line_width: f32,
        close: bool,
    ) {
        if close {
            self.op("h");
        }
        if let Some(color) = fill {
            self.set_fill(color);
        }
        if let Some(color) = stroke {
            self.set_stroke(color);
            self.op(&format!("{} w", pdf_num(line_width)));
        }
        self.paint(fill.is_some(), stroke.is_some());
    }

    #[allow(clippy::too_many_arguments)]
    fn round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Option<&str>,
        stroke: Option<&str>,
        line_width: f32,
    ) {
        let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        let yb = self.y(y + h);
        if r < 0.01 {
            self.op(&format!(
                "{} {} {} {} re",
                pdf_num(x),
                pdf_num(yb),
                pdf_num(w),
                pdf_num(h)
            ));
        } else {
            let k = 0.552_284_8 * r;
            let (x0, x1, y0, y1) = (x, x + w, yb, yb + h);
            let n = |v: f32| pdf_num(v);
            self.op(&format!("{} {} m", n(x0 + r), n(y0)));
            self.op(&format!("{} {} l", n(x1 - r), n(y0)));
            self.op(&format!(
                "{} {} {} {} {} {} c",
                n(x1 - r + k),
                n(y0),
                n(x1),
                n(y0 + r - k),
                n(x1),
                n(y0 + r)
            ));
            self.op(&format!("{} {} l", n(x1), n(y1 - r)));
            self.op(&format!(
                "{} {} {} {} {} {} c",
                n(x1),
                n(y1 - r + k),
                n(x1 - r + k),
                n(y1),
                n(x1 - r),
                n(y1)
            ));
            self.op(&format!("{} {} l", n(x0 + r), n(y1)));
            self.op(&format!(
                "{} {} {} {} {} {} c",
                n(x0 + r - k),
                n(y1),
                n(x0),
                n(y1 - r + k),
                n(x0),
                n(y1 - r)
            ));
            self.op(&format!("{} {} l", n(x0), n(y0 + r)));
            self.op(&format!(
                "{} {} {} {} {} {} c",
                n(x0),
                n(y0 + r - k),
                n(x0 + r - k),
                n(y0),
                n(x0 + r),
                n(y0)
            ));
        }
        self.prepare_paint(fill, stroke, line_width, r >= 0.01);
    }

    fn circle(
        &mut self,
        cx: f32,
        cy_top: f32,
        radius: f32,
        fill: Option<&str>,
        stroke: Option<&str>,
        line_width: f32,
    ) {
        let cy = self.y(cy_top);
        let k = 0.552_284_8 * radius;
        let n = |v: f32| pdf_num(v);
        self.op(&format!("{} {} m", n(cx + radius), n(cy)));
        self.op(&format!(
            "{} {} {} {} {} {} c",
            n(cx + radius),
            n(cy + k),
            n(cx + k),
            n(cy + radius),
            n(cx),
            n(cy + radius)
        ));
        self.op(&format!(
            "{} {} {} {} {} {} c",
            n(cx - k),
            n(cy + radius),
            n(cx - radius),
            n(cy + k),
            n(cx - radius),
            n(cy)
        ));
        self.op(&format!(
            "{} {} {} {} {} {} c",
            n(cx - radius),
            n(cy - k),
            n(cx - k),
            n(cy - radius),
            n(cx),
            n(cy - radius)
        ));
        self.op(&format!(
            "{} {} {} {} {} {} c",
            n(cx + k),
            n(cy - radius),
            n(cx + radius),
            n(cy - k),
            n(cx + radius),
            n(cy)
        ));
        self.prepare_paint(fill, stroke, line_width, true);
    }

    fn polyline(&mut self, pts: &[(f32, f32)], stroke: &str, line_width: f32) {
        let Some((&(x0, y0), rest)) = pts.split_first() else {
            return;
        };
        let y0 = self.y(y0);
        self.op(&format!("{} {} m", pdf_num(x0), pdf_num(y0)));
        for &(x, y) in rest {
            let y = self.y(y);
            self.op(&format!("{} {} l", pdf_num(x), pdf_num(y)));
        }
        self.set_stroke(stroke);
        self.op(&format!("{} w S", pdf_num(line_width)));
    }

    fn polygon(
        &mut self,
        pts: &[(f32, f32)],
        fill: Option<&str>,
        stroke: Option<&str>,
        line_width: f32,
    ) {
        let Some((&(x0, y0), rest)) = pts.split_first() else {
            return;
        };
        let y0 = self.y(y0);
        self.op(&format!("{} {} m", pdf_num(x0), pdf_num(y0)));
        for &(x, y) in rest {
            let y = self.y(y);
            self.op(&format!("{} {} l", pdf_num(x), pdf_num(y)));
        }
        self.prepare_paint(fill, stroke, line_width, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        x: f32,
        baseline_top: f32,
        value: &str,
        size: f32,
        color: &str,
        bold: bool,
        center: bool,
    ) {
        let encoded = pdf_winansi(value);
        if encoded.is_empty() {
            return;
        }
        let width = pdf_text_width(value, size, bold);
        let x0 = if center { x - width * 0.5 } else { x };
        let y = self.y(baseline_top);
        self.set_fill(color);
        let mut cmd = format!(
            "BT /F{} {} Tf 1 0 0 1 {} {} Tm (",
            if bold { 2 } else { 1 },
            pdf_num(size),
            pdf_num(x0),
            pdf_num(y)
        )
        .into_bytes();
        for b in encoded {
            if matches!(b, b'\\' | b'(' | b')') {
                cmd.push(b'\\');
            }
            cmd.push(b);
        }
        cmd.extend_from_slice(b") Tj ET\n");
        self.ops.extend_from_slice(&cmd);
    }

    fn rotated_lane_text(&mut self, cx: f32, cy_top: f32, value: &str, size: f32, color: &str) {
        let encoded = pdf_winansi(value);
        if encoded.is_empty() {
            return;
        }
        let width = pdf_text_width(value, size, true);
        let x = cx + size * 0.35;
        let y = self.y(cy_top) - width * 0.5;
        self.set_fill(color);
        let mut cmd = format!(
            "BT /F2 {} Tf 0 1 -1 0 {} {} Tm (",
            pdf_num(size),
            pdf_num(x),
            pdf_num(y)
        )
        .into_bytes();
        for b in encoded {
            if matches!(b, b'\\' | b'(' | b')') {
                cmd.push(b'\\');
            }
            cmd.push(b);
        }
        cmd.extend_from_slice(b") Tj ET\n");
        self.ops.extend_from_slice(&cmd);
    }

    fn finish(self) -> Vec<u8> {
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 4 0 R >>",
                pdf_num(self.width),
                pdf_num(self.height)
            )
            .into_bytes(),
            {
                let mut stream =
                    format!("<< /Length {} >>\nstream\n", self.ops.len()).into_bytes();
                stream.extend_from_slice(&self.ops);
                stream.extend_from_slice(b"\nendstream");
                stream
            },
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
                .to_vec(),
            b"<< /Producer (GutoFlow Modeler) /Creator (GutoFlow Modeler) >>".to_vec(),
        ];
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for (i, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(object);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 7 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

/// Exports a one-page vector PDF with the same drawing as the SVG export.
pub fn export_pdf(path: &Path, d: &Diagram) -> Result<(), String> {
    let b = d.bounds();
    let pad = 48.0;
    let width = (b.width() + pad * 2.0).max(1.0);
    let height = (b.height() + pad * 2.0).max(1.0);
    let ox = -b.left() + pad;
    let oy = -b.top() + pad;

    let mut page = PdfPage::new(width, height);
    page.op("1 J 1 j");
    page.round_rect(0.0, 0.0, width, height, 0.0, Some("#ffffff"), None, 0.0);
    // Work in the diagram's top-left coordinates translated by the padding.
    page.op(&format!("q 1 0 0 1 {} {} cm", pdf_num(ox), pdf_num(-oy)));

    for (i, lane) in d.lanes.iter().enumerate() {
        let fill = if i % 2 == 0 { "#f8fafc" } else { "#f1f5f9" };
        page.round_rect(
            0.0,
            lane.y,
            d.lane_width(),
            lane.h,
            0.0,
            Some(fill),
            Some("#cbd5e1"),
            1.0,
        );
        page.round_rect(
            0.0,
            lane.y,
            34.0,
            lane.h,
            0.0,
            Some("#e2e8f0"),
            Some("#cbd5e1"),
            1.0,
        );
        page.rotated_lane_text(17.0, lane.y + lane.h * 0.5, &lane.name, 12.0, "#334155");
    }

    for f in &d.flows {
        let pts = d.flow_points(f);
        if pts.len() < 2 {
            continue;
        }
        let points: Vec<(f32, f32)> = pts.iter().map(|p| (p.x, p.y)).collect();
        page.polyline(&points, "#475569", 1.6);
        let end = pts[pts.len() - 1];
        let prev = pts[pts.len() - 2];
        let delta = end - prev;
        if delta.length() > 0.5 {
            let dir = delta.normalized();
            let perp = egui::vec2(-dir.y, dir.x);
            let tip = end + dir * 0.7;
            let back = end - dir * 6.3;
            page.polygon(
                &[
                    (tip.x, tip.y),
                    (back.x + perp.x * 3.5, back.y + perp.y * 3.5),
                    (back.x - perp.x * 3.5, back.y - perp.y * 3.5),
                ],
                Some("#475569"),
                None,
                0.0,
            );
        }
        if !f.label.trim().is_empty() {
            let mid = flow_label_pos(&pts);
            let chip_w = (f.label.chars().count() as f32 * 7.0 + 16.0).max(34.0);
            page.round_rect(
                mid.x - chip_w * 0.5,
                mid.y - 10.0,
                chip_w,
                20.0,
                5.0,
                Some("#ffffff"),
                Some("#e2e8f0"),
                1.0,
            );
            page.text(
                mid.x,
                mid.y + 11.0 * 0.35,
                &f.label,
                11.0,
                "#334155",
                false,
                true,
            );
        }
    }

    for n in &d.nodes {
        let cx = n.x + n.w * 0.5;
        let cy = n.y + n.h * 0.5;
        match n.kind {
            NodeKind::TextNote => {
                page.polyline(
                    &[
                        (n.x + 6.0, n.y + 4.0),
                        (n.x, n.y + 4.0),
                        (n.x, n.y + n.h - 4.0),
                        (n.x + 6.0, n.y + n.h - 4.0),
                    ],
                    "#94a3b8",
                    2.0,
                );
                let lines = wrap_lines(&n.name, n.w - 16.0, 12.0);
                for (i, line) in lines.iter().enumerate().take(5) {
                    page.text(
                        n.x + 14.0,
                        n.y + 18.0 + i as f32 * 16.0,
                        line,
                        12.0,
                        "#475569",
                        false,
                        false,
                    );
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
                page.circle(cx, cy, r - 1.0, Some("#ffffff"), Some(color), stroke);
                if k == NodeKind::IntermediateEvent {
                    page.circle(cx, cy, r - 5.0, None, Some(color), 1.4);
                }
                if !n.name.trim().is_empty() {
                    page.text(cx, n.y + n.h + 15.0, &n.name, 11.0, "#334155", false, true);
                }
            }
            k if k.is_gateway() => {
                let r = n.w.min(n.h) * 0.5 - 1.0;
                page.polygon(
                    &[(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)],
                    Some("#fffbeb"),
                    Some("#d97706"),
                    1.6,
                );
                match k {
                    NodeKind::ExclusiveGateway => {
                        let q = r * 0.4;
                        page.polyline(&[(cx - q, cy - q), (cx + q, cy + q)], "#b45309", 2.0);
                        page.polyline(&[(cx - q, cy + q), (cx + q, cy - q)], "#b45309", 2.0);
                    }
                    NodeKind::ParallelGateway => {
                        let q = r * 0.45;
                        page.polyline(&[(cx - q, cy), (cx + q, cy)], "#b45309", 2.0);
                        page.polyline(&[(cx, cy - q), (cx, cy + q)], "#b45309", 2.0);
                    }
                    _ => {
                        page.circle(cx, cy, r * 0.42, None, Some("#b45309"), 2.0);
                    }
                }
                if !n.name.trim().is_empty() {
                    let lines = wrap_lines(&n.name, 170.0, 11.0);
                    for (i, line) in lines.iter().enumerate().take(2) {
                        page.text(
                            cx,
                            n.y + n.h + 15.0 + i as f32 * 13.0,
                            line,
                            11.0,
                            "#334155",
                            false,
                            true,
                        );
                    }
                }
            }
            _ => {
                page.round_rect(
                    n.x,
                    n.y,
                    n.w,
                    n.h,
                    7.0,
                    Some("#ffffff"),
                    Some("#94a3b8"),
                    1.4,
                );
                page.round_rect(
                    n.x,
                    n.y + 8.0,
                    4.0,
                    (n.h - 16.0).max(0.0),
                    2.0,
                    Some("#64748b"),
                    None,
                    0.0,
                );
                let lines = wrap_lines(&n.name, n.w - 26.0, 13.0);
                let line_h = 17.0;
                let start_y = cy - (lines.len() as f32 - 1.0) * line_h * 0.5 + 4.0;
                for (i, line) in lines.iter().enumerate().take(3) {
                    page.text(
                        cx,
                        start_y + i as f32 * line_h,
                        line,
                        13.0,
                        "#1e293b",
                        false,
                        true,
                    );
                }
            }
        }
    }
    page.op("Q");
    write_atomic(path, &page.finish())
}

fn data_base() -> PathBuf {
    std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .filter(|v| !v.is_empty())
                .map(|p| PathBuf::from(p).join("AppData").join("Roaming"))
        })
        // Never fall back to the current working directory: it may be a
        // read-only install folder or a folder another local user can write.
        .unwrap_or_else(std::env::temp_dir)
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

/// Newest autosave format: a bundle with every dirty tab. Older versions of
/// the app wrote single-tab files at the legacy paths below, which are still
/// read as a fallback.
pub const AUTOSAVE_FORMAT: &str = "gutoflow-autosave";
pub const AUTOSAVE_VERSION: u32 = 1;
pub const MAX_AUTOSAVE_TABS: usize = 256;

pub fn autosave_bundle_path() -> PathBuf {
    appdata_dir().join("autosave-tabs.bpm")
}

/// Single-tab autosave written by previous versions; consulted only for
/// recovery when no multi-tab bundle exists.
pub fn autosave_path() -> PathBuf {
    appdata_dir().join("autosave.bpm")
}

/// Autosave gravado pela versão 0.2; consultado apenas para recuperação.
pub fn previous_autosave_path() -> PathBuf {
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
    /// Checks the public GitHub Releases feed on startup and periodically while
    /// the application stays open.
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// Unix time of the last completed update check (0 means never checked).
    #[serde(default)]
    pub last_update_check: i64,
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
            check_updates: true,
            last_update_check: 0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn read_config_file(path: &Path) -> Option<Config> {
    let bytes = read_bytes_limited(
        path,
        MAX_CONFIG_BYTES,
        "O arquivo de configuração é grande demais.",
    )
    .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_config_to(path: &Path, cfg: &Config) {
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = write_atomic_no_backup(path, text.as_bytes());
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

#[derive(Serialize)]
struct AutosaveBundleRef<'a> {
    format: &'a str,
    version: u32,
    saved_at: String,
    active: usize,
    tabs: Vec<AutosaveTabRef<'a>>,
}

#[derive(Serialize)]
struct AutosaveTabRef<'a> {
    diagram: &'a Diagram,
}

#[derive(Deserialize)]
struct AutosaveTab {
    diagram: Diagram,
}

struct LimitedTabs(Vec<AutosaveTab>);

impl<'de> Deserialize<'de> for LimitedTabs {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct TabsVisitor;
        impl<'de> serde::de::Visitor<'de> for TabsVisitor {
            type Value = LimitedTabs;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("uma lista de abas do autosave")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut tabs = Vec::new();
                while let Some(tab) = seq.next_element::<AutosaveTab>()? {
                    if tabs.len() >= MAX_AUTOSAVE_TABS {
                        return Err(serde::de::Error::custom("abas demais no autosave"));
                    }
                    tabs.push(tab);
                }
                Ok(LimitedTabs(tabs))
            }
        }
        deserializer.deserialize_seq(TabsVisitor)
    }
}

#[derive(Deserialize)]
struct AutosaveBundle {
    format: String,
    version: u32,
    #[serde(default)]
    saved_at: String,
    #[serde(default)]
    active: usize,
    tabs: LimitedTabs,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AutosaveCandidate {
    Bundle(AutosaveBundle),
    Legacy(Project),
}

/// Validated recovery data: either a multi-tab bundle or a single-tab legacy
/// autosave, normalized to the same shape.
#[derive(Clone)]
pub struct AutosaveData {
    pub path: PathBuf,
    pub saved_at: String,
    pub active: usize,
    pub diagrams: Vec<Diagram>,
}

pub fn write_autosave_bundle(
    path: &Path,
    diagrams: &[&Diagram],
    active: usize,
) -> Result<(), String> {
    if diagrams.is_empty() {
        return Err("Não há abas para guardar no autosave.".to_string());
    }
    if diagrams.len() > MAX_AUTOSAVE_TABS {
        return Err("Há abas demais para guardar no autosave.".to_string());
    }
    let bundle = AutosaveBundleRef {
        format: AUTOSAVE_FORMAT,
        version: AUTOSAVE_VERSION,
        saved_at: now_label(),
        active: active.min(diagrams.len() - 1),
        tabs: diagrams
            .iter()
            .map(|diagram| AutosaveTabRef { diagram })
            .collect(),
    };
    let text = serde_json::to_string(&bundle)
        .map_err(|e| format!("Não foi possível preparar o autosave: {e}"))?;
    if text.len() > MAX_PROJECT_BYTES {
        return Err("O autosave ficou grande demais para guardar.".to_string());
    }
    write_atomic_no_backup(path, text.as_bytes())
}

pub fn save_autosave(diagrams: &[&Diagram], active: usize) -> Result<(), String> {
    write_autosave_bundle(&autosave_bundle_path(), diagrams, active)
}

fn parse_autosave(text: &str, path: &Path) -> Option<AutosaveData> {
    match serde_json::from_str::<AutosaveCandidate>(text).ok()? {
        AutosaveCandidate::Bundle(bundle) => {
            if bundle.format != AUTOSAVE_FORMAT || bundle.version != AUTOSAVE_VERSION {
                return None;
            }
            if bundle.tabs.0.is_empty() || bundle.tabs.0.len() > MAX_AUTOSAVE_TABS {
                return None;
            }
            let mut diagrams = Vec::with_capacity(bundle.tabs.0.len());
            for mut tab in bundle.tabs.0 {
                if validate_diagram(&mut tab.diagram).is_err() {
                    return None;
                }
                diagrams.push(tab.diagram);
            }
            Some(AutosaveData {
                path: path.to_path_buf(),
                saved_at: bundle.saved_at,
                active: bundle.active.min(diagrams.len() - 1),
                diagrams,
            })
        }
        AutosaveCandidate::Legacy(mut project) => {
            if (project.format != PROJECT_FORMAT && project.format != LEGACY_PROJECT_FORMAT)
                || project.version != PROJECT_VERSION
                || validate_diagram(&mut project.diagram).is_err()
            {
                return None;
            }
            Some(AutosaveData {
                path: path.to_path_buf(),
                saved_at: project.saved_at,
                active: 0,
                diagrams: vec![project.diagram],
            })
        }
    }
}

/// Procura uma cópia de recuperação válida, primeiro o pacote multiabas e
/// depois os autosaves antigos da pasta atual e da versão anterior.
fn load_autosave_from(candidates: &[PathBuf]) -> Option<AutosaveData> {
    for path in candidates {
        let Ok(bytes) = read_bytes_limited(
            path,
            MAX_PROJECT_BYTES,
            "O arquivo de recuperação é grande demais.",
        ) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if let Some(data) = parse_autosave(&text, path) {
            return Some(data);
        }
    }
    None
}

pub fn load_autosave() -> Option<AutosaveData> {
    load_autosave_from(&[
        autosave_bundle_path(),
        autosave_path(),
        previous_autosave_path(),
        legacy_autosave_path(),
    ])
}

/// Remove as cópias de recuperação (inclusive as da versão anterior) quando
/// todos os diagramas abertos já foram salvos.
pub fn clear_autosave() {
    let _ = fs::remove_file(autosave_bundle_path());
    let _ = fs::remove_file(autosave_path());
    let _ = fs::remove_file(previous_autosave_path());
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
        let path = dir.join("compra.bpm");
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
        assert!(dir.join("compra.bpm.bak").exists());
        // open_any accepts the extension and the generic fallback.
        assert_eq!(open_any(&path).unwrap().nodes.len(), d.nodes.len());
        let generic = dir.join("sem_extensao");
        fs::copy(&path, &generic).unwrap();
        assert_eq!(open_any(&generic).unwrap().nodes.len(), d.nodes.len());

        // .gflow is still exported as the same readable project and reopens.
        let exported = dir.join("compra-exportada.gflow");
        save_project(&exported, &d).unwrap();
        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&exported).unwrap()).unwrap();
        assert_eq!(raw["format"], PROJECT_FORMAT);
        let reopened = open_any(&exported).unwrap();
        assert_eq!(reopened.nodes.len(), d.nodes.len());
        assert_eq!(reopened.flows.len(), d.flows.len());
        assert_eq!(PROJECT_EXT, "bpm");
        assert_eq!(
            autosave_path().extension().and_then(|e| e.to_str()),
            Some("bpm")
        );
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
        let new_auto = dir.join("autosave.bpm");
        let gflow_auto = dir.join("autosave.gflow");
        let old_auto = dir.join("autosave.fluxo");
        fs::write(&old_auto, serde_json::to_string(&json).unwrap()).unwrap();
        let loaded =
            load_autosave_from(&[new_auto.clone(), gflow_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(loaded.path, old_auto);
        assert_eq!(loaded.diagrams.len(), 1);
        assert_eq!(loaded.diagrams[0].name, d.name);

        // An autosave from 0.2 (.gflow) takes precedence over the 0.1 fallback.
        fs::write(&gflow_auto, serde_json::to_string(&json).unwrap()).unwrap();
        let loaded =
            load_autosave_from(&[new_auto.clone(), gflow_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(loaded.path, gflow_auto);

        let newer = serde_json::json!({
            "format": PROJECT_FORMAT,
            "version": PROJECT_VERSION,
            "saved_at": "21/12/2026 10:00",
            "diagram": &d,
        });
        fs::write(&new_auto, serde_json::to_string(&newer).unwrap()).unwrap();
        let loaded =
            load_autosave_from(&[new_auto.clone(), gflow_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(loaded.path, new_auto);
        assert_eq!(loaded.active, 0);

        // A corrupt autosave is skipped in favour of the next candidate.
        fs::write(&new_auto, "lixo").unwrap();
        let loaded = load_autosave_from(&[new_auto, gflow_auto.clone(), old_auto.clone()]).unwrap();
        assert_eq!(loaded.path, gflow_auto);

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
        assert!(
            cfg.check_updates,
            "old configs keep automatic update checks on"
        );
        assert_eq!(
            cfg.last_update_check, 0,
            "old configs have never completed an update check"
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
    fn autosave_bundle_roundtrips_every_tab_and_legacy_still_loads() {
        let dir = temp_dir("autosave-bundle");
        let mut first = crate::model::sample();
        first.name = "Aba A".into();
        let mut second = crate::model::sample();
        second.name = "Aba B".into();
        let bundle = dir.join("autosave-tabs.bpm");
        write_autosave_bundle(&bundle, &[&first, &second], 1).unwrap();
        assert!(bundle.exists());
        assert!(!dir.join("autosave-tabs.bpm.bak").exists());

        let loaded = load_autosave_from(std::slice::from_ref(&bundle)).unwrap();
        assert_eq!(loaded.path, bundle);
        assert_eq!(loaded.active, 1);
        assert!(!loaded.saved_at.is_empty());
        assert_eq!(loaded.diagrams.len(), 2);
        assert_eq!(loaded.diagrams[0].name, "Aba A");
        assert_eq!(loaded.diagrams[1].name, "Aba B");

        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&bundle).unwrap()).unwrap();

        // The reader rejects a file with too many tabs during deserialization.
        let mut oversized = value.clone();
        let repeated = oversized["tabs"][0].clone();
        let tabs = oversized["tabs"].as_array_mut().unwrap();
        while tabs.len() <= MAX_AUTOSAVE_TABS {
            tabs.push(repeated.clone());
        }
        let oversized_path = dir.join("oversized-tabs.bpm");
        fs::write(&oversized_path, serde_json::to_string(&oversized).unwrap()).unwrap();
        assert!(load_autosave_from(std::slice::from_ref(&oversized_path)).is_none());

        // A bundle with invalid geometry is rejected instead of being recovered.
        value["tabs"][0]["diagram"]["nodes"][0]["x"] = serde_json::json!(1.0e38_f64);
        let bad = dir.join("bad-tabs.bpm");
        fs::write(&bad, serde_json::to_string(&value).unwrap()).unwrap();
        assert!(load_autosave_from(std::slice::from_ref(&bad)).is_none());

        // The writer also enforces a maximum number of tabs.
        let many: Vec<Diagram> = (0..=MAX_AUTOSAVE_TABS)
            .map(|_| crate::model::sample())
            .collect();
        let refs: Vec<&Diagram> = many.iter().collect();
        assert!(write_autosave_bundle(&dir.join("many-tabs.bpm"), &refs, 0).is_err());

        // A single-tab project from an older version is still recovered as one tab.
        let legacy = dir.join("autosave.bpm");
        save_project(&legacy, &first).unwrap();
        let loaded = load_autosave_from(&[dir.join("missing.bpm"), legacy.clone()]).unwrap();
        assert_eq!(loaded.path, legacy);
        assert_eq!(loaded.diagrams.len(), 1);
        assert_eq!(loaded.diagrams[0].name, "Aba A");
        assert_eq!(loaded.active, 0);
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
        assert!(svg.contains("Valor &gt; 5 mil?"));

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
    fn jpg_and_pdf_exports_are_valid_files() {
        let dir = temp_dir("image-document");
        let image = egui::ColorImage::new([32, 24], egui::Color32::from_rgb(40, 120, 200));
        let jpg_path = dir.join("compra.jpg");
        save_jpg(&jpg_path, &image).unwrap();
        let jpg = fs::read(&jpg_path).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8]));
        assert!(jpg.ends_with(&[0xFF, 0xD9]));
        let decoded = image::load_from_memory_with_format(&jpg, image::ImageFormat::Jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (32, 24));
        let pixel = decoded.to_rgb8().get_pixel(16, 12).0;
        assert!((pixel[0] as i16 - 40).abs() < 12, "{pixel:?}");
        assert!((pixel[1] as i16 - 120).abs() < 12, "{pixel:?}");
        assert!((pixel[2] as i16 - 200).abs() < 12, "{pixel:?}");

        // Transparent pixels become white instead of turning black in JPEG.
        let clear = egui::ColorImage::new([8, 8], egui::Color32::TRANSPARENT);
        let clear_path = dir.join("transparente.jpg");
        save_jpg(&clear_path, &clear).unwrap();
        let decoded = image::load_from_memory(&fs::read(&clear_path).unwrap()).unwrap();
        let pixel = decoded.to_rgb8().get_pixel(4, 4).0;
        assert!(pixel.iter().all(|c| *c > 240), "{pixel:?}");

        assert_eq!(
            pdf_winansi("Ação — €"),
            vec![b'A', 0xE7, 0xE3, 0x6F, b' ', 0x97, b' ', 0x80]
        );
        let d = crate::model::sample();
        let pdf_path = dir.join("compra.pdf");
        export_pdf(&pdf_path, &d).unwrap();
        let pdf = fs::read(&pdf_path).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let contains = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
        assert!(contains(b"/Type /Page "));
        assert!(contains(b"/MediaBox [0 0 "));
        assert!(contains(b"/BaseFont /Helvetica "));
        assert!(contains(b"/BaseFont /Helvetica-Bold "));
        assert!(contains(b"/Encoding /WinAnsiEncoding"));
        assert!(contains(b"Solicitar"));
        assert!(contains(b"Valor > 5 mil?"));
        assert!(contains(b"Conclu"));
        assert!(contains(b"stream\n"));
        assert!(contains(b"endstream"));

        let text = String::from_utf8_lossy(&pdf);
        let startxref = text.rfind("startxref\n").unwrap() + "startxref\n".len();
        let xref_end = text[startxref..].find('\n').unwrap() + startxref;
        let xref = text[startxref..xref_end].parse::<usize>().unwrap();
        assert!(pdf[xref..].starts_with(b"xref\n"));
        let xref_text = String::from_utf8_lossy(&pdf[xref..]);
        let mut lines = xref_text.lines().skip(3);
        for object in 1..=7 {
            let line = lines.next().unwrap();
            let offset = line[..10].parse::<usize>().unwrap();
            let expected = format!("{object} 0 obj\n");
            assert!(
                pdf[offset..].starts_with(expected.as_bytes()),
                "objeto {object} fora do deslocamento {offset}"
            );
        }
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

        let native = dir.join("rotas.bpm");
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

    #[test]
    fn hostile_documents_are_bounded_and_normalized() {
        let mut d = crate::model::sample();
        d.next_id = u32::MAX;
        validate_diagram(&mut d).unwrap();
        let max_id = d
            .nodes
            .iter()
            .map(|n| n.id)
            .chain(d.flows.iter().map(|f| f.id))
            .chain(d.lanes.iter().map(|l| l.id))
            .max()
            .unwrap();
        assert_eq!(d.next_id, max_id + 1);

        let mut bad_geometry = crate::model::sample();
        bad_geometry.nodes[0].x = f32::NAN;
        assert!(validate_diagram(&mut bad_geometry).is_err());

        let mut extreme_geometry = crate::model::sample();
        extreme_geometry.nodes[0].x = 1e38;
        assert!(validate_diagram(&mut extreme_geometry).is_err());

        let mut duplicate = crate::model::sample();
        duplicate.nodes[1].id = duplicate.nodes[0].id;
        assert!(validate_diagram(&mut duplicate).is_err());

        let mut too_many = Diagram::new("Grande demais");
        for i in 0..=MAX_DIAGRAM_NODES {
            too_many.nodes.push(Node {
                id: i as u32 + 1,
                kind: NodeKind::Task,
                name: "T".into(),
                desc: String::new(),
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
                lane: None,
                fill: None,
            });
        }
        assert!(validate_diagram(&mut too_many).is_err());

        let mut too_many_points = crate::model::sample();
        if let Some(flow) = too_many_points.flows.first_mut() {
            flow.waypoints =
                vec![crate::model::RoutePoint { x: 1.0, y: 1.0 }; MAX_FLOW_WAYPOINTS + 1];
        }
        assert!(validate_diagram(&mut too_many_points).is_err());

        let dir = temp_dir("limits");
        let cfg = dir.join("config.json");
        fs::write(&cfg, vec![b' '; MAX_CONFIG_BYTES + 1]).unwrap();
        assert!(read_config_file(&cfg).is_none());

        let future = dir.join("futuro.bpm");
        let json = serde_json::json!({
            "format": PROJECT_FORMAT,
            "version": PROJECT_VERSION + 1,
            "saved_at": "",
            "diagram": crate::model::sample(),
        });
        fs::write(&future, serde_json::to_string(&json).unwrap()).unwrap();
        assert!(load_project(&future).is_err());
    }

    #[test]
    fn csv_export_neutralizes_spreadsheet_formulas_and_line_breaks() {
        let dir = temp_dir("csv-security");
        let mut d = Diagram::new("=CMD|' /C calc'!A0");
        d.add_lane();
        d.lanes[0].name = "@SUM(1,1)".into();
        let first = d.add_node(
            NodeKind::Task,
            "=HYPERLINK(\"http://evil\",\"x\")",
            10.0,
            10.0,
        );
        d.node_mut(first).unwrap().desc = " +cmd\nsegunda".into();
        let second = d.add_node(NodeKind::Task, "+2+3", 200.0, 10.0);
        d.add_flow(first, second, "=1+1").unwrap();
        let path = dir.join("malicioso.csv");
        export_csv(&path, &d).unwrap();
        let csv = fs::read_to_string(&path).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), d.nodes.len() + 1);
        assert!(
            csv.contains("\"'=HYPERLINK(\"\"http://evil\"\",\"\"x\"\")\""),
            "{csv}"
        );
        assert!(csv.contains("\"' +cmd segunda\""), "{csv}");
        assert!(csv.contains("\"'@SUM(1,1)\""), "{csv}");
        assert!(csv.contains("\"'+2+3\""), "{csv}");
        assert!(!csv.contains("\n+cmd"), "{csv}");
    }

    #[test]
    fn bpmn_import_rejects_dtd_and_sanitizes_non_finite_geometry() {
        let dir = temp_dir("bpmn-security");
        let dtd = dir.join("dtd.bpmn");
        fs::write(
            &dtd,
            r#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY a "b">]><definitions><process id="p"><task id="t" name="&a;"/></process></definitions>"#,
        )
        .unwrap();
        assert!(import_bpmn(&dtd).is_err());

        let weird = dir.join("nan.bpmn");
        fs::write(
            &weird,
            r#"<?xml version="1.0"?>
<definitions xmlns:bpmndi="urn:di" xmlns:dc="urn:dc">
  <process id="p" name="P"><task id="t" name="T" /></process>
  <bpmndi:BPMNDiagram><bpmndi:BPMNPlane><bpmndi:BPMNShape bpmnElement="t">
    <dc:Bounds x="NaN" y="1e999" width="-1" height="NaN" />
  </bpmndi:BPMNShape></bpmndi:BPMNPlane></bpmndi:BPMNDiagram>
</definitions>"#,
        )
        .unwrap();
        let d = import_bpmn(&weird).unwrap();
        let node = &d.nodes[0];
        assert!(
            node.x.is_finite()
                && node.y.is_finite()
                && node.w.is_finite()
                && node.h.is_finite()
                && node.w > 0.0
                && node.h > 0.0
        );
    }

    #[test]
    fn xml_exports_replace_illegal_control_characters() {
        let dir = temp_dir("xml-controls");
        let mut d = crate::model::sample();
        d.nodes[0].name = "Antes\u{1}Depois".into();
        d.notes = "Nota\u{0}segura".into();
        let svg = dir.join("controle.svg");
        export_svg(&svg, &d).unwrap();
        let svg_text = fs::read_to_string(&svg).unwrap();
        assert!(!svg_text.contains('\u{1}'));
        roxmltree::Document::parse(&svg_text).unwrap();
        let bpmn = dir.join("controle.bpmn");
        export_bpmn(&bpmn, &d).unwrap();
        let bpmn_text = fs::read_to_string(&bpmn).unwrap();
        assert!(!bpmn_text.contains('\u{1}'));
        roxmltree::Document::parse(&bpmn_text).unwrap();
    }

    #[test]
    fn preferences_are_written_atomically_without_predictable_temp_files() {
        let dir = temp_dir("atomic-config");
        let path = dir.join("config.json");
        let cfg = Config::default();
        write_config_to(&path, &cfg);
        write_config_to(&path, &cfg);
        assert!(path.exists());
        assert!(!dir.join("config.json.bak").exists());
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["config.json".to_string()]);
    }

    fn node_overlap_groups_for_io(pts: &[Pos2], rect: egui::Rect) -> Vec<(Pos2, Pos2)> {
        routing::node_overlap_groups(pts, rect)
    }
}
