# Installing `deckc` MCP Server (Agent & Cline Setup Guide)

`deckc` is a single ~2.5 MB pure-Rust binary with a built-in zero-dependency stdio JSON-RPC 2.0 MCP server (`deckc mcp --root <dir>`). It requires no Node.js, Python, Chromium, Pandoc, or LibreOffice.

## 1. Install the `deckc` binary

Choose the command for the host OS:

### macOS (Apple Silicon / arm64) or Linux (x86_64) via Homebrew
```bash
brew install longint2/tap/deckc
```

### Direct Prebuilt Binary (macOS arm64)
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-macos-arm64 -o /usr/local/bin/deckc
chmod +x /usr/local/bin/deckc
```

### Direct Prebuilt Binary (Linux x86_64)
```bash
curl -fsSL https://github.com/longint2/deckc/releases/latest/download/deckc-linux-x86_64 -o /usr/local/bin/deckc
chmod +x /usr/local/bin/deckc
```

### Windows (x86_64)
Download `deckc-windows-x86_64.exe` from https://github.com/longint2/deckc/releases/latest and place it on `PATH` as `deckc.exe`.

### Build from Source (any platform, Rust 1.88+)
```bash
git clone https://github.com/longint2/deckc.git
cd deckc && cargo build --release --locked
```

Verify installation:
```bash
deckc --version
```

## 2. Configure the MCP Client

Add `deckc` to your MCP client configuration (replace `/path/to/workspace` with the project directory you want to sandbox):

```json
{
  "mcpServers": {
    "deckc": {
      "command": "deckc",
      "args": ["mcp", "--root", "/path/to/workspace"]
    }
  }
}
```

- **No API keys or cloud accounts required.** `deckc` runs 100% locally and offline.
- **`--root` sandbox:** All file reads and writes are canonicalized and confined inside `--root` (blocking `..` traversal and symlink escapes), and `deck_patch` refuses in-place overwrites of source `.pptx` files.

## 3. Available MCP Tools (7)

| Tool | Purpose |
| :--- | :--- |
| `deck_schema` | Returns the compact `<800`-token YAML IR reference and built-in template catalog |
| `deck_template` | Returns starter YAML for `arch`, `launch`, `earnings`, `defense`, `weekly`, or `demo` |
| `deck_check` | Runs 8 deterministic layout & WCAG 2.1 lint rules on inline YAML, inline Markdown, or a file path, returning `measured` + `fix_hint` |
| `deck_build` | Compiles Markdown or YAML into native editable `.pptx` (`strict: true` by default) and can return the 1-image QA grid inline as an MCP `image` block (`return_preview_image: true`) |
| `deck_inspect` | Reverse-summarizes any existing `.pptx` into structured JSON |
| `deck_patch` | Losslessly replaces text inside an existing `.pptx` to a new output path |
| `deck_diff` | Computes a Git-style slide-by-slide structural diff between two `.pptx` files |

## 4. Smoke-Test the Stdio Handshake

```bash
printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"1.0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | deckc mcp --root .
```
