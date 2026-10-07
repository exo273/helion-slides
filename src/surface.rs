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
}
