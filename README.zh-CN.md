# `deckc` — Agent 原生的无头 PPT 编译器

[![CI](https://github.com/longint2/deckc/actions/workflows/ci.yml/badge.svg)](https://github.com/longint2/deckc/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/longint2/deckc?style=flat-square&color=10B981)](https://github.com/longint2/deckc/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![在线演示](https://img.shields.io/badge/Live_Demo-%E4%BA%A4%E4%BA%92%E5%BC%8F%E6%BC%94%E7%BB%83%E5%9C%BA-38BDF8?style=flat-square)](https://longint2.github.io/deckc/)

[English](README.md) · **简体中文** · **[在线交互式演示 ↗](https://longint2.github.io/deckc/)**

> **2.3 MB 单体 Rust 可执行文件。无需 Chromium、无需 Node、无需 Python、无需 LibreOffice。**  
> 在约 5 ms 内将简洁的声明式 YAML 编译为 **100% 原生可编辑的 `.pptx`** —— 内置确定性排版 Lint（附带 `fix_hint`）、单图整套幻灯片视觉 QA 网格预览，以及现有 `.pptx` 的反向解析与无损补丁能力。

![deckc v0.2 6 页示例总览网格](assets/v02_grid.png)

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

## 性能基准快照（Apple Silicon）

| 指标 | Slidev / Marp + Chromium | LibreOffice Headless | `python-pptx` | **`deckc` (Rust)** |
| :--- | :---: | :---: | :---: | :---: |
| **运行时体积** | ~520 MB | ~410 MB | ~85 MB | **2.3 MB 单文件二进制** |
| **冷启动构建（4–6 页）** | ~2,400 ms | ~1,850 ms | ~320 ms | **~4.6 ms** |
| **确定性排版 Lint** | 无 | 无 | 无 | **8 条规则 + `fix_hint`** |
| **原生可编辑 PPTX** | 多为栅格图 | 部分支持 | 支持 | **100% 原生 OOXML** |
| **反向 PPTX 摘要** | 无 | 无 | 需手动解析 XML | **`deckc inspect` (2.7 ms)** |

---

## 快速开始

### 使用 Homebrew 安装（macOS arm64 / Linux x86_64）

```bash
brew install longint2/tap/deckc
deckc --version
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

编译生成的独立可执行文件位于 `target/release/deckc`（约 2.3 MB）。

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
  "diagnostics": [
    {
      "code": "E001_TEXT_OVERFLOW",
      "severity": "error",
      "node_path": "bad1.card[0].bullets[0]",
      "message": "Text overflows its container or slide bottom by 78.0pt.",
      "fix_hint": "Shorten copy by ~108 chars, lower font_size from 15 to 13, increase card height by 90pt, or split into 2 slides."
    },
    {
      "code": "E003_LOW_CONTRAST",
      "severity": "error",
      "node_path": "bad1.card[1].text[0]",
      "message": "WCAG contrast ratio 1.17:1 is below 4.5:1 (#222938 on #131C2E).",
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

## 支持的排版原语（v0.3）

- **布局（Layouts）**：`hero`、`stack`、`row`、`col`、`grid`（由纯 Rust 引擎 `taffy` 提供 Flexbox/Grid 布局计算）
- **主题（Themes）**：`obsidian-dark`、`swiss-light`、`editorial`
- **节点（Nodes）**：`heading`、`text`、`bullets`、`stat`、`card`、`table`、`chart`（`bar` / `hbar` / `line`）、`flow`、`image`
- **存量 PPTX 工具链**：`inspect`（反向解析任意 `.pptx`）、`patch`（无损原地文本替换）、`diff`（逐页结构化对比）

完整 6 页示例请参考 [examples/v02_showcase.yaml](examples/v02_showcase.yaml)。

---

## 开源协议

MIT — 详见 [LICENSE](LICENSE)。
