use crate::layout::{ElementKind, LayoutDeck, LayoutSlide};
use std::fs;
use std::io::{Cursor, Seek, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const EMU_PER_PT: f32 = 12700.0;

fn pt_to_emu(pt: f32) -> i64 {
    (pt * EMU_PER_PT).round() as i64
}

fn clean_hex(hex: &str) -> String {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 3 {
        let chars: Vec<char> = s.chars().collect();
        format!(
            "{}{}{}{}{}{}",
            chars[0], chars[0], chars[1], chars[1], chars[2], chars[2]
        )
        .to_uppercase()
    } else if s.len() == 6 {
        s.to_uppercase()
    } else {
        "FFFFFF".to_string()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn write_pptx(deck: &LayoutDeck, out_path: &Path) -> Result<(), String> {
    let bytes = write_pptx_bytes(deck)?;
    fs::write(out_path, bytes)
        .map_err(|e| format!("Failed to write {}: {}", out_path.display(), e))
}

pub fn write_pptx_bytes(deck: &LayoutDeck) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let slide_count = deck.slides.len();
        let has_notes = deck.slides.iter().any(|s| {
            s.notes
                .as_deref()
                .map(|n| !n.trim().is_empty())
                .unwrap_or(false)
        });

        // 1. [Content_Types].xml
        let mut slide_overrides = String::new();
        if has_notes {
            slide_overrides.push_str(
                r#"  <Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml"/>"#,
            );
            slide_overrides.push('\n');
        }
        for (idx, slide) in deck.slides.iter().enumerate() {
            let i = idx + 1;
            slide_overrides.push_str(&format!(
                r#"  <Override PartName="/ppt/slides/slide{}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#,
                i
            ));
            slide_overrides.push('\n');
            if slide
                .notes
                .as_deref()
                .map(|n| !n.trim().is_empty())
                .unwrap_or(false)
            {
                slide_overrides.push_str(&format!(
                    r#"  <Override PartName="/ppt/notesSlides/notesSlide{}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"/>"#,
                    i
                ));
                slide_overrides.push('\n');
            }
        }
        let content_types = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Default Extension="jpg" ContentType="image/jpeg"/>
  <Default Extension="jpeg" ContentType="image/jpeg"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
{}
</Types>"#,
            slide_overrides
        );
        write_zip_entry(&mut zip, "[Content_Types].xml", &content_types, opts)?;

        // 2. _rels/.rels
        let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#;
        write_zip_entry(&mut zip, "_rels/.rels", root_rels, opts)?;

        // 3. ppt/presentation.xml & rels
        let mut sld_id_list = String::new();
        let mut pres_rels_entries = String::from(
            r#"  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>"#,
        );
        pres_rels_entries.push('\n');

        for i in 1..=slide_count {
            let rid = i + 1;
            let sid = 255 + i;
            sld_id_list.push_str(&format!(r#"    <p:sldId id="{}" r:id="rId{}"/>"#, sid, rid));
            sld_id_list.push('\n');
            pres_rels_entries.push_str(&format!(
                r#"  <Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{}.xml"/>"#,
                rid, i
            ));
            pres_rels_entries.push('\n');
        }

        let notes_master_section = if has_notes {
            let nm_rid = slide_count + 2;
            pres_rels_entries.push_str(&format!(
                r#"  <Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="notesMasters/notesMaster1.xml"/>"#,
                nm_rid
            ));
            pres_rels_entries.push('\n');
            format!(
                "  <p:notesMasterIdLst>\n    <p:notesMasterId r:id=\"rId{}\"/>\n  </p:notesMasterIdLst>\n",
                nm_rid
            )
        } else {
            String::new()
        };

        let presentation_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:sldMasterIdLst>
    <p:sldMasterId id="2147483648" r:id="rId1"/>
  </p:sldMasterIdLst>
{}  <p:sldIdLst>
{}  </p:sldIdLst>
  <p:sldSz cx="{}" cy="{}"/>
  <p:notesSz cx="{}" cy="{}"/>
</p:presentation>"#,
            notes_master_section,
            sld_id_list,
            pt_to_emu(deck.width),
            pt_to_emu(deck.height),
            pt_to_emu(deck.height),
            pt_to_emu(deck.width),
        );
        write_zip_entry(&mut zip, "ppt/presentation.xml", &presentation_xml, opts)?;

        let pres_rels = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{}
</Relationships>"#,
            pres_rels_entries
        );
        write_zip_entry(&mut zip, "ppt/_rels/presentation.xml.rels", &pres_rels, opts)?;

        // 4. Slide Master, Slide Layout, Theme (and optional Notes Master)
        write_zip_entry(&mut zip, "ppt/slideMasters/slideMaster1.xml", SLIDE_MASTER_XML, opts)?;
        write_zip_entry(
            &mut zip,
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            SLIDE_MASTER_RELS,
            opts,
        )?;
        write_zip_entry(&mut zip, "ppt/slideLayouts/slideLayout1.xml", SLIDE_LAYOUT_XML, opts)?;
        write_zip_entry(
            &mut zip,
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            SLIDE_LAYOUT_RELS,
            opts,
        )?;
        write_zip_entry(&mut zip, "ppt/theme/theme1.xml", THEME_XML, opts)?;

        if has_notes {
            write_zip_entry(
                &mut zip,
                "ppt/notesMasters/notesMaster1.xml",
                NOTES_MASTER_XML,
                opts,
            )?;
            write_zip_entry(
                &mut zip,
                "ppt/notesMasters/_rels/notesMaster1.xml.rels",
                NOTES_MASTER_RELS,
                opts,
            )?;
        }

        // 5. Slides + embedded media + optional speaker notes
        let mut media_counter: usize = 0;
        for (idx, slide) in deck.slides.iter().enumerate() {
            let num = idx + 1;
            let notes_text = slide
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty());
            let (xml, rels, media_files) = render_slide_xml(slide, num, notes_text.is_some(), &mut media_counter);
            write_zip_entry(&mut zip, &format!("ppt/slides/slide{}.xml", num), &xml, opts)?;
            write_zip_entry(
                &mut zip,
                &format!("ppt/slides/_rels/slide{}.xml.rels", num),
                &rels,
                opts,
            )?;
            if let Some(ntext) = notes_text {
                let notes_xml = render_notes_slide_xml(ntext);
                let notes_rels = format!(
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide{}.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="../notesMasters/notesMaster1.xml"/>
</Relationships>"#,
                    num
                );
                write_zip_entry(
                    &mut zip,
                    &format!("ppt/notesSlides/notesSlide{}.xml", num),
                    &notes_xml,
                    opts,
                )?;
                write_zip_entry(
                    &mut zip,
                    &format!("ppt/notesSlides/_rels/notesSlide{}.xml.rels", num),
                    &notes_rels,
                    opts,
                )?;
            }
            for (media_name, bytes) in media_files {
                zip.start_file(&media_name, opts)
                    .map_err(|e| format!("zip start_file {}: {}", media_name, e))?;
                zip.write_all(&bytes)
                    .map_err(|e| format!("zip write {}: {}", media_name, e))?;
            }
        }

        zip.finish().map_err(|e| format!("Failed to finalize pptx zip: {}", e))?;
    }
    Ok(cursor.into_inner())
}

