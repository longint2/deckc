# `deckc` — Pure-Rust Markdown & YAML to Native `.pptx` Compiler

[![CI](https://github.com/longint2/deckc/actions/workflows/ci.yml/badge.svg)](https://github.com/longint2/deckc/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/longint2/deckc?style=flat-square&color=10B981)](https://github.com/longint2/deckc/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Live Demo](https://img.shields.io/badge/Live_Demo-Interactive_Playground-38BDF8?style=flat-square)](https://longint2.github.io/deckc/)
[![Official MCP Registry](https://img.shields.io/badge/MCP_Registry-io.github.longint2%2Fdeckc-6366F1?style=flat-square)](https://registry.modelcontextprotocol.io/v0.1/servers/io.github.longint2%2Fdeckc/versions/latest)
[![deckc MCP server](https://glama.ai/mcp/servers/longint2/deckc/badges/score.svg)](https://glama.ai/mcp/servers/longint2/deckc)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-longint2-deckc-43aa3748/badge.svg)](https://www.tensorblock.co/mcp/servers/github-longint2-deckc-43aa3748)


[English](README.md) · [简体中文](README.zh-CN.md) · **[Interactive Live Demo ↗](https://longint2.github.io/deckc/)** · [Rust Architecture Walkthrough](https://longint2.github.io/deckc/architecture.html)

> **2.6 MB single Rust binary. Zero Chromium, zero Node, zero Python, zero Pandoc, zero LibreOffice.**  
> Compile plain **Markdown (`.md`)** or declarative **YAML** into **100% native editable `.pptx`** (with native OOXML speaker notes) in ~8 ms — with deterministic layout linting (`fix_hint` included), **live-reload browser preview studio** (`deckc watch`), **bidirectional `.pptx` → `.md` conversion** (`deckc to-md`), 5 built-in multi-theme templates, 1-image full-deck visual QA grids, lossless `.pptx` `inspect` / `patch` / `diff`, a **GitHub Action**, and a **built-in stdio MCP server** (`deckc mcp --root`).

![deckc closed-loop lint, build, preview, and patch/diff demo](assets/demo.gif)

<details>
<summary>View full-resolution 6-slide showcase grid (<code>assets/v02_grid.png</code>)</summary>

![deckc 6-slide showcase grid](assets/v02_grid.png)

</details>

---

## Why `deckc`?

Most presentation tools were built for **human eyeballs and mouse cursors** (PowerPoint, Keynote, Figma) or **human frontend developers** (Slidev, Marp, Remotion). When AI agents try to drive them:

1. **Silent layout bugs**: Text overflows cards, elements overlap, and dark-on-dark text fails readability — with zero deterministic feedback.
2. **Dependency & token bloat**: Spinning up Chromium + Node (~500 MB) or stuffing 100+ MCP tool schemas into context burns tokens and stalls multi-agent swarms.
3. **Uneditable output**: Screenshot-based HTML-to-PPTX pipelines leave humans with static raster slides they cannot edit.

**`deckc` treats slide creation like compiling code:**

```text
Agent writes deck.yaml (<800 token schema)
   │
   ▼  5 ms
deckc check deck.yaml --json   ──►  Exact overflow / overlap / WCAG contrast + fix_hint
   │  (0 errors)
   ▼  5 ms
deckc build deck.yaml -o out.pptx --preview grid.png
   ├──► out.pptx   (100% native editable OOXML shapes, charts, tables, images)
   └──► grid.png   (1 image token cost to visually review the entire deck)
```

---

## What's New in v0.6.0: Live Studio, Bidirectional Markdown & Speaker Notes

- **`deckc watch <slides.md|deck.yaml>`**: Zero-dependency pure-Rust live-reload browser preview studio (`http://127.0.0.1:4173`) with slide thumbnails, keyboard navigation, real-time linter diagnostics overlay, speaker notes panel, and 1-click `.pptx` download.
- **`deckc to-md <existing.pptx> -o slides.md`**: Reverse-compile any existing PowerPoint deck (headings, bullets, tables, and speaker notes) into clean, editable `deckc` Markdown — also available as the `deck_to_markdown` MCP tool.
- **Native OOXML Speaker Notes**: Write `<!-- notes: ... -->` in Markdown or `notes: "..."` on any YAML slide to emit standard `ppt/notesSlides/notesSlideN.xml` compatible with PowerPoint, Keynote, Google Slides, and LibreOffice.
- **GitHub Action & 1-Line Installer**: Run `uses: longint2/deckc@v0.6.0` in CI to fail PRs on slide overflow/contrast bugs, or install locally with `curl -fsSL https://raw.githubusercontent.com/longint2/deckc/main/install.sh | sh`.

```bash
# Live-reload browser preview studio (no Node / Chromium needed)
deckc watch examples/slides.md --port 4173

# Bidirectional: convert any existing .pptx back into editable Markdown
deckc to-md presentation.pptx -o slides.md
```

---

## Compile Plain Markdown Directly to Native `.pptx`

Already have a Markdown slide deck (Marp-style `---` separators) or a regular `README.md` / design doc? `deckc` compiles `.md` directly with zero browser or Pandoc dependency:

```bash
# Lint & compile Markdown directly into 100% native editable PowerPoint
deckc check examples/slides.md --json
deckc build examples/slides.md -o slides.pptx --preview grid.png --strict

# Or convert Markdown into full deckc YAML for fine-grained tuning
deckc from-md examples/slides.md -o deck.yaml
```

Supported Markdown syntax:
- Optional YAML frontmatter (`title`, `theme: obsidian-dark|swiss-light|editorial`, `aspect: "16:9"`)
- `---` slide breaks (or automatic splitting on `#` / `##` headings if no `---` is present)
- `<!-- notes: ... -->` HTML comments → native PowerPoint speaker notes (`notesSlides`)
- `### Card Title` sections automatically arrange into 2- or 3-column `taffy` card grids
- Standard GFM pipe tables → native PowerPoint tables; `![caption](path.png)` → embedded images
- Fenced ```` ```chart ```` and ```` ```flow ```` blocks → native vector charts and flow diagrams

---

## 5 Built-in Industry Templates Across 3 Themes

Start from production-ready decks spanning `obsidian-dark`, `swiss-light`, and `editorial` — every template passes `deckc check --strict` with 0 errors and 0 warnings:

![deckc v0.4 5 built-in industry templates across obsidian-dark, swiss-light, and editorial themes](assets/templates_gallery.png)

```bash
deckc templates                          # List all built-in templates & themes
deckc init q4.yaml --template earnings   # swiss-light quarterly financial review
deckc init rfc.yaml --template arch      # obsidian-dark system architecture RFC
deckc init talk.yaml --template defense  # editorial academic/thesis defense
deckc init ship.yaml --template launch   # obsidian-dark product launch keynote
deckc init sync.yaml --template weekly   # swiss-light engineering sprint weekly
```

---

## Connect Your AI Agent (Built-in MCP Server & 1-Click `.mcpb`)

`deckc` ships a **zero-dependency stdio JSON-RPC 2.0 MCP server** (8 tools including `deck_to_markdown`) inside the same 2.6 MB binary.

- **Official MCP Registry**: `mcp-name: io.github.longint2/deckc`
- **1-Click Desktop Extension (`.mcpb`)**: Download `deckc-mcp.mcpb` from [GitHub Releases](https://github.com/longint2/deckc/releases/latest) and open it in Claude Desktop / MCPB-compatible clients (bundles macOS arm64, Linux x86_64, and Windows x86_64 binaries).
- **Manual JSON config** (Claude Code, Cursor, Codex, or Claude Desktop):

```json
{
  "mcpServers": {
    "deckc": {
      "command": "deckc",
      "args": ["mcp", "--root", "/path/to/project"]
    }
  }
}
```

`--root` sandboxes all file reads and writes inside your project directory (blocking `..` traversal and symlink escapes).

| MCP Tool | What it does |
| :--- | :--- |
| `deck_schema` | Returns the `<800`-token YAML IR reference and built-in template catalog |
| `deck_template` | Returns starter YAML for `arch`, `launch`, `earnings`, `defense`, `weekly`, or `demo` |
| `deck_check` | Runs all 8 deterministic lint rules on inline YAML or a file, returning `measured` + `fix_hint` |
| `deck_build` | Compiles native `.pptx` (`strict: true` by default) and can return the 1-image QA grid directly as an MCP `image` block (`return_preview_image: true`) |
| `deck_inspect` | Reverse-summarizes any existing `.pptx` into structured JSON |
| `deck_patch` | Losslessly replaces text in an existing `.pptx` while refusing in-place overwrites |
| `deck_diff` | Computes a Git-style slide-by-slide diff between two `.pptx` files |
| `deck_to_markdown` | Reverse-compiles an existing `.pptx` (including tables and speaker notes) into editable `deckc` Markdown |

### Try it on Glama

View the [`deckc` Glama MCP server listing](https://glama.ai/mcp/servers/longint2/deckc) before installing to:
- browse the server's 7 tools and check its quality score
- test the server online using [MCP Inspector](https://glama.ai/mcp/inspector)

<a href="https://glama.ai/mcp/servers/longint2/deckc"><img width="380" height="200" src="https://glama.ai/mcp/servers/longint2/deckc/badges/card.svg" alt="deckc MCP server" /></a>

---

## Reproducible Benchmarks (Apple M3 Pro)

Reproduce all `deckc` numbers locally (stdlib Python 3 only, no extra packages):

```bash
cargo build --release
python3 bench/run_bench.py
```

### End-to-end `deckc v0.5.0` CLI timings (includes OS subprocess startup)

Binary size: **2.49 MB** (`2,614,992` bytes, macOS arm64, `opt-level = "z"`, LTO + stripped — includes CLI, Markdown compiler, 6 templates, `resvg` renderer, and stdio MCP server).

| Operation | Input | Median (ms) | p95 (ms) |
| :--- | :--- | ---: | ---: |
| `check` (4 slides, 0 errors) | `examples/demo.yaml` | **8.03** | 11.47 |
| `check` (catches `E001`/`E003`) | `examples/bad_deck.yaml` | **7.70** | 11.32 |
| `build` PPTX only (4 slides) | `examples/demo.yaml` | **8.76** | 12.71 |
| `build` PPTX from Markdown (4 slides) | `examples/slides.md` | **~9** *(reproducible via `run_bench.py`)* | ~12 |
| `build` PPTX only (6 slides + PNG embed) | `examples/v02_showcase.yaml` | **14.06** | 15.68 |
| `build` PPTX + PNG QA grid (4 slides) | `examples/demo.yaml --preview` | **488.62** *(font scan + `resvg`)* | 643.03 |
| `inspect` existing `.pptx` (6 slides) | `showcase.pptx` | **6.51** | 8.16 |
| `patch` existing `.pptx` (lossless XML) | `examples/patch_demo.yaml` | **15.07** | 22.29 |
| `diff` two `.pptx` decks (6 slides) | `showcase.pptx` vs `patched.pptx` | **11.79** | 19.46 |

### Architecture comparison vs. legacy headless stacks

| Metric | Slidev / Marp + Chromium | LibreOffice Headless | `python-pptx` | **`deckc` (Rust)** |
| :--- | :---: | :---: | :---: | :---: |
| **Runtime Footprint** | ~520 MB | ~410 MB | ~85 MB | **2.49 MB single binary** |
| **PPTX Build (4–6 slides)** | ~2–3 s *(browser boot)* | ~1.5–2 s | ~300 ms *(Python startup)* | **~7–12 ms CLI** |
| **Deterministic Layout Lint** | None | None | None | **8 rules + `fix_hint`** |
| **Native Editable PPTX** | Mostly raster | Partial | Yes | **100% Native OOXML** |
| **Agent Integration** | External wrappers | None | Custom scripts | **Built-in MCP Server + Skill** |
| **Existing `.pptx` Tooling** | None | None | Manual XML | **`inspect` / `patch` / `diff`** |

---

## Quick Start

### One-Line Installer (macOS arm64 / Linux x86_64)

```bash
curl -fsSL https://raw.githubusercontent.com/longint2/deckc/main/install.sh | sh
deckc --version
```

### Install with Homebrew (macOS arm64 / Linux x86_64)

```bash
brew install longint2/tap/deckc
deckc --version
```

### GitHub Action (Lint & Build Slides in CI)

```yaml
- uses: longint2/deckc@v0.6.0
  with:
    input: docs/slides.md
    output: dist/slides.pptx
    preview: dist/grid.png
    strict: "true"
```

### Download Prebuilt Binary (No Rust Required)

**macOS (Apple Silicon / arm64):**
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-macos-arm64 -o deckc
chmod +x deckc
./deckc --version
```

**Linux (x86_64):**
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-linux-x86_64 -o deckc
chmod +x deckc
./deckc --version
```

**Windows (x86_64):** Download [`deckc-windows-x86_64.exe`](https://github.com/longint2/deckc/releases/latest/download/deckc-windows-x86_64.exe) from the [latest release](https://github.com/longint2/deckc/releases/latest).

> Tip: Move `deckc` into a directory on your `PATH` (for example `mv deckc /usr/local/bin/deckc`) to run `deckc` from anywhere.

### Build from source (Rust 1.88+)

```bash
git clone https://github.com/longint2/deckc.git
cd deckc
cargo build --release
```

The standalone binary is at `target/release/deckc` (~2.5 MB).

### Install as an Agent Skill

Let Claude Code, Codex, Cursor, or Antigravity compile and lint native `.pptx` decks automatically:

```bash
npx skills add longint2/deckc
```

### Agent Lifecycle Commands

```bash
# Assumes `deckc` is on your PATH (or replace with `./deckc` / `./target/release/deckc`)

# 1. Give an AI agent the complete <800-token IR cheat sheet
deckc schema

# 2. Scaffold a starter deck
deckc init demo.yaml

# 3. Run deterministic layout, overflow, contrast, and asset checks
deckc check examples/v02_showcase.yaml --json

# 4. Compile native editable .pptx + 1-image full-deck QA grid
deckc build examples/v02_showcase.yaml \
  -o showcase.pptx --preview grid.png --strict

# 5. Reverse-summarize ANY existing .pptx into compact text/JSON
deckc inspect showcase.pptx --json

# 6. Losslessly patch text in any existing .pptx (preserves masters, layouts & media)
deckc patch showcase.pptx --ops examples/patch_demo.yaml -o updated.pptx

# 7. Git-style structured diff between two .pptx decks
deckc diff showcase.pptx updated.pptx
```

---

## Self-Correcting Deterministic Linter

Run `deckc check examples/bad_deck.yaml --json` on a broken deck and `deckc` returns machine-actionable diagnostics:

```json
{
  "errors": 2,
  "warnings": 1,
  "slides_checked": 1,
  "diagnostics": [
    {
      "code": "E001_TEXT_OVERFLOW",
      "severity": "error",
      "slide_id": "bad1",
      "node_path": "bad1.card[0].bullets[0]",
      "message": "Text overflows its container or slide bottom by 98.7pt.",
      "measured": "intrinsic_h=142.2pt, available_h=43.5pt, overflow=98.7pt, chars=238",
      "fix_hint": "Shorten copy by ~137 chars, lower font_size from 15 to 13, increase card height by 111pt, or split into 2 slides."
    },
    {
      "code": "E003_LOW_CONTRAST",
      "severity": "error",
      "slide_id": "bad1",
      "node_path": "bad1.card[1].text[0]",
      "message": "WCAG contrast ratio 1.17:1 is below 4.5:1 (#222938 on #131C2E).",
      "measured": "ratio=1.17, threshold=4.5",
      "fix_hint": "Change text color from #222938 to #F8FAFC (high contrast on #131C2E)."
    }
  ]
}
```

### Built-in Lint Rules
- **`E001_TEXT_OVERFLOW`**: Real font glyph width & CJK/Latin line-wrap measurement vs container & slide bounds.
- **`E002_ELEMENT_OVERLAP`**: Pairwise bounding-box collision detection across leaf elements.
- **`E003_LOW_CONTRAST`**: WCAG 2.1 contrast ratio check with automatic high-contrast color recommendation.
- **`E004_INVALID_CHART`**: Validates non-empty, equal-length chart series.
- **`E005_MISSING_IMAGE`**: Catches missing local PNG/JPEG assets before packaging.
- **`W001_DENSITY_TOO_HIGH`**: Flags overcrowded slides (> 62% coverage).
- **`W002_VISUAL_IMBALANCE`**: Computes content area centroid to catch heavily skewed slides.
- **`W003_FONT_TOO_SMALL`**: Flags text smaller than `12pt`.

---

## Supported Primitives (v0.6)

- **Layouts**: `hero`, `stack`, `row`, `col`, `grid` (powered by pure-Rust `taffy` Flexbox/Grid)
- **Themes**: `obsidian-dark`, `swiss-light`, `editorial`
- **Nodes**: `heading`, `text`, `bullets`, `stat`, `card`, `table`, `chart` (`bar` / `hbar` / `line`), `flow`, `image`
- **Speaker Notes & Live Preview**: native OOXML `notesSlides` (`<!-- notes: ... -->` / `notes:`), `deckc watch` pure-Rust live-reload browser studio
- **Existing Deck Tooling**: `inspect` (reverse-summarize any `.pptx`), `to-md` (bidirectional `.pptx` → Markdown), `patch` (lossless in-place text edits), `diff` (slide-by-slide structural diff)

See [examples/v02_showcase.yaml](examples/v02_showcase.yaml) for a full 6-slide example.

---

## License

MIT — see [LICENSE](LICENSE).
