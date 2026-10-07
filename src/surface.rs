use super::*;
use cairo::Context as C;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Material {
    #[default]
    Flat,
    Matte,
    Glass,
    Metal,
    Pearl,
    Gloss,
}
use Material::*;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Finish {
    pub material: Material,
    pub depth: u8,
    pub angle: i16,
    pub light: u8,
    pub ring: bool,
    pub palette: u8,
    pub shade: bool,
}
impl Default for Finish {
    fn default() -> Self {
        Self {
            material: Flat,
            depth: 0,
            angle: 55,
            light: 65,
            ring: false,
            palette: 0,
            shade: false,
        }
    }
}
pub fn chart(k: &str) -> bool {
    matches!(k, "pie" | "column" | "bar" | "plot")
}
fn supported(o: &Obj) -> bool {
    !o.locked && (chart(&o.kind) || o.kind != "line" && shapes::lookup(&o.kind).is_some())
}

pub fn series(o: &Obj, i: usize) -> &'static str {
    const SETS: [[&str; 6]; 3] = [
        [
            "#f47861", "#f7a448", "#ebcc9d", "#50496e", "#549a9c", "#bb6689",
        ],
        [
            "#397ad9", "#43cfc2", "#7564cc", "#97bee9", "#118994", "#374872",
        ],
        [
            "#794fc2", "#dc658b", "#f69767", "#454395", "#64adb4", "#ae92db",
        ],
    ];
    if let Some(p) = SETS.get(o.surface.palette.wrapping_sub(1) as usize) {
        p[i % p.len()]
    } else {
        render::series_color(i)
    }
}
impl Finish {
    pub fn active(self) -> bool {
        self.material != Flat || self.depth > 0 || self.shade
    }
    pub fn amount(self) -> f64 {
        self.depth.min(100) as f64 / 100.
    }
    fn dir(self) -> (f64, f64) {
        let (s, c) = (self.angle as f64).to_radians().sin_cos();
        (c, s)
    }
    fn gradient(self, c: &C, base: &str, shade: f64) {
        let (r, g, b) = render::rgb(base);
        let (x, y, a, z) = c.path_extents().unwrap();
        let grad = cairo::LinearGradient::new(x, y, a.max(x + 0.01), z.max(y + 0.01));
        let stops: &[(f64, f64)] = match self.material {
            Flat => &[(0., 0.), (1., 0.)],
            Matte => &[(0., 0.35), (0.7, 0.), (1., -0.13)],
            Glass => &[(0., 0.72), (0.3, 0.28), (0.64, 0.04), (1., 0.47)],
            Metal => &[
                (0., -0.42),
                (0.21, 0.32),
                (0.39, 0.85),
                (0.51, -0.22),
                (0.77, 0.24),
                (1., -0.36),
            ],
            Pearl => &[(0., 0.25), (0.38, 0.89), (0.72, 0.41), (1., -0.1)],
            Gloss => &[(0., 0.61), (0.45, 0.14), (0.46, -0.08), (1., 0.17)],
        };
        for &(t, v) in stops {
            let k = (shade + v * self.light.min(100) as f64 / 80.).clamp(-1., 1.);
            let tone = |n: f64| n * (1. - k.abs()) + k.max(0.);
            grad.add_color_stop_rgba(
                t,
                tone(r),
                tone(g),
                tone(b),
                if self.material == Glass { 0.76 } else { 1. },
            );
        }
        c.set_source(&grad).unwrap()
    }
    // The current path is the front face. Keep it intact for the outline.
    pub fn face(self, c: &C, base: &str, dx: f64, dy: f64) {
        c.save().unwrap();
        let contour = c.copy_path().unwrap();
        let shift = |x: f64, y: f64| {
            c.new_path();
            c.save().unwrap();
            c.translate(x, y);
            c.append_path(&contour);
            c.restore().unwrap();
        };
        let (r, g, b) = render::rgb(base);
        if self.shade {
            let (x, y, a, z) = c.path_extents().unwrap();
            let blur = ((a - x).min(z - y) * 0.14).clamp(1., 12.);
            c.set_line_join(cairo::LineJoin::Round);
            shift(dx, dy + blur * 0.55);
            c.set_source_rgba(r * 0.4, g * 0.4, b * 0.4, 0.032);
            for i in 1..=8 {
                c.set_line_width(blur * i as f64 * 0.28);
                c.stroke_preserve().unwrap()
            }
        }
        let steps = dx.hypot(dy).ceil().min(32.) as usize;
        if steps > 0 {
            let (_, y, _, bottom) = c.path_extents().unwrap();
            let side = cairo::LinearGradient::new(0., y, 0., bottom.max(y + 0.1));
            for (t, k) in [(0., 0.72), (0.62, 0.55), (1., 0.84)] {
                side.add_color_stop_rgb(t, r * k, g * k, b * k)
            }
            c.set_source(&side).unwrap();
            for j in (1..=steps).rev() {
                let k = j as f64 / steps as f64;
                shift(dx * k, dy * k);
                c.fill().unwrap()
            }
        }
        shift(0., 0.);
        self.gradient(c, base, 0.);
        c.fill_preserve().unwrap();
        if self.material != Flat {
            c.set_source_rgba(1., 1., 1., self.light.min(100) as f64 / 200.);
            c.set_line_width(1.3);
            c.set_line_join(cairo::LineJoin::Round);
            c.stroke_preserve().unwrap()
        }
        c.restore().unwrap();
    }
    pub fn shape(self, c: &C, base: &str, w: f64, h: f64) {
        let (x, y) = self.dir();
        let t = w.min(h) * 0.2 * self.amount();
        self.face(c, base, x * t, y * t);
    }
    pub fn sector(self, c: &C, base: &str, cx: f64, cy: f64, r: f64, start: f64, end: f64) {
        if end <= start {
            return;
        }
        let depth = self.amount() * r * 0.32;
        let mid = (end + start) / 2.;
        let gap = if end - start < TAU - 0.0001 {
            (end - start).min(0.09) * 0.25
        } else {
            0.
        };
        let tilt = 1. - self.amount() * 0.32;
        let (dx, dy) = self.dir();
        c.save().unwrap();
        c.translate(
            cx + mid.cos() * gap * r - depth * dx / 2.,
            cy + mid.sin() * gap * r - depth * dy / 2.,
        );
        c.scale(1., tilt);
        c.new_path();
        c.arc(0., 0., r, start + gap, end - gap);
        if self.ring {
            c.arc_negative(0., 0., r * 0.56, end - gap, start + gap)
        } else {
            c.line_to(0., 0.)
        }
        c.close_path();
        self.face(c, base, depth * dx, depth * dy / tilt);
        c.new_path();
        c.restore().unwrap()
    }
    pub fn column(self, c: &C, base: &str, x: f64, y: f64, w: f64, h: f64, bar: bool) {
        if w == 0. || h == 0. {
            return;
        }
        c.save().unwrap();
        c.translate(x, y);
        if bar {
            c.transform(cairo::Matrix::new(0., 1., 1., 0., 0., 0.))
        }
        let (w, h) = if bar { (h, w) } else { (w, h) };
        let width = w * 0.9;
        c.translate(w * 0.05, 0.);
        let (dx, dy) = self.dir();
        let depth = (width * 0.47).min(h.abs() * 0.48) * self.amount();
        let split = width * (0.5 + dx * 0.32);
        let rise = depth * (0.65 + dy * 0.35) * h.signum();
        let surface = |pts: &[(f64, f64)], shade: f64| {
            c.new_path();
            for &(x, y) in pts {
                c.line_to(x, y)
            }
            c.close_path();
            self.gradient(c, base, shade);
            c.fill_preserve().unwrap();
            c.set_source_rgba(1., 1., 1., self.light.min(100) as f64 / 285.);
            c.set_line_width(0.9);
            c.set_line_join(cairo::LineJoin::Round);
            c.stroke().unwrap();
        };
        if self.shade {
            c.save().unwrap();
            c.translate(width / 2., rise / 2.);
            c.scale(width.max(0.1) * 0.84, (depth * 0.9).max(3.));
            let g = cairo::RadialGradient::new(0., 0., 0., 0., 0., 1.);
            let (r, gc, b) = render::rgb(base);
            g.add_color_stop_rgba(0., r * 0.6, gc * 0.6, b * 0.6, 0.37);
            g.add_color_stop_rgba(1., r, gc, b, 0.);
            c.arc(0., 0., 1., 0., TAU);
            c.set_source(&g).unwrap();
            c.fill().unwrap();
            c.restore().unwrap();
        }
        if depth < 0.1 {
            surface(&[(0., 0.), (width, 0.), (width, h), (0., h)], 0.);
        } else {
            let t = h - rise;
            surface(
                &[(0., rise), (split, 0.), (split, h - 2. * rise), (0., t)],
                -0.04,
            );
            surface(
                &[
                    (split, 0.),
                    (width, rise),
                    (width, t),
                    (split, h - 2. * rise),
                ],
                -0.24,
            );
            surface(
                &[
                    (0., t),
                    (width - split, h),
                    (width, t),
                    (split, h - 2. * rise),
                ],
                0.21,
            );
        }
        c.restore().unwrap()
    }
}