fn write_zip_entry<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    name: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<(), String> {
    zip.start_file(name, opts)
        .map_err(|e| format!("zip start_file {}: {}", name, e))?;
    zip.write_all(content.as_bytes())
        .map_err(|e| format!("zip write {}: {}", name, e))?;
    Ok(())
}

fn render_notes_slide_xml(notes: &str) -> String {
    let mut paras = String::new();
    for line in notes.lines() {
        paras.push_str(&format!(
            r#"          <a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>{}</a:t></a:r></a:p>
"#,
            xml_escape(line)
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notes xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 2"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
        <p:spPr/>
        <p:txBody>
          <a:bodyPr/>
          <a:lstStyle/>
{}        </p:txBody>
      </p:sp>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:notes>"#,
        paras
    )
}

fn render_slide_xml(
    slide: &LayoutSlide,
    slide_num: usize,
    has_notes: bool,
    media_counter: &mut usize,
) -> (String, String, Vec<(String, Vec<u8>)>) {
    let mut shapes = String::new();
    let mut shape_id: u32 = 2;
    let mut rel_entries = String::from(
        r#"  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#,
    );
    rel_entries.push('\n');
    let mut next_rid: usize = 2;
    if has_notes {
        rel_entries.push_str(&format!(
            r#"  <Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide{}.xml"/>"#,
            next_rid, slide_num
        ));
        rel_entries.push('\n');
        next_rid += 1;
    }
    let mut media_files: Vec<(String, Vec<u8>)> = Vec::new();

    for el in &slide.elements {
        let x = pt_to_emu(el.rect.x);
        let y = pt_to_emu(el.rect.y);
        let cx = pt_to_emu(el.rect.w.max(10.0));
        let cy = pt_to_emu(el.rect.h.max(10.0));

        match &el.kind {
            ElementKind::CardBox { bg, border, .. } => {
                shapes.push_str(&format!(
                    r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 6000"/></a:avLst></a:prstGeom>
          <a:solidFill><a:srgbClr val="{}"/></a:solidFill>
          <a:ln w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>
        </p:spPr>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>
      </p:sp>
"#,
                    shape_id,
                    xml_escape(&el.path),
                    x,
                    y,
                    cx,
                    cy,
                    clean_hex(bg),
                    clean_hex(border),
                ));
                shape_id += 1;
            }
            ElementKind::Text {
                content,
                font_size,
                bold,
                color,
                align,
                ..
            } => {
                let algn = match align.as_str() {
                    "center" => "ctr",
                    "right" => "r",
                    _ => "l",
                };
                let b_attr = if *bold { " b=\"1\"" } else { "" };
                let sz = (*font_size * 100.0).round() as u32;
                let mut paras = String::new();
                for line in content.split('\n') {
                    paras.push_str(&format!(
                        r#"          <a:p><a:pPr algn="{}"/><a:r><a:rPr lang="en-US" sz="{}"{} dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/></a:rPr><a:t>{}</a:t></a:r></a:p>
"#,
                        algn,
                        sz,
                        b_attr,
                        clean_hex(color),
                        xml_escape(line)
                    ));
                }
                shapes.push_str(&format!(
                    r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:noFill/>
        </p:spPr>
        <p:txBody>
          <a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"/>
          <a:lstStyle/>
{}        </p:txBody>
      </p:sp>
"#,
                    shape_id,
                    xml_escape(&el.path),
                    x,
                    y,
                    cx,
                    cy,
                    paras
                ));
                shape_id += 1;
            }
            ElementKind::Bullets {
                items,
                font_size,
                color,
                ..
            } => {
                let sz = (*font_size * 100.0).round() as u32;
                let mut paras = String::new();
                for item in items {
                    paras.push_str(&format!(
                        r#"          <a:p><a:pPr marL="228600" indent="-171450"><a:spcAft><a:spcPts val="600"/></a:spcAft><a:buChar char="•"/></a:pPr><a:r><a:rPr lang="en-US" sz="{}" dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/></a:rPr><a:t>{}</a:t></a:r></a:p>
"#,
                        sz,
                        clean_hex(color),
                        xml_escape(item)
                    ));
                }
                shapes.push_str(&format!(
                    r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:noFill/>
        </p:spPr>
        <p:txBody>
          <a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"/>
          <a:lstStyle/>
{}        </p:txBody>
      </p:sp>
"#,
                    shape_id,
                    xml_escape(&el.path),
                    x,
                    y,
                    cx,
                    cy,
                    paras
                ));
                shape_id += 1;
            }
            ElementKind::Stat {
                value,
                label,
                value_size,
                label_size,
                value_color,
                label_color,
                ..
            } => {
                let vsz = (*value_size * 100.0).round() as u32;
                let lsz = (*label_size * 100.0).round() as u32;
                shapes.push_str(&format!(
                    r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:noFill/>
        </p:spPr>
        <p:txBody>
          <a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"/>
          <a:lstStyle/>
          <a:p><a:r><a:rPr lang="en-US" sz="{}" b="1" dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/></a:rPr><a:t>{}</a:t></a:r></a:p>
          <a:p><a:pPr><a:spcBef><a:spcPts val="400"/></a:spcBef></a:pPr><a:r><a:rPr lang="en-US" sz="{}" dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/></a:rPr><a:t>{}</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
"#,
                    shape_id,
                    xml_escape(&el.path),
                    x,
                    y,
                    cx,
                    cy,
                    vsz,
                    clean_hex(value_color),
                    xml_escape(value),
                    lsz,
                    clean_hex(label_color),
                    xml_escape(label),
                ));
                shape_id += 1;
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
                let col_count = headers.len().max(1);
                let col_w = cx / col_count as i64;
                let row_h = pt_to_emu((font_size * 2.3).max(30.0));
                let sz = (*font_size * 100.0).round() as u32;
                let mut grid_cols = String::new();
                for _ in 0..col_count {
                    grid_cols.push_str(&format!(r#"<a:gridCol w="{}"/>"#, col_w));
                }

                let mut tr_xml = String::new();
                // Header row
                tr_xml.push_str(&format!(r#"<a:tr h="{}">"#, row_h));
                for h in headers {
                    tr_xml.push_str(&table_cell_xml(h, sz, true, header_bg, text_color, border));
                }
                tr_xml.push_str("</a:tr>\n");
                // Data rows
                for row in rows {
                    tr_xml.push_str(&format!(r#"<a:tr h="{}">"#, row_h));
                    for c_idx in 0..col_count {
                        let val = row.get(c_idx).map(String::as_str).unwrap_or("");
                        tr_xml.push_str(&table_cell_xml(val, sz, false, cell_bg, text_color, border));
                    }
                    tr_xml.push_str("</a:tr>\n");
                }

                shapes.push_str(&format!(
                    r#"      <p:graphicFrame>
        <p:nvGraphicFramePr><p:cNvPr id="{}" name="{}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>
        <p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm>
        <a:graphic>
          <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">
            <a:tbl>
              <a:tblPr firstRow="1" bandRow="1"/>
              <a:tblGrid>{}</a:tblGrid>
              {}
            </a:tbl>
          </a:graphicData>
        </a:graphic>
      </p:graphicFrame>
"#,
                    shape_id,
                    xml_escape(&el.path),
                    x,
                    y,
                    cx,
                    cy,
                    grid_cols,
                    tr_xml
                ));
                shape_id += 1;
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
                // Card backdrop for chart
                shapes.push_str(&rect_shape_xml(
                    shape_id,
                    &format!("{}_bg", el.path),
                    el.rect.x,
                    el.rect.y,
                    el.rect.w,
                    el.rect.h,
                    surface_color,
                    border_color,
                    true,
                ));
                shape_id += 1;

                let pad = 16.0_f32;
                let mut plot_y = el.rect.y + pad;
                if let Some(ref t) = title {
                    shapes.push_str(&simple_text_xml(
                        shape_id,
                        &format!("{}_title", el.path),
                        el.rect.x + pad,
                        plot_y,
                        el.rect.w - pad * 2.0,
                        22.0,
                        t,
                        14.0,
                        true,
                        text_color,
                        "l",
                    ));
                    shape_id += 1;
                    plot_y += 26.0;
                }

                let plot_x = el.rect.x + pad;
                let plot_w = (el.rect.w - pad * 2.0).max(40.0);
                let plot_h = (el.rect.bottom() - pad - plot_y).max(40.0);
                let n = labels.len().min(values.len());
                let max_val = values
                    .iter()
                    .copied()
                    .fold(0.0_f32, f32::max)
                    .max(1.0);

                if kind == "hbar" && n > 0 {
                    let row_h = (plot_h / n as f32).min(38.0);
                    let label_w = (plot_w * 0.26).min(130.0);
                    let bar_area_w = (plot_w - label_w - 60.0).max(30.0);
                    for i in 0..n {
                        let ry = plot_y + i as f32 * row_h;
                        let bh = (row_h * 0.56).max(10.0);
                        let by = ry + (row_h - bh) * 0.5;
                        let bw = ((values[i] / max_val) * bar_area_w).max(4.0);
                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_lbl_{}", el.path, i),
                            plot_x,
                            by - 1.0,
                            label_w - 8.0,
                            bh + 4.0,
                            &labels[i],
                            11.5,
                            false,
                            muted_color,
                            "r",
                        ));
                        shape_id += 1;
                        shapes.push_str(&rect_shape_xml(
                            shape_id,
                            &format!("{}_bar_{}", el.path, i),
                            plot_x + label_w,
                            by,
                            bw,
                            bh,
                            color,
                            color,
                            true,
                        ));
                        shape_id += 1;
                        let vtxt = format!("{}{}", format_num(values[i]), unit);
                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_val_{}", el.path, i),
                            plot_x + label_w + bw + 6.0,
                            by - 1.0,
                            54.0,
                            bh + 4.0,
                            &vtxt,
                            11.5,
                            true,
                            text_color,
                            "l",
                        ));
                        shape_id += 1;
                    }
                } else if n > 0 {
                    // Vertical bar or line chart
                    let label_h = 22.0;
                    let val_h = 18.0;
                    let bars_h = (plot_h - label_h - val_h).max(24.0);
                    let slot_w = plot_w / n as f32;
                    let bar_w = (slot_w * 0.52).clamp(14.0, 56.0);

                    let mut pts = Vec::with_capacity(n);
                    for i in 0..n {
                        let cx_pt = plot_x + slot_w * (i as f32 + 0.5);
                        let frac = (values[i] / max_val).clamp(0.0, 1.0);
                        let bh = (frac * bars_h).max(4.0);
                        let by = plot_y + val_h + (bars_h - bh);
                        pts.push((cx_pt, by));

                        if kind != "line" {
                            shapes.push_str(&rect_shape_xml(
                                shape_id,
                                &format!("{}_bar_{}", el.path, i),
                                cx_pt - bar_w * 0.5,
                                by,
                                bar_w,
                                bh,
                                color,
                                color,
                                true,
                            ));
                            shape_id += 1;
                        } else {
                            // Dot node for line chart
                            shapes.push_str(&rect_shape_xml(
                                shape_id,
                                &format!("{}_dot_{}", el.path, i),
                                cx_pt - 4.5,
                                by - 4.5,
                                9.0,
                                9.0,
                                color,
                                text_color,
                                true,
                            ));
                            shape_id += 1;
                        }

                        let vtxt = format!("{}{}", format_num(values[i]), unit);
                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_val_{}", el.path, i),
                            cx_pt - slot_w * 0.5,
                            by - 18.0,
                            slot_w,
                            16.0,
                            &vtxt,
                            11.0,
                            true,
                            text_color,
                            "ctr",
                        ));
                        shape_id += 1;

                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_lbl_{}", el.path, i),
                            cx_pt - slot_w * 0.5,
                            plot_y + val_h + bars_h + 4.0,
                            slot_w,
                            18.0,
                            &labels[i],
                            11.0,
                            false,
                            muted_color,
                            "ctr",
                        ));
                        shape_id += 1;
                    }

                    if kind == "line" && pts.len() >= 2 {
                        for pair in pts.windows(2) {
                            let (x1, y1) = pair[0];
                            let (x2, y2) = pair[1];
                            let min_x = x1.min(x2);
                            let min_y = y1.min(y2);
                            let dx = (x2 - x1).abs().max(1.0);
                            let dy = (y2 - y1).abs().max(1.0);
                            let flip_v = if y2 < y1 { " flipV=\"1\"" } else { "" };
                            shapes.push_str(&format!(
                                r#"      <p:cxnSp>
        <p:nvCxnSpPr><p:cNvPr id="{}" name="{}_seg"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>
        <p:spPr>
          <a:xfrm{}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="line"><a:avLst/></a:prstGeom>
          <a:ln w="25400"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>
        </p:spPr>
      </p:cxnSp>
"#,
                                shape_id,
                                xml_escape(&el.path),
                                flip_v,
                                pt_to_emu(min_x),
                                pt_to_emu(min_y),
                                pt_to_emu(dx),
                                pt_to_emu(dy),
                                clean_hex(color),
                            ));
                            shape_id += 1;
                        }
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
                    shapes.push_str(&rect_shape_xml(
                        shape_id,
                        &format!("{}_step_{}", el.path, i),
                        sx,
                        el.rect.y,
                        step_w,
                        el.rect.h,
                        surface_color,
                        border,
                        true,
                    ));
                    shape_id += 1;

                    let title_y = if ssub.is_some() {
                        el.rect.y + el.rect.h * 0.24
                    } else {
                        el.rect.y + el.rect.h * 0.36
                    };
                    shapes.push_str(&simple_text_xml(
                        shape_id,
                        &format!("{}_st_{}", el.path, i),
                        sx + 10.0,
                        title_y,
                        step_w - 20.0,
                        24.0,
                        stitle,
                        14.0,
                        true,
                        if *is_accent { accent_color } else { text_color },
                        "ctr",
                    ));
                    shape_id += 1;

                    if let Some(sub) = ssub {
                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_sub_{}", el.path, i),
                            sx + 10.0,
                            title_y + 24.0,
                            step_w - 20.0,
                            el.rect.h * 0.45,
                            sub,
                            11.5,
                            false,
                            muted_color,
                            "ctr",
                        ));
                        shape_id += 1;
                    }

                    if i + 1 < n {
                        let ax = sx + step_w + 4.0;
                        let ay = el.rect.y + el.rect.h * 0.5 - 8.0;
                        shapes.push_str(&format!(
                            r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}_arr_{}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="rightArrow"><a:avLst/></a:prstGeom>
          <a:solidFill><a:srgbClr val="{}"/></a:solidFill>
        </p:spPr>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>
      </p:sp>
"#,
                            shape_id,
                            xml_escape(&el.path),
                            i,
                            pt_to_emu(ax),
                            pt_to_emu(ay),
                            pt_to_emu(arrow_w - 8.0),
                            pt_to_emu(16.0),
                            clean_hex(accent_color),
                        ));
                        shape_id += 1;
                    }
                }
            }
            ElementKind::Image {
                path,
                caption,
                muted_color,
                ..
            } => {
                if let Ok(bytes) = fs::read(path) {
                    *media_counter += 1;
                    let ext = Path::new(path)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("png")
                        .to_lowercase();
                    let media_name = format!("ppt/media/image{}.{}", *media_counter, ext);
                    let rid = format!("rId{}", next_rid);
                    next_rid += 1;
                    rel_entries.push_str(&format!(
                        r#"  <Relationship Id="{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image{}.{}"/>"#,
                        rid, *media_counter, ext
                    ));
                    rel_entries.push('\n');
                    media_files.push((media_name, bytes));

                    let cap_h = if caption.is_some() { 22.0 } else { 0.0 };
                    let img_h = (el.rect.h - cap_h).max(20.0);
                    shapes.push_str(&format!(
                        r#"      <p:pic>
        <p:nvPicPr><p:cNvPr id="{}" name="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>
        <p:blipFill><a:blip r:embed="{}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>
        <p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>
      </p:pic>
"#,
                        shape_id,
                        xml_escape(&el.path),
                        rid,
                        x,
                        y,
                        cx,
                        pt_to_emu(img_h),
                    ));
                    shape_id += 1;

                    if let Some(cap) = caption {
                        shapes.push_str(&simple_text_xml(
                            shape_id,
                            &format!("{}_cap", el.path),
                            el.rect.x,
                            el.rect.y + img_h + 4.0,
                            el.rect.w,
                            18.0,
                            cap,
                            11.5,
                            false,
                            muted_color,
                            "ctr",
                        ));
                        shape_id += 1;
                    }
                }
            }
        }
    }

    let slide_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:bg><p:bgPr><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
{}    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sld>"#,
        clean_hex(&slide.bg),
        shapes
    );
    let rels_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
{}
</Relationships>"#,
        rel_entries
    );
    (slide_xml, rels_xml, media_files)
}

