use crate::{font, inspect, ir, layout, linter, markdown, patch, pptx, preview, templates};
use base64::Engine as _;
use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};

const SERVER_NAME: &str = "deckc";
const DEFAULT_PROTOCOL: &str = "2024-11-05";

/// Run the zero-dependency JSON-RPC 2.0 MCP server over stdio.
pub fn run_stdio(root: Option<PathBuf>) -> Result<(), String> {
    let canonical_root = match root {
        Some(r) => {
            let canon = fs::canonicalize(&r)
                .map_err(|e| format!("Invalid --root directory {}: {}", r.display(), e))?;
            if !canon.is_dir() {
                return Err(format!("--root path is not a directory: {}", canon.display()));
            }
            Some(canon)
        }
        None => None,
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("MCP stdin read error: {}", e))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_request_line(trimmed, canonical_root.as_deref()) {
            writeln!(out, "{}", resp).map_err(|e| format!("MCP stdout write error: {}", e))?;
            out.flush().map_err(|e| format!("MCP stdout flush error: {}", e))?;
        }
    }
    Ok(())
}

/// Process one JSON-RPC 2.0 line. Returns `None` for notifications (no `id`).
pub fn handle_request_line(line: &str, root: Option<&Path>) -> Option<String> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(
                json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {}", e) }
                })
                .to_string(),
            );
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // JSON-RPC notifications have no "id" and must not receive a response.
    let Some(id_val) = id else {
        return None;
    };

    let response = match method {
        "initialize" => {
            let client_ver = params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or(DEFAULT_PROTOCOL);
            json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "protocolVersion": client_ver,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": SERVER_NAME,
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            })
        }
        "ping" => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {}
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "tools": tool_definitions()
            }
        }),
        "tools/call" => {
            let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let result = dispatch_tool(tool_name, &args, root);
            json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": result
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {}", method)
            }
        }),
    };

    Some(response.to_string())
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "deck_schema",
            "description": "Return the concise (<800-token) deckc YAML IR specification and available starter templates.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "deck_template",
            "description": "Return a ready-to-edit YAML deck template (demo, arch, launch, earnings, defense, weekly) or list all templates if name is omitted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Template name: demo, arch, launch, earnings, defense, or weekly"
                    }
                }
            }
        },
        {
            "name": "deck_check",
            "description": "Run deckc's 8 deterministic layout, overflow, overlap, and WCAG 2.1 contrast rules. Returns exact measurements and fix_hint JSON.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "yaml": {
                        "type": "string",
                        "description": "Inline deck YAML content (preferred for fast self-correction loops)"
                    },
                    "markdown": {
                        "type": "string",
                        "description": "Inline Markdown (.md) slide deck content (alternative to yaml)"
                    },
                    "input_path": {
                        "type": "string",
                        "description": "Path to a deck .yaml or .md file (alternative to inline yaml/markdown)"
                    }
                }
            }
        },
        {
            "name": "deck_build",
            "description": "Compile deck YAML into a 100% native editable .pptx file, optionally writing a 1-image QA grid PNG or returning it inline as an image block.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "yaml": {
                        "type": "string",
                        "description": "Inline deck YAML content"
                    },
                    "markdown": {
                        "type": "string",
                        "description": "Inline Markdown (.md) slide deck content"
                    },
                    "input_path": {
                        "type": "string",
                        "description": "Path to a deck .yaml or .md file (alternative to inline yaml/markdown)"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Destination .pptx file path"
                    },
                    "preview_path": {
                        "type": "string",
                        "description": "Optional path to save the 1-image full-deck QA grid PNG"
                    },
                    "return_preview_image": {
                        "type": "boolean",
                        "description": "If true, also attach the rendered 1-image QA grid PNG directly in the MCP response"
                    },
                    "strict": {
                        "type": "boolean",
                        "description": "Abort build if lint errors > 0 (default: true)"
                    }
                },
                "required": ["output_path"]
            }
        },
        {
            "name": "deck_inspect",
            "description": "Reverse-summarize any existing .pptx archive into slide dimensions, color palette, texts, and shape/table/image counts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": {
                        "type": "string",
                        "description": "Path to existing .pptx file"
                    }
                },
                "required": ["input_path"]
            }
        },
        {
            "name": "deck_patch",
            "description": "Losslessly replace text inside an existing .pptx archive while preserving slide masters, layouts, styles, and media.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": {
                        "type": "string",
                        "description": "Source .pptx path"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Destination .pptx path (must be distinct from input_path)"
                    },
                    "ops_path": {
                        "type": "string",
                        "description": "Path to a YAML patch file (alternative to inline replace rules)"
                    },
                    "replace": {
                        "type": "array",
                        "description": "Inline replacement rules: [{ slide?: 1, find: \"old\", to: \"new\" }]",
                        "items": {
                            "type": "object",
                            "properties": {
                                "slide": { "type": "integer" },
                                "find": { "type": "string" },
                                "to": { "type": "string" }
                            },
                            "required": ["find", "to"]
                        }
                    }
                },
                "required": ["input_path", "output_path"]
            }
        },
        {
            "name": "deck_diff",
            "description": "Compute a Git-style slide-by-slide text, palette, and structural diff between two .pptx files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "from_path": {
                        "type": "string",
                        "description": "Baseline .pptx path"
                    },
                    "to_path": {
                        "type": "string",
                        "description": "Updated .pptx path"
                    }
                },
                "required": ["from_path", "to_path"]
            }
        },
        {
            "name": "deck_to_markdown",
            "description": "Reverse-compile an existing .pptx archive (including tables and speaker notes) into clean, editable deckc Markdown.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": {
                        "type": "string",
                        "description": "Path to the .pptx file to convert"
                    },
                    "output_path": {
                        "type": "string",
                        "description": "Optional .md path to write the generated Markdown to"
                    }
                },
                "required": ["input_path"]
            }
        }
    ])
}

