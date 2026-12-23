// SPDX-License-Identifier: MIT
//! Diagram model: nodes, flows, lanes and the operations the editor needs.

use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub type Id = u32;

pub const LANE_WIDTH: f32 = 1200.0;

/// Side of an element's bounding box used by a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Port {
    Top,
    Right,
    Bottom,
    Left,
}

impl Port {
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];

    pub fn normal(self) -> Vec2 {
        match self {
            Self::Top => vec2(0.0, -1.0),
            Self::Right => vec2(1.0, 0.0),
            Self::Bottom => vec2(0.0, 1.0),
            Self::Left => vec2(-1.0, 0.0),
        }
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    pub fn point(self, rect: Rect) -> Pos2 {
        let c = rect.center();
        match self {
            Self::Top => pos2(c.x, rect.top()),
            Self::Right => pos2(rect.right(), c.y),
            Self::Bottom => pos2(c.x, rect.bottom()),
            Self::Left => pos2(rect.left(), c.y),
        }
    }
}

/// A persisted interior bend of a manually adjusted or precision-routed arrow.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoutePoint {
    pub x: f32,
    pub y: f32,
}

impl RoutePoint {
    pub fn from_pos(p: Pos2) -> Self {
        Self { x: p.x, y: p.y }
    }

    pub fn pos(self) -> Pos2 {
        pos2(self.x, self.y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum NodeKind {
    StartEvent,
    EndEvent,
    IntermediateEvent,
    Task,
    UserTask,
    ServiceTask,
    ScriptTask,
    SubProcess,
    ExclusiveGateway,
    ParallelGateway,
    InclusiveGateway,
    TextNote,
}

impl NodeKind {
    pub const ALL: [Self; 12] = [
        Self::StartEvent,
        Self::EndEvent,
        Self::IntermediateEvent,
        Self::Task,
        Self::UserTask,
        Self::ServiceTask,
        Self::ScriptTask,
        Self::SubProcess,
        Self::ExclusiveGateway,
        Self::ParallelGateway,
        Self::InclusiveGateway,
        Self::TextNote,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StartEvent => "Evento de início",
            Self::EndEvent => "Evento de fim",
            Self::IntermediateEvent => "Evento intermediário",
            Self::Task => "Tarefa",
            Self::UserTask => "Tarefa de usuário",
            Self::ServiceTask => "Tarefa de serviço",
            Self::ScriptTask => "Tarefa de script",
            Self::SubProcess => "Subprocesso",
            Self::ExclusiveGateway => "Decisão exclusiva",
            Self::ParallelGateway => "Divisão paralela",
            Self::InclusiveGateway => "Decisão inclusiva",
            Self::TextNote => "Nota de texto",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::StartEvent => "Início",
            Self::EndEvent => "Fim",
            Self::IntermediateEvent => "Intermediário",
            Self::Task => "Tarefa",
            Self::UserTask => "Usuário",
            Self::ServiceTask => "Serviço",
            Self::ScriptTask => "Script",
            Self::SubProcess => "Subprocesso",
            Self::ExclusiveGateway => "Exclusiva",
            Self::ParallelGateway => "Paralela",
            Self::InclusiveGateway => "Inclusiva",
            Self::TextNote => "Nota",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::StartEvent => "Onde o processo começa",
            Self::EndEvent => "Onde o processo termina",
            Self::IntermediateEvent => "Um acontecimento no meio do fluxo",
            Self::Task => "Um trabalho genérico",
            Self::UserTask => "Trabalho feito por uma pessoa",
            Self::ServiceTask => "Trabalho automático ou de um sistema",
            Self::ScriptTask => "Etapa executada por um script",
            Self::SubProcess => "Um processo dentro do processo",
            Self::ExclusiveGateway => "Um caminho ou outro (sim/não)",
            Self::ParallelGateway => "Vários caminhos ao mesmo tempo",
            Self::InclusiveGateway => "Um ou mais caminhos",
            Self::TextNote => "Uma anotação livre no diagrama",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::StartEvent | Self::EndEvent | Self::IntermediateEvent => "Eventos",
            Self::Task
            | Self::UserTask
            | Self::ServiceTask
            | Self::ScriptTask
            | Self::SubProcess => "Atividades",
            Self::ExclusiveGateway | Self::ParallelGateway | Self::InclusiveGateway => "Decisões",
            Self::TextNote => "Anotações",
        }
    }

    pub fn is_event(self) -> bool {
        matches!(
            self,
            Self::StartEvent | Self::EndEvent | Self::IntermediateEvent
        )
    }

    pub fn is_gateway(self) -> bool {
        matches!(
            self,
            Self::ExclusiveGateway | Self::ParallelGateway | Self::InclusiveGateway
        )
    }

    pub fn default_size(self) -> Vec2 {
        match self {
            Self::StartEvent | Self::EndEvent | Self::IntermediateEvent => vec2(48.0, 48.0),
            Self::ExclusiveGateway | Self::ParallelGateway | Self::InclusiveGateway => {
                vec2(62.0, 62.0)
            }
            Self::TextNote => vec2(220.0, 64.0),
            _ => vec2(168.0, 74.0),
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::StartEvent => Color32::from_rgb(70, 190, 120),
            Self::EndEvent => Color32::from_rgb(235, 96, 96),
            Self::IntermediateEvent => Color32::from_rgb(226, 175, 68),
            Self::Task => Color32::from_rgb(105, 150, 235),
            Self::UserTask => Color32::from_rgb(88, 166, 255),
            Self::ServiceTask => Color32::from_rgb(166, 128, 240),
            Self::ScriptTask => Color32::from_rgb(70, 190, 200),
            Self::SubProcess => Color32::from_rgb(120, 160, 240),
            Self::ExclusiveGateway => Color32::from_rgb(226, 175, 68),
            Self::ParallelGateway => Color32::from_rgb(166, 128, 240),
            Self::InclusiveGateway => Color32::from_rgb(70, 190, 200),
            Self::TextNote => Color32::from_rgb(150, 160, 178),
        }
    }

    pub fn bpmn_tag(self) -> &'static str {
        match self {
            Self::StartEvent => "startEvent",
            Self::EndEvent => "endEvent",
            Self::IntermediateEvent => "intermediateThrowEvent",
            Self::Task => "task",
            Self::UserTask => "userTask",
            Self::ServiceTask => "serviceTask",
            Self::ScriptTask => "scriptTask",
            Self::SubProcess => "subProcess",
            Self::ExclusiveGateway => "exclusiveGateway",
            Self::ParallelGateway => "parallelGateway",
            Self::InclusiveGateway => "inclusiveGateway",
            Self::TextNote => "textAnnotation",
        }
    }

    pub fn bpmn_prefix(self) -> &'static str {
        match self {
            Self::StartEvent => "StartEvent",
            Self::EndEvent => "EndEvent",
            Self::IntermediateEvent => "Event",
            Self::Task => "Task",
            Self::UserTask => "UserTask",
            Self::ServiceTask => "ServiceTask",
            Self::ScriptTask => "ScriptTask",
            Self::SubProcess => "SubProcess",
            Self::ExclusiveGateway => "Gateway",
            Self::ParallelGateway => "Gateway",
            Self::InclusiveGateway => "Gateway",
            Self::TextNote => "Note",
        }
    }

