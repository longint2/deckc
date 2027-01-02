use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DeckFile {
    pub deck: DeckMeta,
    pub slides: Vec<Slide>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DeckMeta {
    pub title: String,
    #[serde(default = "default_aspect")]
    pub aspect: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_aspect() -> String {
    "16:9".to_string()
}

fn default_theme() -> String {
    "obsidian-dark".to_string()
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: &'static str,
    pub surface: &'static str,
    pub border: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    pub heading_size: f32,
    pub hero_size: f32,
    pub body_size: f32,
    pub stat_size: f32,
    pub caption_size: f32,
}

impl Theme {
    pub fn from_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "swiss-light" | "light" => Self {
                bg: "#F8FAFC",
                surface: "#FFFFFF",
                border: "#CBD5E1",
                text: "#0F172A",
                muted: "#475569",
                accent: "#2563EB",
                heading_size: 28.0,
                hero_size: 44.0,
                body_size: 16.0,
                stat_size: 38.0,
                caption_size: 13.0,
            },
            "editorial" | "warm" => Self {
                bg: "#FAF7F2",
                surface: "#F2ECE1",
                border: "#D6CFC2",
                text: "#1C1917",
                muted: "#57534E",
                accent: "#B45309",
                heading_size: 28.0,
                hero_size: 44.0,
                body_size: 16.0,
                stat_size: 38.0,
                caption_size: 13.0,
            },
            _ => Self {
                bg: "#0B0F19",
                surface: "#131C2E",
                border: "#25334D",
                text: "#F8FAFC",
                muted: "#94A3B8",
                accent: "#38BDF8",
                heading_size: 28.0,
                hero_size: 44.0,
                body_size: 16.0,
                stat_size: 38.0,
                caption_size: 13.0,
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Slide {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub layout: SlideLayout,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum SlideLayout {
    Preset(String),
    Config(LayoutConfig),
}

impl Default for SlideLayout {
    fn default() -> Self {
        SlideLayout::Preset("stack".to_string())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LayoutConfig {
    #[serde(rename = "type", default = "default_layout_type")]
    pub kind: String, // "col", "row", "grid", "hero"
    #[serde(default)]
    pub cols: Option<usize>,
    #[serde(default)]
    pub gap: Option<f32>,
}

fn default_layout_type() -> String {
    "col".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TextSpec {
    Simple(String),
    Detailed {
        content: String,
        #[serde(default)]
        font_size: Option<f32>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        role: Option<String>, // "subtitle", "muted", "accent"
        #[serde(default)]
        align: Option<String>, // "left", "center", "right"
    },
}

impl TextSpec {
    pub fn content(&self) -> &str {
        match self {
            TextSpec::Simple(s) => s,
            TextSpec::Detailed { content, .. } => content,
        }
    }
    pub fn font_size(&self) -> Option<f32> {
        match self {
            TextSpec::Simple(_) => None,
            TextSpec::Detailed { font_size, .. } => *font_size,
        }
    }
    pub fn color(&self) -> Option<&str> {
        match self {
            TextSpec::Simple(_) => None,
            TextSpec::Detailed { color, .. } => color.as_deref(),
        }
    }
    pub fn role(&self) -> Option<&str> {
        match self {
            TextSpec::Simple(_) => None,
            TextSpec::Detailed { role, .. } => role.as_deref(),
        }
    }
    pub fn align(&self) -> Option<&str> {
        match self {
            TextSpec::Simple(_) => None,
            TextSpec::Detailed { align, .. } => align.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum BulletsSpec {
    Simple(Vec<String>),
    Detailed {
        items: Vec<String>,
        #[serde(default)]
        font_size: Option<f32>,
        #[serde(default)]
        color: Option<String>,
    },
}

impl BulletsSpec {
    pub fn items(&self) -> &[String] {
        match self {
            BulletsSpec::Simple(v) => v,
            BulletsSpec::Detailed { items, .. } => items,
        }
    }
    pub fn font_size(&self) -> Option<f32> {
        match self {
            BulletsSpec::Simple(_) => None,
            BulletsSpec::Detailed { font_size, .. } => *font_size,
        }
    }
    pub fn color(&self) -> Option<&str> {
        match self {
            BulletsSpec::Simple(_) => None,
            BulletsSpec::Detailed { color, .. } => color.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StatSpec {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub font_size: Option<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CardSpec {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub bg: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TableSpec {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub font_size: Option<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContainerSpec {
    #[serde(default)]
    pub gap: Option<f32>,
    #[serde(default)]
    pub cols: Option<usize>,
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ChartSpec {
    #[serde(rename = "type", default = "default_chart_type")]
    pub kind: String, // "bar", "hbar", "line"
    #[serde(default)]
    pub title: Option<String>,
    pub labels: Vec<String>,
    pub values: Vec<f32>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub height: Option<f32>,
}

fn default_chart_type() -> String {
    "bar".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FlowStep {
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub accent: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FlowSpec {
    pub steps: Vec<FlowStep>,
    #[serde(default)]
    pub height: Option<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ImageSpec {
    pub path: String,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub height: Option<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(from = "RawNode", into = "RawNode")]
pub enum Node {
    Heading(TextSpec),
    Text(TextSpec),
    Bullets(BulletsSpec),
    Stat(StatSpec),
    Card(CardSpec),
    Table(TableSpec),
    Chart(ChartSpec),
    Flow(FlowSpec),
    Image(ImageSpec),
    Row(ContainerSpec),
    Col(ContainerSpec),
    Grid(ContainerSpec),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
enum RawNode {
    Heading { heading: TextSpec },
    Text { text: TextSpec },
    Bullets { bullets: BulletsSpec },
    Stat { stat: StatSpec },
    Card { card: CardSpec },
    Table { table: TableSpec },
    Chart { chart: ChartSpec },
    Flow { flow: FlowSpec },
    Image { image: ImageSpec },
    Row { row: ContainerSpec },
    Col { col: ContainerSpec },
    Grid { grid: ContainerSpec },
}

impl From<Node> for RawNode {
    fn from(node: Node) -> Self {
        match node {
            Node::Heading(heading) => RawNode::Heading { heading },
            Node::Text(text) => RawNode::Text { text },
            Node::Bullets(bullets) => RawNode::Bullets { bullets },
            Node::Stat(stat) => RawNode::Stat { stat },
            Node::Card(card) => RawNode::Card { card },
            Node::Table(table) => RawNode::Table { table },
            Node::Chart(chart) => RawNode::Chart { chart },
            Node::Flow(flow) => RawNode::Flow { flow },
            Node::Image(image) => RawNode::Image { image },
            Node::Row(row) => RawNode::Row { row },
            Node::Col(col) => RawNode::Col { col },
            Node::Grid(grid) => RawNode::Grid { grid },
        }
    }
}

impl From<RawNode> for Node {
    fn from(raw: RawNode) -> Self {
        match raw {
            RawNode::Heading { heading } => Node::Heading(heading),
            RawNode::Text { text } => Node::Text(text),
            RawNode::Bullets { bullets } => Node::Bullets(bullets),
            RawNode::Stat { stat } => Node::Stat(stat),
            RawNode::Card { card } => Node::Card(card),
            RawNode::Table { table } => Node::Table(table),
            RawNode::Chart { chart } => Node::Chart(chart),
            RawNode::Flow { flow } => Node::Flow(flow),
            RawNode::Image { image } => Node::Image(image),
            RawNode::Row { row } => Node::Row(row),
            RawNode::Col { col } => Node::Col(col),
            RawNode::Grid { grid } => Node::Grid(grid),
        }
    }
}

pub const SCHEMA_GUIDE: &str = r##"# deckc v0.6 IR Quick Reference (Agent-Native PPT Compiler)

Commands:
  deckc check <file.yaml|md> --json            # Deterministic layout, overflow, contrast, chart & asset checks
  deckc build <file.yaml|md> -o out.pptx --preview grid.png  # Native editable PPTX + 1-image full grid
  deckc watch <file.yaml|md> [--port 4173]     # Zero-dependency live-reload SVG preview studio + 1-click .pptx export
  deckc from-md <slides.md> [-o deck.yaml]     # Convert Markdown into editable deckc YAML IR
  deckc to-md <existing.pptx> [-o slides.md]   # Reverse-compile any existing PPTX (tables + notes) into Markdown
  deckc inspect <existing.pptx> [--json]       # Reverse-summarize any existing PPTX for agent editing
  deckc patch <in.pptx> --ops patch.yaml -o out.pptx [--json]  # Losslessly edit text in any existing PPTX
  deckc diff <a.pptx> <b.pptx> [--json]        # Git-style structured diff between two PPTX decks

Top-level YAML:
  deck:
    title: "Deck Title"
    aspect: "16:9"                             # "16:9" (960x540pt) or "4:3" (720x540pt)
    theme: "obsidian-dark"                     # "obsidian-dark" | "swiss-light" | "editorial"
  slides:
    - id: "s1"
      title: "Optional Header Title"
      subtitle: "Optional Subtitle"
      layout: "hero" | "stack" | { type: "grid"|"row"|"col", cols: 2, gap: 20 }
      background: "#0B0F19"                    # Optional hex override
      notes: "Optional native OOXML speaker notes (or <!-- notes: ... --> in Markdown)"
      children: [ <Node>, ... ]

Valid Nodes:
  - heading: "Text"  OR  { content: "...", font_size: 32, color: "#FFF", align: "center" }
  - text: "Text"     OR  { content: "...", font_size: 16, role: "subtitle"|"muted"|"accent", color: "#..." }
  - bullets: ["Item 1", "Item 2"]  OR  { items: [...], font_size: 15, color: "#..." }
  - stat: { value: "90%+", label: "Metric description", color: "#38BDF8" }
  - card: { title: "Card Title", bg: "#131C2E", height: 260, children: [ <Node> ] }
  - table: { headers: ["Col A", "Col B"], rows: [["v1", "v2"]], font_size: 13 }
  - chart: { type: "bar"|"hbar"|"line", title: "...", labels: ["Q1","Q2"], values: [12, 34], unit: "ms", height: 220 }
  - flow:  { steps: [{ title: "Step 1", subtitle: "Detail", accent: true }, ...], height: 110 }
  - image: { path: "./diagram.png", caption: "Optional caption", height: 220 }
  - row / col / grid: { cols: 2, gap: 16, children: [ <Node> ] }

Workflow:
  1. Write deck.yaml using concise copy (avoid walls of text).
  2. Run `deckc check deck.yaml --json` and apply any `fix_hint` until `errors == 0`.
  3. Run `deckc build deck.yaml -o out.pptx --preview grid.png`.
"##;

pub const DEMO_YAML: &str = r##"deck:
  title: "Agent-Native Software"
  aspect: "16:9"
  theme: "obsidian-dark"

slides:
  - id: s1
    layout: hero
    children:
      - heading:
          content: "Stop Driving GUIs.\nBuild Software for Agents."
          align: center
      - text:
          content: "deckc — A <5MB pure-Rust headless PPT compiler with deterministic layout linting"
          role: subtitle
          align: center

  - id: s2
    title: "Why Legacy Tools Fail AI Agents"
    subtitle: "Human GUIs and bloated wrappers waste tokens and break silently"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - card:
          title: "Token & Dependency Bloat"
          children:
            - stat:
                value: "90%+"
                label: "Context wasted on screenshots, DOM trees, or 100+ MCP schemas"
            - bullets:
                - "Chromium + Node stacks exceed 500MB per worker"
                - "Pixel clicking fails on tiny layout shifts"
      - card:
          title: "Zero Deterministic QA"
          children:
            - stat:
                value: "0"
                label: "Built-in overflow or contrast checks in legacy PPT scripts"
            - bullets:
                - "Silent text clipping and overlapping boxes"
                - "Requires human eyeballs to inspect every slide"

  - id: s3
    title: "Architecture Comparison"
    subtitle: "Comparing python-pptx, Slidev/Marp, and deckc for autonomous workflows"
    layout: stack
    children:
      - table:
          headers: ["Dimension", "python-pptx", "Slidev / Marp", "deckc (Rust)"]
          rows:
            - ["Runtime Size", "Python + libs", "Node + Chromium (~500MB)", "Single binary (<5MB)"]
            - ["Layout Model", "Raw pixel coords", "Unconstrained HTML/CSS", "Orthogonal Flex/Grid IR"]
            - ["Native PPTX", "Editable", "Mostly static raster", "100% Native OOXML"]
            - ["Auto QA Loop", "None", "Manual browser preview", "6 Lint Rules + fix_hint"]

  - id: s4
    title: "Closed-Loop Agent Workflow"
    subtitle: "Write -> Deterministic Check -> Self-Correct -> Native Build"
    layout:
      type: grid
      cols: 3
      gap: 18
    children:
      - card:
          title: "1. Orthogonal IR"
          children:
            - text:
                content: "8 strict layout primitives and built-in themes keep prompts under 800 tokens."
                role: muted
      - card:
          title: "2. Self-Correcting Lint"
          children:
            - text:
                content: "Real font metrics catch overflow, overlap, and WCAG contrast with exact fix hints."
                role: muted
      - card:
          title: "3. Dual Output"
          children:
            - text:
                content: "Emits editable .pptx plus a 1-image grid.png for cheap multimodal QA."
                role: muted
"##;
