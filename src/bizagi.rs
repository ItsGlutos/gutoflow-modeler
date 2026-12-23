// SPDX-License-Identifier: MIT
//! Import of Bizagi Modeler `.bpm` archives (XPDL 2.2 pages inside ZIP files).
//!
//! Bizagi uses the same `.bpm` extension as the native GutoFlow project, but
//! stores a ZIP archive with one nested `.diag` ZIP per page. The largest page
//! becomes an editable GutoFlow diagram; it is never a native project and is
//! therefore imported with a new destination instead of being overwritten.

use crate::io::{
    MAX_ABS_COORD, MAX_DIAGRAM_FLOWS, MAX_DIAGRAM_LANES, MAX_DIAGRAM_NODES, MAX_FLOW_WAYPOINTS,
};
use crate::model::{Diagram, Flow, Lane, Node, NodeKind};
use crate::routing;
use eframe::egui::{pos2, Pos2};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PAGES: usize = 64;
const MAX_OUTER_ENTRIES: usize = 2_048;
const MAX_INNER_ENTRIES: usize = 256;
const MAX_TOTAL_XML_BYTES: usize = 64 * 1024 * 1024;
const MAX_TOTAL_PAGES_NODES: usize = 20_000;

#[derive(Clone, Copy)]
struct Geometry {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Reads a Bizagi `.bpm` and imports its main diagram page.
pub fn import(path: &Path) -> Result<Diagram, String> {
    let bytes = crate::io::read_bytes_limited(
        path,
        MAX_FILE_BYTES,
        "O arquivo do Bizagi é grande demais para importar.",
    )?;
    import_bytes(&bytes)
}

fn import_bytes(bytes: &[u8]) -> Result<Diagram, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("O arquivo do Bizagi é grande demais para importar.".to_string());
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| format!("Este arquivo .bpm não é um pacote do Bizagi Modeler: {e}"))?;
    if archive.len() > MAX_OUTER_ENTRIES {
        return Err("O arquivo do Bizagi tem entradas demais para importar.".to_string());
    }
    let mut diag_names: Vec<(usize, String)> = Vec::new();
    for (index, name) in archive.file_names().enumerate() {
        if name.to_ascii_lowercase().ends_with(".diag") {
            if diag_names.len() >= MAX_PAGES {
                return Err("O arquivo do Bizagi tem páginas demais para importar.".to_string());
            }
            diag_names.push((index, name.to_string()));
        }
    }
    if diag_names.is_empty() {
        return Err(
            "O arquivo não parece ser um modelo do Bizagi Modeler (não há páginas .diag)."
                .to_string(),
        );
    }

    let mut best: Option<Diagram> = None;
    let mut first_error: Option<String> = None;
    let mut xml_budget = MAX_TOTAL_XML_BYTES;
    let mut total_nodes = 0usize;
    for (index, name) in diag_names {
        match read_page(&mut archive, index, &name, &mut xml_budget) {
            Ok(diagram) => {
                total_nodes = total_nodes.saturating_add(diagram.nodes.len());
                if total_nodes > MAX_TOTAL_PAGES_NODES {
                    return Err(
                        "O arquivo do Bizagi tem elementos demais para importar.".to_string()
                    );
                }
                if best
                    .as_ref()
                    .map(|current| diagram.nodes.len() >= current.nodes.len())
                    .unwrap_or(true)
                {
                    best = Some(diagram);
                }
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    let Some(mut best) = best else {
        return Err(first_error.unwrap_or_else(|| {
            "O arquivo do Bizagi não tem uma página que o GutoFlow consiga ler.".to_string()
        }));
    };
    if best.nodes.is_empty() {
        return Err("O arquivo do Bizagi não tem elementos para importar.".to_string());
    }
    if best.notes.is_empty() {
        best.notes = "Importado de um arquivo do Bizagi Modeler.".to_string();
    }
    Ok(best)
}

fn read_limit(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Não foi possível descompactar o arquivo do Bizagi: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("Uma página do arquivo do Bizagi é grande demais para importar.".to_string());
    }
    Ok(bytes)
}

fn read_page<R: Read + std::io::Seek>(
    outer: &mut ZipArchive<R>,
    index: usize,
    name: &str,
    xml_budget: &mut usize,
) -> Result<Diagram, String> {
    let size = outer
        .by_index(index)
        .map_err(|e| format!("Não foi possível ler a página «{name}» do Bizagi: {e}"))?
        .size();
    if size > MAX_ENTRY_BYTES {
        return Err(format!(
            "A página «{name}» do Bizagi é grande demais para importar."
        ));
    }
    let entry = outer
        .by_index(index)
        .map_err(|e| format!("Não foi possível ler a página «{name}» do Bizagi: {e}"))?;
    let diag = read_limit(entry, MAX_ENTRY_BYTES)?;
    let mut inner = ZipArchive::new(Cursor::new(diag))
        .map_err(|e| format!("A página «{name}» do Bizagi não pôde ser aberta: {e}"))?;
    if inner.len() > MAX_INNER_ENTRIES {
        return Err(format!(
            "A página «{name}» do Bizagi tem entradas demais para importar."
        ));
    }
    let xml_name = inner
        .file_names()
        .find(|entry| {
            entry.eq_ignore_ascii_case("Diagram.xml")
                || entry.to_ascii_lowercase().ends_with("/diagram.xml")
        })
        .map(str::to_string)
        .ok_or_else(|| format!("A página «{name}» do Bizagi não tem um Diagram.xml."))?;
    let xml_size = inner
        .by_name(&xml_name)
        .map_err(|e| format!("Não foi possível ler «{xml_name}»: {e}"))?
        .size();
    if xml_size > MAX_ENTRY_BYTES {
        return Err(format!("«{xml_name}» é grande demais para importar."));
    }
    let xml_entry = inner
        .by_name(&xml_name)
        .map_err(|e| format!("Não foi possível ler «{xml_name}»: {e}"))?;
    let xml = read_limit(xml_entry, MAX_ENTRY_BYTES)?;
    if xml.len() > *xml_budget {
        return Err("O arquivo do Bizagi tem dados demais para importar no total.".to_string());
    }
    *xml_budget -= xml.len();
    let xml = std::str::from_utf8(&xml)
        .map_err(|_| format!("«{xml_name}» não está em UTF-8 e não pôde ser lido."))?;
    parse_page(xml).map_err(|e| format!("Página «{name}» do Bizagi: {e}"))
}

fn child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn text_of(node: roxmltree::Node<'_, '_>) -> String {
    node.descendants()
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect::<Vec<_>>()
        .join("")
}

fn number(node: roxmltree::Node<'_, '_>, attr: &str) -> Option<f32> {
    node.attribute(attr)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(-MAX_ABS_COORD, MAX_ABS_COORD))
}

