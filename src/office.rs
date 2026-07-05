use super::*;
use files::msg;
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
type Archive = ZipWriter<Cursor<Vec<u8>>>;
fn put(z: &mut Archive, key: &str, v: impl AsRef<[u8]>) -> Res<()> {
    z.start_file(key, SimpleFileOptions::default())
        .map_err(msg)?;
    z.write_all(v.as_ref()).map_err(msg)
}
fn bytes<R: Read + Seek>(z: &mut ZipArchive<R>, key: &str) -> Res<Vec<u8>> {
    let f = z.by_name(key).map_err(msg)?;
    if f.size() > 256_000_000 {
        return Err(tr("Archivo no válido").into());
    }
    let mut b = vec![];
    f.take(256_000_001).read_to_end(&mut b).map_err(msg)?;
    Ok(b)
}
fn xml<R: Read + Seek>(z: &mut ZipArchive<R>, key: &str) -> Res<String> {
    String::from_utf8(bytes(z, key)?).map_err(msg)
}
fn esc(s: &str) -> String {
    glib::markup_escape_text(s).to_string()
}
fn hex(d: &Deck, s: &str) -> String {
    let v = d.color(s).trim_start_matches('#');
    if v.len() == 6 && v.bytes().all(|c| c.is_ascii_hexdigit()) {
        v.into()
    } else {
        "000000".into()
    }
}
fn fill(d: &Deck, s: &str) -> String {
    if s.is_empty() {
        return "<a:noFill/>".into();
    }
    format!(
        r#"<a:solidFill><a:srgbClr val="{}"/></a:solidFill>"#,
        hex(d, s)
    )
}
fn txt(d: &Deck, o: &Obj, t: &str) -> String {
    let name = esc(if o.font.is_empty() { &d.font } else { &o.font });
    t.split('\n').enumerate().map(|(i,v)|{let prefix=match o.list{1=>"• ".into(),2=>format!("{}. ",i+1),_=>String::new()};
format!(r#"<a:p><a:pPr algn="{}"/><a:r><a:rPr sz="{}" b="{}" i="{}" u="{}" strike="{}">{}<a:latin typeface="{name}"/></a:rPr><a:t>{prefix}{}</a:t></a:r></a:p>"#,["l","ctr","r"][o.align.min(2)],(o.size*75.) as i32,o.bold as u8,o.italic as u8,if o.underline{"sng"}else{"none"},if o.strike{"sngStrike"}else{"noStrike"},fill(d,&o.ink),esc(v))}).collect()
}
fn geom(k: &str) -> &str {
    match k {
        "ellipse" => "ellipse",
        "line" => "line",
        "polygon" => "hexagon",
        "bubble" => "wedgeRectCallout",
        "arrow" => "rightArrow",
        _ => "rect",
    }
}
fn raster(d: &Deck, o: &Obj, i: usize) -> Res<Vec<u8>> {
    let mut tmp = d.clone();
    tmp.w = o.w.clamp(1., 4096.);
    tmp.h = o.h.clamp(1., 4096.);
    let mut a = o.clone();
    a.x = 0.;
    a.y = 0.;
    a.angle = 0.;
    tmp.slides[i].objects = vec![a];
    tmp.numbers = false;
    tmp.logo = Rc::default();
    tmp.footer.clear();
    render::bitmap(&tmp, i)
        .save_to_bufferv("png", &[])
        .map_err(msg)
}
fn objects(d: &Deck, i: usize) -> Vec<Obj> {
    let mut v = d.slides[i].objects.clone();
    if !d.footer.is_empty() {
        v.push(Obj::text(
            &d.footer,
            50.,
            d.h - 45.,
            d.w - 175.,
            34.,
            16.,
            false,
        ))
    }
    if d.numbers {
        v.push(Obj::text(
            &(i + 1).to_string(),
            d.w - 72.,
            d.h - 45.,
            60.,
            32.,
            17.,
            true,
        ))
    }
    if !d.logo.is_empty() {
        v.push(Obj {
            data: d.logo.clone(),
            ..Obj::new("image", d.w - 128., 22., 94., 64.)
        })
    }
    for o in &mut v {
        if o.kind == "number" {
            o.text = (i + 1).to_string()
        }
        if let Some((a, b)) = o.connector
            && let (Some(a), Some(b)) = (d.slides[i].objects.get(a), d.slides[i].objects.get(b))
        {
            let (x, y) = a.center();
            let (u, v) = b.center();
            o.w = (v - y).hypot(u - x).max(1.);
            o.h = 2.;
            o.x = (x + u - o.w) / 2.;
            o.y = (y + v) / 2.;
            o.border = o.ink.clone();
            o.angle = (v - y).atan2(u - x).to_degrees();
            o.connector = None;
        }
    }
    v
}
fn is_image(o: &Obj) -> bool {
    !o.data.is_empty() || matches!(o.kind.as_str(), "plot" | "pie" | "bar" | "column")
}
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
fn relation(id: usize, k: &str, path: &str) -> String {
    format!(r#"<Relationship Id="rId{id}" Type="{REL}/{k}" Target="{path}"/>"#)
}
fn rels(s: String) -> String {
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{s}</Relationships>"#
    )
}
fn em(v: f64) -> i64 {
    (v * 9525.).round() as i64
}
fn ppt(d: &Deck, z: &mut Archive) -> Res<()> {
    let mut base = ZipArchive::new(Cursor::new(
        include_bytes!("../assets/base.pptx").as_slice(),
    ))
    .map_err(msg)?;
    let names: Vec<_> = base
        .file_names()
        .filter(|s| {
            s.starts_with("ppt/")
                && !s.starts_with("ppt/slides/")
                && !s.starts_with("ppt/notesSlides/")
        })
        .map(str::to_owned)
        .collect();
    for k in names {
        put(z, &k, bytes(&mut base, &k)?)?
    }
    let mut types = xml(&mut base, "[Content_Types].xml")?.replace("</Types>", "");
    put(
        z,
        "_rels/.rels",
        rels(relation(1, "officeDocument", "ppt/presentation.xml")),
    )?;
    let mut links = relation(1, "slideMaster", "slideMasters/slideMaster1.xml")
        + &relation(2, "notesMaster", "notesMasters/notesMaster1.xml");
    let mut ids = String::new();
    for (i, s) in d.slides.iter().enumerate() {
        let n = i + 1;
        links += &relation(n + 2, "slide", &format!("slides/slide{n}.xml"));
        ids += &format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, i + 256, n + 2);
        for k in ["slide", "notesSlide"] {
            types += &format!(
                r#"<Override PartName="/ppt/{k}s/{k}{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.{k}+xml"/>"#
            )
        }
        let mut rel = relation(1, "slideLayout", "../slideLayouts/slideLayout7.xml")
            + &relation(
                2,
                "notesSlide",
                &format!("../notesSlides/notesSlide{n}.xml"),
            );
        let mut items = String::new();
        for (j, o) in objects(d, i).iter().enumerate() {
            let id = j + 3;
            let pos = format!(
                r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
                em(o.x),
                em(o.y),
                em(o.w),
                em(o.h)
            );
            let xfrm = format!(
                r#"<a:xfrm rot="{}">{pos}</a:xfrm>"#,
                (o.angle * 60000.) as i32
            );
            let nv = format!(r#"<p:cNvPr id="{id}" name="Object {id}"/>"#);
            if is_image(o) {
                let path = format!("media/s{n}-{id}.png");
                put(z, &format!("ppt/{path}"), raster(d, o, i)?)?;
                rel += &relation(id, "image", &format!("../{path}"));
                items += &format!(
                    r#"<p:pic><p:nvPicPr>{nv}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{id}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
                )
            } else if o.kind == "table" {
                let rows = o.rows();
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let grid = format!(r#"<a:gridCol w="{}"/>"#, em(o.w / cols as f64)).repeat(cols);
                let mut body = String::new();
                for (r, row) in rows.iter().enumerate() {
                    body += &format!(r#"<a:tr h="{}">"#, em(o.h / rows.len() as f64));
                    for k in 0..cols {
                        let mut t = o.clone();
                        if r == 0 {
                            t.ink = "paper".into()
                        }
                        body += &format!(
                            "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr>{}</a:tcPr></a:tc>",
                            txt(d, &t, row.get(k).map_or("", String::as_str)),
                            fill(d, if r == 0 { "accent" } else { "paper" })
                        )
                    }
                    body += "</a:tr>"
                }
                items += &format!(
                    r#"<p:graphicFrame><p:nvGraphicFramePr>{nv}<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{pos}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
                )
            } else {
                items += &format!(
                    r#"<p:sp><p:nvSpPr>{nv}<p:cNvSpPr txBox="{}"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm}<a:prstGeom prst="{}"><a:avLst/></a:prstGeom>{}<a:ln w="{}">{}</a:ln></p:spPr><p:txBody><a:bodyPr lIns="38100" tIns="0" rIns="38100" bIns="0" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>"#,
                    (o.kind == "text") as u8,
                    geom(&o.kind),
                    fill(d, &o.fill),
                    em(o.stroke),
                    fill(d, &o.border),
                    txt(d, o, &o.text)
                )
            }
        }
        let bg = fill(d, if s.bg.is_empty() { "paper" } else { &s.bg });
        let page = xml(&mut base, "ppt/slides/slide1.xml")?
            .replace(
                "<p:cSld>",
                &format!("<p:cSld><p:bg><p:bgPr>{bg}<a:effectLst/></p:bgPr></p:bg>"),
            )
            .replace("</p:spTree>", &(items + "</p:spTree>"))
            .replace(
                "<p:sld ",
                if s.hidden {
                    "<p:sld show=\"0\" "
                } else {
                    "<p:sld "
                },
            );
        put(z, &format!("ppt/slides/slide{n}.xml"), page)?;
        put(z, &format!("ppt/slides/_rels/slide{n}.xml.rels"), rels(rel))?;
        let notes =
            xml(&mut base, "ppt/notesSlides/notesSlide1.xml")?.replace("Hello", &esc(&s.notes));
        put(z, &format!("ppt/notesSlides/notesSlide{n}.xml"), notes)?;
        put(
            z,
            &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
            rels(
                relation(1, "notesMaster", "../notesMasters/notesMaster1.xml")
                    + &relation(2, "slide", &format!("../slides/slide{n}.xml")),
            ),
        )?;
    }
    put(z, "[Content_Types].xml", types + "</Types>")?;
    put(z, "ppt/_rels/presentation.xml.rels", rels(links))?;
    put(
        z,
        "ppt/presentation.xml",
        format!(
            r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="{REL}"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rId2"/></p:notesMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#,
            em(d.w),
            em(d.h)
        ),
    )
}
type N<'a> = Node<'a, 'a>;