fn format_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}

#[allow(clippy::too_many_arguments)]
fn rect_shape_xml(
    id: u32,
    name: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: &str,
    border: &str,
    rounded: bool,
) -> String {
    let geom = if rounded {
        r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 8000"/></a:avLst></a:prstGeom>"#
    } else {
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#
    };
    format!(
        r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          {}
          <a:solidFill><a:srgbClr val="{}"/></a:solidFill>
          <a:ln w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:ln>
        </p:spPr>
        <p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>
      </p:sp>
"#,
        id,
        xml_escape(name),
        pt_to_emu(x),
        pt_to_emu(y),
        pt_to_emu(w.max(2.0)),
        pt_to_emu(h.max(2.0)),
        geom,
        clean_hex(fill),
        clean_hex(border),
    )
}

#[allow(clippy::too_many_arguments)]
fn simple_text_xml(
    id: u32,
    name: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: &str,
    font_size: f32,
    bold: bool,
    color: &str,
    algn: &str,
) -> String {
    let b_attr = if bold { " b=\"1\"" } else { "" };
    let sz = (font_size * 100.0).round() as u32;
    format!(
        r#"      <p:sp>
        <p:nvSpPr><p:cNvPr id="{}" name="{}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>
        <p:spPr>
          <a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
          <a:noFill/>
        </p:spPr>
        <p:txBody>
          <a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"/>
          <a:lstStyle/>
          <a:p><a:pPr algn="{}"/><a:r><a:rPr lang="en-US" sz="{}"{} dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/></a:rPr><a:t>{}</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
"#,
        id,
        xml_escape(name),
        pt_to_emu(x),
        pt_to_emu(y),
        pt_to_emu(w.max(10.0)),
        pt_to_emu(h.max(10.0)),
        algn,
        sz,
        b_attr,
        clean_hex(color),
        xml_escape(text),
    )
}

