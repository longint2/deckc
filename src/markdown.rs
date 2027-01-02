use crate::ir::{
    BulletsSpec, CardSpec, ChartSpec, DeckFile, DeckMeta, FlowSpec, ImageSpec, LayoutConfig, Node,
    Slide, SlideLayout, TableSpec, TextSpec,
};

/// Convert a Markdown document (Marp-style `---` slides or heading-delimited docs)
/// into a `DeckFile` IR ready for `taffy` layout, deterministic linting, and `.pptx` emission.
pub fn parse_markdown_deck(input: &str, default_title: &str) -> Result<DeckFile, String> {
    let normalized = input.replace("\r\n", "\n");
    let (meta, body) = extract_frontmatter(&normalized, default_title);
    let raw_slides = split_raw_slides(body);

    if raw_slides.is_empty() {
        return Err("Markdown document produced 0 slides".to_string());
    }

    let mut slides = Vec::with_capacity(raw_slides.len());
    for (idx, chunk) in raw_slides.iter().enumerate() {
        let slide = parse_single_slide(chunk, idx + 1)?;
        slides.push(slide);
    }

    Ok(DeckFile { deck: meta, slides })
}

fn extract_frontmatter<'a>(input: &'a str, default_title: &str) -> (DeckMeta, &'a str) {
    let mut title = default_title.to_string();
    let mut aspect = "16:9".to_string();
    let mut theme = "obsidian-dark".to_string();

    let trimmed = input.trim_start_matches('\u{feff}');
    if let Some(rest) = trimmed.strip_prefix("---\n") {
        if let Some(end_idx) = rest.find("\n---\n") {
            let fm = &rest[..end_idx];
            let body = &rest[end_idx + 5..];
            if let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(fm) {
                if let Some(t) = val.get("title").and_then(|v| v.as_str()) {
                    if !t.trim().is_empty() {
                        title = t.trim().to_string();
                    }
                }
                if let Some(th) = val.get("theme").and_then(|v| v.as_str()) {
                    if !th.trim().is_empty() {
                        theme = th.trim().to_string();
                    }
                }
                if let Some(asp) = val.get("aspect").and_then(|v| v.as_str()) {
                    if !asp.trim().is_empty() {
                        aspect = asp.trim().to_string();
                    }
                }
            }
            return (
                DeckMeta {
                    title,
                    aspect,
                    theme,
                },
                body,
            );
        }
    }

    (
        DeckMeta {
            title,
            aspect,
            theme,
        },
        trimmed,
    )
}

fn split_raw_slides(body: &str) -> Vec<String> {
    let mut explicit_slides: Vec<String> = Vec::new();
    let mut buf: Vec<&str> = Vec::new();
    let mut in_fence = false;
    let mut saw_separator = false;

    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
            buf.push(line);
            continue;
        }
        if !in_fence && (t == "---" || t == "***") {
            saw_separator = true;
            let joined = buf.join("\n").trim().to_string();
            if !joined.is_empty() {
                explicit_slides.push(joined);
            }
            buf.clear();
        } else {
            buf.push(line);
        }
    }
    let tail = buf.join("\n").trim().to_string();
    if !tail.is_empty() {
        explicit_slides.push(tail);
    }

    if saw_separator {
        return explicit_slides;
    }

    // No explicit `---` separators: split regular Markdown documents on `# ` / `## ` headings.
    let mut heading_slides: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut in_fence = false;

    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
            cur.push(line);
            continue;
        }
        if !in_fence && (t.starts_with("# ") || t.starts_with("## ")) {
            let joined = cur.join("\n").trim().to_string();
            if !joined.is_empty() {
                heading_slides.push(joined);
            }
            cur.clear();
        }
        cur.push(line);
    }
    let last = cur.join("\n").trim().to_string();
    if !last.is_empty() {
        heading_slides.push(last);
    }
    heading_slides
}

