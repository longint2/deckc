# Security Policy

## Local-First Execution

`deckc` is a 100% local, offline Rust binary:
- No outbound network requests or telemetry.
- No browser runtime (Chromium), Node.js, or Python subprocesses.
- When running the built-in stdio MCP server with `--root <dir>`, all file reads and writes are sandboxed inside `<dir>` (`..` traversal and symlink escapes are rejected), and `deck_patch` refuses in-place overwrites.
- `deckc watch` binds to `127.0.0.1` by default and serves read-only previews of the target file.

## Reporting a Vulnerability

Please report security issues privately via GitHub Security Advisories at:
https://github.com/longint2/deckc/security/advisories/new