fn table_cell_xml(text: &str, sz: u32, bold: bool, bg: &str, fg: &str, border: &str) -> String {
    let b = if bold { " b=\"1\"" } else { "" };
    let bhex = clean_hex(border);
    format!(
        r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="{}"{} dirty="0"><a:solidFill><a:srgbClr val="{}"/></a:solidFill><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/></a:rPr><a:t>{}</a:t></a:r></a:p></a:txBody><a:tcPr marL="91440" marR="91440" marT="45720" marB="45720" anchor="ctr"><a:lnL w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:lnL><a:lnR w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:lnR><a:lnT w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:lnT><a:lnB w="12700"><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:lnB><a:solidFill><a:srgbClr val="{}"/></a:solidFill></a:tcPr></a:tc>"#,
        sz,
        b,
        clean_hex(fg),
        xml_escape(text),
        bhex,
        bhex,
        bhex,
        bhex,
        clean_hex(bg)
    )
}

const SLIDE_LAYOUT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#;

const SLIDE_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#;

const SLIDE_LAYOUT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1">
  <p:cSld name="Blank">
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sldLayout>"#;

const SLIDE_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>"#;

const NOTES_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#;

const NOTES_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notesMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
</p:notesMaster>"#;

const THEME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="deckc">
  <a:themeElements>
    <a:clrScheme name="deckc">
      <a:dk1><a:srgbClr val="0F172A"/></a:dk1>
      <a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="1E293B"/></a:dk2>
      <a:lt2><a:srgbClr val="F8FAFC"/></a:lt2>
      <a:accent1><a:srgbClr val="38BDF8"/></a:accent1>
      <a:accent2><a:srgbClr val="2563EB"/></a:accent2>
      <a:accent3><a:srgbClr val="10B981"/></a:accent3>
      <a:accent4><a:srgbClr val="F59E0B"/></a:accent4>
      <a:accent5><a:srgbClr val="EC4899"/></a:accent5>
      <a:accent6><a:srgbClr val="8B5CF6"/></a:accent6>
      <a:hlink><a:srgbClr val="38BDF8"/></a:hlink>
      <a:folHlink><a:srgbClr val="818CF8"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="deckc">
      <a:majorFont><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/><a:cs typeface="Arial"/></a:majorFont>
      <a:minorFont><a:latin typeface="Arial"/><a:ea typeface="PingFang SC"/><a:cs typeface="Arial"/></a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="deckc">
      <a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
      <a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
      <a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>
      <a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>"#;