fn extract_speaker_notes(chunk: &str) -> (String, Option<String>) {
    let mut cleaned = String::with_capacity(chunk.len());
    let mut notes_parts: Vec<String> = Vec::new();
    let mut rest = chunk;

    while let Some(start) = rest.find("<!--") {
        cleaned.push_str(&rest[..start]);
        let after_open = &rest[start + 4..];
        if let Some(end) = after_open.find("-->") {
            let inner = after_open[..end].trim();
            let lower = inner.to_lowercase();
            if lower.starts_with("notes:") {
                let body = inner[6..].trim();
                if !body.is_empty() {
                    notes_parts.push(body.to_string());
                }
            } else if lower.starts_with("note:")
                || lower.starts_with("notes\n")
                || lower.starts_with("notes\r")
            {
                let body = inner[5..].trim();
                if !body.is_empty() {
                    notes_parts.push(body.to_string());
                }
            }
            rest = &after_open[end + 3..];
        } else {
            cleaned.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);

    let notes = if notes_parts.is_empty() {
        None
    } else {
        Some(notes_parts.join("\n"))
    };
    (cleaned, notes)
}

fn parse_single_slide(chunk: &str, idx: usize) -> Result<Slide, String> {
    let (cleaned_chunk, notes) = extract_speaker_notes(chunk);
    let lines: Vec<&str> = cleaned_chunk.lines().collect();
    let mut pos = 0usize;

    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut is_h1 = false;

    while pos < lines.len() && lines[pos].trim().is_empty() {
        pos += 1;
    }

    if pos < lines.len() {
        let t = lines[pos].trim();
        if let Some(rest) = t.strip_prefix("# ") {
            title = Some(strip_inline_md(rest.trim()));
            is_h1 = true;
            pos += 1;
        } else if let Some(rest) = t.strip_prefix("## ") {
            title = Some(strip_inline_md(rest.trim()));
            pos += 1;
        }
    }

    while pos < lines.len() && lines[pos].trim().is_empty() {
        pos += 1;
    }

    if pos < lines.len() {
        if let Some(rest) = lines[pos].trim().strip_prefix("> ") {
            subtitle = Some(strip_inline_md(rest.trim()));
            pos += 1;
        }
    }

    let remaining = &lines[pos..];

    if is_h1 && is_hero_only(remaining) {
        let mut hero_children = Vec::new();
        if let Some(h) = title {
            hero_children.push(Node::Heading(TextSpec::Detailed {
                content: h,
                font_size: None,
                color: None,
                role: None,
                align: Some("center".to_string()),
            }));
        }
        let sub_text = subtitle.or_else(|| {
            let text = remaining
                .iter()
                .map(|l| strip_inline_md(l.trim()))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            if text.is_empty() { None } else { Some(text) }
        });
        if let Some(st) = sub_text {
            hero_children.push(Node::Text(TextSpec::Detailed {
                content: st,
                font_size: None,
                color: None,
                role: Some("subtitle".to_string()),
                align: Some("center".to_string()),
            }));
        }
        return Ok(Slide {
            id: format!("s{}", idx),
            title: None,
            subtitle: None,
            layout: SlideLayout::Preset("hero".to_string()),
            background: None,
            notes,
            children: hero_children,
        });
    }

    let h3_sections = split_h3_sections(remaining);
    if h3_sections.len() >= 2 && h3_sections.len() <= 3 {
        let mut cards = Vec::with_capacity(h3_sections.len());
        for (card_title, card_lines) in h3_sections {
            let inner = parse_blocks(&card_lines)?;
            cards.push(Node::Card(CardSpec {
                title: Some(card_title),
                bg: None,
                border: None,
                height: None,
                children: inner,
            }));
        }
        let cols = cards.len();
        return Ok(Slide {
            id: format!("s{}", idx),
            title,
            subtitle,
            layout: SlideLayout::Config(LayoutConfig {
                kind: "grid".to_string(),
                cols: Some(cols),
                gap: Some(if cols == 3 { 20.0 } else { 24.0 }),
            }),
            background: None,
            notes,
            children: cards,
        });
    }

    let children = parse_blocks(remaining)?;

    let layout = if children.len() == 2
        && children
            .iter()
            .all(|n| matches!(n, Node::Chart(_) | Node::Card(_)))
    {
        SlideLayout::Config(LayoutConfig {
            kind: "grid".to_string(),
            cols: Some(2),
            gap: Some(24.0),
        })
    } else {
        SlideLayout::Preset("stack".to_string())
    };

    Ok(Slide {
        id: format!("s{}", idx),
        title,
        subtitle,
        layout,
        background: None,
        notes,
        children,
    })
}

fn is_hero_only(lines: &[&str]) -> bool {
    let mut non_empty = 0usize;
    for l in lines {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('#')
            || t.starts_with("- ")
            || t.starts_with("* ")
            || t.starts_with('|')
            || t.starts_with("```")
            || t.starts_with("![")
        {
            return false;
        }
        non_empty += 1;
    }
    non_empty <= 2
}

fn split_h3_sections<'a>(lines: &[&'a str]) -> Vec<(String, Vec<&'a str>)> {
    let mut sections: Vec<(String, Vec<&'a str>)> = Vec::new();
    let mut in_fence = false;
    let mut has_preamble = false;

    for &line in lines {
        let t = line.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            if let Some(h3) = t.strip_prefix("### ") {
                sections.push((strip_inline_md(h3.trim()), Vec::new()));
                continue;
            }
        }
        if let Some((_, ref mut body)) = sections.last_mut() {
            body.push(line);
        } else if !t.is_empty() {
            has_preamble = true;
        }
    }

    if has_preamble || sections.len() < 2 {
        return Vec::new();
    }
    sections
}