fn geometry(node: roxmltree::Node<'_, '_>) -> Option<Geometry> {
    let infos = child(node, "NodeGraphicsInfos")?;
    let info = child(infos, "NodeGraphicsInfo")?;
    let coordinates = child(info, "Coordinates")?;
    Some(Geometry {
        x: number(coordinates, "XCoordinate")?,
        y: number(coordinates, "YCoordinate")?,
        w: number(info, "Width").unwrap_or(0.0),
        h: number(info, "Height").unwrap_or(0.0),
    })
}

fn count_activities(process: roxmltree::Node<'_, '_>) -> usize {
    child(process, "Activities")
        .map(|activities| {
            activities
                .children()
                .filter(|c| c.is_element() && c.tag_name().name() == "Activity")
                .count()
        })
        .unwrap_or(0)
}

fn parse_page(xml: &str) -> Result<Diagram, String> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: 200_000,
    };
    let doc = roxmltree::Document::parse_with_options(xml, options)
        .map_err(|e| format!("o Diagram.xml não é um XML válido ({e})."))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Package" {
        return Err("o Diagram.xml não é um pacote XPDL do Bizagi Modeler.".to_string());
    }

    let processes = child(root, "WorkflowProcesses");
    let mut best_process: Option<(usize, roxmltree::Node<'_, '_>)> = None;
    if let Some(processes) = processes {
        for process in processes
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "WorkflowProcess")
        {
            let count = count_activities(process);
            if count > 0 && best_process.map(|(n, _)| count > n).unwrap_or(true) {
                best_process = Some((count, process));
            }
        }
    }
    let Some((_, process)) = best_process else {
        return Err("não encontramos um processo com elementos.".to_string());
    };
    let process_id = process.attribute("Id").unwrap_or("");
    let process_name = process.attribute("Name").unwrap_or("").trim();
    let package_name = root.attribute("Name").unwrap_or("").trim();
    let name = if !package_name.is_empty() {
        package_name
    } else if !process_name.is_empty() {
        process_name
    } else {
        "Processo importado do Bizagi"
    };
    let mut d = Diagram::new(name);

    if let Some(header) = child(root, "RedefinableHeader") {
        if let Some(author) = child(header, "Author") {
            d.author = text_of(author).trim().to_string();
        }
    }
    if let Some(header) = child(root, "PackageHeader") {
        for tag in ["Documentation", "Description"] {
            if let Some(description) = child(header, tag) {
                let plain = html_to_text(&text_of(description));
                if !plain.is_empty() {
                    d.notes = plain;
                    break;
                }
            }
        }
    }

    let pool = child(root, "Pools").and_then(|pools| {
        pools
            .children()
            .find(|c| {
                c.is_element()
                    && c.tag_name().name() == "Pool"
                    && c.attribute("Process") == Some(process_id)
            })
            .or_else(|| {
                pools
                    .children()
                    .find(|c| c.is_element() && c.tag_name().name() == "Pool")
            })
    });

    let mut raw_lanes: Vec<(String, Geometry)> = Vec::new();
    if let Some(lanes) = pool.and_then(|p| child(p, "Lanes")) {
        for lane in lanes
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "Lane")
        {
            if raw_lanes.len() >= MAX_DIAGRAM_LANES {
                return Err("o processo tem raias demais para importar.".to_string());
            }
            raw_lanes.push((
                lane.attribute("Name").unwrap_or("Raia").to_string(),
                geometry(lane).unwrap_or(Geometry {
                    x: 0.0,
                    y: 0.0,
                    w: 0.0,
                    h: 0.0,
                }),
            ));
        }
    }
    if raw_lanes.is_empty() {
        for lane in process
            .descendants()
            .filter(|c| c.tag_name().name() == "Lane")
        {
            if raw_lanes.len() >= MAX_DIAGRAM_LANES {
                return Err("o processo tem raias demais para importar.".to_string());
            }
            raw_lanes.push((
                lane.attribute("Name").unwrap_or("Raia").to_string(),
                geometry(lane).unwrap_or(Geometry {
                    x: 0.0,
                    y: 0.0,
                    w: 0.0,
                    h: 0.0,
                }),
            ));
        }
    }
    raw_lanes.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    let origin_x = raw_lanes
        .iter()
        .map(|(_, g)| g.x)
        .fold(f32::INFINITY, f32::min);
    let origin_x = if origin_x.is_finite() { origin_x } else { 0.0 };
    let origin_y = raw_lanes
        .iter()
        .map(|(_, g)| g.y)
        .fold(f32::INFINITY, f32::min);
    let origin_y = if origin_y.is_finite() { origin_y } else { 0.0 };
    let mut cursor_y = 0.0f32;
    let mut lane_width = 0.0f32;
    for (lane_name, g) in raw_lanes {
        let height = if g.h > 40.0 { g.h } else { 200.0 };
        let lane_id = d.alloc_id();
        d.lanes.push(Lane {
            id: lane_id,
            name: lane_name,
            y: cursor_y,
            h: height,
        });
        cursor_y += height;
        lane_width = lane_width.max(g.w + g.x - origin_x);
    }

    let mut map: HashMap<String, u32> = HashMap::new();
    if let Some(activities) = child(process, "Activities") {
        for activity in activities
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "Activity")
        {
            let Some(xml_id) = activity.attribute("Id") else {
                continue;
            };
            if d.nodes.len() >= MAX_DIAGRAM_NODES {
                return Err("o processo tem elementos demais para importar.".to_string());
            }
            let kind = activity_kind(activity);
            let default = kind.default_size();
            let g = geometry(activity).unwrap_or(Geometry {
                x: 80.0,
                y: 60.0,
                w: default.x,
                h: default.y,
            });
            let id = d.alloc_id();
            map.insert(xml_id.to_string(), id);
            d.nodes.push(Node {
                id,
                kind,
                name: activity.attribute("Name").unwrap_or("").to_string(),
                desc: activity_description(activity),
                x: g.x - origin_x,
                y: g.y - origin_y,
                w: if g.w > 4.0 { g.w } else { default.x },
                h: if g.h > 4.0 { g.h } else { default.y },
                lane: None,
                fill: None,
            });
        }
    }

    if let Some(artifacts) = child(root, "Artifacts") {
        for artifact in artifacts
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "Artifact")
        {
            if artifact.attribute("ArtifactType") != Some("Annotation")
                && artifact.attribute("TextAnnotation").is_none()
            {
                continue;
            }
            let default = NodeKind::TextNote.default_size();
            let g = geometry(artifact).unwrap_or(Geometry {
                x: 80.0,
                y: 60.0,
                w: default.x,
                h: default.y,
            });
            let mut name = artifact
                .attribute("TextAnnotation")
                .unwrap_or("")
                .to_string();
            if name.trim().is_empty() {
                if let Some(text) = child(artifact, "TextAnnotation") {
                    name = text_of(text);
                }
            }
            if name.trim().is_empty() {
                name = artifact.attribute("Name").unwrap_or("").to_string();
            }
            if d.nodes.len() >= MAX_DIAGRAM_NODES {
                return Err("o processo tem elementos demais para importar.".to_string());
            }
            let id = d.alloc_id();
            d.nodes.push(Node {
                id,
                kind: NodeKind::TextNote,
                name,
                desc: child(artifact, "Documentation")
                    .map(|n| html_to_text(&text_of(n)))
                    .unwrap_or_default(),
                x: g.x - origin_x,
                y: g.y - origin_y,
                w: if g.w > 4.0 { g.w } else { default.x },
                h: if g.h > 4.0 { g.h } else { default.y },
                lane: None,
                fill: None,
            });
        }
    }

    if d.nodes.is_empty() {
        return Err("o processo não tem elementos para importar.".to_string());
    }

    if d.lanes.is_empty() {
        let bottom = d.nodes.iter().map(|n| n.y + n.h).fold(200.0f32, f32::max) + 80.0;
        let pool_width = pool
            .and_then(geometry)
            .map(|g| g.w + g.x - origin_x)
            .unwrap_or(0.0);
        let lane_id = d.alloc_id();
        d.lanes.push(Lane {
            id: lane_id,
            name: "Processo".to_string(),
            y: 0.0,
            h: bottom,
        });
        lane_width = lane_width.max(pool_width);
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
    lane_width = lane_width.max(right + 80.0);
    d.lane_width = Some(lane_width.max(crate::model::LANE_WIDTH));

    if let Some(transitions) = child(process, "Transitions") {
        for transition in transitions
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "Transition")
        {
            let (Some(from_xml), Some(to_xml)) =
                (transition.attribute("From"), transition.attribute("To"))
            else {
                continue;
            };
            let (Some(&from), Some(&to)) = (map.get(from_xml), map.get(to_xml)) else {
                continue;
            };
            if d.flows.len() >= MAX_DIAGRAM_FLOWS {
                return Err("o processo tem conexões demais para importar.".to_string());
            }
            let mut flow = Flow::new(
                d.alloc_id(),
                from,
                to,
                transition.attribute("Name").unwrap_or(""),
            );
            let points = connector_points(transition, origin_x, origin_y);
            if points.len() >= 2 {
                if let (Some(ar), Some(br)) =
                    (d.node(from).map(|n| n.rect()), d.node(to).map(|n| n.rect()))
                {
                    let simplified = routing::simplify(&points);
                    routing::assign_route(&mut flow, &simplified, ar, br);
                }
            }
            d.flows.push(flow);
        }
    }

    crate::io::validate_diagram(&mut d)?;
    Ok(d)
}

