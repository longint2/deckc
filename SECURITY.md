# Security Policy

## Supported Versions

Security updates are provided for the latest minor release of `deckc`:

| Version | Supported |
| ------- | --------- |
| 0.6.x   | Yes       |
| < 0.6   | No        |

## Local-First Execution

`deckc` is a 100% local, offline Rust binary:
- No outbound network requests or telemetry.
- No browser runtime (Chromium), Node.js, or Python subprocesses.
- When running the built-in stdio MCP server with `--root <dir>`, all file reads and writes are sandboxed inside `<dir>` (`..` traversal and symlink escapes are rejected), and `deck_patch` refuses in-place overwrites.
- `deckc watch` binds to `127.0.0.1` by default and serves read-only previews of the target file.

## Reporting a Vulnerability

Please do not open public GitHub issues for security vulnerabilities.
Report security issues privately via GitHub Security Advisories:

https://github.com/longint2/deckc/security/advisories/new

We aim to acknowledge reports within 72 hours and provide a fix or mitigation plan promptly.