fn parse_blocks(lines: &[&str]) -> Result<Vec<Node>, String> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() {
            i += 1;
            continue;
        }

        if let Some(lang_raw) = t.strip_prefix("```") {
            let lang = lang_raw.trim().to_lowercase();
            i += 1;
            let mut block_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                block_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            let raw = block_lines.join("\n");
            if lang == "chart" {
                let chart: ChartSpec = serde_yaml::from_str(&raw)
                    .map_err(|e| format!("Invalid ```chart YAML block: {}", e))?;
                nodes.push(Node::Chart(chart));
            } else if lang == "flow" {
                let flow: FlowSpec = serde_yaml::from_str(&raw)
                    .map_err(|e| format!("Invalid ```flow YAML block: {}", e))?;
                nodes.push(Node::Flow(flow));
            } else if !raw.trim().is_empty() {
                nodes.push(Node::Card(CardSpec {
                    title: if lang.is_empty() {
                        None
                    } else {
                        Some(lang.to_uppercase())
                    },
                    bg: None,
                    border: None,
                    height: None,
                    children: vec![Node::Text(TextSpec::Detailed {
                        content: raw.trim_end().to_string(),
                        font_size: Some(13.0),
                        color: None,
                        role: None,
                        align: None,
                    })],
                }));
            }
            continue;
        }

        if t.starts_with("![") {
            if let Some((caption, path)) = parse_md_image(t) {
                nodes.push(Node::Image(ImageSpec {
                    path,
                    caption: if caption.is_empty() { None } else { Some(caption) },
                    height: Some(260.0),
                }));
                i += 1;
                continue;
            }
        }

        if t.starts_with('|') && i + 1 < lines.len() && is_table_separator(lines[i + 1].trim()) {
            let headers = split_table_row(t);
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_table_row(lines[i].trim()));
                i += 1;
            }
            nodes.push(Node::Table(TableSpec {
                headers,
                rows,
                font_size: None,
            }));
            continue;
        }

        if t.starts_with("- ") || t.starts_with("* ") {
            let mut items = Vec::new();
            while i < lines.len() {
                let lt = lines[i].trim();
                if let Some(rest) = lt.strip_prefix("- ").or_else(|| lt.strip_prefix("* ")) {
                    items.push(strip_inline_md(rest.trim()));
                    i += 1;
                } else {
                    break;
                }
            }
            nodes.push(Node::Bullets(BulletsSpec::Simple(items)));
            continue;
        }

        if let Some(rest) = t.strip_prefix("### ") {
            nodes.push(Node::Heading(TextSpec::Detailed {
                content: strip_inline_md(rest.trim()),
                font_size: Some(20.0),
                color: None,
                role: None,
                align: None,
            }));
            i += 1;
            continue;
        }

        let mut para = Vec::new();
        while i < lines.len() {
            let lt = lines[i].trim();
            if lt.is_empty()
                || lt.starts_with('#')
                || lt.starts_with("- ")
                || lt.starts_with("* ")
                || lt.starts_with("```")
                || lt.starts_with('|')
                || lt.starts_with("![")
            {
                break;
            }
            let cleaned = lt.strip_prefix("> ").unwrap_or(lt);
            para.push(strip_inline_md(cleaned));
            i += 1;
        }
        let content = para.join(" ");
        if !content.is_empty() {
            nodes.push(Node::Text(TextSpec::Simple(content)));
        }
    }

    Ok(nodes)
}

fn parse_md_image(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("![")?;
    let close_bracket = rest.find("](")?;
    let caption = rest[..close_bracket].trim().to_string();
    let after = &rest[close_bracket + 2..];
    let close_paren = after.find(')')?;
    let path = after[..close_paren].trim().to_string();
    if path.is_empty() {
        return None;
    }
    Some((caption, path))
}

fn is_table_separator(line: &str) -> bool {
    if !line.starts_with('|') {
        return false;
    }
    let cells = split_table_row(line);
    !cells.is_empty()
        && cells
            .iter()
            .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '))
}

fn split_table_row(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner
        .split('|')
        .map(|cell| strip_inline_md(cell.trim()))
        .collect()
}

fn strip_inline_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(close_b) = chars[i + 1..].iter().position(|&c| c == ']') {
                let b_idx = i + 1 + close_b;
                if b_idx + 1 < chars.len() && chars[b_idx + 1] == '(' {
                    if let Some(close_p) = chars[b_idx + 2..].iter().position(|&c| c == ')') {
                        for &c in &chars[i + 1..b_idx] {
                            out.push(c);
                        }
                        i = b_idx + 2 + close_p + 1;
                        continue;
                    }
                }
            }
        }
        if i + 1 < chars.len()
            && ((chars[i] == '*' && chars[i + 1] == '*')
                || (chars[i] == '_' && chars[i + 1] == '_'))
        {
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
