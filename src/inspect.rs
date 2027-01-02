use roxmltree::Document;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

#[derive(Debug, Clone, Serialize)]
pub struct SlideSummary {
    pub index: usize,
    pub shape_count: usize,
    pub table_count: usize,
    pub image_count: usize,
    pub texts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Vec<Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectReport {
    pub file: String,
    pub width_pt: f32,
    pub height_pt: f32,
    pub slide_count: usize,
    pub palette: Vec<String>,
    pub slides: Vec<SlideSummary>,
}

pub fn inspect_pptx(path: &Path) -> Result<InspectReport, String> {
    let file = File::open(path).map_err(|e| format!("Cannot open {}: {}", path.display(), e))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Not a valid PPTX/ZIP archive: {}", e))?;

    let mut width_pt = 960.0_f32;
    let mut height_pt = 540.0_f32;

    if let Ok(mut pres_entry) = archive.by_name("ppt/presentation.xml") {
        let mut xml = String::new();
        if pres_entry.read_to_string(&mut xml).is_ok() {
            if let Ok(doc) = Document::parse(&xml) {
                if let Some(sz) = doc.descendants().find(|n| n.tag_name().name() == "sldSz") {
                    if let (Some(cx), Some(cy)) = (sz.attribute("cx"), sz.attribute("cy")) {
                        if let (Ok(cx_i), Ok(cy_i)) = (cx.parse::<f32>(), cy.parse::<f32>()) {
                            width_pt = (cx_i / 12700.0).round();
                            height_pt = (cy_i / 12700.0).round();
                        }
                    }
                }
            }
        }
    }

    // Collect slide XML entries sorted numerically (slide1.xml, slide2.xml, ...)
    let mut slide_entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_string();
            if let Some(rest) = name.strip_prefix("ppt/slides/slide") {
                if let Some(num_str) = rest.strip_suffix(".xml") {
                    if let Ok(num) = num_str.parse::<usize>() {
                        slide_entries.push((num, name));
                    }
                }
            }
        }
    }
    slide_entries.sort_by_key(|(n, _)| *n);

    let mut global_palette = BTreeSet::new();
    let mut slides = Vec::new();

    for (num, entry_name) in slide_entries {
        let mut xml = String::new();
        if let Ok(mut entry) = archive.by_name(&entry_name) {
            let _ = entry.read_to_string(&mut xml);
        }

        let mut shape_count = 0;
        let mut table_count = 0;
        let mut image_count = 0;
        let mut texts = Vec::new();
        let mut tables: Vec<Vec<Vec<String>>> = Vec::new();
        let mut slide_colors = BTreeSet::new();

        if let Ok(doc) = Document::parse(&xml) {
            for node in doc.descendants() {
                match node.tag_name().name() {
                    "sp" => shape_count += 1,
                    "tbl" => {
                        table_count += 1;
                        let mut rows = Vec::new();
                        for tr in node.children().filter(|n| n.tag_name().name() == "tr") {
                            let mut cells = Vec::new();
                            for tc in tr.children().filter(|n| n.tag_name().name() == "tc") {
                                let mut cell_text = String::new();
                                for t in tc.descendants().filter(|n| n.tag_name().name() == "t") {
                                    if let Some(txt) = t.text() {
                                        cell_text.push_str(txt);
                                    }
                                }
                                cells.push(cell_text.trim().to_string());
                            }
                            if !cells.is_empty() {
                                rows.push(cells);
                            }
                        }
                        if !rows.is_empty() {
                            tables.push(rows);
                        }
                    }
                    "pic" => image_count += 1,
                    "srgbClr" => {
                        if let Some(val) = node.attribute("val") {
                            let hex = format!("#{}", val.to_uppercase());
                            slide_colors.insert(hex.clone());
                            global_palette.insert(hex);
                        }
                    }
                    "p" => {
                        // Skip paragraphs inside table cells (already captured structurally in `tables`,
                        // while still keeping them in `texts` for backward-compatible inspect/diff).
                        let mut line = String::new();
                        for t in node.descendants().filter(|n| n.tag_name().name() == "t") {
                            if let Some(txt) = t.text() {
                                line.push_str(txt);
                            }
                        }
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            texts.push(trimmed.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }

        let notes = read_slide_notes(&mut archive, num);

        slides.push(SlideSummary {
            index: num,
            shape_count,
            table_count,
            image_count,
            texts,
            tables,
            notes,
            colors: slide_colors.into_iter().collect(),
        });
    }

    Ok(InspectReport {
        file: path.display().to_string(),
        width_pt,
        height_pt,
        slide_count: slides.len(),
        palette: global_palette.into_iter().collect(),
        slides,
    })
}

fn read_slide_notes(archive: &mut ZipArchive<File>, slide_num: usize) -> Option<String> {
    let rels_path = format!("ppt/slides/_rels/slide{}.xml.rels", slide_num);
    let mut target_notes_path = None;
    if let Ok(mut rels_entry) = archive.by_name(&rels_path) {
        let mut rels_xml = String::new();
        if rels_entry.read_to_string(&mut rels_xml).is_ok() {
            if let Ok(doc) = Document::parse(&rels_xml) {
                for node in doc.descendants().filter(|n| n.tag_name().name() == "Relationship") {
                    let is_notes = node
                        .attribute("Type")
                        .map(|t| t.ends_with("/notesSlide"))
                        .unwrap_or(false);
                    if is_notes {
                        if let Some(target) = node.attribute("Target") {
                            let normalized = target
                                .trim_start_matches("../")
                                .trim_start_matches('/');
                            target_notes_path = Some(if normalized.starts_with("ppt/") {
                                normalized.to_string()
                            } else {
                                format!("ppt/{}", normalized)
                            });
                            break;
                        }
                    }
                }
            }
        }
    }

    let notes_path =
        target_notes_path.unwrap_or_else(|| format!("ppt/notesSlides/notesSlide{}.xml", slide_num));
    let mut notes_entry = archive.by_name(&notes_path).ok()?;
    let mut xml = String::new();
    notes_entry.read_to_string(&mut xml).ok()?;
    let doc = Document::parse(&xml).ok()?;

    let mut lines = Vec::new();
    for sp in doc.descendants().filter(|n| n.tag_name().name() == "sp") {
        // Ignore slide number placeholder (<p:ph type="sldNum"/>)
        let is_sld_num = sp
            .descendants()
            .any(|n| n.tag_name().name() == "ph" && n.attribute("type") == Some("sldNum"));
        if is_sld_num {
            continue;
        }
        for p in sp.descendants().filter(|n| n.tag_name().name() == "p") {
            let mut line = String::new();
            for t in p.descendants().filter(|n| n.tag_name().name() == "t") {
                if let Some(txt) = t.text() {
                    line.push_str(txt);
                }
            }
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

/// Reverse-compile any existing `.pptx` into clean, editable `deckc` Markdown.
pub fn pptx_to_markdown(path: &Path) -> Result<String, String> {
    let report = inspect_pptx(path)?;
    let aspect = if (report.width_pt / report.height_pt.max(1.0) - 4.0 / 3.0).abs() < 0.1 {
        "4:3"
    } else {
        "16:9"
    };
    let default_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Deck");
    let deck_title = report
        .slides
        .first()
        .and_then(|s| s.texts.first())
        .map(|t| t.replace('\n', " "))
        .filter(|t| !t.is_empty() && t.len() <= 100)
        .unwrap_or_else(|| default_title.to_string());

    let theme = guess_theme_from_palette(&report.palette);

    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!(
        "title: \"{}\"\n",
        deck_title.replace('\\', "\\\\").replace('"', "\\\"")
    ));
    out.push_str(&format!("aspect: \"{}\"\n", aspect));
    out.push_str(&format!("theme: \"{}\"\n", theme));
    out.push_str("---\n\n");

    for (idx, slide) in report.slides.iter().enumerate() {
        if idx > 0 {
            out.push_str("\n---\n\n");
        }

        // Collect all cell texts from tables so we don't duplicate table cells as bullets.
        let mut table_cell_set = BTreeSet::new();
        for tbl in &slide.tables {
            for row in tbl {
                for cell in row {
                    if !cell.is_empty() {
                        table_cell_set.insert(cell.clone());
                    }
                }
            }
        }

        let non_table_texts: Vec<&String> = slide
            .texts
            .iter()
            .filter(|t| !table_cell_set.contains(*t))
            .collect();

        if let Some((first, rest)) = non_table_texts.split_first() {
            if idx == 0 {
                out.push_str(&format!("# {}\n\n", first));
            } else {
                out.push_str(&format!("## {}\n\n", first));
            }

            if idx == 0 && rest.len() == 1 {
                out.push_str(&format!("> {}\n", rest[0]));
            } else {
                for item in rest {
                    let clean = item
                        .trim_start_matches('•')
                        .trim_start_matches('-')
                        .trim();
                    if !clean.is_empty() {
                        out.push_str(&format!("- {}\n", clean));
                    }
                }
            }
        } else {
            out.push_str(&format!("## Slide {}\n", slide.index));
        }

        for tbl in &slide.tables {
            if let Some((headers, rows)) = tbl.split_first() {
                if !headers.is_empty() {
                    out.push('\n');
                    out.push_str(&format!("| {} |\n", headers.join(" | ")));
                    let seps = vec!["---"; headers.len()];
                    out.push_str(&format!("| {} |\n", seps.join(" | ")));
                    for row in rows {
                        let padded: Vec<&str> = (0..headers.len())
                            .map(|ci| row.get(ci).map(String::as_str).unwrap_or(""))
                            .collect();
                        out.push_str(&format!("| {} |\n", padded.join(" | ")));
                    }
                }
            }
        }

        if let Some(ref notes) = slide.notes {
            if !notes.trim().is_empty() {
                out.push_str(&format!("\n<!-- notes: {} -->\n", notes.trim()));
            }
        }
    }

    Ok(out)
}

fn guess_theme_from_palette(palette: &[String]) -> &'static str {
    if palette.iter().any(|c| c == "#FAF7F2" || c == "#F2ECE1") {
        "editorial"
    } else if palette.iter().any(|c| c == "#F8FAFC" || c == "#FFFFFF")
        && !palette.iter().any(|c| c == "#0B0F19")
    {
        "swiss-light"
    } else {
        "obsidian-dark"
    }
}