fn ok_text(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn err_text(msg: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": msg }],
        "isError": true
    })
}

fn resolve_path(raw: &str, root: Option<&Path>, must_exist: bool) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("Path cannot be empty".to_string());
    }
    let raw_path = Path::new(raw);
    let candidate = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else if let Some(r) = root {
        r.join(raw_path)
    } else {
        std::env::current_dir()
            .map_err(|e| format!("Cannot read current directory: {}", e))?
            .join(raw_path)
    };

    if must_exist {
        let canon = fs::canonicalize(&candidate)
            .map_err(|e| format!("Cannot access {}: {}", candidate.display(), e))?;
        if let Some(r) = root {
            if !canon.starts_with(r) {
                return Err(format!(
                    "Path '{}' escapes --root '{}'",
                    raw,
                    r.display()
                ));
            }
        }
        return Ok(canon);
    }

    // For output paths that may not exist yet: canonicalize nearest existing ancestor
    // and ensure no `..` components escape `--root`.
    let mut existing = candidate.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                tail.push(name.to_os_string());
                if !existing.pop() {
                    break;
                }
            }
            None => break,
        }
    }
    // Reject explicit parent traversal or writing through symlinks when rooted
    if root.is_some() {
        if raw_path
            .components()
            .any(|c| matches!(c, Component::ParentDir))
        {
            return Err(format!(
                "Path '{}' contains '..' which is disallowed under --root",
                raw
            ));
        }
        if candidate
            .symlink_metadata()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Err(format!(
                "Refusing to write through symlink '{}' under --root",
                raw
            ));
        }
    }

    let base_canon = fs::canonicalize(&existing)
        .map_err(|e| format!("Invalid parent directory for {}: {}", candidate.display(), e))?;
    let mut resolved = base_canon;
    for seg in tail.into_iter().rev() {
        resolved.push(seg);
    }
    if let Some(r) = root {
        if !resolved.starts_with(r) {
            return Err(format!(
                "Path '{}' escapes --root '{}'",
                raw,
                r.display()
            ));
        }
    }
    Ok(resolved)
}