    pub fn from_bpmn_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "startEvent" => Self::StartEvent,
            "endEvent" => Self::EndEvent,
            "intermediateThrowEvent" | "intermediateCatchEvent" => Self::IntermediateEvent,
            "userTask" => Self::UserTask,
            "serviceTask" => Self::ServiceTask,
            "scriptTask" => Self::ScriptTask,
            "subProcess" => Self::SubProcess,
            "exclusiveGateway" => Self::ExclusiveGateway,
            "parallelGateway" => Self::ParallelGateway,
            "inclusiveGateway" => Self::InclusiveGateway,
            "textAnnotation" => Self::TextNote,
            "task" | "manualTask" | "businessRuleTask" | "sendTask" | "receiveTask" => Self::Task,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: Id,
    pub kind: NodeKind,
    pub name: String,
    pub desc: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub lane: Option<Id>,
    pub fill: Option<[u8; 3]>,
}

impl Node {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, self.h))
    }

    pub fn center(&self) -> Pos2 {
        self.rect().center()
    }

    pub fn set_center(&mut self, c: Pos2) {
        self.x = c.x - self.w * 0.5;
        self.y = c.y - self.h * 0.5;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flow {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    pub label: String,
    /// Explicit source side. `None` keeps the classic automatic port choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_port: Option<Port>,
    /// Explicit target side. `None` keeps the classic automatic port choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_port: Option<Port>,
    /// Interior bend points of an adjusted or precision-routed arrow.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waypoints: Vec<RoutePoint>,
}

impl Flow {
    pub fn new(id: Id, from: Id, to: Id, label: &str) -> Self {
        Self {
            id,
            from,
            to,
            label: label.to_string(),
            from_port: None,
            to_port: None,
            waypoints: Vec::new(),
        }
    }

    pub fn waypoint_positions(&self) -> Vec<Pos2> {
        self.waypoints.iter().map(|p| p.pos()).collect()
    }

    pub fn is_custom_route(&self) -> bool {
        self.from_port.is_some() || self.to_port.is_some() || !self.waypoints.is_empty()
    }

    pub fn clear_route(&mut self) {
        self.from_port = None;
        self.to_port = None;
        self.waypoints.clear();
    }

    pub fn set_route(&mut self, plan: &crate::routing::RoutePlan) {
        self.from_port = Some(plan.from_port);
        self.to_port = Some(plan.to_port);
        self.waypoints = plan
            .waypoints
            .iter()
            .copied()
            .map(RoutePoint::from_pos)
            .collect();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lane {
    pub id: Id,
    pub name: String,
    pub y: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagram {
    pub name: String,
    pub author: String,
    pub notes: String,
    pub nodes: Vec<Node>,
    pub flows: Vec<Flow>,
    pub lanes: Vec<Lane>,
    /// Width of the horizontal swimlanes. Older projects and new local
    /// diagrams use the classic fixed width; imported Bizagi processes can be
    /// much wider and keep their original x coordinates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_width: Option<f32>,
    pub next_id: Id,
}

impl Diagram {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            author: String::new(),
            notes: String::new(),
            nodes: Vec::new(),
            flows: Vec::new(),
            lanes: Vec::new(),
            lane_width: None,
            next_id: 1,
        }
    }

    /// Horizontal span of the lanes in world coordinates.
    pub fn lane_width(&self) -> f32 {
        self.lane_width
            .filter(|w| w.is_finite())
            .map(|w| w.clamp(LANE_WIDTH, 100_000.0))
            .unwrap_or(LANE_WIDTH)
    }

    pub fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        // Loaded documents are normalized so `next_id` is always free, but keep
        // allocation panic-free even if a future caller builds an extreme ID.
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: Id) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn flow(&self, id: Id) -> Option<&Flow> {
        self.flows.iter().find(|f| f.id == id)
    }

    pub fn flow_mut(&mut self, id: Id) -> Option<&mut Flow> {
        self.flows.iter_mut().find(|f| f.id == id)
    }

    pub fn add_node(&mut self, kind: NodeKind, name: &str, x: f32, y: f32) -> Id {
        let id = self.alloc_id();
        let size = kind.default_size();
        let lane = self.lane_at(y + size.y * 0.5).map(|l| l.id);
        self.nodes.push(Node {
            id,
            kind,
            name: name.to_string(),
            desc: String::new(),
            x,
            y,
            w: size.x,
            h: size.y,
            lane,
            fill: None,
        });
        id
    }

    pub fn default_name(&self, kind: NodeKind) -> String {
        let base = kind.short_label();
        let used = self
            .nodes
            .iter()
            .filter(|n| n.kind == kind)
            .filter(|n| n.name.starts_with(base))
            .count();
        if used == 0 {
            base.to_string()
        } else {
            format!("{base} {}", used + 1)
        }
    }

    pub fn add_flow(&mut self, from: Id, to: Id, label: &str) -> Option<Id> {
        if from == to {
            return None;
        }
        if self.flows.iter().any(|f| f.from == from && f.to == to) {
            return None;
        }
        if self.node(from).is_none() || self.node(to).is_none() {
            return None;
        }
        let id = self.alloc_id();
        self.flows.push(Flow::new(id, from, to, label));
        Some(id)
    }

    /// Adds a flow using the selected routing policy at creation time. A
    /// precision route is stored as normal bends; toggling precision later never
    /// retroactively changes this or any older connection.
    pub fn add_routed_flow(
        &mut self,
        from: Id,
        to: Id,
        label: &str,
        precision: bool,
    ) -> Option<Id> {
        if from == to
            || self.node(from).is_none()
            || self.node(to).is_none()
            || self.flows.iter().any(|f| f.from == from && f.to == to)
        {
            return None;
        }
        let plan = precision
            .then(|| self.precision_route(from, to, None))
            .flatten();
        let id = self.alloc_id();
        let mut flow = Flow::new(id, from, to, label);
        if let Some(plan) = plan {
            let (Some(a), Some(b)) = (self.node(from), self.node(to)) else {
                return None;
            };
            if !plan.matches_auto(a.rect(), b.rect()) {
                flow.set_route(&plan);
            }
        }
        self.flows.push(flow);
        Some(id)
    }

    pub fn remove_node(&mut self, id: Id) {
        self.nodes.retain(|n| n.id != id);
        self.flows.retain(|f| f.from != id && f.to != id);
    }

    pub fn remove_flow(&mut self, id: Id) {
        self.flows.retain(|f| f.id != id);
    }

    pub fn lane_at(&self, y: f32) -> Option<&Lane> {
        self.lanes.iter().find(|l| y >= l.y && y < l.y + l.h)
    }

    pub fn lane(&self, id: Id) -> Option<&Lane> {
        self.lanes.iter().find(|l| l.id == id)
    }

    pub fn lane_name(&self, id: Option<Id>) -> String {
        id.and_then(|i| self.lane(i))
            .map(|l| l.name.clone())
            .unwrap_or_else(|| "Sem raia".to_string())
    }

    pub fn add_lane(&mut self) -> Id {
        let id = self.alloc_id();
        let y = self.lanes.iter().map(|l| l.y + l.h).fold(0.0f32, f32::max);
        let h = if self.lanes.is_empty() { 220.0 } else { 200.0 };
        self.lanes.push(Lane {
            id,
            name: format!("Raia {}", self.lanes.len() + 1),
            y,
            h,
        });
        id
    }

    pub fn relayout_lanes(&mut self) {
        let mut y = 0.0;
        for lane in &mut self.lanes {
            lane.y = y;
            y += lane.h;
        }
        for node in &mut self.nodes {
            let cy = node.center().y;
            node.lane = self
                .lanes
                .iter()
                .find(|l| cy >= l.y && cy < l.y + l.h)
                .map(|l| l.id);
        }
    }

    pub fn bounds(&self) -> Rect {
        let mut r: Option<Rect> = None;
        for lane in &self.lanes {
            let lr = Rect::from_min_size(pos2(0.0, lane.y), vec2(self.lane_width(), lane.h));
            r = Some(match r {
                Some(acc) => acc.union(lr),
                None => lr,
            });
        }
        for n in &self.nodes {
            r = Some(match r {
                Some(acc) => acc.union(n.rect()),
                None => n.rect(),
            });
        }
        // Include routed connections (loop-backs can leave the lanes) with room for labels.
        for f in &self.flows {
            for p in self.flow_points(f) {
                let pr = Rect::from_center_size(p, vec2(28.0, 28.0));
                r = Some(match r {
                    Some(acc) => acc.union(pr),
                    None => pr,
                });
            }
        }
        r.unwrap_or_else(|| Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 500.0)))
    }

    /// Orthogonal route between two elements, in world coordinates.
    pub fn flow_points(&self, flow: &Flow) -> Vec<Pos2> {
        let (Some(a), Some(b)) = (self.node(flow.from), self.node(flow.to)) else {
            return Vec::new();
        };
        let ar = a.rect();
        let br = b.rect();
        let ac = ar.center();

        if flow.from == flow.to {
            let r = 46.0;
            return vec![
                pos2(ar.right(), ac.y - 12.0),
                pos2(ar.right() + r, ac.y - 12.0),
                pos2(ar.right() + r, ac.y + 18.0),
                pos2(ar.right(), ac.y + 18.0),
            ];
        }
        crate::routing::expand_route(
            ar,
            br,
            flow.from_port,
            flow.to_port,
            &flow.waypoint_positions(),
        )
    }

    /// Plans a precision route for a new connection (or a reroute excluding
    /// `ignore_flow`). It is intentionally computed on demand, not per frame.
    pub fn precision_route(
        &self,
        from: Id,
        to: Id,
        ignore_flow: Option<Id>,
    ) -> Option<crate::routing::RoutePlan> {
        crate::routing::precision_route(self, from, to, ignore_flow)
    }

    /// One entry for every node/arrow or arrow/arrow overlap on the canvas.
    pub fn overlaps(&self) -> Vec<crate::routing::Overlap> {
        crate::routing::find_overlaps(self)
    }

    /// Replans only connections involved in a node collision or a perpendicular
    /// arrow crossing. Existing clean or manually adjusted routes stay intact.
    pub fn apply_precision_routes(&mut self) -> bool {
        crate::routing::reroute_for_precision(self)
    }

    pub fn validate(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        let starts: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::StartEvent)
            .collect();
        let ends: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::EndEvent)
            .collect();
        // Count connections once instead of rescanning every flow for every
        // node: imports are capped, but validation still runs every frame.
        let mut incoming_count: std::collections::HashMap<Id, usize> =
            std::collections::HashMap::new();
        let mut outgoing_count: std::collections::HashMap<Id, usize> =
            std::collections::HashMap::new();
        for f in &self.flows {
            *outgoing_count.entry(f.from).or_default() += 1;
            *incoming_count.entry(f.to).or_default() += 1;
        }

        if starts.is_empty() {
            issues.push(Issue::error("O processo não tem evento de início."));
        }
        if ends.is_empty() {
            issues.push(Issue::error("O processo não tem evento de fim."));
        }
        if starts.len() > 1 {
            issues.push(Issue::warning(
                "Há mais de um evento de início; confirme se são processos separados.",
            ));
        }

        for n in &self.nodes {
            if n.kind == NodeKind::TextNote {
                continue;
            }
            let incoming = incoming_count.get(&n.id).copied().unwrap_or(0);
            let outgoing = outgoing_count.get(&n.id).copied().unwrap_or(0);
            if n.kind != NodeKind::StartEvent && incoming == 0 && self.nodes.len() > 1 {
                issues.push(
                    Issue::warning(format!("«{}» não recebe nenhuma conexão.", display_name(n)))
                        .at_node(n.id),
                );
            }
            if n.kind != NodeKind::EndEvent && outgoing == 0 && self.nodes.len() > 1 {
                issues.push(
                    Issue::warning(format!("«{}» não continua o fluxo.", display_name(n)))
                        .at_node(n.id),
                );
            }
            if n.kind == NodeKind::StartEvent && incoming > 0 {
                issues.push(
                    Issue::error(format!(
                        "«{}» é um início e não pode ter entrada.",
                        display_name(n)
                    ))
                    .at_node(n.id),
                );
            }
            if n.kind == NodeKind::EndEvent && outgoing > 0 {
                issues.push(
                    Issue::error(format!(
                        "«{}» é um fim e não pode ter saída.",
                        display_name(n)
                    ))
                    .at_node(n.id),
                );
            }
            if n.kind.is_gateway() && outgoing < 2 && self.nodes.len() > 1 {
                issues.push(
                    Issue::warning(format!(
                        "A decisão «{}» precisa de pelo menos duas saídas.",
                        display_name(n)
                    ))
                    .at_node(n.id),
                );
            }
            if n.kind != NodeKind::TextNote && n.name.trim().is_empty() {
                issues.push(
                    Issue::warning(format!(
                        "Um elemento do tipo {} está sem nome.",
                        n.kind.label().to_lowercase()
                    ))
                    .at_node(n.id),
                );
            }
        }

        let mut seen: HashSet<(Id, Id)> = HashSet::new();
        for f in &self.flows {
            if !seen.insert((f.from, f.to)) {
                issues.push(
                    Issue::warning(format!(
                        "Existe mais de uma conexão entre «{}» e «{}».",
                        self.node(f.from).map(display_name).unwrap_or_default(),
                        self.node(f.to).map(display_name).unwrap_or_default()
                    ))
                    .at_flow(f.id),
                );
            }
        }
        issues
    }
}

