use crate::layout::{ElementKind, LayoutDeck, LayoutElement, LayoutSlide, RectBox};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warn,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub slide_id: String,
    pub node_path: String,
    pub message: String,
    pub measured: String,
    pub fix_hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LintReport {
    pub errors: usize,
    pub warnings: usize,
    pub slides_checked: usize,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn lint_deck(deck: &LayoutDeck) -> LintReport {
    let mut diagnostics = Vec::new();
    for slide in &deck.slides {
        lint_slide(slide, &mut diagnostics);
    }
    let errors = diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Error))
        .count();
    let warnings = diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Warn))
        .count();
    LintReport {
        errors,
        warnings,
        slides_checked: deck.slides.len(),
        diagnostics,
    }
}

fn lint_slide(slide: &LayoutSlide, out: &mut Vec<Diagnostic>) {
    let safe_bottom = slide.height - 24.0;
    let safe_right = slide.width - 24.0;

    // Collect card containers so we can check if children overflow their parent card
    let cards: Vec<(&str, RectBox)> = slide
        .elements
        .iter()
        .filter_map(|e| match e.kind {
            ElementKind::CardBox { .. } => Some((e.path.as_str(), e.rect)),
            _ => None,
        })
        .collect();

    let mut content_boxes: Vec<(&LayoutElement, RectBox)> = Vec::new();

    for el in &slide.elements {
        // 1. E001 TEXT_OVERFLOW: check intrinsic height vs allocated box, card bounds, and slide bounds
        if let Some((intrinsic_h, font_size, char_count)) = text_metrics_of(el) {
            // Check against allocated rect (e.g. constrained container)
            let box_overflow = intrinsic_h - el.rect.h;
            // Check against slide bottom
            let slide_available_h = (safe_bottom - el.rect.y).max(0.0);
            let slide_overflow = (el.rect.y + intrinsic_h) - safe_bottom;
            // Check against parent card bottom if this element is inside a card
            let mut card_overflow = 0.0_f32;
            let mut card_available_h = f32::INFINITY;
            for (card_path, card_rect) in &cards {
                if el.path.starts_with(card_path) && el.path.len() > card_path.len() {
                    let avail = (card_rect.bottom() - 12.0 - el.rect.y).max(0.0);
                    if avail < card_available_h {
                        card_available_h = avail;
                    }
                    let ov = (el.rect.y + intrinsic_h) - (card_rect.bottom() - 12.0);
                    if ov > card_overflow {
                        card_overflow = ov;
                    }
                }
            }

            let effective_available_h = el.rect.h.min(slide_available_h).min(card_available_h);
            let worst_overflow = box_overflow.max(slide_overflow).max(card_overflow);
            if worst_overflow > 4.0 {
                let est_chars_over = ((worst_overflow / (font_size * 1.35)) * 28.0).ceil() as usize;
                let suggested_fs = (font_size - 2.0).max(12.0);
                out.push(Diagnostic {
                    code: "E001_TEXT_OVERFLOW",
                    severity: Severity::Error,
                    slide_id: slide.id.clone(),
                    node_path: el.path.clone(),
                    message: format!("Text overflows its container or slide bottom by {:.1}pt.", worst_overflow),
                    measured: format!(
                        "intrinsic_h={:.1}pt, available_h={:.1}pt, overflow={:.1}pt, chars={}",
                        intrinsic_h, effective_available_h, worst_overflow, char_count
                    ),
                    fix_hint: format!(
                        "Shorten copy by ~{} chars, lower font_size from {:.0} to {:.0}, increase card height by {:.0}pt, or split into 2 slides.",
                        est_chars_over.max(10),
                        font_size,
                        suggested_fs,
                        worst_overflow.ceil() + 12.0
                    ),
                });
            }
        }

        // Also check non-text elements clipping slide boundary
        if el.rect.right() > safe_right + 4.0 || el.rect.bottom() > safe_bottom + 4.0 {
            if text_metrics_of(el).is_none() {
                let ov_y = (el.rect.bottom() - safe_bottom).max(0.0);
                let ov_x = (el.rect.right() - safe_right).max(0.0);
                out.push(Diagnostic {
                    code: "E001_TEXT_OVERFLOW",
                    severity: Severity::Error,
                    slide_id: slide.id.clone(),
                    node_path: el.path.clone(),
                    message: format!("Element exceeds slide safe bounds (right +{:.1}pt, bottom +{:.1}pt).", ov_x, ov_y),
                    measured: format!("rect=({:.0},{:.0},{:.0}x{:.0}) vs safe=({:.0}x{:.0})", el.rect.x, el.rect.y, el.rect.w, el.rect.h, safe_right, safe_bottom),
                    fix_hint: "Reduce element count, decrease gap/height, or split content across slides.".to_string(),
                });
            }
        }

        // 3. E003 LOW_CONTRAST (WCAG 2.1)
        if let Some((fg, bg, is_large)) = colors_of(el) {
            if let Some(ratio) = contrast_ratio(fg, bg) {
                let threshold = if is_large { 3.0 } else { 4.5 };
                if ratio < threshold {
                    let suggested = suggest_high_contrast_fg(bg);
                    out.push(Diagnostic {
                        code: "E003_LOW_CONTRAST",
                        severity: Severity::Error,
                        slide_id: slide.id.clone(),
                        node_path: el.path.clone(),
                        message: format!(
                            "WCAG contrast ratio {:.2}:1 is below {:.1}:1 ({} on {}).",
                            ratio, threshold, fg, bg
                        ),
                        measured: format!("ratio={:.2}, threshold={:.1}", ratio, threshold),
                        fix_hint: format!("Change text color from {} to {} (high contrast on {}).", fg, suggested, bg),
                    });
                }
            }
        }

        // Validate chart data integrity & image asset existence
        match &el.kind {
            ElementKind::Chart { labels, values, .. } => {
                if labels.is_empty() || labels.len() != values.len() {
                    out.push(Diagnostic {
                        code: "E004_INVALID_CHART",
                        severity: Severity::Error,
                        slide_id: slide.id.clone(),
                        node_path: el.path.clone(),
                        message: format!(
                            "Chart labels ({}) and values ({}) must be non-empty and equal length.",
                            labels.len(),
                            values.len()
                        ),
                        measured: format!("labels={}, values={}", labels.len(), values.len()),
                        fix_hint: "Ensure `labels` and `values` arrays have the exact same non-zero length.".to_string(),
                    });
                }
            }
            ElementKind::Image { path, .. } => {
                if !std::path::Path::new(path).exists() {
                    out.push(Diagnostic {
                        code: "E005_MISSING_IMAGE",
                        severity: Severity::Error,
                        slide_id: slide.id.clone(),
                        node_path: el.path.clone(),
                        message: format!("Image file not found: {}", path),
                        measured: format!("path={}", path),
                        fix_hint: "Provide a valid local PNG/JPEG path or remove the image node.".to_string(),
                    });
                }
            }
            _ => {}
        }

        // 6. W003 FONT_TOO_SMALL
        if let Some((_, fs, _)) = text_metrics_of(el) {
            if fs < 12.0 {
                out.push(Diagnostic {
                    code: "W003_FONT_TOO_SMALL",
                    severity: Severity::Warn,
                    slide_id: slide.id.clone(),
                    node_path: el.path.clone(),
                    message: format!("Font size {:.1}pt is too small for slide projection (min 12pt).", fs),
                    measured: format!("font_size={:.1}pt", fs),
                    fix_hint: "Increase font_size to at least 12 (recommended 14–16 for body text).".to_string(),
                });
            }
        }

        if !matches!(el.kind, ElementKind::CardBox { .. }) {
            content_boxes.push((el, el.rect));
        }
    }

    // 2. E002 ELEMENT_OVERLAP: pairwise check among non-container leaf elements
    for i in 0..content_boxes.len() {
        for j in (i + 1)..content_boxes.len() {
            let (a, ra) = content_boxes[i];
            let (b, rb) = content_boxes[j];
            let area = ra.intersect_area(&rb);
            if area > 16.0 {
                out.push(Diagnostic {
                    code: "E002_ELEMENT_OVERLAP",
                    severity: Severity::Error,
                    slide_id: slide.id.clone(),
                    node_path: format!("{} <-> {}", a.path, b.path),
                    message: format!("Elements overlap by {:.0} sq pt.", area),
                    measured: format!("overlap_area={:.1}pt^2", area),
                    fix_hint: "Increase layout gap, remove fixed card heights, or shorten preceding text.".to_string(),
                });
            }
        }
    }

    // 4. W001 DENSITY_TOO_HIGH & 5. W002 VISUAL_IMBALANCE
    let canvas_area = slide.width * slide.height;
    let mut total_content_area = 0.0_f32;
    let mut weighted_cx = 0.0_f32;

    for (_, r) in &content_boxes {
        let a = r.area();
        total_content_area += a;
        weighted_cx += (r.x + r.w * 0.5) * a;
    }

    let density = total_content_area / canvas_area.max(1.0);
    if density > 0.62 {
        out.push(Diagnostic {
            code: "W001_DENSITY_TOO_HIGH",
            severity: Severity::Warn,
            slide_id: slide.id.clone(),
            node_path: slide.id.clone(),
            message: format!("Slide content coverage is {:.0}% (recommended <= 60% for clean whitespace).", density * 100.0),
            measured: format!("coverage={:.2}", density),
            fix_hint: "Trim verbose bullets or split this slide into two focused slides.".to_string(),
        });
    }

    if total_content_area > 0.0 && content_boxes.len() >= 2 {
        let centroid_x = weighted_cx / total_content_area;
        let offset_ratio = ((centroid_x - slide.width * 0.5) / slide.width).abs();
        if offset_ratio > 0.20 {
            let side = if centroid_x < slide.width * 0.5 { "left" } else { "right" };
            out.push(Diagnostic {
                code: "W002_VISUAL_IMBALANCE",
                severity: Severity::Warn,
                slide_id: slide.id.clone(),
                node_path: slide.id.clone(),
                message: format!("Visual mass is heavily skewed to the {} (center offset {:.0}%).", side, offset_ratio * 100.0),
                measured: format!("centroid_x={:.0}pt vs center={:.0}pt", centroid_x, slide.width * 0.5),
                fix_hint: "Switch to a balanced 2-column grid or add a visual/stat card on the lighter side.".to_string(),
            });
        }
    }
}

