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
        let mut slide_colors = BTreeSet::new();

        if let Ok(doc) = Document::parse(&xml) {
            for node in doc.descendants() {
                match node.tag_name().name() {
                    "sp" => shape_count += 1,
                    "tbl" => table_count += 1,
                    "pic" => image_count += 1,
                    "srgbClr" => {
                        if let Some(val) = node.attribute("val") {
                            let hex = format!("#{}", val.to_uppercase());
                            slide_colors.insert(hex.clone());
                            global_palette.insert(hex);
                        }
                    }
                    "p" => {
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

        slides.push(SlideSummary {
            index: num,
            shape_count,
            table_count,
            image_count,
            texts,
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
