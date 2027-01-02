use crate::font::FontMetrics;
use crate::ir::{DeckFile, Node, Slide, SlideLayout, Theme};
use taffy::prelude::*;

#[derive(Debug, Clone, Copy)]
pub struct RectBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectBox {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn area(&self) -> f32 {
        (self.w.max(0.0)) * (self.h.max(0.0))
    }
    pub fn intersect_area(&self, other: &RectBox) -> f32 {
        let ix = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let iy = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        ix * iy
    }
}

#[derive(Debug, Clone)]
pub enum ElementKind {
    CardBox {
        bg: String,
        border: String,
        radius: f32,
    },
    Text {
        content: String,
        lines: Vec<String>,
        font_size: f32,
        bold: bool,
        color: String,
        bg_color: String,
        align: String,
        intrinsic_h: f32,
    },
    Bullets {
        items: Vec<String>,
        wrapped_items: Vec<Vec<String>>,
        font_size: f32,
        color: String,
        bg_color: String,
        intrinsic_h: f32,
    },
    Stat {
        value: String,
        label: String,
        label_lines: Vec<String>,
        value_size: f32,
        label_size: f32,
        value_color: String,
        label_color: String,
        bg_color: String,
        intrinsic_h: f32,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
        font_size: f32,
        header_bg: String,
        cell_bg: String,
        border: String,
        text_color: String,
        intrinsic_h: f32,
    },
    Chart {
        kind: String,
        title: Option<String>,
        labels: Vec<String>,
        values: Vec<f32>,
        unit: String,
        color: String,
        text_color: String,
        muted_color: String,
        border_color: String,
        surface_color: String,
    },
    Flow {
        steps: Vec<(String, Option<String>, bool)>,
        surface_color: String,
        border_color: String,
        accent_color: String,
        text_color: String,
        muted_color: String,
    },
    Image {
        path: String,
        caption: Option<String>,
        border_color: String,
        muted_color: String,
    },
}

#[derive(Debug, Clone)]
pub struct LayoutElement {
    pub path: String,
    pub rect: RectBox,
    pub kind: ElementKind,
}

#[derive(Debug, Clone)]
pub struct LayoutSlide {
    pub id: String,
    pub width: f32,
    pub height: f32,
    pub bg: String,
    pub notes: Option<String>,
    pub elements: Vec<LayoutElement>,
}

#[derive(Debug, Clone)]
pub struct LayoutDeck {
    pub width: f32,
    pub height: f32,
    pub slides: Vec<LayoutSlide>,
}

pub fn canvas_size(aspect: &str) -> (f32, f32) {
    match aspect {
        "4:3" => (720.0, 540.0),
        _ => (960.0, 540.0),
    }
}

pub fn layout_deck(deck: &DeckFile, fonts: &FontMetrics) -> LayoutDeck {
    let theme = Theme::from_name(&deck.deck.theme);
    let (w, h) = canvas_size(&deck.deck.aspect);
    let slides = deck
        .slides
        .iter()
        .map(|s| layout_slide(s, w, h, &theme, fonts))
        .collect();

    LayoutDeck {
        width: w,
        height: h,
        slides,
    }
}

