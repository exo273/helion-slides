use super::*;

fn picture(bytes: &[u8], name: String) -> Option<Obj> {
    let data = Rc::new(glib::base64_encode(bytes).to_string());
    let p = render::pix(&data)?;
    Some(Obj {
        data,
        name,
        ..Obj::new("image", 0., 0., p.width() as f64, p.height() as f64)
    })
}
fn place(u: &Rc<Ui>, mut items: Vec<Obj>, point: Option<(f64, f64)>) {
    if items.is_empty() {
        u.error(tr("Imagen no válida"));
        return;
    }
    editor::finish(u, false);
    u.change(|d, i| {
        let n = items.len();
        let cols = (n as f64).sqrt().ceil() as usize;
        let rows = n.div_ceil(cols);
        let (w, h) = if n == 1 {
            (d.w * 0.60, d.h * 0.65)
        } else {
            (d.w * 0.9, d.h * 0.9)
        };
        let (cx, cy) = point.unwrap_or((d.w / 2., d.h / 2.));
        let x = (cx - w / 2.).clamp(0., d.w - w);
        let y = (cy - h / 2.).clamp(0., d.h - h);
        let (cw, ch) = (w / cols as f64, h / rows as f64);
        for (k, o) in items.iter_mut().enumerate() {
            let scale = (cw / o.w).min(ch / o.h) * if n > 1 { 0.94 } else { 1. };
            o.w *= scale;
            o.h *= scale;
            o.x = x + cw * (k % cols) as f64 + (cw - o.w) / 2.;
            o.y = y + ch * (k / cols) as f64 + (ch - o.h) / 2.;
        }
        let objs = &mut d.slides[i].objects;
        let start = objs.len();
        objs.append(&mut items);
        u.sel.replace((start..objs.len()).collect());
    });
    u.canvas.grab_focus();
}
fn files(u: &Rc<Ui>, list: gdk::FileList, point: Option<(f64, f64)>) {
    let files = list.files();
    let items: Vec<_> = files
        .iter()
        .filter_map(|f| {
            let path = f.path()?;
            let name = path.file_name()?.to_string_lossy().into_owned();
            picture(&fs::read(path).ok()?, name)
        })
        .collect();
    let skipped = files.len() - items.len();
    place(u, items, point);
    if skipped > 0 {
        u.status
            .set_text(&format!("{} ({skipped})", tr("Imagen no válida")))
    }
}
fn texture(u: &Rc<Ui>, t: &gdk::Texture, point: Option<(f64, f64)>) {
    place(
        u,
        picture(&t.save_to_png_bytes(), String::new())
            .into_iter()
            .collect(),
        point,
    )
}
pub fn paste(u: &Rc<Ui>, cb: &gdk::Clipboard) -> bool {
    let formats = cb.formats();
    let weak = Rc::downgrade(u);
    if formats.contains_type(gdk::FileList::static_type())
        || formats.contain_mime_type("text/uri-list")
    {
        cb.read_value_async(
            gdk::FileList::static_type(),
            glib::Priority::DEFAULT,
            gio::Cancellable::NONE,
            move |value| {
                if let Some(u) = weak.upgrade() {
                    match value.ok().and_then(|v| v.get::<gdk::FileList>().ok()) {
                        Some(list) => files(&u, list, None),
                        None => u.error(tr("Imagen no válida")),
                    }
                }
            },
        );
    } else if formats.contains_type(gdk::Texture::static_type())
        || formats.mime_types().iter().any(|s| s.starts_with("image/"))
    {
        cb.read_texture_async(gio::Cancellable::NONE, move |value| {
            if let Some(u) = weak.upgrade() {
                if let Ok(Some(t)) = value {
                    texture(&u, &t, None)
                } else {
                    u.error(tr("Imagen no válida"))
                }
            }
        });
    } else {
        return false;
    }
    true
}
pub fn wire(u: &Rc<Ui>) {
    let target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    target.set_types(&[gdk::FileList::static_type(), gdk::Texture::static_type()]);
    let weak = Rc::downgrade(u);
    target.connect_drop(move |_, v, x, y| {
        let Some(u) = weak.upgrade() else {
            return false;
        };
        let (x, y, _) = canvas::coords(&u, x, y);
        if let Ok(list) = v.get::<gdk::FileList>() {
            files(&u, list, Some((x, y)))
        } else if let Ok(t) = v.get::<gdk::Texture>() {
            texture(&u, &t, Some((x, y)))
        } else {
            return false;
        }
        true
    });
    u.canvas.add_controller(target)
}

// Crop is stored as a cover scale and fractions of the overflow on each axis.
#[derive(Clone, Copy, Debug)]
struct Frame {
    l: f64,
    t: f64,
    r: f64,
    b: f64,
}
impl Frame {
    fn full(w: f64, h: f64) -> Self {
        Self {
            l: 0.,
            t: 0.,
            r: w,
            b: h,
        }
    }
    fn load(o: &Obj, w: f64, h: f64) -> Self {
        if o.crop <= 1. && !o.framed && !o.oval {
            return Self::full(w, h);
        }
        let scale = (o.w / w).max(o.h / h) * o.crop;
        let (cw, ch) = (o.w / scale, o.h / scale);
        let l = (w - cw) * o.crop_origin[0];
        let t = (h - ch) * o.crop_origin[1];
        Self {
            l,
            t,
            r: l + cw,
            b: t + ch,
        }
    }
    fn apply(self, o: &mut Obj, w: f64, h: f64) {
        let (cw, ch) = (self.r - self.l, self.b - self.t);
        let k = (o.w / cw).min(o.h / ch);
        let (x, y) = o.center();
        o.w = cw * k;
        o.h = ch * k;
        o.x = x - o.w / 2.;
        o.y = y - o.h / 2.;
        o.crop = (w / cw).min(h / ch).max(1.);
        o.crop_origin = [
            if w - cw > 1e-8 {
                self.l / (w - cw)
            } else {
                0.5
            },
            if h - ch > 1e-8 {
                self.t / (h - ch)
            } else {
                0.5
            },
        ];
        o.framed = cw < w - 1e-8 || ch < h - 1e-8;
    }
}