fn connector_points(
    transition: roxmltree::Node<'_, '_>,
    origin_x: f32,
    origin_y: f32,
) -> Vec<Pos2> {
    let Some(infos) = child(transition, "ConnectorGraphicsInfos") else {
        return Vec::new();
    };
    for info in infos
        .children()
        .filter(|c| c.is_element() && c.tag_name().name() == "ConnectorGraphicsInfo")
    {
        let points: Vec<Pos2> = info
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "Coordinates")
            .take(MAX_FLOW_WAYPOINTS)
            .filter_map(|c| {
                Some(pos2(
                    number(c, "XCoordinate")? - origin_x,
                    number(c, "YCoordinate")? - origin_y,
                ))
            })
            .collect();
        if points.len() >= 2 {
            return points;
        }
    }
    Vec::new()
}

fn activity_kind(activity: roxmltree::Node<'_, '_>) -> NodeKind {
    if let Some(event) = child(activity, "Event") {
        if let Some(kind) = event.children().find_map(|c| match c.tag_name().name() {
            "StartEvent" => Some(NodeKind::StartEvent),
            "EndEvent" => Some(NodeKind::EndEvent),
            "IntermediateEvent" => Some(NodeKind::IntermediateEvent),
            _ => None,
        }) {
            return kind;
        }
    }
    if let Some(route) = child(activity, "Route") {
        let gateway_type = route
            .attribute("GatewayType")
            .unwrap_or("")
            .to_ascii_lowercase();
        return match gateway_type.as_str() {
            "parallel" => NodeKind::ParallelGateway,
            "inclusive" => NodeKind::InclusiveGateway,
            _ => NodeKind::ExclusiveGateway,
        };
    }
    if let Some(implementation) = child(activity, "Implementation") {
        if child(implementation, "SubFlow").is_some()
            || child(implementation, "BlockActivity").is_some()
        {
            return NodeKind::SubProcess;
        }
    }
    NodeKind::Task
}