fn layout_slide(slide: &Slide, w: f32, h: f32, theme: &Theme, fonts: &FontMetrics) -> LayoutSlide {
    let bg = slide
        .background
        .clone()
        .unwrap_or_else(|| theme.bg.to_string());
    let pad_x = 48.0_f32;
    let pad_y = 38.0_f32;
    let content_w = w - pad_x * 2.0;

    let mut elements = Vec::new();
    let mut cursor_y = pad_y;

    // Optional slide header (title + subtitle)
    if let Some(ref title) = slide.title {
        let fs = theme.heading_size;
        let m = fonts.measure_wrapped(title, fs, content_w, 1.25);
        elements.push(LayoutElement {
            path: format!("{}.title", slide.id),
            rect: RectBox {
                x: pad_x,
                y: cursor_y,
                w: content_w,
                h: m.height_pt,
            },
            kind: ElementKind::Text {
                content: title.clone(),
                lines: m.lines,
                font_size: fs,
                bold: true,
                color: theme.text.to_string(),
                bg_color: bg.clone(),
                align: "left".to_string(),
                intrinsic_h: m.height_pt,
            },
        });
        cursor_y += m.height_pt + 6.0;
    }

    if let Some(ref subtitle) = slide.subtitle {
        let fs = theme.body_size;
        let m = fonts.measure_wrapped(subtitle, fs, content_w, 1.3);
        elements.push(LayoutElement {
            path: format!("{}.subtitle", slide.id),
            rect: RectBox {
                x: pad_x,
                y: cursor_y,
                w: content_w,
                h: m.height_pt,
            },
            kind: ElementKind::Text {
                content: subtitle.clone(),
                lines: m.lines,
                font_size: fs,
                bold: false,
                color: theme.muted.to_string(),
                bg_color: bg.clone(),
                align: "left".to_string(),
                intrinsic_h: m.height_pt,
            },
        });
        cursor_y += m.height_pt + 18.0;
    } else if slide.title.is_some() {
        cursor_y += 14.0;
    }

    let body_box = RectBox {
        x: pad_x,
        y: cursor_y,
        w: content_w,
        h: (h - pad_y - cursor_y).max(40.0),
    };

    let (kind, cols, gap) = match &slide.layout {
        SlideLayout::Preset(p) => match p.as_str() {
            "hero" => ("hero".to_string(), 1, 18.0),
            "two-col" | "row" => ("row".to_string(), 2, 24.0),
            _ => ("col".to_string(), 1, 16.0),
        },
        SlideLayout::Config(cfg) => (
            cfg.kind.clone(),
            cfg.cols.unwrap_or(2).max(1),
            cfg.gap.unwrap_or(20.0),
        ),
    };

    layout_children(
        &slide.children,
        &kind,
        cols,
        gap,
        body_box,
        &bg,
        &slide.id,
        kind == "hero",
        theme,
        fonts,
        &mut elements,
    );

    LayoutSlide {
        id: slide.id.clone(),
        width: w,
        height: h,
        bg,
        notes: slide.notes.clone(),
        elements,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_children(
    children: &[Node],
    layout_kind: &str,
    cols: usize,
    gap: f32,
    container: RectBox,
    parent_bg: &str,
    prefix: &str,
    is_hero: bool,
    theme: &Theme,
    fonts: &FontMetrics,
    out: &mut Vec<LayoutElement>,
) {
    if children.is_empty() {
        return;
    }

    // Use Taffy to compute child rects cleanly for col, row, and grid!
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let mut child_ids = Vec::with_capacity(children.len());

    let col_count = if layout_kind == "grid" {
        cols.max(1)
    } else if layout_kind == "row" {
        children.len().max(1)
    } else {
        1
    };

    let approx_child_w = if col_count > 1 {
        ((container.w - gap * (col_count as f32 - 1.0)) / col_count as f32).max(40.0)
    } else {
        container.w
    };

    for child in children {
        let est_h = estimate_node_height(child, approx_child_w, is_hero, theme, fonts);
        let style = match layout_kind {
            "row" => Style {
                flex_grow: 1.0,
                flex_basis: Dimension::Length(0.0),
                size: Size {
                    width: Dimension::Auto,
                    height: match explicit_node_height(child) {
                        Some(h) => Dimension::Length(h),
                        None => Dimension::Length(est_h.max(container.h)),
                    },
                },
                ..Default::default()
            },
            "grid" => Style {
                size: Size {
                    width: Dimension::Auto,
                    height: match explicit_node_height(child) {
                        Some(h) => Dimension::Length(h),
                        None => Dimension::Length(est_h),
                    },
                },
                ..Default::default()
            },
            _ => Style {
                size: Size {
                    width: Dimension::Percent(1.0),
                    height: match explicit_node_height(child) {
                        Some(h) => Dimension::Length(h),
                        None => Dimension::Length(est_h),
                    },
                },
                ..Default::default()
            },
        };
        child_ids.push(taffy.new_leaf(style).unwrap());
    }

    let root_style = match layout_kind {
        "row" => Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            gap: Size {
                width: LengthPercentage::Length(gap),
                height: LengthPercentage::Length(gap),
            },
            size: Size {
                width: Dimension::Length(container.w),
                height: Dimension::Length(container.h),
            },
            ..Default::default()
        },
        "grid" => Style {
            display: Display::Grid,
            grid_template_columns: vec![fr(1.0_f32); col_count],
            gap: Size {
                width: LengthPercentage::Length(gap),
                height: LengthPercentage::Length(gap),
            },
            size: Size {
                width: Dimension::Length(container.w),
                height: Dimension::Auto,
            },
            ..Default::default()
        },
        "hero" => Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            justify_content: Some(JustifyContent::Center),
            align_items: Some(AlignItems::Center),
            gap: Size {
                width: LengthPercentage::Length(gap),
                height: LengthPercentage::Length(gap),
            },
            size: Size {
                width: Dimension::Length(container.w),
                height: Dimension::Length(container.h),
            },
            ..Default::default()
        },
        _ => Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            gap: Size {
                width: LengthPercentage::Length(gap),
                height: LengthPercentage::Length(gap),
            },
            size: Size {
                width: Dimension::Length(container.w),
                height: Dimension::Auto,
            },
            ..Default::default()
        },
    };

    let root = taffy.new_with_children(root_style, &child_ids).unwrap();
    let _ = taffy.compute_layout(
        root,
        Size {
            width: AvailableSpace::Definite(container.w),
            height: AvailableSpace::Definite(container.h),
        },
    );

    for (idx, (child, cid)) in children.iter().zip(child_ids.iter()).enumerate() {
        let lay = taffy.layout(*cid).unwrap();
        let rect = RectBox {
            x: container.x + lay.location.x,
            y: container.y + lay.location.y,
            w: lay.size.width,
            h: lay.size.height,
        };
        emit_node(
            child,
            rect,
            parent_bg,
            &format!("{}.{}[{}]", prefix, node_tag(child), idx),
            is_hero,
            theme,
            fonts,
            out,
        );
    }
}