fn load_deck_from_args(args: &Value, root: Option<&Path>) -> Result<ir::DeckFile, String> {
    if let Some(yaml) = args.get("yaml").and_then(|v| v.as_str()) {
        serde_yaml::from_str(yaml).map_err(|e| format!("Invalid deck YAML: {}", e))
    } else if let Some(md) = args.get("markdown").and_then(|v| v.as_str()) {
        markdown::parse_markdown_deck(md, "Untitled Deck")
    } else if let Some(path_str) = args.get("input_path").and_then(|v| v.as_str()) {
        let p = resolve_path(path_str, root, true)?;
        let content =
            fs::read_to_string(&p).map_err(|e| format!("Cannot read {}: {}", p.display(), e))?;
        let is_md = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| matches!(ext.to_lowercase().as_str(), "md" | "markdown" | "mdx"))
            .unwrap_or(false);
        if is_md {
            let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled Deck");
            markdown::parse_markdown_deck(&content, title)
        } else {
            serde_yaml::from_str(&content)
                .map_err(|e| format!("Invalid deck YAML ({}): {}", p.display(), e))
        }
    } else {
        Err("Provide 'yaml', 'markdown', or 'input_path'".to_string())
    }
}

fn ensure_distinct_paths(input: &Path, output: &Path) -> Result<(), String> {
    if output.exists() {
        let in_c = fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
        let out_c = fs::canonicalize(output).unwrap_or_else(|_| output.to_path_buf());
        if in_c == out_c {
            return Err(
                "output_path must resolve to a different file than input_path (in-place overwrite is disallowed)"
                    .to_string(),
            );
        }
    }
    Ok(())
}

