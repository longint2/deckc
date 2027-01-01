use crate::ir::DEMO_YAML;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct TemplateMeta {
    pub name: &'static str,
    pub theme: &'static str,
    pub description: &'static str,
}

pub struct TemplateEntry {
    pub name: &'static str,
    pub theme: &'static str,
    pub description: &'static str,
    pub yaml: &'static str,
}

pub fn list_templates() -> Vec<TemplateMeta> {
    TEMPLATES
        .iter()
        .map(|t| TemplateMeta {
            name: t.name,
            theme: t.theme,
            description: t.description,
        })
        .collect()
}

pub fn get_template(name: &str) -> Option<&'static TemplateEntry> {
    let q = name.trim().to_lowercase();
    TEMPLATES.iter().find(|t| t.name == q)
}

pub const TEMPLATES: &[TemplateEntry] = &[
    TemplateEntry {
        name: "demo",
        theme: "obsidian-dark",
        description: "Default starter deck showcasing deckc primitives",
        yaml: DEMO_YAML,
    },
    TemplateEntry {
        name: "arch",
        theme: "obsidian-dark",
        description: "System Architecture Review & RFC (flow, p99 chart, risk matrix)",
        yaml: ARCH_TEMPLATE,
    },
    TemplateEntry {
        name: "launch",
        theme: "obsidian-dark",
        description: "Product Launch Keynote (hero, benchmarks, rollout timeline)",
        yaml: LAUNCH_TEMPLATE,
    },
    TemplateEntry {
        name: "earnings",
        theme: "swiss-light",
        description: "Quarterly Business & Financial Review (KPIs, revenue charts, regional table)",
        yaml: EARNINGS_TEMPLATE,
    },
    TemplateEntry {
        name: "defense",
        theme: "editorial",
        description: "Academic Research & Thesis Defense (methodology flow, ablation study)",
        yaml: DEFENSE_TEMPLATE,
    },
    TemplateEntry {
        name: "weekly",
        theme: "swiss-light",
        description: "Engineering Sprint & Weekly Update (velocity, shipped vs risks, owners)",
        yaml: WEEKLY_TEMPLATE,
    },
];

pub const ARCH_TEMPLATE: &str = r##"deck:
  title: "RFC-042: Edge Cache & Read Path Redesign"
  aspect: "16:9"
  theme: "obsidian-dark"

slides:
  - id: cover
    layout: hero
    children:
      - heading:
          content: "RFC-042: Edge Cache Redesign"
          align: center
      - text:
          content: "Cutting global p99 API latency from 410ms to 38ms with zero stale writes"
          role: subtitle
          align: center

  - id: problem
    title: "Current Bottlenecks & Design Constraints"
    subtitle: "Regional database hops dominate tail latency during traffic spikes"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - card:
          title: "Observed Production Pain"
          children:
            - stat:
                value: "410 ms"
                label: "Current global p99 read latency on catalog endpoints"
            - bullets:
                - "Cross-region round trips hit primary DB on 72% of requests"
                - "Cache stampedes double origin CPU during deploy waves"
      - chart:
          type: bar
          title: "p99 Latency Breakdown (ms)"
          labels: ["DNS+TLS", "Edge", "Origin", "DB Hop"]
          values: [24, 18, 96, 272]
          unit: "ms"
          height: 270

  - id: flow
    title: "Proposed Request Pipeline"
    subtitle: "Coalesced single-flight reads with asynchronous invalidation bus"
    layout: stack
    children:
      - flow:
          height: 105
          steps:
            - { title: "1. Edge POP", subtitle: "Stale-while-revalidate" }
            - { title: "2. Single-Flight", subtitle: "Coalesce misses", accent: true }
            - { title: "3. Read Replica", subtitle: "Bounded staleness" }
            - { title: "4. Event Bus", subtitle: "Sub-200ms purge" }
      - chart:
          type: line
          title: "Projected p99 Latency Across Rollout Phases (ms)"
          labels: ["Baseline", "Shadow", "10% POP", "50% POP", "100%"]
          values: [410, 395, 190, 82, 38]
          unit: "ms"
          color: "#34D399"
          height: 200

  - id: risks
    title: "Rollout Plan & Risk Mitigations"
    subtitle: "Reversible feature flags with automated error-budget gates"
    layout: stack
    children:
      - table:
          headers: ["Risk Area", "Failure Mode", "Mitigation", "Owner"]
          rows:
            - ["Stale Reads", "Delayed invalidation event", "5s TTL cap + versioned keys", "Core Infra"]
            - ["Hot Key Stampede", "Burst miss on single SKU", "In-memory single-flight lock", "Edge Team"]
            - ["Memory Pressure", "Eviction thrash at POP", "TinyLFU admission filter", "Edge Team"]
            - ["Rollback Safety", "Unexpected 5xx spike", "Instant flag bypass to origin", "SRE On-Call"]
"##;

pub const LAUNCH_TEMPLATE: &str = r##"deck:
  title: "Acme Engine v2.0 — Product Launch"
  aspect: "16:9"
  theme: "obsidian-dark"

