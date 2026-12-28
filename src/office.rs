mod charts;
mod text;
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
fn raster(d: &Deck, o: &Obj, _i: usize) -> Res<Vec<u8>> {
    let mut tmp = d.style_only();
    tmp.w = o.w.clamp(1., 4096.);
    tmp.h = o.h.clamp(1., 4096.);
    let mut a = o.clone();
    a.x = 0.;
    a.y = 0.;
    a.angle = 0.;
    tmp.slides = vec![Slide {
        objects: vec![a],
        ..Default::default()
    }];
    tmp.numbers = false;
    tmp.logo = Rc::default();
    tmp.footer.clear();
    render::bitmap(&tmp, 0)
        .save_to_bufferv("png", &[])
        .map_err(msg)
}
fn objects(d: &Deck, s: &Slide, i: usize) -> Vec<Obj> {
    let mut v: Vec<_> = s.objects.iter().filter(|o| s.visible(o)).cloned().collect();
    v.extend(d.decorations(i, false));
    for o in &mut v {
        if o.kind == "number" {
            o.text = (i + 1).to_string()
        }
        if let Some((a, b)) = o.connector
            && let (Some(a), Some(b)) = (s.objects.get(a), s.objects.get(b))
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
        let scoped = d.local_style(i);
        let d = scoped.as_ref().unwrap_or(d);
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
        for (j, o) in objects(d, s, i).iter().enumerate() {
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
            if let Some(series) = sheet::chart(o) {
                let key = format!("chart{n}_{id}");
                charts::write_chart(z, d, o, &key, &series)?;
                types += &format!(
                    r#"<Override PartName="/ppt/charts/{key}.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/><Override PartName="/ppt/embeddings/{key}.xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#
                );
                rel += &relation(id, "chart", &format!("../charts/{key}.xml"));
                items += &format!(
                    r#"<p:graphicFrame><p:nvGraphicFramePr>{nv}<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{pos}</p:xfrm><a:graphic><a:graphicData uri="{0}"><c:chart xmlns:c="{0}" r:id="rId{id}"/></a:graphicData></a:graphic></p:graphicFrame>"#,
                    charts::NS
                );
            } else if is_image(o) {
                let path = format!("media/s{n}-{id}.png");
                put(z, &format!("ppt/{path}"), raster(d, o, i)?)?;
                rel += &relation(id, "image", &format!("../{path}"));
                items += &format!(
                    r#"<p:pic><p:nvPicPr>{nv}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{id}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
                )
            } else if o.kind == "table" {
                let rows = o.rows();
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let grid = sheet::lengths(&o.sheet.widths, cols, o.w)
                    .into_iter()
                    .map(|w| format!(r#"<a:gridCol w="{}"/>"#, em(w)))
                    .collect::<String>();
                let heights = sheet::lengths(&o.sheet.heights, rows.len(), o.h);
                let boxes = sheet::boxes(o, &rows);
                let mut body = String::new();
                for (r, height) in heights.into_iter().enumerate() {
                    body += &format!(r#"<a:tr h="{}">"#, em(height));
                    for k in 0..cols {
                        let cell = boxes
                            .iter()
                            .find(|v| v.contains(r, k))
                            .ok_or_else(|| tr("Datos no válidos").to_owned())?;
                        let mut merge = String::new();
                        if cell.k < k {
                            merge += r#" hMerge="1""#
                        } else if cell.w > 1 {
                            merge += &format!(r#" gridSpan="{}""#, cell.w)
                        }
                        if cell.r < r {
                            merge += r#" vMerge="1""#
                        } else if cell.h > 1 {
                            merge += &format!(r#" rowSpan="{}""#, cell.h)
                        }
                        let value = if cell.r == r && cell.k == k {
                            cell.content(&rows)
                        } else {
                            String::new()
                        };
                        let bg = if !cell.bg.is_empty() {
                            &cell.bg
                        } else if cell.r == 0 {
                            "accent"
                        } else {
                            "paper"
                        };
                        let mut props = String::new();
                        if let Some(edges) = &cell.edges {
                            for (name, n) in [("lnL", 3), ("lnR", 1), ("lnT", 0), ("lnB", 2)] {
                                props += &format!(
                                    r#"<a:{name} w="{}">{}</a:{name}>"#,
                                    em(o.stroke * 0.85),
                                    fill(d, &edges[n])
                                )
                            }
                        }
                        props += &fill(d, bg);
                        let mut t = o.clone();
                        t.bold = r == 0;
                        if r == 0 {
                            t.ink = "paper".into()
                        }
                        body += &format!(
                            "<a:tc{merge}><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr>{}</a:tcPr></a:tc>",
                            {
                                t.text = value;
                                t.runs.clear();
                                t.paras.clear();
                                text::write_text(d, &t, id, &mut rel)
                            },
                            props
                        );
                    }
                    body += "</a:tr>"
                }
                items += &format!(
                    r#"<p:graphicFrame><p:nvGraphicFramePr>{nv}<p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{pos}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
                )
            } else {
                items += &format!(
                    r#"<p:sp><p:nvSpPr>{nv}<p:cNvSpPr txBox="{}"/><p:nvPr/></p:nvSpPr><p:spPr>{xfrm}<a:prstGeom prst="{}"><a:avLst/></a:prstGeom>{}<a:ln w="{}">{}</a:ln></p:spPr><p:txBody><a:bodyPr lIns="38100" tIns="0" rIns="38100" bIns="0" anchor="t" numCol="{}">{}</a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>"#,
                    (o.kind == "text") as u8,
                    geom(&o.kind),
                    fill(d, &o.fill),
                    em(o.stroke),
                    fill(d, &o.border),
                    o.columns,
                    if o.fit {
                        "<a:normAutofit/>"
                    } else {
                        "<a:noAutofit/>"
                    },
                    text::write_text(d, o, id, &mut rel)
                )
            }
        }
        let bg = fill(d, if s.bg.is_empty() { "paper" } else { &s.bg });
        let effect = match s.transition {
            1 => "<p:fade/>",
            2 => r#"<p:cover dir="l"/>"#,
            3 => r#"<p:push dir="l"/>"#,
            _ => "",
        };
        let speed = if s.duration < 0.75 {
            "fast"
        } else if s.duration < 1.5 {
            "med"
        } else {
            "slow"
        };
        let transition = if effect.is_empty() {
            String::new()
        } else {
            format!(
                r#"<p:transition xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="p14" spd="{speed}" p14:dur="{}">{effect}</p:transition>"#,
                (s.duration * 1000.).round() as u32
            )
        };
        let page = xml(&mut base, "ppt/slides/slide1.xml")?
            .replace(
                "<p:cSld>",
                &format!("<p:cSld><p:bg><p:bgPr>{bg}<a:effectLst/></p:bgPr></p:bg>"),
            )
            .replace("</p:sld>", &format!("{transition}</p:sld>"))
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
                if attr(r, "Type").ends_with("/hyperlink") && rich::url(attr(r, "Target")) {
                    out.insert(format!("url/{}", attr(r, "Id")), attr(r, "Target").into());
                }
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
        if let Some(t) = find(page.root(), "transition") {
            s.transition = if find(t, "fade").is_some() {
                1
            } else if find(t, "cover").is_some() {
                2
            } else if find(t, "push").is_some() {
                3
            } else {
                0
            };
            s.duration = attr(t, "dur")
                .parse::<u32>()
                .map(|ms| (ms as f64 / 1000.).min(60.))
                .unwrap_or(match attr(t, "spd") {
                    "slow" => 2.,
                    "med" => 1.,
                    _ => 0.5,
                });
        }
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
            if let Some(chart) = find(n, "chart") {
                let result = rel
                    .get(attr(chart, "id"))
                    .ok_or_else(|| tr("Datos no válidos").to_string())
                    .and_then(|k| xml(z, k))
                    .and_then(|src| charts::read_chart(&src, &mut o));
                if let Err(reason) = result {
                    o.kind = "text".into();
                    o.text = format!("{} · {reason}", tr("Gráfico"));
                }
            } else if let Some(img) = find(n, "blip") {
                let Some(k) = rel.get(attr(img, "embed")) else {
                    continue;
                };
                o.kind = "image".into();
                o.data = Rc::new(glib::base64_encode(&bytes(z, k)?).to_string());
            } else if let Some(tbl) = find(n, "tbl") {
                o.kind = "table".into();
                let widths = tbl
                    .descendants()
                    .filter(|n| n.has_tag_name("gridCol"))
                    .map(|n| num(n, "w"))
                    .collect::<Vec<_>>();
                let heights = tbl
                    .children()
                    .filter(|n| n.has_tag_name("tr"))
                    .map(|n| num(n, "h"))
                    .collect::<Vec<_>>();
                if widths.len() > 32 || heights.len() > 80 {
                    return Err(tr(sheet::LIMIT).into());
                }
                let relative = |vals: Vec<f64>| {
                    let avg = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
                    if avg > 0. && avg.is_finite() {
                        vals.iter().map(|v| (v / avg).clamp(0.1, 100.)).collect()
                    } else {
                        vec![]
                    }
                };
                o.sheet.widths = relative(widths);
                o.sheet.heights = relative(heights);
                for (r, row) in tbl
                    .children()
                    .filter(|v| v.has_tag_name("tr"))
                    .take(80)
                    .enumerate()
                {
                    for (k, cell) in row
                        .children()
                        .filter(|v| v.has_tag_name("tc"))
                        .take(32)
                        .enumerate()
                    {
                        if matches!(attr(cell, "hMerge"), "1" | "true")
                            || matches!(attr(cell, "vMerge"), "1" | "true")
                        {
                            continue;
                        }
                        let vertical = (num(cell, "rowSpan") as usize).clamp(1, 80);
                        if vertical > 1 {
                            o.sheet.vertical.push((r, k, vertical))
                        }
                        if let Some(props) = find(cell, "tcPr")
                            && ["lnT", "lnR", "lnB", "lnL"]
                                .iter()
                                .any(|name| find(props, name).is_some())
                        {
                            o.sheet.edges.push((
                                r,
                                k,
                                ["lnT", "lnR", "lnB", "lnL"].map(|name| pptcolor(props, name)),
                            ))
                        }
                        let span = (num(cell, "gridSpan") as usize).clamp(1, 32);
                        let bg = find(cell, "tcPr")
                            .and_then(|p| p.children().find(|v| v.has_tag_name("solidFill")))
                            .map(|v| pptcolor(v, "solidFill"))
                            .unwrap_or_default();
                        if span > 1 || !bg.is_empty() {
                            o.cells.push((r, k, span, bg))
                        }
                    }
                }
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
                o.size = find(tbl, "rPr")
                    .map(|p| num(p, "sz") / 75.)
                    .filter(|x| *x > 0.)
                    .unwrap_or(21.);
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
                    o.script = match num(r, "baseline") {
                        x if x > 0. => 1,
                        x if x < 0. => 2,
                        _ => 0,
                    };
                    o.strike = attr(r, "strike") == "sngStrike";
                    if let Some(f) = find(r, "latin") {
                        o.font = attr(f, "typeface").into()
                    }
                    let ink = pptcolor(r, r.tag_name().name());
                    if !ink.is_empty() {
                        o.ink = ink
                    }
                }
                if let Some(body) = find(n, "bodyPr") {
                    o.columns = (num(body, "numCol") as usize).clamp(1, 10);
                    o.fit = find(body, "noAutofit").is_none();
                }
                if let Some(a) = find(n, "pPr") {
                    if let Some(v) = find(a, "lnSpc").and_then(|l| find(l, "spcPct")) {
                        o.spacing = (num(v, "val") / 100000.).clamp(0.1, 10.);
                    }
                    if let Some(v) = find(a, "spcAft").and_then(|l| find(l, "spcPts")) {
                        o.gap = (num(v, "val") / 75.).clamp(0., 1000.);
                    }
                    o.list = if find(a, "buAutoNum").is_some() {
                        2
                    } else if find(a, "buChar").is_some() {
                        1
                    } else {
                        0
                    };
                    o.align = match attr(a, "algn") {
                        "ctr" => 1,
                        "r" => 2,
                        _ => 0,
                    }
                }
            }
            if find(n, "txBody").is_some()
                && !matches!(
                    o.kind.as_str(),
                    "table" | "image" | "bar" | "pie" | "plot" | "column"
                )
            {
                text::read_text(n, &mut o, &rel)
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
        let scoped = d.local_style(i);
        let d = scoped.as_ref().unwrap_or(d);
        styles += &format!(
            r##"<style:style style:name="bg{i}" style:family="drawing-page"><style:drawing-page-properties draw:fill="solid" draw:fill-color="#{}"/></style:style>"##,
            hex(d, if s.bg.is_empty() { "paper" } else { &s.bg })
        );
        slides += &format!(
            r#"<draw:page draw:name="Slide {}" draw:master-page-name="Meridian" draw:style-name="bg{i}">"#,
            i + 1
        );
        for (j, o) in objects(d, s, i).iter().enumerate() {
            let id = format!("s{i}_{j}");
            let pos = format!(
                r#"svg:x="{}pt" svg:y="{}pt" svg:width="{}pt" svg:height="{}pt" draw:style-name="{id}""#,
                o.x * 0.75,
                o.y * 0.75,
                o.w * 0.75,
                o.h * 0.75
            );
            let family = esc(if o.font.is_empty() { &d.font } else { &o.font });
            styles += &format!(
                r##"<style:style style:family="graphic" style:name="{id}"><style:graphic-properties draw:fill="{}" draw:fill-color="#{}" draw:stroke="none"/><style:text-properties fo:font-family="{family}" fo:font-size="{}pt" fo:font-weight="{}" fo:color="#{}"/></style:style>"##,
                if o.fill.is_empty() { "none" } else { "solid" },
                hex(d, &o.fill),
                o.size * 0.75,
                if o.bold { "bold" } else { "normal" },
                hex(d, &o.ink)
            );
            styles += &format!(
                r##"<style:style style:name="t{id}" style:family="text"><style:text-properties fo:font-family="{family}" fo:font-size="{}pt" fo:font-weight="{}" fo:color="#{}" fo:font-style="{}"/></style:style>"##,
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
                    o.font = attr(t, "font-family").to_owned();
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
        let mut d = serde_json::from_slice::<Deck>(&bytes(&mut z, "presentation.json")?)
            .map_err(msg)?
            .validate()?;
        for (i, s) in d.slides.iter_mut().enumerate() {
            for (j, o) in s.objects.iter_mut().enumerate() {
                if o.kind == "media" && o.embedded {
                    o.payload = Rc::new(bytes(&mut z, &format!("media/{i}-{j}"))?);
                }
            }
        }
        d.recognize_layouts();
        Ok(d)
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
        s.transition = 3;
        s.duration = 0.85;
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
            assert_eq!(
                a.slides[1].objects[2].kind,
                if od { "image" } else { "column" }
            );
            if !od {
                assert_eq!(a.slides[1].objects[2].text, "A\t2\nB\t5");
                assert_eq!(a.slides[1].transition, 3);
                assert_eq!(a.slides[1].duration, 0.85);
            }
            if !od {
                assert_eq!(a.slides[1].objects[1].text, d.slides[1].objects[1].text)
            }
        }
    }
}

#[test]
fn pptx_editable_elements() {
    let mut d = Deck::default();
    d.slides.clear();
    for (n, kind) in ["column", "bar", "plot", "pie"].iter().enumerate() {
        let mut s = d.layout(5);
        s.duration = 1.23;
        s.transition = n;
        s.objects.push(Obj {
            text: "R&D\t2.5\nPlan <B>\t7".into(),
            size: 20.,
            ..Obj::new(kind, 50., 80., 560., 440.)
        });
        s.objects.push(Obj {
            text: "A\tB\n1\t2".into(),
            cells: vec![(0, 0, 2, "#403566".into())],
            ..Obj::new("table", 658., 80., 550., 200.)
        });
        s.objects.push(Obj {
            text: "Uno\nDos".into(),
            list: 2,
            spacing: 1.2,
            gap: 4.,
            script: 1,
            columns: 2,
            fit: false,
            ..Obj::new("text", 658., 320., 550., 220.)
        });
        d.slides.push(s);
    }
    let dir = std::env::var_os("SLIDES_TEST")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("charts-{}.pptx", glib::uuid_string_random()));
    write(&d, &p, false).unwrap();
    let loaded = read(&p).unwrap();
    if std::env::var_os("SLIDES_TEST").is_none() {
        fs::remove_file(&p).unwrap()
    }
    assert_eq!(loaded.slides.len(), 4);
    for (s, t) in d.slides.iter().zip(loaded.slides) {
        assert_eq!(s.transition, t.transition);
        assert_eq!(s.objects[0].kind, t.objects[0].kind);
        assert_eq!(s.objects[0].text, t.objects[0].text);
        assert_eq!(s.objects[1].cells[0], t.objects[1].cells[0]);
        let a = &t.objects[2];
        assert_eq!(
            (a.list, a.spacing, a.gap, a.script, a.columns, a.fit),
            (2, 1.2, 4., 1, 2, false)
        );
    }
}

#[test]
fn rich_text_roundtrip() {
    let dir = std::env::var_os("SLIDES_TEST")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(glib::uuid_string_random().as_str()));
    fs::create_dir_all(&dir).unwrap();
    let mut deck = Deck::default();
    let mut o = Obj::text(
        "Meridian Slides\nDiseña tu presentación\nConsulta la guía",
        104.,
        106.,
        1040.,
        510.,
        58.,
        false,
    );
    o.format_range(9, 15, |s| {
        s.bold = Some(true);
        s.italic = Some(true);
        s.underline = Some(true);
        s.ink = Some("#442276".into());
        s.size = Some(68.);
        s.highlight = "#ffd268".into()
    });
    let end = o.text.chars().count();
    o.format_range(end - 4, end, |s| {
        s.link = "https://example.org/?a=1&b=2".into()
    });
    o.paras = vec![
        Para::default(),
        Para { list: 2, level: 0 },
        Para { list: 1, level: 1 },
    ];
    deck.slides[0].objects = vec![o.clone()];
    let p = dir.join("Rich.mslide");
    fs::write(&p, files::native(&deck).unwrap()).unwrap();
    assert_eq!(read(&p).unwrap(), deck);
    let p = dir.join("Rich.pptx");
    write(&deck, &p, false).unwrap();
    let imported = read(&p).unwrap();
    let loaded = &imported.slides[0].objects[0];
    assert_eq!(o.text, loaded.text);
    assert_eq!(o.paras, loaded.paras);
    assert_eq!(o.style_at(9), loaded.style_at(9));
    assert_eq!(o.style_at(end - 1).link, loaded.style_at(end - 1).link);
    let pdf = dir.join("Rich.pdf");
    files::pdf(&deck, &pdf, 0).unwrap();
    let bytes = fs::read(pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    if let Ok(info) = std::process::Command::new("pdfinfo")
        .arg("-url")
        .arg(dir.join("Rich.pdf"))
        .output()
    {
        assert!(info.status.success());
        assert!(String::from_utf8_lossy(&info.stdout).contains("https://example.org/?a=1&b=2"));
    }
    if std::env::var_os("SLIDES_TEST").is_none() {
        fs::remove_dir_all(dir).unwrap()
    }
}

#[test]
fn hidden_layers_and_connectors_are_native_only() {
    let mut d = Deck::default();
    d.slides[0].objects = vec![
        Obj {
            name: "Notas".into(),
            hidden: true,
            ..Obj::text("Reservado", 90., 100., 250., 100., 24., false)
        },
        Obj::text("Visible", 350., 120., 240., 100., 24., false),
        Obj {
            connector: Some((0, 1)),
            ..Obj::new("line", 0., 0., 1., 1.)
        },
    ];
    let dir = std::env::temp_dir().join(glib::uuid_string_random().as_str());
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join("hidden.mslide");
    fs::write(&p, files::native(&d).unwrap()).unwrap();
    assert_eq!(read(&p).unwrap(), d);
    for od in [true, false] {
        let path = dir.join(if od { "hidden.odp" } else { "hidden.pptx" });
        write(&d, &path, od).unwrap();
        let check = read(&path).unwrap();
        assert_eq!(check.slides[0].objects.len(), 1);
        assert_eq!(check.slides[0].objects[0].text, "Visible");
    }
    fs::remove_dir_all(dir).unwrap();
}