fn activity_description(activity: roxmltree::Node<'_, '_>) -> String {
    for tag in ["Description", "Documentation"] {
        if let Some(node) = child(activity, tag) {
            let text = html_to_text(&text_of(node));
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

/// Bizagi keeps rich text as escaped HTML in `Description`/`Documentation`.
/// GutoFlow's description field is plain text, so tags become line breaks and
/// entities are decoded without pulling in an HTML parser.
fn html_to_text(html: &str) -> String {
    let mut raw = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                for c in chars.by_ref() {
                    if c == '>' {
                        break;
                    }
                    tag.push(c);
                }
                let tag = tag
                    .trim()
                    .trim_start_matches('/')
                    .trim_end_matches('/')
                    .to_ascii_lowercase();
                let name = tag.split_whitespace().next().unwrap_or("");
                let block = matches!(
                    name,
                    "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "br"
                );
                if block && !raw.ends_with('\n') {
                    raw.push('\n');
                }
            }
            '&' => {
                let mut entity = String::new();
                let mut consumed = false;
                while entity.len() < 12 {
                    if let Some(&next) = chars.peek() {
                        if next == ';' {
                            chars.next();
                            consumed = true;
                            break;
                        }
                        if !(next.is_ascii_alphanumeric() || next == '#') {
                            break;
                        }
                        entity.push(chars.next().unwrap_or(' '));
                    } else {
                        break;
                    }
                }
                let decoded = if consumed {
                    decode_entity(&entity)
                } else {
                    None
                };
                if let Some(value) = decoded {
                    raw.push(value);
                } else {
                    raw.push('&');
                    raw.push_str(&entity);
                    if consumed {
                        raw.push(';');
                    }
                }
            }
            '\r' => {}
            c => raw.push(c),
        }
    }
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let cleaned: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            if lines.last().map(|l| !l.is_empty()).unwrap_or(false) {
                lines.push(String::new());
            }
        } else {
            lines.push(cleaned);
        }
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    const PAGE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://www.wfmc.org/2009/XPDL2.2" Id="pkg" Name="Frete Teste" OnlyOneProcess="false">
  <PackageHeader>
    <XPDLVersion>2.2</XPDLVersion>
    <Vendor>Bizagi Process Modeler.</Vendor>
    <Documentation>&lt;p&gt;Validação &lt;b&gt;geral&lt;/b&gt; do frete.&lt;/p&gt;</Documentation>
  </PackageHeader>
  <RedefinableHeader><Author>Equipe de Testes</Author></RedefinableHeader>
  <Pools>
    <Pool Id="pool" Name="Frete Teste" Process="principal" BoundaryVisible="true">
      <Lanes>
        <Lane Id="l1" Name="Transportadora">
          <NodeGraphicsInfos><NodeGraphicsInfo Width="2000" Height="240"><Coordinates XCoordinate="10" YCoordinate="0" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Lane>
        <Lane Id="l2" Name="Custos">
          <NodeGraphicsInfos><NodeGraphicsInfo Width="2000" Height="260"><Coordinates XCoordinate="10" YCoordinate="240" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Lane>
      </Lanes>
    </Pool>
  </Pools>
  <Artifacts>
    <Artifact Id="a1" ArtifactType="Annotation" TextAnnotation="Conferir os anexos">
      <NodeGraphicsInfos><NodeGraphicsInfo Width="160" Height="60"><Coordinates XCoordinate="520" YCoordinate="160" /></NodeGraphicsInfo></NodeGraphicsInfos>
    </Artifact>
  </Artifacts>
  <WorkflowProcesses>
    <WorkflowProcess Id="vazio" Name="Main Process" />
    <WorkflowProcess Id="principal" Name="Frete Teste">
      <Activities>
        <Activity Id="s1" Name="Início">
          <Description>&lt;p&gt;Começa &lt;b&gt;aqui&lt;/b&gt; &amp;amp; segue.&lt;/p&gt;</Description>
          <Event><StartEvent Trigger="None" /></Event>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="36" Height="36"><Coordinates XCoordinate="60" YCoordinate="80" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="t1" Name="Analisar">
          <Implementation><Task /></Implementation>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="150" Height="70"><Coordinates XCoordinate="220" YCoordinate="63" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="g1" Name="Tudo certo?">
          <Route />
          <NodeGraphicsInfos><NodeGraphicsInfo Width="50" Height="50"><Coordinates XCoordinate="500" YCoordinate="75" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="g2" Name="Seguir em paralelo">
          <Route GatewayType="Parallel" />
          <NodeGraphicsInfos><NodeGraphicsInfo Width="40" Height="40"><Coordinates XCoordinate="650" YCoordinate="80" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="t2" Name="Caminho A">
          <Implementation><Task /></Implementation>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="140" Height="60"><Coordinates XCoordinate="850" YCoordinate="30" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="t3" Name="Caminho B">
          <Implementation><Task /></Implementation>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="140" Height="60"><Coordinates XCoordinate="850" YCoordinate="280" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="sub" Name="Detalhar documentos">
          <Implementation><SubFlow Id="subprocesso" /></Implementation>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="120" Height="60"><Coordinates XCoordinate="1100" YCoordinate="190" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
        <Activity Id="e1" Name="Fim">
          <Event><EndEvent Result="None" /></Event>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="36" Height="36"><Coordinates XCoordinate="1100" YCoordinate="92" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>
      </Activities>
      <Transitions>
        <Transition Id="f1" From="s1" To="t1" />
        <Transition Id="f2" From="t1" To="g1" Name="Analisar" />
        <Transition Id="f3" From="g1" To="g2">
          <ConnectorGraphicsInfos><ConnectorGraphicsInfo><Coordinates XCoordinate="550" YCoordinate="100" /><Coordinates XCoordinate="650" YCoordinate="100" /></ConnectorGraphicsInfo></ConnectorGraphicsInfos>
        </Transition>
        <Transition Id="f4" From="g1" To="t3" Name="Não">
          <ConnectorGraphicsInfos><ConnectorGraphicsInfo><Coordinates XCoordinate="525" YCoordinate="125" /><Coordinates XCoordinate="525" YCoordinate="280" /><Coordinates XCoordinate="730" YCoordinate="280" /><Coordinates XCoordinate="730" YCoordinate="310" /><Coordinates XCoordinate="850" YCoordinate="310" /></ConnectorGraphicsInfo></ConnectorGraphicsInfos>
        </Transition>
        <Transition Id="f5" From="g2" To="t2" />
        <Transition Id="f6" From="g2" To="t3" Name="Sim" />
        <Transition Id="f7" From="t2" To="e1" />
        <Transition Id="f8" From="t3" To="sub" />
      </Transitions>
    </WorkflowProcess>
  </WorkflowProcesses>