slides:
  - id: hero
    layout: hero
    children:
      - heading:
          content: "Meet Acme Engine v2.0"
          align: center
      - text:
          content: "Zero-config local builds, 18x faster cold starts, native single binary"
          role: subtitle
          align: center

  - id: why
    title: "Why We Rebuilt From Scratch"
    subtitle: "Eliminating runtime overhead for CI runners and developer laptops"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - card:
          title: "Legacy Stack (v1)"
          children:
            - stat:
                value: "480 MB"
                label: "Container image overhead before running a single task"
                color: "#F87171"
            - bullets:
                - "3.2s average cold startup per invocation"
                - "Version drift across local and CI environments"
      - card:
          title: "Acme Engine v2.0"
          children:
            - stat:
                value: "4.8 MB"
                label: "Self-contained native binary with zero external runtime"
                color: "#34D399"
            - bullets:
                - "180ms end-to-end build with deterministic output"
                - "Identical behavior on macOS, Linux, and Windows"

  - id: bench
    title: "Verified Performance Gains"
    subtitle: "Median cold-build latency and memory footprint on 1,000-file workspace"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - chart:
          type: bar
          title: "Cold Build Time (ms, lower is better)"
          labels: ["v1 Node", "Docker", "Python", "v2 Rust"]
          values: [3200, 2100, 940, 180]
          unit: "ms"
          height: 270
      - chart:
          type: hbar
          title: "Peak Resident Memory (MB)"
          labels: ["v1 Node", "Docker", "Python", "v2 Rust"]
          values: [640, 490, 210, 28]
          unit: "MB"
          color: "#818CF8"
          height: 270

  - id: roadmap
    title: "Availability & Adoption Path"
    subtitle: "Drop-in migration with zero config changes required"
    layout: stack
    children:
      - flow:
          height: 110
          steps:
            - { title: "1. Install", subtitle: "Single curl / brew" }
            - { title: "2. Validate", subtitle: "Drop-in config check", accent: true }
            - { title: "3. Ship", subtitle: "18x faster CI builds" }
      - card:
          title: "Launch Milestones"
          children:
            - bullets:
                - "Today: Open-source MIT release with prebuilt binaries for arm64 and x86_64"
                - "Next Week: Official GitHub Action and Homebrew formula"
                - "Q2: Distributed remote cache and IDE diagnostics plugin"
"##;

pub const EARNINGS_TEMPLATE: &str = r##"deck:
  title: "Q4 Business & Financial Review"
  aspect: "16:9"
  theme: "swiss-light"

slides:
  - id: cover
    layout: hero
    children:
      - heading:
          content: "Q4 Financial & Operating Review"
          align: center
      - text:
          content: "Executive Summary  ·  FY26 Performance & FY27 Outlook"
          role: subtitle
          align: center

  - id: kpis
    title: "Headline Financial Performance"
    subtitle: "Strong enterprise expansion drove record operating efficiency in Q4"
    layout:
      type: grid
      cols: 3
      gap: 20
    children:
      - card:
          title: "Annual Recurring Revenue"
          children:
            - stat:
                value: "$48.2M"
                label: "Up 34% YoY with $4.9M net new ARR in Q4"
      - card:
          title: "Net Dollar Retention"
          children:
            - stat:
                value: "118%"
                label: "Enterprise cohort (>100k ACV) reached 126% NDR"
      - card:
          title: "Gross Margin"
          children:
            - stat:
                value: "81.4%"
                label: "Improved 320 bps YoY via inference caching"

  - id: growth
    title: "Quarterly Revenue & Margin Trajectory"
    subtitle: "Consistent top-line acceleration paired with disciplined cloud spend"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - chart:
          type: bar
          title: "Quarterly Revenue ($M)"
          labels: ["Q1", "Q2", "Q3", "Q4"]
          values: [9.4, 10.6, 11.8, 13.1]
          unit: "M"
          height: 270
      - chart:
          type: line
          title: "Non-GAAP Gross Margin (%)"
          labels: ["Q1", "Q2", "Q3", "Q4"]
          values: [78.1, 79.4, 80.6, 81.4]
          unit: "%"
          color: "#059669"
          height: 270

  - id: regions
    title: "Regional Performance Breakdown"
    subtitle: "APAC and EMEA outpaced plan while North America led enterprise upsells"
    layout: stack
    children:
      - table:
          headers: ["Region", "Q4 ARR", "YoY Growth", "New Logos", "Pipeline Coverage"]
          rows:
            - ["North America", "$28.4M", "+31%", "42", "3.4x"]
            - ["EMEA", "$12.1M", "+39%", "27", "3.1x"]
            - ["APAC", "$7.7M", "+44%", "19", "3.8x"]
            - ["Total", "$48.2M", "+34%", "88", "3.4x"]
"##;

pub const DEFENSE_TEMPLATE: &str = r##"deck:
  title: "Deterministic Layout Verification for Document Synthesis"
  aspect: "16:9"
  theme: "editorial"

