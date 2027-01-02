# `deckc` — 纯 Rust Markdown / YAML 原生 `.pptx` 编译器

[![CI](https://github.com/longint2/deckc/actions/workflows/ci.yml/badge.svg)](https://github.com/longint2/deckc/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/longint2/deckc?style=flat-square&color=10B981)](https://github.com/longint2/deckc/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![在线演示](https://img.shields.io/badge/Live_Demo-%E4%BA%A4%E4%BA%92%E5%BC%8F%E6%BC%94%E7%BB%83%E5%9C%BA-38BDF8?style=flat-square)](https://longint2.github.io/deckc/)
[![Official MCP Registry](https://img.shields.io/badge/MCP_Registry-io.github.longint2%2Fdeckc-6366F1?style=flat-square)](https://registry.modelcontextprotocol.io/v0.1/servers/io.github.longint2%2Fdeckc/versions/latest)
[![deckc MCP server](https://glama.ai/mcp/servers/longint2/deckc/badges/score.svg)](https://glama.ai/mcp/servers/longint2/deckc)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-longint2-deckc-43aa3748/badge.svg)](https://www.tensorblock.co/mcp/servers/github-longint2-deckc-43aa3748)


[English](README.md) · **简体中文** · **[在线交互式演示 ↗](https://longint2.github.io/deckc/)** · [Rust 架构实现实录 (EN)](https://longint2.github.io/deckc/architecture.html)

> **2.6 MB 单体 Rust 可执行文件。无需 Chromium、无需 Node、无需 Python、无需 Pandoc、无需 LibreOffice。**  
> 在约 8 ms 内将标准 **Markdown（`.md`）** 或声明式 **YAML** 直接编译为 **100% 原生可编辑的 `.pptx`**（含原生 OOXML 演讲者备注）—— 内置确定性排版 Lint（附带 `fix_hint`）、**零依赖实时热重载预览台**（`deckc watch`）、**双向 `.pptx` → `.md` 转换**（`deckc to-md`）、5 套多主题行业模板、单图全册视觉 QA 网格预览、存量 `.pptx` 反向解析/无损补丁/Diff、**GitHub Action**，以及**内置零依赖 stdio MCP Server**（`deckc mcp --root`）。

![deckc 确定性 Lint、编译预览与无损 Patch/Diff 闭环演示](assets/demo.gif)

<details>
<summary>查看高分辨率 6 页输出总览网格（<code>assets/v02_grid.png</code>）</summary>

![deckc 6 页示例总览网格](assets/v02_grid.png)

</details>

---

## 为什么做 `deckc`？

绝大多数演示文稿工具都是为**人类视觉和鼠标拖拽**（PowerPoint、Keynote、Figma）或**前端开发者**（Slidev、Marp、Remotion）设计的。当 AI Agent 尝试驱动这些工具时，通常会遇到三类痛点：

1. **静默排版故障**：文字溢出卡片、元素彼此遮挡、深底深字导致不可读 —— 却没有任何确定性的报错反馈。
2. **环境与 Token 膨胀**：拉起 Chromium + Node（~500 MB）或把上百个 MCP 工具 Schema 塞进上下文，既烧 Token 又拖慢多 Agent 并发执行。
3. **产物不可编辑**：基于截图的 HTML 转 PPTX 流水线只会产出静态栅格图片，人类无法在 PowerPoint 中继续二次编辑。

**`deckc` 把制作幻灯片当作编译代码来处理：**

```text
Agent 编写 deck.yaml（<800 Token 的声明式 Schema）
   │
   ▼  5 ms
deckc check deck.yaml --json   ──►  精准定位溢出 / 重叠 / WCAG 对比度问题 + fix_hint
   │  (0 errors)
   ▼  5 ms
deckc build deck.yaml -o out.pptx --preview grid.png
   ├──► out.pptx   (100% 原生可编辑 OOXML 形状、图表、表格、图片)
   └──► grid.png   (仅需 1 张图的视觉 Token 成本即可审阅整套幻灯片)
```

---

## v0.6.0 新特性：实时预览台、双向 Markdown 与演讲者备注

- **`deckc watch <slides.md|deck.yaml>`**：纯 Rust 零依赖实时热重载浏览器预览台（`http://127.0.0.1:4173`），包含缩略图导航、快捷键翻页、实时排版 Lint 诊断浮层、演讲者备注栏与一键下载原生 `.pptx`。
- **`deckc to-md <existing.pptx> -o slides.md`**：将任意存量 `.pptx`（含标题、要点、表格与演讲者备注）反向转换为干净可编辑的 `deckc` Markdown，同时已暴露为 `deck_to_markdown` MCP 工具。
- **原生 OOXML 演讲者备注**：在 Markdown 中写 `<!-- notes: ... -->` 或在 YAML 单页中写 `notes: "..."`，直接生成符合 PowerPoint / Keynote / Google Slides / LibreOffice 规范的 `ppt/notesSlides/notesSlideN.xml`。
- **GitHub Action 与一行安装脚本**：可在任意仓库 CI 中通过 `uses: longint2/deckc@v0.6.0` 自动拦截排版溢出/低对比度问题，或通过 `curl -fsSL https://raw.githubusercontent.com/longint2/deckc/main/install.sh | sh` 一键安装。

```bash
# 启动纯 Rust 零依赖实时热重载浏览器预览台
deckc watch examples/slides.md --port 4173

# 双向转换：把存量 .pptx 反向转成可编辑 Markdown
deckc to-md presentation.pptx -o slides.md
```

---

## 直接将标准 Markdown 编译为原生可编辑 `.pptx`

手头已有 Marp 风格（`---` 分页）的 Markdown 讲稿，或者一份普通 `README.md` / 设计文档？`deckc` 可零依赖直接校验并编译为原生 PowerPoint：

```bash
# 直接校验并编译 Markdown 为 100% 原生可编辑 .pptx
deckc check examples/slides.md --json
deckc build examples/slides.md -o slides.pptx --preview grid.png --strict

# 也可转成完整 deckc YAML 进一步精调版式
deckc from-md examples/slides.md -o deck.yaml
```

支持的 Markdown 语法：
- 可选 YAML frontmatter（`title`、`theme: obsidian-dark|swiss-light|editorial`、`aspect: "16:9"`）
- `---` 手动分页（若无 `---`，则自动按 `#` / `##` 标题拆页）
- `<!-- notes: ... -->` 注释自动转为原生 PowerPoint 演讲者备注（`notesSlides`）
- 同一页内 2–3 个 `### 卡片标题` 自动通过 `taffy` 排成双列/三列卡片网格
- 标准 GFM 表格直接转原生 PowerPoint 表格；`![说明](path.png)` 自动嵌入图片
- 支持在 Markdown 内直接写 ```` ```chart ```` 与 ```` ```flow ```` 代码块生成原生矢量图表和流程图

---

## 5 套内置行业模板（覆盖全部 3 套主题）

覆盖 `obsidian-dark`、`swiss-light` 与 `editorial` 三套主题，所有模板均已通过 `deckc check --strict`（0 errors、0 warnings）：

![deckc v0.4 5 套内置多主题行业模板成品展示](assets/templates_gallery.png)

```bash
deckc templates                          # 查看所有内置模板与主题
deckc init q4.yaml --template earnings   # swiss-light 季度经营与财报复盘
deckc init rfc.yaml --template arch      # obsidian-dark 系统架构评审 / RFC
deckc init talk.yaml --template defense  # editorial 学术论文 / 毕业答辩
deckc init ship.yaml --template launch   # obsidian-dark 产品发布会主视觉
deckc init sync.yaml --template weekly   # swiss-light 研发周报与迭代复盘
```

---

## 一行接入 AI Agent（内置零依赖 MCP Server）

`deckc` 在同一个 2.5 MB 二进制里直接内置了标准 **stdio JSON-RPC 2.0 MCP Server**，无需 Node/Python 运行时即可接入 Claude Code、Cursor、Codex 或 Claude Desktop：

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

`--root` 会将所有文件读写限制在项目目录沙箱内（拦截 `..` 路径穿越与软链接逃逸）。

| MCP 工具 | 说明 |
| :--- | :--- |
| `deck_schema` | 返回 `<800` Token 的 YAML IR 速查表与内置模板清单 |
| `deck_template` | 返回 `arch`、`launch`、`earnings`、`defense`、`weekly` 或 `demo` 起步模板 |
| `deck_check` | 对内联 YAML 或文件执行 8 条确定性 Lint，输出精确测量值与 `fix_hint` |
| `deck_build` | 编译原生 `.pptx`（默认 `strict: true`），支持 `return_preview_image: true` 在响应中直接返回 1 图 QA 网格 PNG |
| `deck_inspect` | 反向解析任意存量 `.pptx` 为结构化 JSON |
| `deck_patch` | 无损替换存量 `.pptx` 文本（强制拦截原地覆写输入文件） |
| `deck_diff` | 输出两份 `.pptx` 的逐页 Git 风格结构化差异 |
| `deck_to_markdown` | 将存量 `.pptx`（含表格与演讲者备注）反向转换为可编辑的 `deckc` Markdown |

### 在 Glama 上查看与在线试测

可在安装前访问 [`deckc` Glama MCP Server 页面](https://glama.ai/mcp/servers/longint2/deckc)：
- 浏览 7 个 MCP 工具详情与质量评分
- 使用 [MCP Inspector](https://glama.ai/mcp/inspector) 在线测试工具调用

<a href="https://glama.ai/mcp/servers/longint2/deckc"><img width="380" height="200" src="https://glama.ai/mcp/servers/longint2/deckc/badges/card.svg" alt="deckc MCP server" /></a>

---

## 可复现性能基准（Apple M3 Pro）

使用仓库内置的标准库脚本即可在本机复现所有 `deckc` 数据（无需额外依赖）：

```bash
cargo build --release
python3 bench/run_bench.py
```

### `deckc v0.5.0` 端到端 CLI 耗时（含操作系统进程启动开销）

单文件二进制体积：**2.49 MB**（`2,614,992` 字节，macOS arm64，`opt-level = "z"`，LTO + strip，已含 CLI、Markdown 编译器、6 套模板、`resvg` 渲染器与内置 MCP Server）。

| 操作 | 输入 | 中位数 (ms) | p95 (ms) |
| :--- | :--- | ---: | ---: |
| `check`（4 页，0 错误） | `examples/demo.yaml` | **8.03** | 11.47 |
| `check`（拦截 `E001`/`E003`） | `examples/bad_deck.yaml` | **7.70** | 11.32 |
| `build` 仅生成 PPTX（4 页） | `examples/demo.yaml` | **8.76** | 12.71 |
| `build` 从 Markdown 编译 PPTX（4 页） | `examples/slides.md` | **5.90** *(可用 `run_bench.py` 复现)* | ~10 |
| `build` 仅生成 PPTX（6 页 + 嵌入 PNG） | `examples/v02_showcase.yaml` | **14.06** | 15.68 |
| `build` PPTX + PNG 视觉网格（4 页） | `examples/demo.yaml --preview` | **488.62** *(含字体加载与 `resvg`)* | 643.03 |
| `inspect` 反向解析现有 `.pptx`（6 页） | `showcase.pptx` | **6.51** | 8.16 |
| `patch` 无损 XML 补丁 | `examples/patch_demo.yaml` | **15.07** | 22.29 |
| `diff` 两份 `.pptx` 对比（6 页） | `showcase.pptx` vs `patched.pptx` | **11.79** | 19.46 |

### 与传统无头方案的架构对比

| 指标 | Slidev / Marp + Chromium | LibreOffice Headless | `python-pptx` | **`deckc` (Rust)** |
| :--- | :---: | :---: | :---: | :---: |
| **运行时体积** | ~520 MB | ~410 MB | ~85 MB | **2.49 MB 单文件二进制** |
| **PPTX 构建（4–6 页）** | ~2–3 s *(含浏览器启动)* | ~1.5–2 s | ~300 ms *(含 Python 启动)* | **~7–12 ms CLI** |
| **确定性排版 Lint** | 无 | 无 | 无 | **8 条规则 + `fix_hint`** |
| **原生可编辑 PPTX** | 多为栅格图 | 部分支持 | 支持 | **100% 原生 OOXML** |
| **Agent 原生集成** | 外部包装 | 无 | 手写脚本 | **内置 MCP Server + Skill** |
| **存量 `.pptx` 工具链** | 无 | 无 | 需手动解析 XML | **`inspect` / `patch` / `diff`** |

---

## 快速开始

### 一行脚本安装（macOS arm64 / Linux x86_64）

```bash
curl -fsSL https://raw.githubusercontent.com/longint2/deckc/main/install.sh | sh
deckc --version
```

### 使用 Homebrew 安装（macOS arm64 / Linux x86_64）

```bash
brew install longint2/tap/deckc
deckc --version
```

### GitHub Action（在 CI 中自动校验并编译 PPTX）

```yaml
- uses: longint2/deckc@v0.6.0
  with:
    input: docs/slides.md
    output: dist/slides.pptx
    preview: dist/grid.png
    strict: "true"
```

### 下载预编译二进制（无需安装 Rust）

**macOS (Apple Silicon / arm64)：**
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-macos-arm64 -o deckc
chmod +x deckc
./deckc --version
```

**Linux (x86_64)：**
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-linux-x86_64 -o deckc
chmod +x deckc
./deckc --version
```

**Windows (x86_64)：** 从 [Latest Release](https://github.com/longint2/deckc/releases/latest) 直接下载 [`deckc-windows-x86_64.exe`](https://github.com/longint2/deckc/releases/latest/download/deckc-windows-x86_64.exe)。

> 提示：将 `deckc` 移动到 `PATH` 目录（例如 `mv deckc /usr/local/bin/deckc`）即可在任意目录直接执行 `deckc`。

### 从源码构建（Rust 1.88+）

```bash
git clone https://github.com/longint2/deckc.git
cd deckc
cargo build --release
```

编译生成的独立可执行文件位于 `target/release/deckc`（约 2.5 MB）。

### 安装为 Agent Skill

让 Claude Code、Codex、Cursor 或 Antigravity 自动使用 `deckc` 校验并编译原生 `.pptx`：

```bash
npx skills add longint2/deckc
```

### Agent 全生命周期命令

```bash
# 假设 `deckc` 已加入 PATH（否则替换为 `./deckc` 或 `./target/release/deckc`）

# 1. 向 AI Agent 输出完整且 <800 Token 的 IR 速查表
deckc schema

# 2. 生成一份入门示例 YAML
deckc init demo.yaml

# 3. 执行确定性的排版、溢出、对比度与资源检查
deckc check examples/v02_showcase.yaml --json

# 4. 编译原生可编辑 .pptx + 单图整套幻灯片 QA 预览网格
deckc build examples/v02_showcase.yaml \
  -o showcase.pptx --preview grid.png --strict

# 5. 将任意现有 .pptx 反向汇总为紧凑的文本/JSON 结构
deckc inspect showcase.pptx --json

# 6. 无损替换任意现有 .pptx 中的文本（完整保留母版、版式与媒体资源）
deckc patch showcase.pptx --ops examples/patch_demo.yaml -o updated.pptx

# 7. 以 Git 风格输出两份 .pptx 之间的结构化差异
deckc diff showcase.pptx updated.pptx
```

---

## 可自修复的确定性 Linter

对存在排版问题的文稿运行 `deckc check examples/bad_deck.yaml --json`，`deckc` 会返回机器可直接执行的诊断结果：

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

### 内置 Lint 规则
- **`E001_TEXT_OVERFLOW`**：基于真实字形宽度与中日韩/拉丁换行测算，对比容器与页面边界检测文字溢出。
- **`E002_ELEMENT_OVERLAP`**：对叶子元素进行两两包围盒碰撞检测。
- **`E003_LOW_CONTRAST`**：WCAG 2.1 对比度校验，并自动推荐高对比度替代色。
- **`E004_INVALID_CHART`**：校验图表数据系列非空且长度一致。
- **`E005_MISSING_IMAGE`**：在打包前提前捕获缺失的本地 PNG/JPEG 图片资源。
- **`W001_DENSITY_TOO_HIGH`**：标记版面过于拥挤的幻灯片（内容覆盖率 > 62%）。
- **`W002_VISUAL_IMBALANCE`**：通过内容区域质心计算，识别视觉重心严重偏移的页面。
- **`W003_FONT_TOO_SMALL`**：标记小于 `12pt` 的过小字号。

---

## 支持的排版原语（v0.6）

- **布局（Layouts）**：`hero`、`stack`、`row`、`col`、`grid`（由纯 Rust 引擎 `taffy` 提供 Flexbox/Grid 布局计算）
- **主题（Themes）**：`obsidian-dark`、`swiss-light`、`editorial`
- **节点（Nodes）**：`heading`、`text`、`bullets`、`stat`、`card`、`table`、`chart`（`bar` / `hbar` / `line`）、`flow`、`image`
- **演讲者备注与实时预览**：原生 OOXML `notesSlides`（`<!-- notes: ... -->` / `notes:`）、`deckc watch` 纯 Rust 零依赖实时热重载预览台
- **存量 PPTX 工具链**：`inspect`（反向解析任意 `.pptx`）、`to-md`（双向 `.pptx` → Markdown）、`patch`（无损原地文本替换）、`diff`（逐页结构化对比）
- **Official MCP Registry**：`mcp-name: io.github.longint2/deckc`（Releases 提供一键安装多平台 `.mcpb` 桌面扩展包）

完整 6 页示例请参考 [examples/v02_showcase.yaml](examples/v02_showcase.yaml)。

---

## 开源协议

MIT — 详见 [LICENSE](LICENSE)。
