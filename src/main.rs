mod font;
mod inspect;
mod ir;
mod layout;
mod linter;
mod markdown;
mod mcp;
mod patch;
mod pptx;
mod preview;
mod templates;
mod watch;

use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "deckc",
    version,
    about = "Agent-native headless PPT compiler with deterministic layout linting"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print concise (<800 token) IR quick reference for AI agents
    Schema,
    /// List built-in industry deck templates
    Templates {
        #[arg(long)]
        json: bool,
    },
    /// Generate a starter deck YAML file (supports --template arch|launch|earnings|defense|weekly|demo)
    Init {
        #[arg(default_value = "demo.yaml")]
        output: PathBuf,
        #[arg(short, long, default_value = "demo")]
        template: String,
    },
    /// Run a zero-dependency stdio MCP server for Claude Code, Cursor, Codex, and MCP clients
    Mcp {
        /// Optional root directory to sandbox all file reads and writes
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Convert a Markdown (.md) deck into editable deckc YAML IR
    FromMd {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Reverse-compile any existing .pptx file into clean, editable deckc Markdown (.md)
    ToMd {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Live-reload browser preview studio with real-time lint diagnostics and 1-click .pptx export
    Watch {
        input: PathBuf,
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(short, long, default_value_t = 4173)]
        port: u16,
    },
    /// Run deterministic layout, overflow, contrast, and balance checks (supports .yaml and .md)
    Check {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Compile deck YAML or Markdown (.md) into native editable .pptx (and optional 1-image grid preview)
    Build {
        input: PathBuf,
        #[arg(short, long, default_value = "out.pptx")]
        output: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        strict: bool,
    },
    /// Reverse-summarize any existing .pptx file into a compact agent-friendly tree
    Inspect {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Losslessly patch text inside an existing .pptx while preserving masters, styles & media
    Patch {
        input: PathBuf,
        #[arg(long)]
        ops: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Compute a structured slide-by-slide diff between two .pptx files
    Diff {
        from: PathBuf,
        to: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

fn is_markdown_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| matches!(ext.to_lowercase().as_str(), "md" | "markdown" | "mdx"))
        .unwrap_or(false)
}

fn load_deck(path: &PathBuf) -> Result<ir::DeckFile, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
    if is_markdown_path(path) {
        let default_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled Deck");
        markdown::parse_markdown_deck(&content, default_title)
    } else {
        serde_yaml::from_str(&content)
            .map_err(|e| format!("Invalid deck YAML ({}): {}", path.display(), e))
    }
}

fn main() {
    let cli = Cli::parse();
    let t0 = Instant::now();

    match cli.command {
        Commands::Schema => {
            print!("{}", ir::SCHEMA_GUIDE);
        }
        Commands::Templates { json } => {
            let list = templates::list_templates();
            if json {
                println!("{}", serde_json::to_string_pretty(&list).unwrap());
            } else {
                println!("Built-in templates (use with `deckc init out.yaml --template <name>`):\n");
                for t in list {
                    println!("  {:10} [{:13}]  {}", t.name, t.theme, t.description);
                }
            }
        }
        Commands::Init { output, template } => {
            let Some(tpl) = templates::get_template(&template) else {
                eprintln!(
                    "Unknown template '{}'. Run `deckc templates` to see available templates.",
                    template
                );
                process::exit(2);
            };
            if let Err(e) = fs::write(&output, tpl.yaml) {
                eprintln!("Error writing {}: {}", output.display(), e);
                process::exit(1);
            }
            println!(
                "Created '{}' template deck ({}) at {}",
                tpl.name,
                tpl.theme,
                output.display()
            );
        }
        Commands::Mcp { root } => {
            if let Err(e) = mcp::run_stdio(root) {
                eprintln!("MCP server error: {}", e);
                process::exit(1);
            }
        }
        Commands::FromMd { input, output } => {
            let content = match fs::read_to_string(&input) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Cannot read {}: {}", input.display(), e);
                    process::exit(2);
                }
            };
            let default_title = input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled Deck");
            let deck = match markdown::parse_markdown_deck(&content, default_title) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(2);
                }
            };
            let yaml = serde_yaml::to_string(&deck).unwrap();
            if let Some(out_path) = output {
                if let Err(e) = fs::write(&out_path, &yaml) {
                    eprintln!("Error writing {}: {}", out_path.display(), e);
                    process::exit(1);
                }
                println!(
                    "Converted {} ({} slides) -> {} in {:.1}ms",
                    input.display(),
                    deck.slides.len(),
                    out_path.display(),
                    t0.elapsed().as_secs_f64() * 1000.0
                );
            } else {
                print!("{}", yaml);
            }
        }
        Commands::ToMd { input, output } => {
            let md = match inspect::pptx_to_markdown(&input) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            };
            if let Some(out_path) = output {
                if let Err(e) = fs::write(&out_path, &md) {
                    eprintln!("Error writing {}: {}", out_path.display(), e);
                    process::exit(1);
                }
                println!(
                    "Converted {} -> {} in {:.1}ms",
                    input.display(),
                    out_path.display(),
                    t0.elapsed().as_secs_f64() * 1000.0
                );
            } else {
                print!("{}", md);
            }
        }
        Commands::Watch { input, host, port } => {
            if let Err(e) = watch::serve_watch(&input, &host, port) {
                eprintln!("Error: {}", e);
                process::exit(1);
            }
        }
        Commands::Check { input, json } => {
            let deck = match load_deck(&input) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(2);
                }
            };
            let fonts = font::FontMetrics::load_system();
            let laid_out = layout::layout_deck(&deck, &fonts);
            let report = linter::lint_deck(&laid_out);

            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "Checked {} slides in {:.1}ms: {} error(s), {} warning(s)",
                    report.slides_checked,
                    t0.elapsed().as_secs_f64() * 1000.0,
                    report.errors,
                    report.warnings
                );
                for d in &report.diagnostics {
                    let tag = match d.severity {
                        linter::Severity::Error => "ERROR",
                        linter::Severity::Warn => "WARN ",
                    };
                    println!("[{}] {} ({}): {}", tag, d.code, d.node_path, d.message);
                    println!("        measured: {}", d.measured);
                    println!("        fix_hint: {}", d.fix_hint);
                }
            }
            if report.errors > 0 {
                process::exit(1);
            }
        }
        Commands::Build {
            input,
            output,
            preview: preview_path,
            strict,
        } => {
            let deck = match load_deck(&input) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(2);
                }
            };
            let fonts = font::FontMetrics::load_system();
            let laid_out = layout::layout_deck(&deck, &fonts);
            let report = linter::lint_deck(&laid_out);

            if strict && report.errors > 0 {
                eprintln!(
                    "Build aborted (--strict): {} layout error(s). Run `deckc check {} --json` for fix hints.",
                    report.errors,
                    input.display()
                );
                process::exit(1);
            }

            if let Err(e) = pptx::write_pptx(&laid_out, &output) {
                eprintln!("Error: {}", e);
                process::exit(1);
            }

            if let Some(ref ppath) = preview_path {
                if let Err(e) = preview::render_grid_png(&laid_out, ppath, fonts.font_path.as_deref()) {
                    eprintln!("Preview error: {}", e);
                    process::exit(1);
                }
            }

            println!(
                "Built {} ({} slides, {} errors, {} warnings) in {:.1}ms{}",
                output.display(),
                laid_out.slides.len(),
                report.errors,
                report.warnings,
                t0.elapsed().as_secs_f64() * 1000.0,
                preview_path
                    .as_ref()
                    .map(|p| format!(" + preview {}", p.display()))
                    .unwrap_or_default()
            );
        }
        Commands::Inspect { input, json } => {
            let report = match inspect::inspect_pptx(&input) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "Inspected {} ({:.0}x{:.0}pt, {} slides) in {:.1}ms",
                    report.file,
                    report.width_pt,
                    report.height_pt,
                    report.slide_count,
                    t0.elapsed().as_secs_f64() * 1000.0
                );
                println!("Palette: {}", report.palette.join(", "));
                for s in &report.slides {
                    println!(
                        "\n[Slide {}] shapes={}, tables={}, images={}",
                        s.index, s.shape_count, s.table_count, s.image_count
                    );
                    for t in &s.texts {
                        println!("  - {}", t);
                    }
                    if let Some(ref notes) = s.notes {
                        println!("  [notes] {}", notes.replace('\n', " / "));
                    }
                }
            }
        }
        Commands::Patch {
            input,
            ops,
            output,
            json,
        } => {
            let ops_str = match fs::read_to_string(&ops) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error reading {}: {}", ops.display(), e);
                    process::exit(2);
                }
            };
            let patch_file: patch::PatchFile = match serde_yaml::from_str(&ops_str) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Invalid patch YAML ({}): {}", ops.display(), e);
                    process::exit(2);
                }
            };
            let report = match patch::apply_patch(&input, &patch_file, &output) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "Patched {} -> {} ({} replacement(s) across {} slide(s), {} unmatched rule(s)) in {:.1}ms",
                    report.input,
                    report.output,
                    report.total_replacements,
                    report.slides_modified,
                    report.unmatched_rules,
                    t0.elapsed().as_secs_f64() * 1000.0
                );
                for r in &report.rules {
                    if r.replacements == 0 {
                        println!(
                            "  [WARN] rule #{} unmatched: {:?} -> {:?}",
                            r.rule_index, r.find, r.to
                        );
                    }
                }
            }
        }
        Commands::Diff { from, to, json } => {
            let report = match patch::diff_pptx(&from, &to) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "Diff {} ({} slides) -> {} ({} slides) in {:.1}ms",
                    report.from,
                    report.slide_count_from,
                    report.to,
                    report.slide_count_to,
                    t0.elapsed().as_secs_f64() * 1000.0
                );
                if report.changed_slides.is_empty() {
                    println!("No slide differences detected.");
                } else {
                    for s in &report.changed_slides {
                        println!(
                            "\n[Slide {}] shapes {:+}, tables {:+}, images {:+}",
                            s.index, s.shape_delta, s.table_delta, s.image_delta
                        );
                        for t in &s.removed_texts {
                            println!("  - {}", t);
                        }
                        for t in &s.added_texts {
                            println!("  + {}", t);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_yaml_passes_zero_errors() {
        let deck: ir::DeckFile = serde_yaml::from_str(ir::DEMO_YAML).expect("valid demo yaml");
        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);
        let report = linter::lint_deck(&laid_out);
        assert_eq!(report.errors, 0, "demo yaml should have 0 lint errors");
        assert_eq!(laid_out.slides.len(), 4);
    }

    #[test]
    fn linter_catches_overflow_and_low_contrast() {
        let yaml = r##"
deck:
  title: "Bad"
  theme: "obsidian-dark"
slides:
  - id: s1
    layout: stack
    children:
      - card:
          title: "Tiny"
          height: 90
          children:
            - bullets:
                - "Line one with plenty of words that wraps inside the fixed box."
                - "Line two overflowing far past the bottom of this tiny card."
                - "Line three definitely out of bounds."
      - text:
          content: "Unreadable dark gray"
          color: "#111827"
          font_size: 9
"##;
        let deck: ir::DeckFile = serde_yaml::from_str(yaml).expect("valid yaml");
        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);
        let report = linter::lint_deck(&laid_out);

        let codes: Vec<&str> = report.diagnostics.iter().map(|d| d.code).collect();
        assert!(codes.contains(&"E001_TEXT_OVERFLOW"), "expected overflow error, got {:?}", codes);
        assert!(codes.contains(&"E003_LOW_CONTRAST"), "expected contrast error, got {:?}", codes);
        assert!(codes.contains(&"W003_FONT_TOO_SMALL"), "expected small font warning, got {:?}", codes);

        let ov = report
            .diagnostics
            .iter()
            .find(|d| d.code == "E001_TEXT_OVERFLOW")
            .expect("overflow diagnostic");
        assert!(
            ov.measured.contains("overflow="),
            "expected explicit overflow measurement, got {}",
            ov.measured
        );
        // Constrained 90pt card leaves well under 90pt available height for body bullets.
        let avail_str = ov
            .measured
            .split("available_h=")
            .nth(1)
            .and_then(|s| s.split("pt").next())
            .expect("available_h present");
        let avail_h: f32 = avail_str.parse().expect("numeric available_h");
        assert!(
            avail_h < 60.0,
            "expected card-bounded available_h < 60pt, got {} ({})",
            avail_h,
            ov.measured
        );
    }

    #[test]
    fn build_and_inspect_roundtrip() {
        let deck: ir::DeckFile = serde_yaml::from_str(ir::DEMO_YAML).expect("valid demo yaml");
        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);

        let tmp = std::env::temp_dir().join("deckc_unit_test.pptx");
        pptx::write_pptx(&laid_out, &tmp).expect("write pptx");
        let inspected = inspect::inspect_pptx(&tmp).expect("inspect pptx");
        let _ = fs::remove_file(&tmp);

        assert_eq!(inspected.slide_count, 4);
        assert_eq!(inspected.width_pt, 960.0);
        assert_eq!(inspected.height_pt, 540.0);
        assert!(inspected.slides[0].texts.iter().any(|t| t.contains("Stop Driving GUIs")));
    }

    #[test]
    fn wcag_contrast_sanity() {
        let high = linter::contrast_ratio("#FFFFFF", "#000000").unwrap();
        assert!(high > 20.0);
        let low = linter::contrast_ratio("#222938", "#131C2E").unwrap();
        assert!(low < 2.0);
    }

    #[test]
    fn patch_and_diff_roundtrip() {
        let deck: ir::DeckFile = serde_yaml::from_str(ir::DEMO_YAML).expect("valid demo yaml");
        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);

        let src = std::env::temp_dir().join("deckc_patch_src.pptx");
        let dst = std::env::temp_dir().join("deckc_patch_dst.pptx");
        pptx::write_pptx(&laid_out, &src).expect("write src");

        let p = patch::PatchFile {
            replace: vec![patch::ReplaceRule {
                slide: Some(1),
                find: "Stop Driving GUIs.".to_string(),
                to: "Built Purely for Agents.".to_string(),
            }],
        };
        let preport = patch::apply_patch(&src, &p, &dst).expect("apply patch");
        assert_eq!(preport.total_replacements, 1);
        assert_eq!(preport.slides_modified, 1);

        let diff = patch::diff_pptx(&src, &dst).expect("diff pptx");
        assert_eq!(diff.changed_slides.len(), 1);
        assert_eq!(diff.changed_slides[0].index, 1);
        assert!(diff.changed_slides[0]
            .added_texts
            .iter()
            .any(|t| t.contains("Built Purely for Agents.")));

        let _ = fs::remove_file(&src);
        let _ = fs::remove_file(&dst);
    }

    #[test]
    fn all_builtin_templates_pass_strict_lint_cleanly() {
        let fonts = font::FontMetrics::load_system();
        assert_eq!(templates::TEMPLATES.len(), 6);
        for tpl in templates::TEMPLATES {
            let deck: ir::DeckFile = serde_yaml::from_str(tpl.yaml)
                .unwrap_or_else(|e| panic!("template '{}' invalid yaml: {}", tpl.name, e));
            let laid_out = layout::layout_deck(&deck, &fonts);
            let report = linter::lint_deck(&laid_out);
            assert_eq!(
                report.errors, 0,
                "template '{}' had lint errors: {:?}",
                tpl.name, report.diagnostics
            );
            assert_eq!(
                report.warnings, 0,
                "template '{}' had lint warnings: {:?}",
                tpl.name, report.diagnostics
            );
        }
    }

    #[test]
    fn mcp_stdio_end_to_end_and_root_sandbox() {
        use base64::Engine as _;

        let root_dir = std::env::temp_dir().join(format!(
            "deckc_mcp_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root_dir);
        fs::create_dir_all(&root_dir).expect("create temp root");
        let canon_root = fs::canonicalize(&root_dir).expect("canonical root");

        // 1. initialize & notification
        let init_resp = mcp::handle_request_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            Some(&canon_root),
        )
        .expect("init response");
        let init_json: serde_json::Value = serde_json::from_str(&init_resp).unwrap();
        assert_eq!(init_json["result"]["serverInfo"]["name"], "deckc");
        assert_eq!(init_json["result"]["protocolVersion"], "2025-03-26");

        assert!(mcp::handle_request_line(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            Some(&canon_root),
        )
        .is_none());

        // 2. tools/list has all 8 tools
        let list_resp = mcp::handle_request_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            Some(&canon_root),
        )
        .unwrap();
        let list_json: serde_json::Value = serde_json::from_str(&list_resp).unwrap();
        let tools = list_json["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 8);

        // 3. deck_template + deck_build with inline preview image
        let build_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "deck_build",
                "arguments": {
                    "yaml": templates::ARCH_TEMPLATE,
                    "output_path": "arch.pptx",
                    "return_preview_image": true
                }
            }
        });
        let build_resp = mcp::handle_request_line(&build_req.to_string(), Some(&canon_root)).unwrap();
        let build_json: serde_json::Value = serde_json::from_str(&build_resp).unwrap();
        assert_eq!(build_json["result"]["isError"], false);
        let content = build_json["result"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[1]["type"], "image");
        assert_eq!(content[1]["mimeType"], "image/png");
        let png_bytes = base64::engine::general_purpose::STANDARD
            .decode(content[1]["data"].as_str().unwrap())
            .expect("valid base64");
        assert_eq!(&png_bytes[..4], b"\x89PNG");
        assert!(canon_root.join("arch.pptx").is_file());

        // 4. deck_patch (inline rules) + deck_diff
        let patch_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "deck_patch",
                "arguments": {
                    "input_path": "arch.pptx",
                    "output_path": "arch_v2.pptx",
                    "replace": [{"slide": 1, "find": "RFC-042", "to": "RFC-043"}]
                }
            }
        });
        let patch_resp = mcp::handle_request_line(&patch_req.to_string(), Some(&canon_root)).unwrap();
        let patch_json: serde_json::Value = serde_json::from_str(&patch_resp).unwrap();
        assert_eq!(patch_json["result"]["isError"], false);

        let diff_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "deck_diff",
                "arguments": {"from_path": "arch.pptx", "to_path": "arch_v2.pptx"}
            }
        });
        let diff_resp = mcp::handle_request_line(&diff_req.to_string(), Some(&canon_root)).unwrap();
        assert!(diff_resp.contains("RFC-043"));

        // 5. Security: reject path traversal outside --root
        let esc_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "deck_build",
                "arguments": {
                    "yaml": templates::ARCH_TEMPLATE,
                    "output_path": "../escape.pptx"
                }
            }
        });
        let esc_resp = mcp::handle_request_line(&esc_req.to_string(), Some(&canon_root)).unwrap();
        let esc_json: serde_json::Value = serde_json::from_str(&esc_resp).unwrap();
        assert_eq!(esc_json["result"]["isError"], true);

        // 6. Safety: reject in-place overwrite on deck_patch
        let same_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "deck_patch",
                "arguments": {
                    "input_path": "arch.pptx",
                    "output_path": "arch.pptx",
                    "replace": [{"find": "RFC-042", "to": "RFC-043"}]
                }
            }
        });
        let same_resp = mcp::handle_request_line(&same_req.to_string(), Some(&canon_root)).unwrap();
        let same_json: serde_json::Value = serde_json::from_str(&same_resp).unwrap();
        assert_eq!(same_json["result"]["isError"], true);

        let _ = fs::remove_dir_all(&root_dir);
    }

    #[test]
    fn markdown_slides_parse_lint_build_and_roundtrip_yaml() {
        let md = fs::read_to_string("examples/slides.md").expect("examples/slides.md present");
        let deck = markdown::parse_markdown_deck(&md, "Slides").expect("valid markdown deck");
        assert_eq!(deck.deck.theme, "swiss-light");
        assert_eq!(deck.slides.len(), 4);

        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);
        let report = linter::lint_deck(&laid_out);
        assert_eq!(report.errors, 0, "slides.md errors: {:?}", report.diagnostics);
        assert_eq!(report.warnings, 0, "slides.md warnings: {:?}", report.diagnostics);

        // Round-trip serialize to deckc YAML and re-parse
        let yaml_str = serde_yaml::to_string(&deck).expect("serialize to yaml");
        let reparsed: ir::DeckFile =
            serde_yaml::from_str(&yaml_str).expect("reparse generated yaml");
        assert_eq!(reparsed.slides.len(), 4);

        // Also verify heading-based splitting when no `---` separators exist
        let doc_md = "# Doc Title\n\nIntro tagline\n\n## Architecture\n\n- Point A\n- Point B\n";
        let doc_deck = markdown::parse_markdown_deck(doc_md, "Doc").expect("doc split");
        assert_eq!(doc_deck.slides.len(), 2);

        // Verify MCP accepts inline markdown directly
        let resp = mcp::handle_request_line(
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": {
                    "name": "deck_check",
                    "arguments": { "markdown": md }
                }
            })
            .to_string(),
            None,
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["result"]["isError"], false);
        assert!(v["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"errors\": 0"));
    }

    #[test]
    fn speaker_notes_to_md_and_watch_state_roundtrip() {
        let md = r#"---
title: "v0.6 Speaker Notes Demo"
aspect: "16:9"
theme: "obsidian-dark"
---

# Launching deckc v0.6

> Live preview studio, bidirectional Markdown, and native OOXML speaker notes

<!-- notes: Welcome everyone! Remember to show deckc watch live reload. -->

---

## Core Capabilities

- Native OOXML notesSlides XML
- Bidirectional pptx to Markdown

| Mode | Output |
| --- | --- |
| Build | Native .pptx |
| Watch | Live SVG Studio |

<!-- notes:
Emphasize zero Chromium or Python dependencies.
Point out the table survives to-md roundtrip.
-->
"#;
        let deck = markdown::parse_markdown_deck(md, "Fallback").expect("parse md with notes");
        assert_eq!(deck.slides.len(), 2);
        assert_eq!(
            deck.slides[0].notes.as_deref(),
            Some("Welcome everyone! Remember to show deckc watch live reload.")
        );
        assert!(deck.slides[1]
            .notes
            .as_deref()
            .unwrap()
            .contains("Point out the table survives"));

        let fonts = font::FontMetrics::load_system();
        let laid_out = layout::layout_deck(&deck, &fonts);
        let report = linter::lint_deck(&laid_out);
        assert_eq!(report.errors, 0, "notes deck errors: {:?}", report.diagnostics);

        let tmp_pptx = std::env::temp_dir().join("deckc_v06_notes_roundtrip.pptx");
        pptx::write_pptx(&laid_out, &tmp_pptx).expect("write pptx with notes");

        // Inspect verifies OOXML notesSlides + tables are valid and readable
        let inspected = inspect::inspect_pptx(&tmp_pptx).expect("inspect pptx");
        assert_eq!(inspected.slide_count, 2);
        assert_eq!(
            inspected.slides[0].notes.as_deref(),
            Some("Welcome everyone! Remember to show deckc watch live reload.")
        );
        assert!(inspected.slides[1]
            .notes
            .as_deref()
            .unwrap()
            .contains("Emphasize zero Chromium"));
        assert_eq!(inspected.slides[1].tables.len(), 1);
        assert_eq!(inspected.slides[1].tables[0][0], vec!["Mode", "Output"]);

        // Reverse-compile .pptx back to deckc Markdown and verify it re-parses cleanly!
        let exported_md = inspect::pptx_to_markdown(&tmp_pptx).expect("pptx to md");
        assert!(exported_md.contains("# Launching deckc v0.6"), "{exported_md}");
        assert!(exported_md.contains("| Mode | Output |"), "{exported_md}");
        assert!(
            exported_md.contains("<!-- notes: Welcome everyone!"),
            "{exported_md}"
        );
        let reparsed = markdown::parse_markdown_deck(&exported_md, "Roundtrip")
            .expect("reparse exported markdown");
        assert_eq!(reparsed.slides.len(), 2);
        assert_eq!(
            reparsed.slides[0].notes.as_deref(),
            Some("Welcome everyone! Remember to show deckc watch live reload.")
        );

        // Verify watch studio state builder renders crisp SVGs + notes + 0 errors
        let tmp_md = std::env::temp_dir().join("deckc_v06_watch_test.md");
        fs::write(&tmp_md, md).expect("write tmp md");
        let wstate = watch::build_watch_state(&tmp_md, &fonts);
        assert!(wstate.ok);
        assert_eq!(wstate.slide_count, 2);
        assert_eq!(wstate.errors, 0);
        assert!(wstate.slides[0].svg.starts_with("<svg "));
        assert!(wstate.slides[0].notes.is_some());

        let _ = fs::remove_file(&tmp_pptx);
        let _ = fs::remove_file(&tmp_md);
    }
}