slides:
  - id: title
    layout: hero
    children:
      - heading:
          content: "Deterministic Layout Verification\nfor Structured Document Synthesis"
          align: center
      - text:
          content: "Thesis Defense  ·  Department of Computer Science"
          role: subtitle
          align: center

  - id: intro
    title: "Research Motivation & Core Hypothesis"
    subtitle: "Bridging symbolic constraint checking with neural document generation"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - card:
          title: "Problem Statement"
          children:
            - bullets:
                - "End-to-end neural generators frequently violate geometric bounds"
                - "Visual feedback loops alone incur high latency and token cost"
                - "Rasterized outputs prevent downstream human editing"
      - card:
          title: "Key Contributions"
          children:
            - bullets:
                - "Declarative intermediate representation with formal box bounds"
                - "Glyph-level static checker with structured repair hints"
                - "68% to 3% layout defect reduction within two iterations"

  - id: method
    title: "Methodology & Iterative Error Convergence"
    subtitle: "Static geometric verification precedes multimodal aesthetic review"
    layout: stack
    children:
      - flow:
          height: 105
          steps:
            - { title: "1. Synthesize IR", subtitle: "Compact YAML AST" }
            - { title: "2. Solve Boxes", subtitle: "Flex/Grid solver" }
            - { title: "3. Static Check", subtitle: "Overflow & WCAG", accent: true }
            - { title: "4. Emit Native", subtitle: "Editable OOXML" }
      - chart:
          type: line
          title: "Layout Defect Rate Across Repair Iterations (%)"
          labels: ["Zero-Shot", "Iter 1", "Iter 2", "Iter 3"]
          values: [68, 19, 3, 0]
          unit: "%"
          color: "#B45309"
          height: 200

  - id: results
    title: "Ablation Study Across 120 Synthetic Decks"
    subtitle: "Combining glyph metrics with actionable repair hints yields highest pass rate"
    layout: stack
    children:
      - table:
          headers: ["Method Variant", "Pass Rate", "Avg Tokens", "Median Latency", "Editable"]
          rows:
            - ["Raw Coordinate Script", "32%", "4,120", "320 ms", "Yes"]
            - ["HTML + Headless Browser", "71%", "6,480", "2,400 ms", "No (Raster)"]
            - ["IR + Box Solver Only", "84%", "1,650", "8 ms", "Yes"]
            - ["IR + Static Lint + fix_hint", "97%", "1,940", "13 ms", "Yes"]
"##;

pub const WEEKLY_TEMPLATE: &str = r##"deck:
  title: "Platform Engineering — Sprint 24 Weekly"
  aspect: "16:9"
  theme: "swiss-light"

slides:
  - id: cover
    layout: hero
    children:
      - heading:
          content: "Platform Engineering Weekly"
          align: center
      - text:
          content: "Sprint 24 Summary  ·  Reliability, Throughput & Next Week Plan"
          role: subtitle
          align: center

  - id: metrics
    title: "Sprint 24 Execution Metrics"
    subtitle: "All reliability SLOs met while closing two P1 backlog items"
    layout:
      type: grid
      cols: 3
      gap: 20
    children:
      - card:
          title: "Shipped Stories"
          children:
            - stat:
                value: "18 / 20"
                label: "90% sprint commitment completed on schedule"
      - card:
          title: "API Availability"
          children:
            - stat:
                value: "99.98%"
                label: "Zero Sev-1 or Sev-2 customer incidents this week"
      - card:
          title: "Deploy Lead Time"
          children:
            - stat:
                value: "11 min"
                label: "Down 24% after switching CI artifacts to Rust cache"

  - id: updates
    title: "Key Wins & Active Blockers"
    subtitle: "Highlights shipped to production and items requiring cross-team help"
    layout:
      type: grid
      cols: 2
      gap: 24
    children:
      - card:
          title: "Shipped This Week"
          children:
            - bullets:
                - "Zero-downtime PostgreSQL 17 upgrade completed in eu-west"
                - "Cut worker cold-start memory by 42% via streaming parser"
                - "Automated canary rollback wired to p99 latency alerts"
      - card:
          title: "Risks & Blockers"
          children:
            - bullets:
                - "Waiting on Security sign-off for OAuth token rotation PR"
                - "Staging GPU runner queue spiking above 8 min during peak"
                - "Two flaky integration tests in billing webhook suite"

  - id: next
    title: "Next Week Priorities"
    subtitle: "Focused scope for Sprint 25 kickoff"
    layout: stack
    children:
      - table:
          headers: ["Priority", "Deliverable", "Owner", "Target"]
          rows:
            - ["P0", "Roll out PG 17 upgrade (us-east)", "Data Infra", "Tue"]
            - ["P0", "Ship OAuth token rotation PR", "Auth Team", "Wed"]
            - ["P1", "Deflake billing webhook tests", "Payments", "Thu"]
            - ["P1", "Publish Q1 GPU capacity plan", "SRE", "Fri"]
"##;