fn node_tag(node: &Node) -> &'static str {
    match node {
        Node::Heading(_) => "heading",
        Node::Text(_) => "text",
        Node::Bullets(_) => "bullets",
        Node::Stat(_) => "stat",
        Node::Card(_) => "card",
        Node::Table(_) => "table",
        Node::Chart(_) => "chart",
        Node::Flow(_) => "flow",
        Node::Image(_) => "image",
        Node::Row(_) => "row",
        Node::Col(_) => "col",
        Node::Grid(_) => "grid",
    }
}

fn explicit_node_height(node: &Node) -> Option<f32> {
    match node {
        Node::Card(c) => c.height,
        Node::Chart(c) => c.height,
        Node::Flow(f) => f.height,
        Node::Image(i) => i.height,
        _ => None,
    }
}

fn estimate_node_height(
    node: &Node,
    w: f32,
    is_hero: bool,
    theme: &Theme,
    fonts: &FontMetrics,
) -> f32 {
    match node {
        Node::Heading(spec) => {
            let fs = spec
                .font_size()
                .unwrap_or(if is_hero { theme.hero_size } else { theme.heading_size });
            fonts.measure_wrapped(spec.content(), fs, w, 1.22).height_pt
        }
        Node::Text(spec) => {
            let default_fs = if spec.role() == Some("subtitle") && is_hero {
                20.0
            } else {
                theme.body_size
            };
            let fs = spec.font_size().unwrap_or(default_fs);
            fonts.measure_wrapped(spec.content(), fs, w, 1.38).height_pt
        }
        Node::Bullets(spec) => {
            let fs = spec.font_size().unwrap_or(theme.body_size - 1.0);
            let mut total = 0.0;
            for item in spec.items() {
                let m = fonts.measure_wrapped(item, fs, (w - 18.0).max(20.0), 1.38);
                total += m.height_pt + 6.0;
            }
            total.max(fs * 1.4)
        }
        Node::Stat(spec) => {
            let vs = spec.font_size.unwrap_or(theme.stat_size);
            let ls = theme.caption_size;
            let lm = fonts.measure_wrapped(&spec.label, ls, w, 1.3);
            vs * 1.15 + 6.0 + lm.height_pt
        }
        Node::Card(spec) => {
            if let Some(h) = spec.height {
                return h;
            }
            let pad = 20.0;
            let inner_w = (w - pad * 2.0).max(40.0);
            let mut h = pad * 2.0;
            if let Some(ref title) = spec.title {
                let m = fonts.measure_wrapped(title, 18.0, inner_w, 1.25);
                h += m.height_pt + 12.0;
            }
            for (i, ch) in spec.children.iter().enumerate() {
                h += estimate_node_height(ch, inner_w, false, theme, fonts);
                if i + 1 < spec.children.len() {
                    h += 12.0;
                }
            }
            h
        }
        Node::Table(spec) => {
            let fs = spec.font_size.unwrap_or(13.5);
            let row_h = (fs * 2.3).max(30.0);
            (1 + spec.rows.len()) as f32 * row_h
        }
        Node::Chart(spec) => spec.height.unwrap_or(220.0),
        Node::Flow(spec) => spec.height.unwrap_or(105.0),
        Node::Image(spec) => spec.height.unwrap_or(220.0),
        Node::Row(c) => {
            let gap = c.gap.unwrap_or(16.0);
            let n = c.children.len().max(1);
            let cw = ((w - gap * (n as f32 - 1.0)) / n as f32).max(40.0);
            c.children
                .iter()
                .map(|ch| estimate_node_height(ch, cw, false, theme, fonts))
                .fold(0.0_f32, f32::max)
        }
        Node::Col(c) => {
            let gap = c.gap.unwrap_or(12.0);
            let mut total = 0.0;
            for (i, ch) in c.children.iter().enumerate() {
                total += estimate_node_height(ch, w, false, theme, fonts);
                if i + 1 < c.children.len() {
                    total += gap;
                }
            }
            total
        }
        Node::Grid(c) => {
            let cols = c.cols.unwrap_or(2).max(1);
            let gap = c.gap.unwrap_or(16.0);
            let cw = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(40.0);
            let mut total = 0.0;
            for (row_idx, chunk) in c.children.chunks(cols).enumerate() {
                let row_h = chunk
                    .iter()
                    .map(|ch| estimate_node_height(ch, cw, false, theme, fonts))
                    .fold(0.0_f32, f32::max);
                total += row_h;
                if row_idx > 0 {
                    total += gap;
                }
            }
            total
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_node(
    node: &Node,
    rect: RectBox,
    parent_bg: &str,
    path: &str,
    is_hero: bool,
    theme: &Theme,
    fonts: &FontMetrics,
    out: &mut Vec<LayoutElement>,
) {
    match node {
        Node::Heading(spec) => {
            let fs = spec
                .font_size()
                .unwrap_or(if is_hero { theme.hero_size } else { theme.heading_size });
            let color = spec
                .color()
                .map(str::to_string)
                .unwrap_or_else(|| theme.text.to_string());
            let align = spec
                .align()
                .unwrap_or(if is_hero { "center" } else { "left" })
                .to_string();
            let m = fonts.measure_wrapped(spec.content(), fs, rect.w, 1.22);
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Text {
                    content: spec.content().to_string(),
                    lines: m.lines,
                    font_size: fs,
                    bold: true,
                    color,
                    bg_color: parent_bg.to_string(),
                    align,
                    intrinsic_h: m.height_pt,
                },
            });
        }
        Node::Text(spec) => {
            let default_fs = if spec.role() == Some("subtitle") && is_hero {
                20.0
            } else {
                theme.body_size
            };
            let fs = spec.font_size().unwrap_or(default_fs);
            let color = spec
                .color()
                .map(str::to_string)
                .unwrap_or_else(|| match spec.role() {
                    Some("subtitle") | Some("muted") => theme.muted.to_string(),
                    Some("accent") => theme.accent.to_string(),
                    _ => theme.text.to_string(),
                });
            let align = spec
                .align()
                .unwrap_or(if is_hero { "center" } else { "left" })
                .to_string();
            let m = fonts.measure_wrapped(spec.content(), fs, rect.w, 1.38);
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Text {
                    content: spec.content().to_string(),
                    lines: m.lines,
                    font_size: fs,
                    bold: false,
                    color,
                    bg_color: parent_bg.to_string(),
                    align,
                    intrinsic_h: m.height_pt,
                },
            });
        }
        Node::Bullets(spec) => {
            let fs = spec.font_size().unwrap_or(theme.body_size - 1.0);
            let color = spec
                .color()
                .map(str::to_string)
                .unwrap_or_else(|| theme.text.to_string());
            let mut wrapped_items = Vec::new();
            let mut total_h = 0.0;
            for item in spec.items() {
                let m = fonts.measure_wrapped(item, fs, (rect.w - 18.0).max(20.0), 1.38);
                total_h += m.height_pt + 6.0;
                wrapped_items.push(m.lines);
            }
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Bullets {
                    items: spec.items().to_vec(),
                    wrapped_items,
                    font_size: fs,
                    color,
                    bg_color: parent_bg.to_string(),
                    intrinsic_h: total_h,
                },
            });
        }
        Node::Stat(spec) => {
            let vs = spec.font_size.unwrap_or(theme.stat_size);
            let ls = theme.caption_size;
            let value_color = spec
                .color
                .clone()
                .unwrap_or_else(|| theme.accent.to_string());
            let lm = fonts.measure_wrapped(&spec.label, ls, rect.w, 1.3);
            let intrinsic_h = vs * 1.15 + 6.0 + lm.height_pt;
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Stat {
                    value: spec.value.clone(),
                    label: spec.label.clone(),
                    label_lines: lm.lines,
                    value_size: vs,
                    label_size: ls,
                    value_color,
                    label_color: theme.muted.to_string(),
                    bg_color: parent_bg.to_string(),
                    intrinsic_h,
                },
            });
        }
        Node::Card(spec) => {
            let card_bg = spec
                .bg
                .clone()
                .unwrap_or_else(|| theme.surface.to_string());
            let border = spec
                .border
                .clone()
                .unwrap_or_else(|| theme.border.to_string());
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::CardBox {
                    bg: card_bg.clone(),
                    border,
                    radius: 12.0,
                },
            });

            let pad = 20.0;
            let mut inner_y = rect.y + pad;
            let inner_x = rect.x + pad;
            let inner_w = (rect.w - pad * 2.0).max(20.0);

            if let Some(ref title) = spec.title {
                let fs = 18.0;
                let m = fonts.measure_wrapped(title, fs, inner_w, 1.25);
                out.push(LayoutElement {
                    path: format!("{}.title", path),
                    rect: RectBox {
                        x: inner_x,
                        y: inner_y,
                        w: inner_w,
                        h: m.height_pt,
                    },
                    kind: ElementKind::Text {
                        content: title.clone(),
                        lines: m.lines,
                        font_size: fs,
                        bold: true,
                        color: theme.text.to_string(),
                        bg_color: card_bg.clone(),
                        align: "left".to_string(),
                        intrinsic_h: m.height_pt,
                    },
                });
                inner_y += m.height_pt + 12.0;
            }

            let inner_box = RectBox {
                x: inner_x,
                y: inner_y,
                w: inner_w,
                h: (rect.bottom() - pad - inner_y).max(10.0),
            };

            layout_children(
                &spec.children,
                "col",
                1,
                12.0,
                inner_box,
                &card_bg,
                path,
                false,
                theme,
                fonts,
                out,
            );
        }
        Node::Table(spec) => {
            let fs = spec.font_size.unwrap_or(13.5);
            let row_h = (fs * 2.3).max(30.0);
            let intrinsic_h = (1 + spec.rows.len()) as f32 * row_h;
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Table {
                    headers: spec.headers.clone(),
                    rows: spec.rows.clone(),
                    font_size: fs,
                    header_bg: theme.surface.to_string(),
                    cell_bg: parent_bg.to_string(),
                    border: theme.border.to_string(),
                    text_color: theme.text.to_string(),
                    intrinsic_h,
                },
            });
        }
        Node::Chart(spec) => {
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Chart {
                    kind: spec.kind.clone(),
                    title: spec.title.clone(),
                    labels: spec.labels.clone(),
                    values: spec.values.clone(),
                    unit: spec.unit.clone().unwrap_or_default(),
                    color: spec
                        .color
                        .clone()
                        .unwrap_or_else(|| theme.accent.to_string()),
                    text_color: theme.text.to_string(),
                    muted_color: theme.muted.to_string(),
                    border_color: theme.border.to_string(),
                    surface_color: theme.surface.to_string(),
                },
            });
        }
        Node::Flow(spec) => {
            let steps = spec
                .steps
                .iter()
                .map(|s| (s.title.clone(), s.subtitle.clone(), s.accent.unwrap_or(false)))
                .collect();
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Flow {
                    steps,
                    surface_color: theme.surface.to_string(),
                    border_color: theme.border.to_string(),
                    accent_color: theme.accent.to_string(),
                    text_color: theme.text.to_string(),
                    muted_color: theme.muted.to_string(),
                },
            });
        }
        Node::Image(spec) => {
            out.push(LayoutElement {
                path: path.to_string(),
                rect,
                kind: ElementKind::Image {
                    path: spec.path.clone(),
                    caption: spec.caption.clone(),
                    border_color: theme.border.to_string(),
                    muted_color: theme.muted.to_string(),
                },
            });
        }
        Node::Row(c) => {
            layout_children(
                &c.children,
                "row",
                c.children.len().max(1),
                c.gap.unwrap_or(16.0),
                rect,
                parent_bg,
                path,
                false,
                theme,
                fonts,
                out,
            );
        }
        Node::Col(c) => {
            layout_children(
                &c.children,
                "col",
                1,
                c.gap.unwrap_or(12.0),
                rect,
                parent_bg,
                path,
                false,
                theme,
                fonts,
                out,
            );
        }
        Node::Grid(c) => {
            layout_children(
                &c.children,
                "grid",
                c.cols.unwrap_or(2).max(1),
                c.gap.unwrap_or(16.0),
                rect,
                parent_bg,
                path,
                false,
                theme,
                fonts,
                out,
            );
        }
    }
}
