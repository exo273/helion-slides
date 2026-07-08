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
