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
    let lines: Vec<_> = value
        .split('\n')
        .enumerate()
        .map(|(i, v)| match o.list {
            1 => format!("•  {v}"),
            2 => format!("{}.  {v}", i + 1),
            _ => v.into(),
        })
        .collect();
    color(c, d.color(&o.ink));
    for (i, part) in lines.chunks(lines.len().div_ceil(cols)).enumerate() {
        let mut s = glib::markup_escape_text(&part.join("\n")).to_string();
        for (on, tag) in [
            (o.underline, "u"),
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
        c.move_to(4. + i as f64 * (width + 8.), 0.);
        pangocairo::functions::show_layout(c, &layout);
    }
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
