use crate::{font, ir, layout, linter, markdown, pptx, preview};
use serde::Serialize;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Serialize)]
pub struct WatchSlidePayload {
    pub id: String,
    pub svg: String,
    pub notes: Option<String>,
    pub errors: usize,
    pub warnings: usize,
}

#[derive(Debug, Serialize)]
pub struct WatchState {
    pub ok: bool,
    pub error: Option<String>,
    pub file: String,
    pub title: String,
    pub theme: String,
    pub aspect: String,
    pub mtime_ms: u128,
    pub slide_count: usize,
    pub errors: usize,
    pub warnings: usize,
    pub diagnostics: Vec<linter::Diagnostic>,
    pub slides: Vec<WatchSlidePayload>,
}

fn file_mtime_ms(path: &Path) -> u128 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn load_deck_from_path(path: &Path) -> Result<ir::DeckFile, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
    let is_md = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|ext| matches!(ext.to_lowercase().as_str(), "md" | "markdown" | "mdx"))
        .unwrap_or(false);
    if is_md {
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

pub fn build_watch_state(path: &Path, fonts: &font::FontMetrics) -> WatchState {
    let mtime_ms = file_mtime_ms(path);
    let file = path.display().to_string();
    match load_deck_from_path(path) {
        Ok(deck) => {
            let laid_out = layout::layout_deck(&deck, fonts);
            let report = linter::lint_deck(&laid_out);
            let slides = laid_out
                .slides
                .iter()
                .map(|s| {
                    let s_errors = report
                        .diagnostics
                        .iter()
                        .filter(|d| {
                            d.slide_id == s.id && matches!(d.severity, linter::Severity::Error)
                        })
                        .count();
                    let s_warnings = report
                        .diagnostics
                        .iter()
                        .filter(|d| {
                            d.slide_id == s.id && matches!(d.severity, linter::Severity::Warn)
                        })
                        .count();
                    WatchSlidePayload {
                        id: s.id.clone(),
                        svg: preview::render_slide_svg_standalone(s),
                        notes: s.notes.clone(),
                        errors: s_errors,
                        warnings: s_warnings,
                    }
                })
                .collect::<Vec<_>>();
            WatchState {
                ok: true,
                error: None,
                file,
                title: deck.deck.title,
                theme: deck.deck.theme,
                aspect: deck.deck.aspect,
                mtime_ms,
                slide_count: slides.len(),
                errors: report.errors,
                warnings: report.warnings,
                diagnostics: report.diagnostics,
                slides,
            }
        }
        Err(err) => WatchState {
            ok: false,
            error: Some(err),
            file,
            title: "Parse Error".to_string(),
            theme: "obsidian-dark".to_string(),
            aspect: "16:9".to_string(),
            mtime_ms,
            slide_count: 0,
            errors: 1,
            warnings: 0,
            diagnostics: Vec::new(),
            slides: Vec::new(),
        },
    }
}

pub fn serve_watch(path: &Path, host: &str, port: u16) -> Result<(), String> {
    let addr = format!("{}:{}", host, port);
    let listener =
        TcpListener::bind(&addr).map_err(|e| format!("Failed to bind {}: {}", addr, e))?;
    let fonts = font::FontMetrics::load_system();
    let export_name = format!(
        "{}.pptx",
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("deck")
    );

    println!(
        "deckc watch live preview for {}\n  URL: http://{}:{}\n  Press Ctrl+C to stop.",
        path.display(),
        host,
        port
    );

    for stream in listener.incoming().flatten() {
        let _ = handle_connection(stream, path, &export_name, &fonts);
    }
    Ok(())
}

fn handle_connection(
    mut stream: TcpStream,
    path: &Path,
    export_name: &str,
    fonts: &font::FontMetrics,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    // Drain request headers
    let mut header_line = String::new();
    while reader.read_line(&mut header_line)? > 0 {
        if header_line == "\r\n" || header_line == "\n" {
            break;
        }
        header_line.clear();
    }

    let raw_target = req_line.split_whitespace().nth(1).unwrap_or("/");
    let route = raw_target.split('?').next().unwrap_or("/");

    match route {
        "/" | "/index.html" => {
            write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                WATCH_HTML.as_bytes(),
                None,
            )?;
        }
        "/api/state" => {
            let state = build_watch_state(path, fonts);
            let json = serde_json::to_vec(&state).unwrap_or_else(|_| b"{}".to_vec());
            write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                &json,
                None,
            )?;
        }
        "/export.pptx" => match load_deck_from_path(path) {
            Ok(deck) => {
                let laid_out = layout::layout_deck(&deck, fonts);
                match pptx::write_pptx_bytes(&laid_out) {
                    Ok(bytes) => {
                        let disp = format!("attachment; filename=\"{}\"", export_name);
                        write_response(
                            &mut stream,
                            "200 OK",
                            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                            &bytes,
                            Some(&disp),
                        )?;
                    }
                    Err(e) => {
                        write_response(
                            &mut stream,
                            "500 Internal Server Error",
                            "text/plain; charset=utf-8",
                            e.as_bytes(),
                            None,
                        )?;
                    }
                }
            }
            Err(e) => {
                write_response(
                    &mut stream,
                    "400 Bad Request",
                    "text/plain; charset=utf-8",
                    e.as_bytes(),
                    None,
                )?;
            }
        },
        _ => {
            write_response(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"Not Found",
                None,
            )?;
        }
    }
    Ok(())
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    content_disposition: Option<&str>,
) -> std::io::Result<()> {
    let mut header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        status,
        content_type,
        body.len()
    );
    if let Some(disp) = content_disposition {
        header.push_str(&format!("Content-Disposition: {}\r\n", disp));
    }
    header.push_str("\r\n");
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