</Package>"#;

    fn archive_with_pages(pages: &[&str]) -> Vec<u8> {
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut outer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (index, page) in pages.iter().enumerate() {
            let mut inner = zip::ZipWriter::new(Cursor::new(Vec::new()));
            inner.start_file("Diagram.xml", options).unwrap();
            inner.write_all(page.as_bytes()).unwrap();
            let inner = inner.finish().unwrap().into_inner();
            outer
                .start_file(format!("pagina-{index}.diag"), options)
                .unwrap();
            outer.write_all(&inner).unwrap();
        }
        outer.finish().unwrap().into_inner()
    }

    #[test]
    fn imports_xpdl_structure_positions_and_routes() {
        let d = import_bytes(&archive_with_pages(&[PAGE])).unwrap();
        assert_eq!(d.name, "Frete Teste");
        assert_eq!(d.author, "Equipe de Testes");
        assert_eq!(d.notes, "Validação geral do frete.");
        assert_eq!(d.lanes.len(), 2);
        assert_eq!(d.lanes[0].name, "Transportadora");
        assert_eq!(d.lanes[1].name, "Custos");
        assert_eq!(d.lanes[0].y, 0.0);
        assert_eq!(d.lanes[1].y, 240.0);
        assert_eq!(d.lane_width(), 2000.0);

        let by_name = |name: &str| d.nodes.iter().find(|n| n.name == name).unwrap();
        let start = by_name("Início");
        assert_eq!(start.kind, NodeKind::StartEvent);
        assert_eq!(start.desc, "Começa aqui & segue.");
        // Coordinates are rebased on the left edge of the lane header.
        assert_eq!(
            (start.x, start.y, start.w, start.h),
            (50.0, 80.0, 36.0, 36.0)
        );
        assert_eq!(start.lane, Some(d.lanes[0].id));
        assert_eq!(by_name("Tudo certo?").kind, NodeKind::ExclusiveGateway);
        assert_eq!(
            by_name("Seguir em paralelo").kind,
            NodeKind::ParallelGateway
        );
        assert_eq!(by_name("Detalhar documentos").kind, NodeKind::SubProcess);
        assert_eq!(by_name("Caminho B").lane, Some(d.lanes[1].id));
        let note = by_name("Conferir os anexos");
        assert_eq!(note.kind, NodeKind::TextNote);
        assert_eq!(
            (note.x, note.y, note.w, note.h),
            (510.0, 160.0, 160.0, 60.0)
        );
        assert_eq!(note.lane, Some(d.lanes[0].id));
        assert_eq!(d.nodes.len(), 9);
        assert_eq!(d.flows.len(), 8);
        let nao = d.flows.iter().find(|f| f.label == "Não").unwrap();
        assert_eq!(d.node(nao.from).unwrap().name, "Tudo certo?");
        assert_eq!(d.node(nao.to).unwrap().name, "Caminho B");
        assert!(nao.is_custom_route());
        assert!(!nao.waypoints.is_empty());
        assert_eq!(nao.from_port, Some(crate::model::Port::Bottom));
        assert_eq!(nao.waypoints[0].x, 515.0);
        let straight = d.flows.iter().find(|f| f.label == "Sim").unwrap();
        assert_eq!(d.node(straight.from).unwrap().name, "Seguir em paralelo");
        assert_eq!(d.node(straight.to).unwrap().name, "Caminho B");
        let straight_pts = d.flow_points(straight);
        assert!(straight_pts.len() >= 2, "{straight_pts:?}");
        assert!((straight_pts[0].x - 680.0).abs() < 0.01);
        assert!((straight_pts.last().unwrap().x - 840.0).abs() < 0.01);
    }

    #[test]
    fn chooses_the_page_with_the_most_elements_and_rejects_junk() {
        let tiny = PAGE.replace("Frete Teste", "Página vazia").replace(
            r#"<Activity Id="t2" Name="Caminho A">
          <Implementation><Task /></Implementation>
          <NodeGraphicsInfos><NodeGraphicsInfo Width="140" Height="60"><Coordinates XCoordinate="850" YCoordinate="30" /></NodeGraphicsInfo></NodeGraphicsInfos>
        </Activity>"#,
            "",
        );
        let d = import_bytes(&archive_with_pages(&[tiny.as_str(), PAGE])).unwrap();
        assert_eq!(d.name, "Frete Teste");
        assert_eq!(d.nodes.len(), 9);
        assert!(import_bytes(b"PK\x03\x04isto-nao-e-um-zip").is_err());
        assert!(import_bytes(b"isto nao e zip").is_err());
        assert!(import_bytes(&archive_with_pages(&["<Package />"])).is_err());
    }

    #[test]
    fn html_descriptions_become_plain_text() {
        assert_eq!(
            html_to_text("<p>Um</p><p>Dois &amp; três<br/>Quatro</p>"),
            "Um\nDois & três\nQuatro"
        );
        assert_eq!(html_to_text("Sem HTML"), "Sem HTML");
    }

    #[test]
    fn shared_bpm_extension_is_resolved_by_content_and_wide_lanes_survive_saving() {
        let dir = std::env::temp_dir().join(format!(
            "gutoflow-modeler-tests-bizagi-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bizagi = dir.join("frete.bpm");
        std::fs::write(&bizagi, archive_with_pages(&[PAGE])).unwrap();
        let (diagram, source) = crate::io::open_any_kind(&bizagi).unwrap();
        assert_eq!(source, crate::io::SourceKind::Bizagi);
        assert_eq!(diagram.nodes.len(), 9);
        assert_eq!(diagram.lane_width(), 2000.0);
        assert_eq!(diagram.lanes[1].h, 260.0);

        // Saving as a native project keeps the wider lane span and reads it back.
        let native = dir.join("editado.bpm");
        crate::io::save_project(&native, &diagram).unwrap();
        let (back, source) = crate::io::open_any_kind(&native).unwrap();
        assert_eq!(source, crate::io::SourceKind::Native);
        assert_eq!(back.lane_width(), 2000.0);
        assert_eq!(back.nodes.len(), 9);
        assert_eq!(back.flows.len(), 8);
        let svg = dir.join("editado.svg");
        crate::io::export_svg(&svg, &diagram).unwrap();
        let svg_text = std::fs::read_to_string(&svg).unwrap();
        assert!(
            svg_text.contains("width=\"2000\""),
            "the wide lane must reach the SVG export"
        );

        // BPMN interchange also keeps the lane width on the way back.
        let bpmn = dir.join("editado.bpmn");
        crate::io::export_bpmn(&bpmn, &diagram).unwrap();
        let from_bpmn = crate::io::open_any(&bpmn).unwrap();
        assert_eq!(from_bpmn.lane_width(), 2000.0);
        assert_eq!(from_bpmn.nodes.len(), diagram.nodes.len());
    }

    #[test]
    fn rejects_excessive_inner_entries_and_dtd() {
        let options = SimpleFileOptions::default();
        let mut inner = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..=MAX_INNER_ENTRIES {
            inner
                .start_file(format!("ruido-{index}.txt"), options)
                .unwrap();
        }
        let inner = inner.finish().unwrap().into_inner();
        let mut outer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        outer.start_file("pagina.diag", options).unwrap();
        outer.write_all(&inner).unwrap();
        let bytes = outer.finish().unwrap().into_inner();
        assert!(import_bytes(&bytes).is_err());
        assert!(parse_page(r#"<!DOCTYPE Package><Package />"#).is_err());
    }
}
