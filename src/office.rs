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
