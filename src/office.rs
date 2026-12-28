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
fn find<'a>(n: N<'a>, k: &str) -> Option<N<'a>> {
    n.descendants().find(|t| t.has_tag_name(k))
}
fn attr<'a>(n: N<'a>, k: &str) -> &'a str {
    n.attributes()
        .find(|v| v.name() == k)
        .map_or("", |a| a.value())
}
fn num(n: N, k: &str) -> f64 {
    attr(n, k).parse::<f64>().unwrap_or_default()
}
fn content(n: N) -> String {
    n.descendants()
        .filter(|p| p.has_tag_name("p"))
        .map(|p| {
            p.descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn parse(s: &str) -> Res<Document<'_>> {
    Document::parse(s).map_err(msg)
}
type Z = ZipArchive<fs::File>;
fn links(z: &mut Z, path: &str) -> HashMap<String, String> {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let mut out = HashMap::new();
    if let Ok(src) = xml(z, &format!("{dir}/_rels/{name}.rels"))
        && let Ok(doc) = parse(&src)
    {
        for r in doc.root_element().children().filter(Node::is_element) {
            if attr(r, "TargetMode") == "External" {
                continue;
            }
            let mut p = PathBuf::from(dir);
            p.push(attr(r, "Target"));
            let mut norm = PathBuf::new();
            for c in p.components() {
                match c {
                    std::path::Component::ParentDir => {
                        norm.pop();
                    }
                    std::path::Component::Normal(v) => norm.push(v),
                    _ => {}
                }
            }
            let v = norm.to_string_lossy().to_string();
            out.insert(attr(r, "Id").into(), v.clone());
            out.insert(attr(r, "Type").rsplit('/').next().unwrap_or("").into(), v);
        }
    }
    out
}
fn pptcolor(n: N, k: &str) -> String {
    let Some(parent) = find(n, k) else {
        return String::new();
    };
    let Some(fill) = find(parent, "solidFill") else {
        return String::new();
    };
    if let Some(color) = find(fill, "srgbClr") {
        return format!("#{}", attr(color, "val"));
    }
    if let Some(c) = find(fill, "schemeClr") {
        return match attr(c, "val") {
            "lt1" | "bg1" => "#ffffff",
            "accent1" => "accent",
            "accent2" => "gold",
            _ => "ink",
        }
        .into();
    }
    String::new()
}
fn read_ppt(z: &mut Z) -> Res<Deck> {
    let mut d = Deck::default();
    d.slides.clear();
    let p = xml(z, "ppt/presentation.xml")?;
    let doc = parse(&p)?;
    let r = links(z, "ppt/presentation.xml");
    if let Some(sz) = find(doc.root(), "sldSz") {
        d.w = num(sz, "cx") / 9525.;
        d.h = num(sz, "cy") / 9525.
    }
    for id in doc.descendants().filter(|t| t.has_tag_name("sldId")) {
        let Some(path) = id.attribute((REL, "id")).and_then(|k| r.get(k)) else {
            continue;
        };
        let v = xml(z, path)?;
        let page = parse(&v)?;
        let rel = links(z, path);
        let mut s = Slide {
            hidden: matches!(attr(page.root_element(), "show"), "0" | "false"),
            bg: pptcolor(page.root(), "bg"),
            ..Default::default()
        };
        if let Some(notes) = rel.get("notesSlide")
            && let Ok(b) = xml(z, notes)
            && let Ok(nd) = parse(&b)
        {
            for p in nd.descendants().filter(|n| n.has_tag_name("sp")) {
                if find(p, "ph").is_some_and(|h| attr(h, "type") == "body") {
                    s.notes = content(p)
                }
            }
        }
        let layout = rel
            .get("slideLayout")
            .and_then(|k| xml(z, k).ok())
            .unwrap_or_default();
        let layout = parse(&layout).ok();
        for n in page
            .descendants()
            .filter(|n| matches!(n.tag_name().name(), "sp" | "pic" | "graphicFrame" | "cxnSp"))
        {
            let ph = find(n, "ph");
            let title = ph.is_some_and(|p| matches!(attr(p, "type"), "title" | "ctrTitle"));
            let mut o = Obj::text(
                &content(n),
                65.,
                if title { 48. } else { 190. },
                d.w - 130.,
                if title { 120. } else { d.h * 0.56 },
                if title { 56. } else { 31. },
                title,
            );
            let transform = find(n, "xfrm").or_else(|| {
                let p = ph?;
                let node = layout
                    .as_ref()?
                    .descendants()
                    .find(|v| v.has_tag_name("ph") && attr(*v, "idx") == attr(p, "idx"))?;
                find(node.ancestors().find(|v| v.has_tag_name("sp"))?, "xfrm")
            });
            if let Some(x) = transform {
                if let Some(off) = find(x, "off") {
                    o.x = num(off, "x") / 9525.;
                    o.y = num(off, "y") / 9525.
                }
                if let Some(ext) = find(x, "ext") {
                    o.w = (num(ext, "cx") / 9525.).max(1.);
                    o.h = (num(ext, "cy") / 9525.).max(1.)
                }
                o.angle = num(x, "rot") / 60000.
            }
            if let Some(img) = find(n, "blip") {
                let Some(k) = rel.get(attr(img, "embed")) else {
                    continue;
                };
                o.kind = "image".into();
                o.data = Rc::new(glib::base64_encode(&bytes(z, k)?).to_string());
            } else if let Some(tbl) = find(n, "tbl") {
                o.kind = "table".into();
                o.text = tbl
                    .children()
                    .filter(|v| v.has_tag_name("tr"))
                    .map(|r| {
                        r.children()
                            .filter(|c| c.has_tag_name("tc"))
                            .map(|v| content(v).replace('\n', " "))
                            .collect::<Vec<_>>()
                            .join("\t")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                o.size = 21.;
            } else {
                if let Some(props) = find(n, "spPr") {
                    if props.children().any(|v| v.has_tag_name("solidFill")) {
                        o.fill = pptcolor(n, "spPr")
                    }
                    o.border = pptcolor(props, "ln");
                    if let Some(l) = find(props, "ln") {
                        o.stroke = (num(l, "w") / 9525.).max(1.)
                    }
                    if let Some(geom) = find(props, "prstGeom") {
                        o.kind = match attr(geom, "prst") {
                            "ellipse" => "ellipse",
                            "line" | "straightConnector1" => "line",
                            "rightArrow" => "arrow",
                            "hexagon" => "polygon",
                            "wedgeRectCallout" => "bubble",
                            _ if o.text.is_empty() => "rect",
                            _ => "text",
                        }
                        .into()
                    }
                }
                if let Some(r) = find(n, "rPr").or_else(|| find(n, "defRPr")) {
                    let sz = num(r, "sz");
                    if sz > 0. {
                        o.size = sz / 75.
                    }
                    o.bold = matches!(attr(r, "b"), "1" | "true");
                    o.italic = matches!(attr(r, "i"), "1" | "true");
                    o.underline = attr(r, "u") == "sng";
                    o.strike = attr(r, "strike") == "sngStrike";
                    if let Some(f) = find(r, "latin") {
                        o.font = attr(f, "typeface").into()
                    }
                    let ink = pptcolor(r, r.tag_name().name());
                    if !ink.is_empty() {
                        o.ink = ink
                    }
                }
                if let Some(a) = find(n, "pPr") {
                    o.align = match attr(a, "algn") {
                        "ctr" => 1,
                        "r" => 2,
                        _ => 0,
                    }
                }
            }
            s.objects.push(o)
        }
        d.slides.push(s)
    }
    d.validate()
}
const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" office:version="1.3""#;
fn odtext(v: &str) -> String {
    v.split('\n')
        .map(|s| format!("<text:p>{}</text:p>", esc(s)))
        .collect()
}
fn odp(d: &Deck, z: &mut Archive) -> Res<()> {
    let mime = "application/vnd.oasis.opendocument.presentation";
    z.start_file(
        "mimetype",
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .map_err(msg)?;
    z.write_all(mime.as_bytes()).map_err(msg)?;
    let mut manifest = format!(
        r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="{mime}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/>"#
    );
    put(
        z,
        "styles.xml",
        format!(
            r#"<office:document-styles {NS}><office:styles/><office:automatic-styles><style:page-layout style:name="size"><style:page-layout-properties fo:margin-top="0cm" fo:margin-bottom="0cm" fo:margin-left="0cm" fo:margin-right="0cm" fo:page-width="{:.4}cm" fo:page-height="{:.4}cm" style:print-orientation="landscape"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name="Meridian" style:page-layout-name="size"/></office:master-styles></office:document-styles>"#,
            d.w * 2.54 / 96.,
            d.h * 2.54 / 96.
        ),
    )?;
    let (mut styles, mut slides) = (String::new(), String::new());
    for (i, s) in d.slides.iter().enumerate() {
        styles += &format!(
            r##"<style:style style:name="bg{i}" style:family="drawing-page"><style:drawing-page-properties draw:fill="solid" draw:fill-color="#{}"/></style:style>"##,
            hex(d, if s.bg.is_empty() { "paper" } else { &s.bg })
        );
        slides += &format!(
            r#"<draw:page draw:name="Slide {}" draw:master-page-name="Meridian" draw:style-name="bg{i}">"#,
            i + 1
        );
        for (j, o) in objects(d, i).iter().enumerate() {
            let id = format!("s{i}_{j}");
            let pos = format!(
                r#"svg:x="{}pt" svg:y="{}pt" svg:width="{}pt" svg:height="{}pt" draw:style-name="{id}""#,
                o.x * 0.75,
                o.y * 0.75,
                o.w * 0.75,
                o.h * 0.75
            );
            styles += &format!(
                r##"<style:style style:family="graphic" style:name="{id}"><style:graphic-properties draw:fill="{}" draw:fill-color="#{}" draw:stroke="none"/><style:text-properties fo:font-size="{}pt" fo:font-weight="{}" fo:color="#{}"/></style:style>"##,
                if o.fill.is_empty() { "none" } else { "solid" },
                hex(d, &o.fill),
                o.size * 0.75,
                if o.bold { "bold" } else { "normal" },
                hex(d, &o.ink)
            );
            styles += &format!(
                r##"<style:style style:name="t{id}" style:family="text"><style:text-properties fo:font-size="{}pt" fo:font-weight="{}" fo:color="#{}" fo:font-style="{}"/></style:style>"##,
                o.size * 0.75,
                if o.bold { "bold" } else { "normal" },
                hex(d, &o.ink),
                if o.italic { "italic" } else { "normal" }
            );
            if is_image(o) || o.kind == "table" {
                let k = format!("Pictures/{id}.png");
                put(z, &k, raster(d, o, i)?)?;
                manifest += &format!(
                    r#"<manifest:file-entry manifest:full-path="{k}" manifest:media-type="image/png"/>"#
                );
                slides += &format!(
                    r#"<draw:frame {pos}><draw:image xlink:href="{k}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame>"#
                )
            } else if o.kind == "text" {
                slides += &format!(
                    "<draw:frame {pos}><draw:text-box>{}</draw:text-box></draw:frame>",
                    odtext(&o.text)
                        .replace(
                            "<text:p>",
                            &format!(r#"<text:p><text:span text:style-name="t{id}">"#)
                        )
                        .replace("</text:p>", "</text:span></text:p>")
                )
            } else {
                let tag = if o.kind == "ellipse" {
                    "ellipse"
                } else {
                    "rect"
                };
                slides += &format!(
                    "<draw:{tag} {pos}>{}</draw:{tag}>",
                    odtext(&o.text)
                        .replace(
                            "<text:p>",
                            &format!(r#"<text:p><text:span text:style-name="t{id}">"#)
                        )
                        .replace("</text:p>", "</text:span></text:p>")
                )
            }
        }
        slides += &format!(
            r#"<presentation:notes><draw:frame presentation:class="notes" svg:width="15cm" svg:height="10cm" svg:x="1cm" svg:y="12cm"><draw:text-box>{}</draw:text-box></draw:frame></presentation:notes></draw:page>"#,
            odtext(&s.notes)
        );
    }
    put(
        z,
        "META-INF/manifest.xml",
        manifest + "</manifest:manifest>",
    )?;
    put(
        z,
        "content.xml",
        format!(
            "<office:document-content {NS}><office:automatic-styles>{styles}</office:automatic-styles><office:body><office:presentation>{slides}</office:presentation></office:body></office:document-content>"
        ),
    )
}
fn unit(s: &str) -> f64 {
    for (suffix, f) in [
        ("cm", 96. / 2.54),
        ("mm", 96. / 25.4),
        ("pt", 96. / 72.),
        ("in", 96.),
        ("px", 1.),
    ] {
        if let Some(n) = s.strip_suffix(suffix) {
            return n.parse::<f64>().unwrap_or_default() * f;
        }
    }
    0.
}
fn read_odp(z: &mut Z) -> Res<Deck> {
    let mut d = Deck::default();
    d.slides.clear();
    if let Ok(s) = xml(z, "styles.xml")
        && let Ok(doc) = parse(&s)
        && let Some(p) = doc
            .descendants()
            .find(|n| {
                n.has_tag_name("page-layout-properties")
                    && attr(*n, "print-orientation") == "landscape"
            })
            .or_else(|| find(doc.root(), "page-layout-properties"))
    {
        let (w, h) = (unit(attr(p, "page-width")), unit(attr(p, "page-height")));
        if w > 0. && h > 0. {
            d.w = w;
            d.h = h
        }
    }
    let s = xml(z, "content.xml")?;
    let doc = parse(&s)?;
    let styles: HashMap<_, _> = doc
        .descendants()
        .filter(|v| v.has_tag_name("style"))
        .map(|n| (attr(n, "name"), n))
        .collect();
    for p in doc.descendants().filter(|v| v.has_tag_name("page")) {
        let mut slide = Slide::default();
        if let Some(style) = styles.get(attr(p, "style-name"))
            && let Some(bg) = find(*style, "drawing-page-properties")
        {
            slide.bg = attr(bg, "fill-color").into()
        }
        for n in p.children().filter(Node::is_element) {
            let k = match n.tag_name().name() {
                "notes" => {
                    slide.notes = content(n);
                    continue;
                }
                "ellipse" => "ellipse",
                "rect" | "custom-shape" => "rect",
                "frame" => "text",
                _ => continue,
            };
            let mut o = Obj::new(
                k,
                unit(attr(n, "x")),
                unit(attr(n, "y")),
                unit(attr(n, "width")).max(1.),
                unit(attr(n, "height")).max(1.),
            );
            o.text = content(n);
            if let Some(style) = styles.get(attr(n, "style-name")) {
                if let Some(t) = find(*style, "text-properties") {
                    o.size = unit(attr(t, "font-size")).max(12.);
                    o.bold = attr(t, "font-weight") == "bold";
                    o.ink = attr(t, "color").into()
                }
                if let Some(g) = find(*style, "graphic-properties")
                    && attr(g, "fill") == "solid"
                {
                    o.fill = attr(g, "fill-color").into()
                }
            }
            if let Some(img) = find(n, "image")
                && let Ok(b) = bytes(z, attr(img, "href").trim_start_matches("./"))
            {
                o.kind = "image".into();
                o.data = Rc::new(glib::base64_encode(&b).into())
            }
            slide.objects.push(o)
        }
        d.slides.push(slide)
    }
    d.validate()
}
pub fn read(p: &Path) -> Res<Deck> {
    let mut z = ZipArchive::new(fs::File::open(p).map_err(msg)?).map_err(msg)?;
    if z.index_for_name("ppt/presentation.xml").is_some() {
        read_ppt(&mut z)
    } else if z.index_for_name("content.xml").is_some() {
        read_odp(&mut z)
    } else {
        serde_json::from_slice::<Deck>(&bytes(&mut z, "presentation.json")?)
            .map_err(msg)?
            .validate()
    }
}
pub fn write(d: &Deck, p: &Path, od: bool) -> Res<()> {
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    if od {
        odp(d, &mut z)?
    } else {
        ppt(d, &mut z)?
    }
    atomic(p, &z.finish().map_err(msg)?.into_inner()).map_err(msg)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let dir = std::env::var_os("SLIDES_TEST")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join(glib::uuid_string_random().as_str()));
        fs::create_dir_all(&dir).unwrap();
        let mut d = Deck::default();
        d.slides[0].notes = "Anotación & ejemplo".into();
        let mut s = d.layout(4);
        s.objects.push(Obj {
            text: "Item\tAño\nA\t2026".into(),
            size: 24.,
            ..Obj::new("table", 80., 200., 480., 210.)
        });
        s.objects.push(Obj {
            text: "A\t2\nB\t5".into(),
            size: 22.,
            ..Obj::new("column", 630., 200., 420., 300.)
        });
        d.slides.push(s);
        d.numbers = true;
        let p = dir.join("Meridian.mslide");
        fs::write(&p, files::native(&d).unwrap()).unwrap();
        assert_eq!(read(&p).unwrap(), d);
        files::pdf(&d, &dir.join("native.pdf"), 0).unwrap();
        for od in [false, true] {
            let path = dir.join(if od { "Basic.odp" } else { "Slides.pptx" });
            write(&d, &path, od).unwrap();
            let a = read(&path).unwrap();
            assert_eq!(a.slides.len(), 2);
            assert_eq!(a.slides[0].notes, d.slides[0].notes);
            assert_eq!(a.slides[0].objects[0].text, d.slides[0].objects[0].text);
            assert_eq!(a.slides[1].objects[2].kind, "image");
            if !od {
                assert_eq!(a.slides[1].objects[1].text, d.slides[1].objects[1].text)
            }
        }
    }
}