fn dispatch_tool(name: &str, args: &Value, root: Option<&Path>) -> Value {
    match name {
        "deck_schema" => {
            let tpl_summary: Vec<String> = templates::list_templates()
                .into_iter()
                .map(|t| format!("  - {} ({}): {}", t.name, t.theme, t.description))
                .collect();
            let text = format!(
                "{}\nBuilt-in Templates (call deck_template):\n{}\n",
                ir::SCHEMA_GUIDE,
                tpl_summary.join("\n")
            );
            ok_text(text)
        }
        "deck_template" => {
            if let Some(tname) = args.get("name").and_then(|v| v.as_str()) {
                match templates::get_template(tname) {
                    Some(t) => ok_text(t.yaml.to_string()),
                    None => err_text(format!(
                        "Unknown template '{}'. Available: demo, arch, launch, earnings, defense, weekly",
                        tname
                    )),
                }
            } else {
                ok_text(serde_json::to_string_pretty(&templates::list_templates()).unwrap())
            }
        }
        "deck_check" => {
            let deck = match load_deck_from_args(args, root) {
                Ok(d) => d,
                Err(e) => return err_text(e),
            };
            let fonts = font::FontMetrics::load_system();
            let laid_out = layout::layout_deck(&deck, &fonts);
            let report = linter::lint_deck(&laid_out);
            ok_text(serde_json::to_string_pretty(&report).unwrap())
        }
        "deck_build" => {
            let deck = match load_deck_from_args(args, root) {
                Ok(d) => d,
                Err(e) => return err_text(e),
            };
            let Some(out_raw) = args.get("output_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'output_path'".to_string());
            };
            let out_path = match resolve_path(out_raw, root, false) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            if let Some(parent) = out_path.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    return err_text(format!("Failed to create output directory: {}", e));
                }
            }

            let strict = args.get("strict").and_then(|v| v.as_bool()).unwrap_or(true);
            let fonts = font::FontMetrics::load_system();
            let laid_out = layout::layout_deck(&deck, &fonts);
            let report = linter::lint_deck(&laid_out);

            if strict && report.errors > 0 {
                return err_text(format!(
                    "Build aborted (strict=true): {} layout error(s).\n{}",
                    report.errors,
                    serde_json::to_string_pretty(&report).unwrap()
                ));
            }

            if let Err(e) = pptx::write_pptx(&laid_out, &out_path) {
                return err_text(e);
            }

            let mut preview_saved: Option<String> = None;
            let mut preview_b64: Option<String> = None;
            let return_img = args
                .get("return_preview_image")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let preview_raw = args.get("preview_path").and_then(|v| v.as_str());

            if preview_raw.is_some() || return_img {
                let png_bytes =
                    match preview::render_grid_png_bytes(&laid_out, fonts.font_path.as_deref()) {
                        Ok(b) => b,
                        Err(e) => return err_text(format!("Preview render error: {}", e)),
                    };
                if let Some(p_raw) = preview_raw {
                    let p_path = match resolve_path(p_raw, root, false) {
                        Ok(p) => p,
                        Err(e) => return err_text(e),
                    };
                    if let Err(e) = fs::write(&p_path, &png_bytes) {
                        return err_text(format!("Failed writing preview PNG: {}", e));
                    }
                    preview_saved = Some(p_path.display().to_string());
                }
                if return_img {
                    preview_b64 = Some(base64::engine::general_purpose::STANDARD.encode(&png_bytes));
                }
            }

            let summary = json!({
                "output_path": out_path.display().to_string(),
                "slides": laid_out.slides.len(),
                "errors": report.errors,
                "warnings": report.warnings,
                "preview_path": preview_saved,
                "diagnostics": report.diagnostics
            });
            let mut content = vec![json!({
                "type": "text",
                "text": serde_json::to_string_pretty(&summary).unwrap()
            })];
            if let Some(b64) = preview_b64 {
                content.push(json!({
                    "type": "image",
                    "data": b64,
                    "mimeType": "image/png"
                }));
            }
            json!({
                "content": content,
                "isError": false
            })
        }
        "deck_inspect" => {
            let Some(in_raw) = args.get("input_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'input_path'".to_string());
            };
            let in_path = match resolve_path(in_raw, root, true) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            match inspect::inspect_pptx(&in_path) {
                Ok(report) => ok_text(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => err_text(e),
            }
        }
        "deck_patch" => {
            let Some(in_raw) = args.get("input_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'input_path'".to_string());
            };
            let Some(out_raw) = args.get("output_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'output_path'".to_string());
            };
            let in_path = match resolve_path(in_raw, root, true) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            let out_path = match resolve_path(out_raw, root, false) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            if let Err(e) = ensure_distinct_paths(&in_path, &out_path) {
                return err_text(e);
            }

            let patch_file: patch::PatchFile = if let Some(rules_val) = args.get("replace") {
                match serde_json::from_value::<Vec<patch::ReplaceRule>>(rules_val.clone()) {
                    Ok(replace) => patch::PatchFile { replace },
                    Err(e) => return err_text(format!("Invalid 'replace' array: {}", e)),
                }
            } else if let Some(ops_raw) = args.get("ops_path").and_then(|v| v.as_str()) {
                let ops_path = match resolve_path(ops_raw, root, true) {
                    Ok(p) => p,
                    Err(e) => return err_text(e),
                };
                let ops_str = match fs::read_to_string(&ops_path) {
                    Ok(s) => s,
                    Err(e) => return err_text(format!("Cannot read ops file: {}", e)),
                };
                match serde_yaml::from_str(&ops_str) {
                    Ok(p) => p,
                    Err(e) => return err_text(format!("Invalid patch YAML: {}", e)),
                }
            } else {
                return err_text("Provide either 'replace' array or 'ops_path'".to_string());
            };

            match patch::apply_patch(&in_path, &patch_file, &out_path) {
                Ok(report) => ok_text(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => err_text(e),
            }
        }
        "deck_diff" => {
            let Some(from_raw) = args.get("from_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'from_path'".to_string());
            };
            let Some(to_raw) = args.get("to_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'to_path'".to_string());
            };
            let from_path = match resolve_path(from_raw, root, true) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            let to_path = match resolve_path(to_raw, root, true) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            match patch::diff_pptx(&from_path, &to_path) {
                Ok(report) => ok_text(serde_json::to_string_pretty(&report).unwrap()),
                Err(e) => err_text(e),
            }
        }
        "deck_to_markdown" => {
            let Some(in_raw) = args.get("input_path").and_then(|v| v.as_str()) else {
                return err_text("Missing required argument 'input_path'".to_string());
            };
            let in_path = match resolve_path(in_raw, root, true) {
                Ok(p) => p,
                Err(e) => return err_text(e),
            };
            let md = match inspect::pptx_to_markdown(&in_path) {
                Ok(m) => m,
                Err(e) => return err_text(e),
            };
            if let Some(out_raw) = args.get("output_path").and_then(|v| v.as_str()) {
                let out_path = match resolve_path(out_raw, root, false) {
                    Ok(p) => p,
                    Err(e) => return err_text(e),
                };
                if let Err(e) = fs::write(&out_path, &md) {
                    return err_text(format!("Failed writing Markdown: {}", e));
                }
            }
            ok_text(md)
        }
        _ => err_text(format!("Unknown tool: {}", name)),
    }
}
