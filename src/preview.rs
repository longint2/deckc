use crate::layout::{ElementKind, LayoutDeck, LayoutSlide};
use base64::Engine as _;
use resvg::tiny_skia;
use resvg::usvg;
use std::fs;
use std::path::Path;

fn svg_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn render_grid_png_bytes(deck: &LayoutDeck, font_path: Option<&str>) -> Result<Vec<u8>, String> {
    let svg = build_grid_svg(deck);

    let mut opt = usvg::Options::default();
    let mut fontdb = usvg::fontdb::Database::new();
    let mut loaded_direct = false;
    if let Some(fp) = font_path {
        if fontdb.load_font_file(fp).is_ok() {
            loaded_direct = true;
        }
    }
    // Load bold Arial & CJK fallback directly (avoids slow 700ms full-system font scan)
    let _ = fontdb.load_font_file("/System/Library/Fonts/Supplemental/Arial Bold.ttf");
    let _ = fontdb.load_font_file("/Library/Fonts/Arial Unicode.ttf");
    if !loaded_direct {
        fontdb.load_system_fonts();
    }
    opt.fontdb = std::sync::Arc::new(fontdb);
    opt.font_family = "Arial".to_string();

    let tree = usvg::Tree::from_str(&svg, &opt)
        .map_err(|e| format!("Failed to parse preview SVG: {}", e))?;

    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| "Failed to allocate preview pixmap".to_string())?;

    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| format!("Failed to encode preview PNG: {}", e))
}

pub fn render_grid_png(deck: &LayoutDeck, out_path: &Path, font_path: Option<&str>) -> Result<(), String> {
    let bytes = render_grid_png_bytes(deck, font_path)?;
    fs::write(out_path, bytes)
        .map_err(|e| format!("Failed to save {}: {}", out_path.display(), e))?;
    Ok(())
}

pub fn build_grid_svg(deck: &LayoutDeck) -> String {
    let n = deck.slides.len().max(1);
    let cols: usize = if n == 1 {
        1
    } else if n <= 4 {
        2
    } else {
        3
    };
    let rows = (n + cols - 1) / cols;

    let scale = 0.65_f32;
    let tile_w = (deck.width * scale).round();
    let tile_h = (deck.height * scale).round();
    let gap = 24.0_f32;
    let pad = 28.0_f32;
    let total_w = pad * 2.0 + cols as f32 * tile_w + (cols.saturating_sub(1)) as f32 * gap;
    let total_h = pad * 2.0 + rows as f32 * tile_h + (rows.saturating_sub(1)) as f32 * gap;

    let mut body = String::new();
    body.push_str(&format!(
        r##"<rect x="0" y="0" width="{}" height="{}" fill="#050811"/>"##,
        total_w, total_h
    ));

    for (idx, slide) in deck.slides.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let ox = pad + c as f32 * (tile_w + gap);
        let oy = pad + r as f32 * (tile_h + gap);

        body.push_str(&format!(
            r#"<g transform="translate({:.1},{:.1}) scale({:.4})">"#,
            ox, oy, scale
        ));
        body.push_str(&render_slide_svg_inner(slide));
        // Subtle outer border + slide ID pill
        body.push_str(&format!(
            r##"<rect x="0" y="0" width="{}" height="{}" fill="none" stroke="#334155" stroke-width="2"/>"##,
            slide.width, slide.height
        ));
        body.push_str(&format!(
            r##"<rect x="14" y="10" width="44" height="22" rx="6" fill="#1E293B" fill-opacity="0.85"/><text x="36" y="25" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="12" font-weight="bold" fill="#94A3B8">{}</text>"##,
            svg_escape(&slide.id)
        ));
        body.push_str("</g>\n");
    }

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.0}" height="{:.0}" viewBox="0 0 {:.0} {:.0}">{}</svg>"#,
        total_w, total_h, total_w, total_h, body
    )
}

pub fn render_slide_svg_standalone(slide: &LayoutSlide) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="100%" height="100%">{}</svg>"#,
        slide.width,
        slide.height,
        render_slide_svg_inner(slide)
    )
}