fn text_metrics_of(el: &LayoutElement) -> Option<(f32, f32, usize)> {
    match &el.kind {
        ElementKind::Text {
            content,
            font_size,
            intrinsic_h,
            ..
        } => Some((*intrinsic_h, *font_size, content.chars().count())),
        ElementKind::Bullets {
            items,
            font_size,
            intrinsic_h,
            ..
        } => {
            let chars: usize = items.iter().map(|s| s.chars().count()).sum();
            Some((*intrinsic_h, *font_size, chars))
        }
        ElementKind::Stat {
            label,
            label_size,
            intrinsic_h,
            ..
        } => Some((*intrinsic_h, *label_size, label.chars().count())),
        ElementKind::Table {
            font_size,
            intrinsic_h,
            rows,
            ..
        } => Some((*intrinsic_h, *font_size, rows.len() * 10)),
        ElementKind::CardBox { .. }
        | ElementKind::Chart { .. }
        | ElementKind::Flow { .. }
        | ElementKind::Image { .. } => None,
    }
}

fn colors_of(el: &LayoutElement) -> Option<(&str, &str, bool)> {
    match &el.kind {
        ElementKind::Text {
            color,
            bg_color,
            font_size,
            bold,
            ..
        } => Some((color.as_str(), bg_color.as_str(), *font_size >= 18.0 || (*bold && *font_size >= 14.0))),
        ElementKind::Bullets {
            color,
            bg_color,
            font_size,
            ..
        } => Some((color.as_str(), bg_color.as_str(), *font_size >= 18.0)),
        ElementKind::Stat {
            value_color,
            bg_color,
            ..
        } => Some((value_color.as_str(), bg_color.as_str(), true)),
        ElementKind::Table {
            text_color,
            cell_bg,
            ..
        } => Some((text_color.as_str(), cell_bg.as_str(), false)),
        ElementKind::CardBox { .. }
        | ElementKind::Chart { .. }
        | ElementKind::Flow { .. }
        | ElementKind::Image { .. } => None,
    }
}