pub fn display_name(n: &Node) -> String {
    if n.name.trim().is_empty() {
        n.kind.label().to_string()
    } else {
        n.name.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueLevel {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub level: IssueLevel,
    pub text: String,
    pub node: Option<Id>,
    pub flow: Option<Id>,
}

impl Issue {
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            level: IssueLevel::Error,
            text: text.into(),
            node: None,
            flow: None,
        }
    }

    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            level: IssueLevel::Warning,
            text: text.into(),
            node: None,
            flow: None,
        }
    }

    pub fn at_node(mut self, id: Id) -> Self {
        self.node = Some(id);
        self
    }

    pub fn at_flow(mut self, id: Id) -> Self {
        self.flow = Some(id);
        self
    }
}

/// A ready-to-edit example so the app never opens on an empty canvas.
pub fn sample() -> Diagram {
    let mut d = Diagram::new("Processo de Compras");
    d.author = "Equipe de Processos".to_string();
    d.notes = "Exemplo: solicitação, cotação, aprovação e registro da compra.".to_string();
    d.lanes = vec![
        Lane {
            id: 1,
            name: "Solicitante".to_string(),
            y: 0.0,
            h: 220.0,
        },
        Lane {
            id: 2,
            name: "Compras".to_string(),
            y: 220.0,
            h: 220.0,
        },
        Lane {
            id: 3,
            name: "Financeiro".to_string(),
            y: 440.0,
            h: 200.0,
        },
    ];
    d.next_id = 100;

    let start = d.add_node(NodeKind::StartEvent, "Necessidade", 70.0, 86.0);
    let solicitar = d.add_node(NodeKind::UserTask, "Solicitar compra", 170.0, 73.0);
    let valor = d.add_node(NodeKind::ExclusiveGateway, "Valor > 5 mil?", 390.0, 79.0);
    let direta = d.add_node(NodeKind::Task, "Compra direta", 530.0, 73.0);
    let fim1 = d.add_node(NodeKind::EndEvent, "Encerrado", 1080.0, 86.0);
    let cotar = d.add_node(NodeKind::ServiceTask, "Cotar fornecedores", 390.0, 293.0);
    let negociar = d.add_node(NodeKind::UserTask, "Negociar prazo", 620.0, 293.0);
    let aprovado = d.add_node(NodeKind::ExclusiveGateway, "Aprovado?", 850.0, 299.0);
    let emitir = d.add_node(NodeKind::Task, "Emitir pedido", 390.0, 503.0);
    let registrar = d.add_node(NodeKind::Task, "Registrar nota", 620.0, 503.0);
    let fim2 = d.add_node(NodeKind::EndEvent, "Concluído", 1080.0, 516.0);
    let nota = d.add_node(
        NodeKind::TextNote,
        "Acima de 5 mil é preciso cotar com 3 fornecedores.",
        800.0,
        32.0,
    );
    if let Some(n) = d.node_mut(nota) {
        n.w = 210.0;
        n.h = 54.0;
        n.lane = Some(1);
    }
    if let Some(n) = d.node_mut(fim1) {
        n.lane = Some(1);
    }
    if let Some(n) = d.node_mut(fim2) {
        n.lane = Some(3);
    }

    d.add_flow(start, solicitar, "");
    d.add_flow(solicitar, valor, "");
    d.add_flow(valor, direta, "Não");
    d.add_flow(direta, fim1, "");
    d.add_flow(valor, cotar, "Sim");
    d.add_flow(cotar, negociar, "");
    d.add_flow(negociar, aprovado, "");
    d.add_flow(aprovado, emitir, "Sim");
    d.add_flow(emitir, registrar, "");
    d.add_flow(registrar, fim2, "");
    d.add_flow(aprovado, solicitar, "Não");
    d
}