fn render_slide_svg_inner(slide: &LayoutSlide) -> String {
    let mut s = format!(
        r#"<rect x="0" y="0" width="{}" height="{}" fill="{}"/>"#,
        slide.width, slide.height, slide.bg
    );

    for el in &slide.elements {
        match &el.kind {
            ElementKind::CardBox { bg, border, radius } => {
                s.push_str(&format!(
                    r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{}" stroke="{}" stroke-width="1.5"/>"#,
                    el.rect.x, el.rect.y, el.rect.w, el.rect.h, radius, bg, border
                ));
            }
            ElementKind::Text {
                lines,
                font_size,
                bold,
                color,
                align,
                ..
            } => {
                let weight = if *bold { "bold" } else { "normal" };
                let (anchor, tx) = match align.as_str() {
                    "center" => ("middle", el.rect.x + el.rect.w * 0.5),
                    "right" => ("end", el.rect.x + el.rect.w),
                    _ => ("start", el.rect.x),
                };
                let lh = font_size * 1.3;
                for (i, line) in lines.iter().enumerate() {
                    let ty = el.rect.y + font_size + i as f32 * lh;
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" text-anchor="{}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" font-weight="{}" fill="{}">{}</text>"#,
                        tx,
                        ty,
                        anchor,
                        font_size,
                        weight,
                        color,
                        svg_escape(line)
                    ));
                }
            }
            ElementKind::Bullets {
                wrapped_items,
                font_size,
                color,
                ..
            } => {
                let lh = font_size * 1.38;
                let mut y = el.rect.y + font_size;
                for lines in wrapped_items {
                    for (li, line) in lines.iter().enumerate() {
                        if li == 0 {
                            s.push_str(&format!(
                                r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" fill="{}">•</text>"#,
                                el.rect.x + 2.0, y, font_size, color
                            ));
                        }
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" fill="{}">{}</text>"#,
                            el.rect.x + 16.0,
                            y,
                            font_size,
                            color,
                            svg_escape(line)
                        ));
                        y += lh;
                    }
                    y += 6.0;
                }
            }
            ElementKind::Stat {
                value,
                label_lines,
                value_size,
                label_size,
                value_color,
                label_color,
                ..
            } => {
                let vy = el.rect.y + value_size;
                s.push_str(&format!(
                    r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" font-weight="bold" fill="{}">{}</text>"#,
                    el.rect.x,
                    vy,
                    value_size,
                    value_color,
                    svg_escape(value)
                ));
                let lh = label_size * 1.3;
                for (i, line) in label_lines.iter().enumerate() {
                    let ly = vy + 10.0 + label_size + i as f32 * lh;
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" fill="{}">{}</text>"#,
                        el.rect.x,
                        ly,
                        label_size,
                        label_color,
                        svg_escape(line)
                    ));
                }
            }
            ElementKind::Table {
                headers,
                rows,
                font_size,
                header_bg,
                cell_bg,
                border,
                text_color,
                ..
            } => {
                let cols = headers.len().max(1);
                let cw = el.rect.w / cols as f32;
                let rh = (font_size * 2.3).max(30.0);

                // Header row
                for (ci, h) in headers.iter().enumerate() {
                    let cx = el.rect.x + ci as f32 * cw;
                    let cy = el.rect.y;
                    s.push_str(&format!(
                        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1"/>"#,
                        cx, cy, cw, rh, header_bg, border
                    ));
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" font-weight="bold" fill="{}">{}</text>"#,
                        cx + 10.0,
                        cy + rh * 0.65,
                        font_size,
                        text_color,
                        svg_escape(h)
                    ));
                }

                // Data rows
                for (ri, row) in rows.iter().enumerate() {
                    let cy = el.rect.y + (ri + 1) as f32 * rh;
                    for ci in 0..cols {
                        let cx = el.rect.x + ci as f32 * cw;
                        let val = row.get(ci).map(String::as_str).unwrap_or("");
                        s.push_str(&format!(
                            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}" stroke="{}" stroke-width="1"/>"#,
                            cx, cy, cw, rh, cell_bg, border
                        ));
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="{:.1}" fill="{}">{}</text>"#,
                            cx + 10.0,
                            cy + rh * 0.65,
                            font_size,
                            text_color,
                            svg_escape(val)
                        ));
                    }
                }
            }
            ElementKind::Chart {
                kind,
                title,
                labels,
                values,
                unit,
                color,
                text_color,
                muted_color,
                border_color,
                surface_color,
            } => {
                s.push_str(&format!(
                    r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="{}" stroke="{}" stroke-width="1.5"/>"#,
                    el.rect.x, el.rect.y, el.rect.w, el.rect.h, surface_color, border_color
                ));
                let pad = 16.0_f32;
                let mut plot_y = el.rect.y + pad;
                if let Some(ref t) = title {
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="14" font-weight="bold" fill="{}">{}</text>"#,
                        el.rect.x + pad,
                        plot_y + 14.0,
                        text_color,
                        svg_escape(t)
                    ));
                    plot_y += 28.0;
                }
                let plot_x = el.rect.x + pad;
                let plot_w = (el.rect.w - pad * 2.0).max(40.0);
                let plot_h = (el.rect.bottom() - pad - plot_y).max(40.0);
                let n = labels.len().min(values.len());
                let max_val = values.iter().copied().fold(0.0_f32, f32::max).max(1.0);

                if kind == "hbar" && n > 0 {
                    let row_h = (plot_h / n as f32).min(38.0);
                    let label_w = (plot_w * 0.26).min(130.0);
                    let bar_area_w = (plot_w - label_w - 60.0).max(30.0);
                    for i in 0..n {
                        let ry = plot_y + i as f32 * row_h;
                        let bh = (row_h * 0.56).max(10.0);
                        let by = ry + (row_h - bh) * 0.5;
                        let bw = ((values[i] / max_val) * bar_area_w).max(4.0);
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" text-anchor="end" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11.5" fill="{}">{}</text>"#,
                            plot_x + label_w - 8.0,
                            by + bh * 0.72,
                            muted_color,
                            svg_escape(&labels[i])
                        ));
                        s.push_str(&format!(
                            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4" fill="{}"/>"#,
                            plot_x + label_w, by, bw, bh, color
                        ));
                        let vtxt = format!("{}{}", fmt_num(values[i]), unit);
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11.5" font-weight="bold" fill="{}">{}</text>"#,
                            plot_x + label_w + bw + 6.0,
                            by + bh * 0.72,
                            text_color,
                            svg_escape(&vtxt)
                        ));
                    }
                } else if n > 0 {
                    let label_h = 22.0;
                    let val_h = 18.0;
                    let bars_h = (plot_h - label_h - val_h).max(24.0);
                    let slot_w = plot_w / n as f32;
                    let bar_w = (slot_w * 0.52).clamp(14.0, 56.0);
                    let base_y = plot_y + val_h + bars_h;

                    // Subtle baseline
                    s.push_str(&format!(
                        r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1"/>"#,
                        plot_x, base_y, plot_x + plot_w, base_y, border_color
                    ));

                    let mut poly_pts = String::new();
                    let mut coords = Vec::with_capacity(n);
                    for i in 0..n {
                        let cx = plot_x + slot_w * (i as f32 + 0.5);
                        let frac = (values[i] / max_val).clamp(0.0, 1.0);
                        let bh = (frac * bars_h).max(4.0);
                        let by = base_y - bh;
                        coords.push((cx, by, bh));
                        poly_pts.push_str(&format!("{:.1},{:.1} ", cx, by));
                    }

                    if kind == "line" && coords.len() >= 2 {
                        s.push_str(&format!(
                            r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="2.5"/>"#,
                            poly_pts.trim(), color
                        ));
                    }

                    for i in 0..n {
                        let (cx, by, bh) = coords[i];
                        if kind != "line" {
                            s.push_str(&format!(
                                r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4" fill="{}"/>"#,
                                cx - bar_w * 0.5, by, bar_w, bh, color
                            ));
                        } else {
                            s.push_str(&format!(
                                r#"<circle cx="{:.1}" cy="{:.1}" r="4.5" fill="{}" stroke="{}" stroke-width="1.5"/>"#,
                                cx, by, color, text_color
                            ));
                        }
                        let vtxt = format!("{}{}", fmt_num(values[i]), unit);
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11" font-weight="bold" fill="{}">{}</text>"#,
                            cx, by - 6.0, text_color, svg_escape(&vtxt)
                        ));
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11" fill="{}">{}</text>"#,
                            cx, base_y + 15.0, muted_color, svg_escape(&labels[i])
                        ));
                    }
                }
            }
            ElementKind::Flow {
                steps,
                surface_color,
                border_color,
                accent_color,
                text_color,
                muted_color,
            } => {
                let n = steps.len().max(1);
                let arrow_w = 24.0_f32;
                let step_w = ((el.rect.w - arrow_w * (n.saturating_sub(1)) as f32) / n as f32).max(40.0);
                for (i, (stitle, ssub, is_accent)) in steps.iter().enumerate() {
                    let sx = el.rect.x + i as f32 * (step_w + arrow_w);
                    let border = if *is_accent { accent_color } else { border_color };
                    s.push_str(&format!(
                        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="10" fill="{}" stroke="{}" stroke-width="{}"/>"#,
                        sx,
                        el.rect.y,
                        step_w,
                        el.rect.h,
                        surface_color,
                        border,
                        if *is_accent { "2.2" } else { "1.5" }
                    ));
                    let cx = sx + step_w * 0.5;
                    let ty = if ssub.is_some() {
                        el.rect.y + el.rect.h * 0.42
                    } else {
                        el.rect.y + el.rect.h * 0.55
                    };
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="14" font-weight="bold" fill="{}">{}</text>"#,
                        cx,
                        ty,
                        if *is_accent { accent_color } else { text_color },
                        svg_escape(stitle)
                    ));
                    if let Some(sub) = ssub {
                        s.push_str(&format!(
                            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11.5" fill="{}">{}</text>"#,
                            cx,
                            ty + 20.0,
                            muted_color,
                            svg_escape(sub)
                        ));
                    }
                    if i + 1 < n {
                        let ax1 = sx + step_w + 4.0;
                        let ax2 = sx + step_w + arrow_w - 5.0;
                        let ay = el.rect.y + el.rect.h * 0.5;
                        s.push_str(&format!(
                            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="2"/><polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}"/>"#,
                            ax1, ay, ax2 - 4.0, ay, accent_color,
                            ax2, ay, ax2 - 7.0, ay - 5.0, ax2 - 7.0, ay + 5.0, accent_color
                        ));
                    }
                }
            }
            ElementKind::Image {
                path,
                caption,
                border_color,
                muted_color,
            } => {
                let cap_h = if caption.is_some() { 22.0 } else { 0.0 };
                let img_h = (el.rect.h - cap_h).max(20.0);
                if let Ok(bytes) = fs::read(path) {
                    let mime = if path.to_lowercase().ends_with(".jpg") || path.to_lowercase().ends_with(".jpeg") {
                        "image/jpeg"
                    } else {
                        "image/png"
                    };
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                    s.push_str(&format!(
                        r#"<image x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" href="data:{};base64,{}" preserveAspectRatio="xMidYMid meet"/>"#,
                        el.rect.x, el.rect.y, el.rect.w, img_h, mime, b64
                    ));
                } else {
                    s.push_str(&format!(
                        r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="{}" stroke-dasharray="4 4"/>"#,
                        el.rect.x, el.rect.y, el.rect.w, img_h, border_color
                    ));
                }
                if let Some(cap) = caption {
                    s.push_str(&format!(
                        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="Arial, Arial Unicode MS, sans-serif" font-size="11.5" fill="{}">{}</text>"#,
                        el.rect.x + el.rect.w * 0.5,
                        el.rect.y + img_h + 15.0,
                        muted_color,
                        svg_escape(cap)
                    ));
                }
            }
        }
    }
    s
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}
