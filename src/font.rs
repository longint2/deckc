use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use std::fs;
use std::path::Path;

pub struct FontMetrics {
    font: Option<FontVec>,
    pub font_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TextMeasure {
    pub lines: Vec<String>,
    pub height_pt: f32,
}

const CANDIDATE_FONT_PATHS: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial Unicode.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
];

impl FontMetrics {
    pub fn load_system() -> Self {
        for path in CANDIDATE_FONT_PATHS {
            if Path::new(path).exists() {
                if let Ok(bytes) = fs::read(path) {
                    if let Ok(font) = FontVec::try_from_vec(bytes) {
                        return Self {
                            font: Some(font),
                            font_path: Some((*path).to_string()),
                        };
                    }
                }
            }
        }
        Self {
            font: None,
            font_path: None,
        }
    }

    pub fn char_width_pt(&self, ch: char, font_size_pt: f32) -> f32 {
        if let Some(ref font) = self.font {
            let scale = PxScale::from(font_size_pt);
            let scaled = font.as_scaled(scale);
            let glyph_id = font.glyph_id(ch);
            if glyph_id.0 != 0 {
                let adv = scaled.h_advance(glyph_id);
                if adv > 0.0 {
                    return adv;
                }
            }
        }
        // Accurate fallback estimation for CJK vs Latin characters
        if is_wide_char(ch) {
            font_size_pt * 1.0
        } else if ch.is_whitespace() {
            font_size_pt * 0.28
        } else if ch.is_ascii_uppercase() {
            font_size_pt * 0.64
        } else if ch.is_ascii_digit() {
            font_size_pt * 0.56
        } else {
            font_size_pt * 0.52
        }
    }

    pub fn measure_str_pt(&self, s: &str, font_size_pt: f32) -> f32 {
        s.chars().map(|c| self.char_width_pt(c, font_size_pt)).sum()
    }

    pub fn measure_wrapped(
        &self,
        text: &str,
        font_size_pt: f32,
        max_width_pt: f32,
        line_height_ratio: f32,
    ) -> TextMeasure {
        // Apply 0.90 safety factor so SVG/PowerPoint font substitution never clips the right edge
        let max_w = (max_width_pt * 0.90).max(24.0);
        let mut lines = Vec::new();

        for raw_para in text.split('\n') {
            if raw_para.trim().is_empty() {
                lines.push(String::new());
                continue;
            }
            let tokens = tokenize_for_wrap(raw_para);
            let mut current = String::new();
            let mut current_w: f32 = 0.0;

            for tok in tokens {
                let tok_w = self.measure_str_pt(&tok, font_size_pt);
                if !current.is_empty() && current_w + tok_w > max_w {
                    let trimmed = current.trim_end().to_string();
                    lines.push(trimmed);
                    current.clear();
                    current_w = 0.0;
                    let tok_trimmed = tok.trim_start();
                    if !tok_trimmed.is_empty() {
                        current.push_str(tok_trimmed);
                        current_w = self.measure_str_pt(tok_trimmed, font_size_pt);
                    }
                } else {
                    current.push_str(&tok);
                    current_w += tok_w;
                }
            }
            if !current.is_empty() {
                let trimmed = current.trim_end().to_string();
                lines.push(trimmed);
            }
        }

        if lines.is_empty() {
            lines.push(String::new());
        }

        let line_h = font_size_pt * line_height_ratio;
        let height_pt = lines.len() as f32 * line_h;
        TextMeasure {
            lines,
            height_pt,
        }
    }
}

fn is_wide_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x2FA1F
    )
}

fn tokenize_for_wrap(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut buf = String::new();
    for ch in s.chars() {
        if is_wide_char(ch) {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
            tokens.push(ch.to_string());
        } else if ch.is_whitespace() {
            buf.push(ch);
            tokens.push(std::mem::take(&mut buf));
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push(buf);
    }
    tokens
}
