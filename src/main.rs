mod font;
mod inspect;
mod ir;
mod layout;
mod linter;
mod patch;
mod pptx;
mod preview;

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
    /// Generate a starter demo deck YAML file
    Init {
        #[arg(default_value = "demo.yaml")]
        output: PathBuf,
    },
    /// Run deterministic layout, overflow, contrast, and balance checks
    Check {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Compile deck YAML into native editable .pptx (and optional 1-image grid preview)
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

fn load_deck(path: &PathBuf) -> Result<ir::DeckFile, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
    serde_yaml::from_str(&content)
        .map_err(|e| format!("Invalid deck YAML ({}): {}", path.display(), e))
}

fn main() {
    let cli = Cli::parse();
    let t0 = Instant::now();

    match cli.command {
        Commands::Schema => {
            print!("{}", ir::SCHEMA_GUIDE);
        }
        Commands::Init { output } => {
            if let Err(e) = fs::write(&output, ir::DEMO_YAML) {
                eprintln!("Error writing {}: {}", output.display(), e);
                process::exit(1);
            }
            println!("Created starter deck at {}", output.display());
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
}