fn preview(d: Rc<Deck>, mut o: Obj, state: Rc<Cell<Finish>>, w: i32, h: i32) -> DrawingArea {
    let a = DrawingArea::builder()
        .content_width(w)
        .content_height(h)
        .build();
    o.x = 0.;
    o.y = 0.;
    o.angle = 0.;
    if !chart(&o.kind) && o.fill.is_empty() {
        o.fill = "accent".into()
    }
    a.set_draw_func(move |_, c, w, h| {
        let (w, h) = (w as f64, h as f64);
        shapes::path(c, "roundRect", w, h);
        render::color(c, d.color("paper"));
        c.fill().unwrap();
        let z = (w / o.w).min(h / o.h) * if chart(&o.kind) { 0.92 } else { 0.72 };
        c.translate((w - o.w * z) / 2., (h - o.h * z) / 2.);
        c.scale(z, z);
        let mut sample = o.clone();
        sample.surface = state.get();
        render::draw(c, &d, &sample, 0);
    });
    a
}
fn tile(name: &str, child: &DrawingArea) -> gtk::ToggleButton {
    let b = gtk::ToggleButton::builder()
        .css_classes(["flat", "sample-tile"])
        .build();
    let col = Row::new(Vertical, 4);
    col.append(child);
    let caption = Label::new(Some(tr(name)));
    caption.add_css_class("caption");
    col.append(&caption);
    b.set_child(Some(&col));
    b.update_property(&[gtk::accessible::Property::Label(tr(name))]);
    b
}
