use crate::inspect::inspect_pptx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Deserialize)]
pub struct PatchFile {
    #[serde(default)]
    pub replace: Vec<ReplaceRule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReplaceRule {
    /// Optional 1-based slide index; if omitted, applies to all slides.
    #[serde(default)]
    pub slide: Option<usize>,
    pub find: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuleHit {
    pub rule_index: usize,
    pub slide: Option<usize>,
    pub find: String,
    pub to: String,
    pub replacements: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PatchReport {
    pub input: String,
    pub output: String,
    pub slides_modified: usize,
    pub total_replacements: usize,
    pub unmatched_rules: usize,
    pub rules: Vec<RuleHit>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Losslessly patches an existing .pptx archive, preserving masters, layouts, media, and styling.
pub fn apply_patch(
    input_path: &Path,
    patch: &PatchFile,
    output_path: &Path,
) -> Result<PatchReport, String> {
    let in_file =
        File::open(input_path).map_err(|e| format!("Cannot open {}: {}", input_path.display(), e))?;
    let mut archive =
        ZipArchive::new(in_file).map_err(|e| format!("Invalid PPTX archive: {}", e))?;

    let out_file = File::create(output_path)
        .map_err(|e| format!("Cannot create {}: {}", output_path.display(), e))?;
    let mut writer = ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut rule_counts = vec![0usize; patch.replace.len()];
    let mut slides_modified = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Zip read error: {}", e))?;
        let name = entry.name().to_string();

        if entry.is_dir() {
            let _ = writer.add_directory(&name, opts);
            continue;
        }

        let slide_num = name
            .strip_prefix("ppt/slides/slide")
            .and_then(|rest| rest.strip_suffix(".xml"))
            .and_then(|num| num.parse::<usize>().ok());

        if let Some(snum) = slide_num {
            let mut xml = String::new();
            entry
                .read_to_string(&mut xml)
                .map_err(|e| format!("Failed reading {}: {}", name, e))?;

            let mut modified_this_slide = false;
            for (ridx, rule) in patch.replace.iter().enumerate() {
                if rule.slide.is_some() && rule.slide != Some(snum) {
                    continue;
                }
                let (updated, count) = replace_inside_text_tags(&xml, &rule.find, &rule.to);
                if count > 0 {
                    xml = updated;
                    rule_counts[ridx] += count;
                    modified_this_slide = true;
                }
            }
            if modified_this_slide {
                slides_modified += 1;
            }
            writer
                .start_file(&name, opts)
                .map_err(|e| format!("Zip write error {}: {}", name, e))?;
            writer
                .write_all(xml.as_bytes())
                .map_err(|e| format!("Zip write error {}: {}", name, e))?;
        } else {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Failed reading {}: {}", name, e))?;
            writer
                .start_file(&name, opts)
                .map_err(|e| format!("Zip write error {}: {}", name, e))?;
            writer
                .write_all(&buf)
                .map_err(|e| format!("Zip write error {}: {}", name, e))?;
        }
    }

    writer
        .finish()
        .map_err(|e| format!("Failed finalizing patched PPTX: {}", e))?;

    let mut rules_report = Vec::with_capacity(patch.replace.len());
    let mut total_replacements = 0usize;
    let mut unmatched_rules = 0usize;

    for (idx, rule) in patch.replace.iter().enumerate() {
        let count = rule_counts[idx];
        total_replacements += count;
        if count == 0 {
            unmatched_rules += 1;
        }
        rules_report.push(RuleHit {
            rule_index: idx,
            slide: rule.slide,
            find: rule.find.clone(),
            to: rule.to.clone(),
            replacements: count,
        });
    }

    Ok(PatchReport {
        input: input_path.display().to_string(),
        output: output_path.display().to_string(),
        slides_modified,
        total_replacements,
        unmatched_rules,
        rules: rules_report,
    })
}

/// Replaces occurrences of `find` with `to` safely inside `<a:t>...</a:t>` elements only,
/// never corrupting XML tags or attributes.
fn replace_inside_text_tags(xml: &str, find: &str, to: &str) -> (String, usize) {
    if find.is_empty() {
        return (xml.to_string(), 0);
    }
    let find_esc = xml_escape(find);
    let to_esc = xml_escape(to);

    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    let mut total_count = 0usize;

    while let Some(open_pos) = rest.find("<a:t") {
        let after_open = &rest[open_pos..];
        let Some(tag_end) = after_open.find('>') else {
            out.push_str(rest);
            return (out, total_count);
        };
        let open_tag_len = open_pos + tag_end + 1;
        out.push_str(&rest[..open_tag_len]);
        rest = &rest[open_tag_len..];

        let Some(close_pos) = rest.find("</a:t>") else {
            out.push_str(rest);
            return (out, total_count);
        };
        let inner = &rest[..close_pos];
        let hits = inner.matches(&find_esc).count();
        if hits > 0 {
            total_count += hits;
            out.push_str(&inner.replace(&find_esc, &to_esc));
        } else {
            out.push_str(inner);
        }
        out.push_str("</a:t>");
        rest = &rest[close_pos + 6..];
    }
    out.push_str(rest);
    (out, total_count)
}

#[derive(Debug, Clone, Serialize)]
pub struct SlideDiff {
    pub index: usize,
    pub removed_texts: Vec<String>,
    pub added_texts: Vec<String>,
    pub shape_delta: isize,
    pub table_delta: isize,
    pub image_delta: isize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffReport {
    pub from: String,
    pub to: String,
    pub slide_count_from: usize,
    pub slide_count_to: usize,
    pub added_colors: Vec<String>,
    pub removed_colors: Vec<String>,
    pub changed_slides: Vec<SlideDiff>,
}

pub fn diff_pptx(from_path: &Path, to_path: &Path) -> Result<DiffReport, String> {
    let a = inspect_pptx(from_path)?;
    let b = inspect_pptx(to_path)?;

    let pal_a: BTreeSet<String> = a.palette.into_iter().collect();
    let pal_b: BTreeSet<String> = b.palette.into_iter().collect();
    let added_colors: Vec<String> = pal_b.difference(&pal_a).cloned().collect();
    let removed_colors: Vec<String> = pal_a.difference(&pal_b).cloned().collect();

    let max_slides = a.slides.len().max(b.slides.len());
    let mut changed_slides = Vec::new();

    for i in 0..max_slides {
        let sa = a.slides.get(i);
        let sb = b.slides.get(i);

        let texts_a: Vec<String> = sa.map(|s| s.texts.clone()).unwrap_or_default();
        let texts_b: Vec<String> = sb.map(|s| s.texts.clone()).unwrap_or_default();

        let removed_texts: Vec<String> = texts_a
            .iter()
            .filter(|t| !texts_b.contains(t))
            .cloned()
            .collect();
        let added_texts: Vec<String> = texts_b
            .iter()
            .filter(|t| !texts_a.contains(t))
            .cloned()
            .collect();

        let shape_delta =
            sb.map(|s| s.shape_count as isize).unwrap_or(0) - sa.map(|s| s.shape_count as isize).unwrap_or(0);
        let table_delta =
            sb.map(|s| s.table_count as isize).unwrap_or(0) - sa.map(|s| s.table_count as isize).unwrap_or(0);
        let image_delta =
            sb.map(|s| s.image_count as isize).unwrap_or(0) - sa.map(|s| s.image_count as isize).unwrap_or(0);

        if !removed_texts.is_empty()
            || !added_texts.is_empty()
            || shape_delta != 0
            || table_delta != 0
            || image_delta != 0
        {
            changed_slides.push(SlideDiff {
                index: i + 1,
                removed_texts,
                added_texts,
                shape_delta,
                table_delta,
                image_delta,
            });
        }
    }

    Ok(DiffReport {
        from: from_path.display().to_string(),
        to: to_path.display().to_string(),
        slide_count_from: a.slide_count,
        slide_count_to: b.slide_count,
        added_colors,
        removed_colors,
        changed_slides,
    })
}