fn parse_hex_rgb(hex: &str) -> Option<(f64, f64, f64)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()? as f64 / 255.0;
        let g = u8::from_str_radix(&s[2..4], 16).ok()? as f64 / 255.0;
        let b = u8::from_str_radix(&s[4..6], 16).ok()? as f64 / 255.0;
        Some((r, g, b))
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()? as f64 * 17.0 / 255.0;
        let g = u8::from_str_radix(&s[1..2], 16).ok()? as f64 * 17.0 / 255.0;
        let b = u8::from_str_radix(&s[2..3], 16).ok()? as f64 * 17.0 / 255.0;
        Some((r, g, b))
    } else {
        None
    }
}

fn rel_luminance(hex: &str) -> Option<f64> {
    let (r, g, b) = parse_hex_rgb(hex)?;
    let lin = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b))
}

pub fn contrast_ratio(fg: &str, bg: &str) -> Option<f64> {
    let l1 = rel_luminance(fg)?;
    let l2 = rel_luminance(bg)?;
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    Some((hi + 0.05) / (lo + 0.05))
}

fn suggest_high_contrast_fg(bg: &str) -> &'static str {
    match rel_luminance(bg) {
        Some(l) if l < 0.35 => "#F8FAFC",
        _ => "#0F172A",
    }
}
