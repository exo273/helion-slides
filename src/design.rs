use super::*;
use serde::{Deserialize, Serialize};
// All frames are stored in slide-relative units so the master survives resizing.
pub type Frames = std::collections::BTreeMap<String, [f64; 5]>;
pub fn valid(f: &Frames) -> bool {
    f.values().all(|[x, y, w, h, s]| {
        x.abs() <= 10.
            && y.abs() <= 10.
            && *w > 0.
            && *w <= 10.
            && *h > 0.
            && *h <= 10.
            && *s > 0.
            && *s <= 0.5
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brand {
    pub frames: Frames,
    font: String,
    logo: Rc<String>,
    numbers: bool,
    footer: String,
    palette: [String; 4],
}
impl Deck {
    // Pre-0.5 files have no slot IDs. Only link a layout when its entire
    // geometry matches, leaving hand-made slides unchanged.
    pub fn recognize_layouts(&mut self) {
        if self.slides.iter().all(|s| s.layout_id.is_some()) {
            return;
        }
        let candidates: Vec<_> = (0..7).map(|n| self.layout(n)).collect();
        for s in self
            .slides
            .iter_mut()
            .filter(|s| s.layout_id.is_none() && s.local.is_none())
        {
            if let Some(layout) = candidates.iter().find(|l| {
                l.objects.len() == s.objects.len()
                    && l.objects.iter().zip(&s.objects).all(|(a, b)| {
                        a.kind == b.kind
                            && [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h]
                                .iter()
                                .all(|x| x.abs() < 0.001)
                    })
            }) {
                s.layout_id = layout.layout_id;
                for (o, t) in s.objects.iter_mut().zip(&layout.objects) {
                    o.slot = t.slot.clone()
                }
            }
        }
    }
    pub fn style_only(&self) -> Self {
        Self {
            w: self.w,
            h: self.h,
            slides: vec![],
            frames: self.frames.clone(),
            font: self.font.clone(),
            palette: self.palette.clone(),
            logo: self.logo.clone(),
            numbers: self.numbers,
            footer: self.footer.clone(),
        }
    }
    pub fn brand(&self) -> Brand {
        Brand {
            frames: self.frames.clone(),
            font: self.font.clone(),
            logo: self.logo.clone(),
            numbers: self.numbers,
            footer: self.footer.clone(),
            palette: self.palette.clone(),
        }
    }
    pub fn local_style(&self, i: usize) -> Option<Self> {
        let b = self.slides[i].local.as_ref()?;
        Some(Self {
            slides: vec![],
            w: self.w,
            h: self.h,
            frames: b.frames.clone(),
            font: b.font.clone(),
            logo: b.logo.clone(),
            numbers: b.numbers,
            footer: b.footer.clone(),
            palette: b.palette.clone(),
        })
    }
    pub fn place(&self, key: &str, o: &mut Obj) {
        if let Some([x, y, w, h, s]) = self.frames.get(key) {
            o.x = x * self.w;
            o.y = y * self.h;
            o.w = w * self.w;
            o.h = h * self.h;
            o.size = s * self.h.min(self.w)
        }
    }
    pub fn decorations(&self, i: usize, preview: bool) -> Vec<Obj> {
        let mut v = vec![];
        let mut push = |key: &str, mut o: Obj| {
            o.slot = key.into();
            o.x *= self.w / 1280.;
            o.w *= self.w / 1280.;
            o.y *= self.h / 720.;
            o.h *= self.h / 720.;
            o.size *= (self.w / 1280.).min(self.h / 720.);
            self.place(key, &mut o);
            v.push(o)
        };
        if preview || !self.footer.is_empty() {
            push(
                "footer",
                Obj::text(
                    if self.footer.is_empty() {
                        tr("Pie de página")
                    } else {
                        &self.footer
                    },
                    50.,
                    675.,
                    1105.,
                    34.,
                    16.,
                    false,
                ),
            )
        }
        if preview || self.numbers {
            push(
                "number",
                Obj::text(&(i + 1).to_string(), 1208., 675., 60., 32., 17., true),
            )
        }
        if !self.logo.is_empty() {
            push(
                "logo",
                Obj {
                    data: self.logo.clone(),
                    ..Obj::new("image", 1152., 22., 94., 64.)
                },
            )
        } else if preview {
            push(
                "logo",
                Obj {
                    fill: "accent".into(),
                    ink: "paper".into(),
                    ..Obj::text(tr("Logo"), 1152., 22., 94., 64., 19., true)
                },
            )
        }
        v
    }
    pub fn apply_master(&mut self, next: &Self) {
        for n in 0..LAYOUTS.len() {
            let before = self.layout(n);
            let after = next.layout(n);
            for s in self
                .slides
                .iter_mut()
                .filter(|s| s.layout_id == Some(n) && s.local.is_none())
            {
                update_slots(s, &before, &after)
            }
        }
        self.frames = next.frames.clone();
        self.logo = next.logo.clone();
        self.font = next.font.clone();
        self.footer = next.footer.clone();
        self.numbers = next.numbers;
    }
    pub fn toggle_local(&mut self, i: usize) {
        if let Some(old) = self.local_style(i) {
            if let Some(n) = self.slides[i].layout_id {
                let before = old.layout(n);
                let after = self.layout(n);
                update_slots(&mut self.slides[i], &before, &after)
            }
            self.slides[i].local = None;
        } else {
            self.slides[i].local = Some(self.brand())
        }
    }
}
