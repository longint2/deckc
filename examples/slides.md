---
title: "Markdown to Native PPTX in 7 ms"
theme: swiss-light
aspect: "16:9"
---

# Markdown to Native PPTX

> Write plain Markdown, compile directly to 100% editable PowerPoint — zero Chromium, zero Pandoc

<!-- notes: Welcome! Run `deckc watch examples/slides.md` to preview live SVGs, speaker notes, and linter badges in your browser. -->

---

## Why Compile Markdown Instead of Screenshotting HTML?

> One 2.4 MB Rust binary replaces headless browser pipelines for both humans and AI agents

### Traditional HTML Slide Tools
- Require Chromium + Node (~500 MB runtime)
- Export static raster images you cannot edit
- Silent text clipping and broken contrast

### deckc Native Compiler
- Compiles `.md` directly into native OOXML `.pptx`
- Runs 8 deterministic layout & WCAG lint rules first
- Optional 1-image QA grid (`--preview grid.png`)

---

## Charts & Diagrams Right Inside Markdown

> Drop fenced `flow` or `chart` blocks anywhere in your Markdown deck

```flow
height: 105
steps:
  - { title: "1. slides.md", subtitle: "Plain Markdown" }
  - { title: "2. deckc check", subtitle: "6ms layout lint", accent: true }
  - { title: "3. deckc build", subtitle: "7ms native .pptx" }
```

```chart
type: bar
title: "End-to-End Build Latency (ms, lower is better)"
labels: ["Marp+Chrome", "LibreOffice", "python-pptx", "deckc"]
values: [2400, 1850, 320, 7.1]
unit: "ms"
height: 205
```

---

## Feature Matrix

> Standard GitHub-Flavored Markdown tables compile to native PowerPoint tables

| Feature | Marp + Chromium | Pandoc + LibreOffice | deckc (Rust) |
| --- | --- | --- | --- |
| Binary Footprint | ~520 MB | ~410 MB | 2.4 MB single binary |
| Editable Native PPTX | Rasterized | Partial | 100% Native OOXML |
| Layout Overflow Lint | None | None | 8 rules + fix_hint |
| Built-in MCP Server | None | None | `deckc mcp --root` |
