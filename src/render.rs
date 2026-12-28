use super::*;
use cairo::{Context as C, Format, ImageSurface};
use gtk::{gdk_pixbuf::Pixbuf, pango};
use std::f64::consts::{PI, TAU};
pub fn rgb(s: &str) -> (f64, f64, f64) {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    (
        ((v >> 16) & 255) as f64 / 255.,
        ((v >> 8) & 255) as f64 / 255.,
        (v & 255) as f64 / 255.,
    )
}
pub fn color(c: &C, s: &str) {
    let (r, g, b) = rgb(s);
    c.set_source_rgb(r, g, b)
}
pub fn font(name: &str) -> &str {
    match name {
        "Calibri" | "Calibri Light" => "Carlito",
        "Arial" => "Liberation Sans",
        "Times New Roman" => "Liberation Serif",
        "Courier New" => "Liberation Mono",
        _ => name,
    }
}
fn text(c: &C, d: &Deck, o: &Obj, value: &str) {
    rich_text(c, d, o, value, None);
}
fn rich_text(
    c: &C,
    d: &Deck,
    o: &Obj,
    value: &str,
    measure: Option<&Cell<f64>>,
) -> Vec<((f64, f64, f64, f64), String)> {
    let mut link_boxes = vec![];
    let cols = o.columns.clamp(1, 10);
    let width = (o.w / cols as f64 - 8.).max(1.);
    let layout = pangocairo::functions::create_layout(c);
    layout.set_width((width * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_alignment(match o.align {
        1 => pango::Alignment::Center,
        2 => pango::Alignment::Right,
        _ => pango::Alignment::Left,
    });
    layout.set_spacing((o.gap * 1024.) as i32);
    if (o.spacing - 1.).abs() > 0.001 {
        layout.set_line_spacing(o.spacing as f32);
    }
    let mut desc = pango::FontDescription::new();
    desc.set_family(font(if o.font.is_empty() { &d.font } else { &o.font }));
    if o.bold {
        desc.set_weight(pango::Weight::Bold)
    }
    if o.italic {
        desc.set_style(pango::Style::Italic)
    }
    let mut offset = 0;
    let prefixes = o.prefixes();
    let chars = value.chars().collect::<Vec<_>>();
    let lines:Vec<_>=value.split('\n').enumerate().map(|(i,v)|{
        let p=o.para(i);
        let mut prefix="    ".repeat(p.level.min(8));
        if p.list>0{
            prefix.push_str(prefixes.get(i).map_or("•",String::as_str));
            prefix.push_str("  ");
        }
        let mut markup=prefix.clone();
        let mut links=vec![];
        let mut bytes=prefix.len();
        let end=offset+v.chars().count();
        for (a,b,style) in o.segments(offset,end){
            let raw:String=chars[a..b].iter().collect();
            let mut part=glib::markup_escape_text(&raw).to_string();
            if style!=Style::default(){
                let link=rich::url(&style.link);
                if link{links.push((bytes,bytes+raw.len(),style.link.clone()))}
                let mut attrs=String::new();
                if let Some(size)=style.size{attrs+=&format!(" size=\"{:.4}%\"",100.*size/o.size)}
                if let Some(font)=&style.font{attrs+=&format!(" font_family=\"{}\"",glib::markup_escape_text(font))}
                if !style.highlight.is_empty(){attrs+=&format!(" background=\"{}\"",glib::markup_escape_text(d.color(&style.highlight)))}
                let ink=style.ink.as_deref().unwrap_or(if link{"#2877d3"}else{&o.ink});
                part=format!(r#"<span weight="{}" style="{}" underline="{}" foreground="{}"{attrs}>{part}</span>"#,if style.bold.unwrap_or(o.bold){"bold"}else{"normal"},if style.italic.unwrap_or(o.italic){"italic"}else{"normal"},if link||style.underline.unwrap_or(o.underline){"single"}else{"none"},glib::markup_escape_text(d.color(ink)));
            }else if o.underline{part=format!("<u>{part}</u>")}
            bytes+=raw.len();
            markup+=&part
        }
        offset=end+1;
        (markup,bytes,links)
    }).collect();
    color(c, d.color(&o.ink));
    for (i, part) in lines.chunks(lines.len().div_ceil(cols)).enumerate() {
        let mut s = part
            .iter()
            .map(|v| v.0.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for (on, tag) in [
            (o.strike, "s"),
            (o.script == 1, "sup"),
            (o.script == 2, "sub"),
        ] {
            if on {
                s = format!("<{tag}>{s}</{tag}>")
            }
        }
        layout.set_markup(&s);
        let mut size = o.size;
        loop {
            desc.set_absolute_size(size * 1024.);
            layout.set_font_description(Some(&desc));
            if !o.fit || layout.pixel_size().1 as f64 <= o.h || size <= 6. {
                break;
            }
            size *= 0.93
        }
        if let Some(target) = measure {
            target.set(target.get().min(size));
            continue;
        }
        let left = 4. + i as f64 * (width + 8.);
        let mut base = 0;
        for (_, len, links) in part {
            for (a, b, url) in links {
                for line in layout.lines_readonly() {
                    let start = line.start_index() as usize;
                    let end = start + line.length() as usize;
                    let x = start.max(base + a);
                    let y = end.min(base + b);
                    if y <= x {
                        continue;
                    }
                    let pos = layout.index_to_pos(x as i32);
                    for pair in line.x_ranges(x as i32, y as i32).chunks_exact(2) {
                        let rect = (
                            left + pair[0] as f64 / 1024.,
                            pos.y() as f64 / 1024.,
                            (pair[1] - pair[0]) as f64 / 1024.,
                            pos.height() as f64 / 1024.,
                        );
                        if c.target().type_() == cairo::SurfaceType::Pdf {
                            let (px, py) = c.user_to_device(rect.0, rect.1);
                            let (w, h) = c
                                .user_to_device_distance(rect.2, rect.3)
                                .unwrap_or((0., 0.));
                            if w > 0. && h > 0. {
                                c.tag_begin(
                                    "Link",
                                    &format!("uri='{url}' rect=[{px} {py} {w} {h}]"),
                                );
                                c.tag_end("Link");
                            }
                        }
                        link_boxes.push((rect, url.clone()));
                    }
                }
            }
            base += len + 1;
        }
        c.move_to(left, 0.);
        pangocairo::functions::show_layout(c, &layout);
    }
    link_boxes
}
pub fn link_at(d: &Deck, o: &Obj, x: f64, y: f64) -> Option<String> {
    if !o.runs.iter().any(|r| rich::url(&r.style.link)) {
        return None;
    }
    let surf = ImageSurface::create(Format::ARgb32, 1, 1).ok()?;
    let c = C::new(&surf).ok()?;
    let (cx, cy) = o.center();
    let (sin, cos) = o.angle.to_radians().sin_cos();
    let (u, v) = (
        (x - cx) * cos + (y - cy) * sin + o.w / 2.,
        (y - cy) * cos - (x - cx) * sin + o.h / 2.,
    );
    rich_text(&c, d, o, &o.text, None)
        .into_iter()
        .find(|((a, b, w, h), _)| u >= *a && u < a + w && v >= *b && v < b + h)
        .map(|v| v.1)
}
fn path(c: &C, k: &str, w: f64, h: f64) {
    c.new_path();
    match k {
        "ellipse" => {
            c.save().unwrap();
            c.scale(w / 2., h / 2.);
            c.arc(1., 1., 1., 0., TAU);
            c.restore().unwrap()
        }
        "line" => {
            c.move_to(0., h / 2.);
            c.line_to(w, h / 2.)
        }
        "arrow" | "polygon" | "bubble" => {
            let pts: &[(f64, f64)] = match k {
                "arrow" => &[
                    (0., 0.35),
                    (0.65, 0.35),
                    (0.65, 0.),
                    (1., 0.5),
                    (0.65, 1.),
                    (0.65, 0.65),
                    (0., 0.65),
                ],
                "bubble" => &[
                    (0., 0.),
                    (1., 0.),
                    (1., 0.8),
                    (0.4, 0.8),
                    (0.17, 1.),
                    (0.2, 0.8),
                    (0., 0.8),
                ],
                _ => &[
                    (0.25, 0.),
                    (0.75, 0.),
                    (1., 0.5),
                    (0.75, 1.),
                    (0.25, 1.),
                    (0., 0.5),
                ],
            };
            for &(x, y) in pts {
                c.line_to(w * x, h * y)
            }
            c.close_path()
        }
        _ => c.rectangle(0., 0., w, h),
    }
}
thread_local! {static CACHE:RefCell<Vec<(Rc<String>,Pixbuf)>>=const{RefCell::new(vec![])}}
pub fn pix(data: &Rc<String>) -> Option<Pixbuf> {
    CACHE.with_borrow_mut(|cache| {
        if let Some((_, p)) = cache.iter().find(|(k, _)| Rc::ptr_eq(k, data)) {
            return Some(p.clone());
        }
        let bytes = glib::Bytes::from_owned(glib::base64_decode(data.as_str()));
        let p = Pixbuf::from_read(std::io::Cursor::new(bytes.clone()))
            .ok()
            .or_else(|| {
                let tex = gdk::Texture::from_bytes(&bytes).ok()?;
                Pixbuf::from_read(std::io::Cursor::new(tex.save_to_png_bytes())).ok()
            })?;
        if cache.len() >= 20 {
            cache.remove(0);
        }
        cache.push((data.clone(), p.clone()));
        Some(p)
    })
}
fn table(c: &C, d: &Deck, o: &Obj) {
    let rows = o.rows();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let w = o.w / cols as f64;
    let h = o.h / rows.len().max(1) as f64;
    for (r, row) in rows.iter().enumerate() {
        let mut j = 0;
        while j < cols {
            let info = o.cells.iter().find(|a| a.0 == r && a.1 == j);
            let span = info.map_or(1, |s| s.2.max(1)).min(cols - j);
            let bg = info
                .map(|a| a.3.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(if r == 0 { "accent" } else { "paper" });
            c.save().unwrap();
            c.translate(w * j as f64, h * r as f64);
            c.rectangle(0., 0., w * span as f64, h);
            color(c, d.color(bg));
            c.fill_preserve().unwrap();
            color(
                c,
                d.color(if o.border.is_empty() {
                    "ink"
                } else {
                    &o.border
                }),
            );
            c.set_line_width(o.stroke * 0.4);
            c.stroke().unwrap();
            let mut t = Obj::text("", 0., 0., w * span as f64 - 4., h - 4., o.size, r == 0);
            if r == 0 {
                t.ink = "paper".into()
            }
            c.translate(2., 2.);
            let content = row
                .iter()
                .skip(j)
                .take(span)
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            text(c, d, &t, &content);
            c.restore().unwrap();
            j += span;
        }
    }
}
fn chart(c: &C, d: &Deck, o: &Obj) {
    let values: Vec<_> = o
        .rows()
        .iter()
        .filter_map(|r| {
            Some((
                r.first()?.clone(),
                r.get(1)?.replace(',', ".").parse::<f64>().ok()?,
            ))
        })
        .collect();
    let min = values.iter().map(|v| v.1).fold(0., f64::min);
    let max = values.iter().map(|v| v.1).fold(0., f64::max);
    if (o.kind == "pie" && min < 0.)
        || values.iter().any(|v| !v.1.is_finite())
        || !(max - min).is_finite()
    {
        text(c, d, o, tr("Datos no válidos"));
        return;
    }
    let range = if min == max { 1. } else { max - min };
    let sum = values
        .iter()
        .map(|v| v.1)
        .sum::<f64>()
        .max(f64::MIN_POSITIVE);
    let w = o.w;
    let h = o.h;
    let n = values.len().max(1) as f64;
    let mut angle = -PI / 2.;
    let mut last = None;
    for (i, (name, v)) in values.iter().enumerate() {
        let a = i as f64;
        let shade = d.color(["accent", "gold", "ink", "#649b99", "#a879ba"][i % 5]);
        color(c, shade);
        let mut x = a * w / n;
        let mut y = h - 30.;
        let mut tw = w / n;
        match o.kind.as_str() {
            "pie" => {
                let r = (w * 0.28).min(h / 2.);
                c.move_to(r, h / 2.);
                c.arc(r, h / 2., r, angle, angle + TAU * (v / sum));
                angle += TAU * (v / sum);
                x = w * 0.62;
                y = a * h / n;
                tw = w - x;
                c.rectangle(x - 18., y + 4., 12., 12.)
            }
            "bar" => {
                y = a * h / n;
                tw = w * 0.33;
                c.rectangle(
                    tw - (w - tw) * (min / range),
                    y,
                    (w - tw) * (v / range),
                    h / n * 0.68,
                );
                x = 0.
            }
            "plot" => {
                let pt = (x + w / n / 2., y * ((max - v) / range) * 0.9 + 5.);
                if let Some((px, py)) = last {
                    c.move_to(px, py);
                    c.line_to(pt.0, pt.1);
                    c.set_line_width(4.);
                    c.stroke().unwrap()
                }
                last = Some(pt);
                c.arc(pt.0, pt.1, 6., 0., TAU)
            }
            _ => {
                let ht = (h - 38.) * (v / range);
                c.rectangle(
                    x + tw * 0.18,
                    4. + (h - 38.) * ((max - v) / range),
                    tw * 0.64,
                    ht,
                )
            }
        }
        c.fill().unwrap();
        c.save().unwrap();
        c.translate(x, y);
        let mut t = Obj::text("", 0., 0., tw, 28., o.size, false);
        t.align = 1;
        text(c, d, &t, &format!("{name} {v}"));
        c.restore().unwrap();
    }
}
pub fn draw(c: &C, d: &Deck, o: &Obj, index: usize) {
    let (w, h) = (o.w, o.h);
    c.save().unwrap();
    c.translate(o.x + w / 2., o.y + h / 2.);
    c.rotate(o.angle.to_radians());
    c.translate(-w / 2., -h / 2.);
    if o.opacity < 1. {
        c.push_group()
    }
    let kind = if o.oval { "ellipse" } else { &o.kind };
    if o.shadow {
        for i in 0..10 {
            c.save().unwrap();
            let f = i as f64;
            c.translate(4. - f, 8. - f);
            path(c, kind, w + 2. * f, h + 2. * f);
            c.set_source_rgba(0., 0., 0., 0.023);
            c.fill().unwrap();
            c.restore().unwrap()
        }
    }
    if !o.fill.is_empty() || !o.border.is_empty() {
        path(c, kind, w, h);
        if !o.fill.is_empty() {
            color(c, d.color(&o.fill));
            if !o.gradient.is_empty() {
                let g = cairo::LinearGradient::new(0., 0., w, h);
                for (i, s) in [(0., &o.fill), (1., &o.gradient)] {
                    let (r, b, a) = rgb(d.color(s));
                    g.add_color_stop_rgb(i, r, b, a)
                }
                let _ = c.set_source(g);
            }
            c.fill_preserve().unwrap()
        }
        if !o.border.is_empty() {
            color(c, d.color(&o.border));
            c.set_line_width(o.stroke);
            if o.dashed {
                c.set_dash(&[9., 6.], 0.)
            }
            c.stroke().unwrap()
        }
        c.new_path()
    }
    path(c, if kind == "line" { "rect" } else { kind }, w, h);
    c.clip();
    match o.kind.as_str() {
        "image" | "Pizarrón" | "Mermaid" | "TeX" => {
            if let Some(p) = pix(&o.data) {
                let sw = w / p.width() as f64;
                let sh = h / p.height() as f64;
                let z = if o.crop > 1. || o.framed || o.oval {
                    sw.max(sh)
                } else {
                    sw.min(sh)
                } * o.crop;
                c.translate(
                    (w - p.width() as f64 * z) * o.crop_origin[0].clamp(0., 1.),
                    (h - p.height() as f64 * z) * o.crop_origin[1].clamp(0., 1.),
                );
                c.scale(z, z);
                c.set_source_pixbuf(&p, 0., 0.);
                c.paint().unwrap()
            }
        }
        "table" => table(c, d, o),
        "bar" | "column" | "pie" | "plot" => chart(c, d, o),
        "media" => text(
            c,
            d,
            o,
            &format!(
                "▶   {}",
                Path::new(&o.text)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            ),
        ),
        "number" => text(c, d, o, &(index + 1).to_string()),
        _ => {
            if !o.text.is_empty() {
                text(c, d, o, &o.text)
            }
        }
    }
    if o.opacity < 1. {
        c.reset_clip();
        let _ = c.pop_group_to_source();
        let _ = c.paint_with_alpha(o.opacity);
    }
    c.restore().unwrap()
}
pub fn scene(c: &C, d: &Deck, i: usize, stage: Option<(usize, f64)>) {
    let s = &d.slides[i];
    c.save().unwrap();
    c.rectangle(0., 0., d.w, d.h);
    c.clip();
    color(c, d.color(if s.bg.is_empty() { "paper" } else { &s.bg }));
    c.paint().unwrap();
    for o in &s.objects {
        if !s.visible(o) {
            continue;
        }
        if let Some((a, b)) = o.connector {
            if let (Some(p), Some(q)) = (s.objects.get(a), s.objects.get(b)) {
                let (x, y) = p.center();
                let (u, v) = q.center();
                color(c, d.color(&o.ink));
                c.set_line_width(o.stroke);
                c.move_to(x, y);
                c.line_to(u, v);
                let _ = c.stroke();
            }
            continue;
        }
        if let Some((step, t)) = stage
            && o.effect > 0
        {
            if (o.order > step && o.effect <= 3) || (o.order < step && o.effect == 4) {
                continue;
            }
            if o.order == step {
                let mut tmp = o.clone();
                match o.effect {
                    2 => tmp.opacity *= t,
                    3 => tmp.x -= (1. - t) * d.w,
                    4 => tmp.opacity *= 1. - t,
                    5 => {
                        let delta = (PI * t).sin() * 0.06;
                        tmp.x -= tmp.w * delta / 2.;
                        tmp.y -= tmp.h * delta / 2.;
                        tmp.w *= 1. + delta;
                        tmp.h *= 1. + delta
                    }
                    _ => {}
                }
                draw(c, d, &tmp, i);
                continue;
            }
        }
        draw(c, d, o, i)
    }
    if !d.footer.is_empty() {
        draw(
            c,
            d,
            &Obj::text(&d.footer, 50., d.h - 45., d.w - 175., 34., 16., false),
            i,
        )
    }
    if d.numbers {
        draw(
            c,
            d,
            &Obj::text(
                &(i + 1).to_string(),
                d.w - 72.,
                d.h - 45.,
                60.,
                32.,
                17.,
                true,
            ),
            i,
        )
    }
    if !d.logo.is_empty() {
        draw(
            c,
            d,
            &Obj {
                data: d.logo.clone(),
                ..Obj::new("image", d.w - 128., 22., 94., 64.)
            },
            i,
        )
    }
    c.restore().unwrap()
}
pub fn bitmap(d: &Deck, i: usize) -> Pixbuf {
    let mut s = ImageSurface::create(Format::ARgb32, d.w.ceil() as i32, d.h.ceil() as i32).unwrap();
    {
        let c = C::new(&s).unwrap();
        scene(&c, d, i, None)
    }
    let (w, h) = (s.width(), s.height());
    let stride = s.stride();
    let mut pixels = s.data().unwrap().to_vec();
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2)
    }
    Pixbuf::from_mut_slice(
        pixels,
        gtk::gdk_pixbuf::Colorspace::Rgb,
        true,
        8,
        w,
        h,
        stride,
    )
}

pub fn fitted_size(d: &Deck, o: &Obj) -> f64 {
    let size = Cell::new(o.size);
    if o.fit
        && let Ok(s) = ImageSurface::create(Format::ARgb32, 1, 1)
        && let Ok(c) = C::new(&s)
    {
        rich_text(&c, d, o, &o.text, Some(&size));
    }
    size.get()
}