const WATCH_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>deckc watch — Live Slide Studio</title>
<style>
  :root { --bg: #0b1020; --panel: #111827; --border: #1f2937; --text: #f3f4f6; --muted: #9ca3af; --accent: #38bdf8; --err: #f87171; --warn: #fbbf24; --ok: #34d399; }
  * { box-sizing: border-box; }
  body { margin: 0; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: var(--bg); color: var(--text); height: 100vh; display: flex; flex-direction: column; overflow: hidden; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 10px 16px; background: var(--panel); border-bottom: 1px solid var(--border); gap: 12px; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 14px; }
  .pill { font-size: 12px; padding: 3px 9px; border-radius: 999px; font-weight: 600; background: #1e293b; color: var(--muted); }
  .pill.ok { background: rgba(52,211,153,0.15); color: var(--ok); }
  .pill.err { background: rgba(248,113,113,0.18); color: var(--err); }
  .pill.warn { background: rgba(251,191,36,0.18); color: var(--warn); }
  .actions { display: flex; align-items: center; gap: 8px; }
  .btn { background: var(--accent); color: #04101d; border: 0; border-radius: 8px; padding: 7px 14px; font-weight: 600; font-size: 13px; cursor: pointer; text-decoration: none; }
  .btn:hover { filter: brightness(1.08); }
  .btn.ghost { background: #1f2937; color: var(--text); }
  main { flex: 1; display: grid; grid-template-columns: 220px 1fr 300px; min-height: 0; }
  aside.thumbs { overflow-y: auto; border-right: 1px solid var(--border); padding: 12px; display: flex; flex-direction: column; gap: 10px; background: #0d1324; }
  .thumb { border: 2px solid var(--border); border-radius: 8px; overflow: hidden; cursor: pointer; background: #000; position: relative; transition: border-color .12s; }
  .thumb.active { border-color: var(--accent); }
  .thumb-meta { position: absolute; bottom: 4px; right: 6px; font-size: 11px; padding: 1px 6px; border-radius: 4px; background: rgba(15,23,42,0.85); color: var(--text); display: flex; gap: 6px; }
  .stage { display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 24px; gap: 14px; overflow: auto; }
  .canvas { width: min(100%, 960px); aspect-ratio: 16 / 9; border-radius: 10px; overflow: hidden; box-shadow: 0 20px 60px rgba(0,0,0,0.45); border: 1px solid var(--border); background: #000; }
  .nav { display: flex; align-items: center; gap: 12px; color: var(--muted); font-size: 13px; }
  aside.inspector { border-left: 1px solid var(--border); background: var(--panel); padding: 14px; overflow-y: auto; display: flex; flex-direction: column; gap: 14px; }
  .section-title { font-size: 11px; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); font-weight: 700; margin-bottom: 6px; }
  .diag { border: 1px solid var(--border); border-left: 3px solid var(--warn); border-radius: 6px; padding: 9px 10px; font-size: 12px; background: #0f172a; margin-bottom: 8px; }
  .diag.error { border-left-color: var(--err); }
  .diag code { color: var(--accent); font-size: 11px; }
  .diag .hint { color: var(--muted); margin-top: 4px; }
  .notes-box { background: #0f172a; border: 1px solid var(--border); border-radius: 8px; padding: 10px 12px; font-size: 13px; line-height: 1.5; white-space: pre-wrap; color: #e2e8f0; }
  .error-banner { background: rgba(248,113,113,0.16); border: 1px solid var(--err); color: #fecaca; padding: 14px; border-radius: 8px; font-family: monospace; font-size: 13px; max-width: 720px; white-space: pre-wrap; }
</style>
</head>
<body>
<header>
  <div class="brand">
    <span>deckc watch</span>
    <span id="title" style="color:var(--muted);font-weight:400;">Loading…</span>
    <span id="status-pill" class="pill">checking</span>
  </div>
  <div class="actions">
    <span id="file-label" style="font-size:12px;color:var(--muted);font-family:monospace;"></span>
    <a class="btn" href="/export.pptx">Download .pptx</a>
  </div>
</header>
<main>
  <aside id="thumbs" class="thumbs"></aside>
  <section class="stage">
    <div id="error-box" style="display:none;" class="error-banner"></div>
    <div id="canvas" class="canvas"></div>
    <div class="nav">
      <button class="btn ghost" id="prev-btn">← Prev</button>
      <span id="slide-counter">0 / 0</span>
      <button class="btn ghost" id="next-btn">Next →</button>
    </div>
  </section>
  <aside class="inspector">
    <div>
      <div class="section-title">Speaker Notes</div>
      <div id="notes-box" class="notes-box">No speaker notes on this slide.</div>
    </div>
    <div>
      <div class="section-title">Layout Linter Diagnostics</div>
      <div id="diags"></div>
    </div>
  </aside>
</main>
<script>
let state = null;
let currentIdx = 0;
let lastHash = "";

function render() {
  if (!state) return;
  document.getElementById('title').textContent = state.title || '';
  document.getElementById('file-label').textContent = state.file || '';
  const pill = document.getElementById('status-pill');
  if (!state.ok) {
    pill.className = 'pill err';
    pill.textContent = 'Parse Error';
  } else if (state.errors > 0) {
    pill.className = 'pill err';
    pill.textContent = `${state.errors} error(s), ${state.warnings} warn(s)`;
  } else if (state.warnings > 0) {
    pill.className = 'pill warn';
    pill.textContent = `0 errors, ${state.warnings} warn(s)`;
  } else {
    pill.className = 'pill ok';
    pill.textContent = `Lint Clean · ${state.slide_count} slides`;
  }

  const errBox = document.getElementById('error-box');
  const canvas = document.getElementById('canvas');
  if (!state.ok) {
    errBox.style.display = 'block';
    errBox.textContent = state.error || 'Unknown error';
    canvas.style.display = 'none';
    return;
  }
  errBox.style.display = 'none';
  canvas.style.display = 'block';
  canvas.style.aspectRatio = state.aspect === '4:3' ? '4 / 3' : '16 / 9';

  if (currentIdx >= state.slides.length) currentIdx = Math.max(0, state.slides.length - 1);
  const thumbs = document.getElementById('thumbs');
  thumbs.innerHTML = '';
  state.slides.forEach((s, i) => {
    const el = document.createElement('div');
    el.className = 'thumb' + (i === currentIdx ? ' active' : '');
    const badge = s.errors > 0 ? `<span style="color:var(--err)">●${s.errors}</span>`
                : s.warnings > 0 ? `<span style="color:var(--warn)">●${s.warnings}</span>` : '';
    el.innerHTML = s.svg + `<div class="thumb-meta"><span>${i + 1} · ${s.id}</span>${badge}</div>`;
    el.onclick = () => { currentIdx = i; render(); };
    thumbs.appendChild(el);
  });

  const active = state.slides[currentIdx];
  canvas.innerHTML = active ? active.svg : '';
  document.getElementById('slide-counter').textContent = state.slides.length ? `${currentIdx + 1} / ${state.slides.length} (${active.id})` : '0 / 0';
  document.getElementById('notes-box').textContent = (active && active.notes) ? active.notes : 'No speaker notes on this slide.';

  const diagsEl = document.getElementById('diags');
  const slideDiags = active ? state.diagnostics.filter(d => d.slide_id === active.id) : [];
  if (slideDiags.length === 0) {
    diagsEl.innerHTML = '<div style="color:var(--ok);font-size:12px;">No layout issues on this slide.</div>';
  } else {
    diagsEl.innerHTML = slideDiags.map(d => `
      <div class="diag ${d.severity}">
        <div><strong>${d.severity.toUpperCase()}</strong> <code>${d.code}</code></div>
        <div style="margin-top:3px;">${d.message}</div>
        <div class="hint">fix: ${d.fix_hint}</div>
      </div>`).join('');
  }
}

async function poll() {
  try {
    const res = await fetch('/api/state', { cache: 'no-store' });
    const text = await res.text();
    if (text !== lastHash) {
      lastHash = text;
      state = JSON.parse(text);
      render();
    }
  } catch (e) {}
}

document.getElementById('prev-btn').onclick = () => { if (currentIdx > 0) { currentIdx--; render(); } };
document.getElementById('next-btn').onclick = () => { if (state && currentIdx + 1 < state.slides.length) { currentIdx++; render(); } };
window.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') { if (currentIdx > 0) { currentIdx--; render(); } }
  if (e.key === 'ArrowRight' || e.key === 'ArrowDown' || e.key === ' ') { if (state && currentIdx + 1 < state.slides.length) { currentIdx++; render(); } }
});

poll();
setInterval(poll, 500);
</script>
</body>
</html>
"##;
