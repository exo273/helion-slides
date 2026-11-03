use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub preset: u8,
    pub header: bool,
    pub stripes: bool,
    pub first: bool,
    pub total: bool,
    pub keep_colors: bool,
}

struct Theme {
    name: &'static str,
    // Header, body, stripe, highlighted cells, body text, dividing lines.
    colors: [&'static str; 6],
    vertical: bool,
    flags: [bool; 3],
}
const THEMES: [Theme; 9] = [
    Theme {
        name: "Original",
        colors: ["accent", "paper", "paper", "accent", "ink", "ink"],
        vertical: true,
        flags: [false, false, false],
    },
    Theme {
        name: "Nord",
        colors: [
            "#21436B", "#FFFFFF", "#EDF4FD", "#D1E5FA", "#162F4D", "#CBD9EA",
        ],
        vertical: false,
        flags: [true, false, false],
    },
    Theme {
        name: "Salvia",
        colors: ["#14675B", "#FAFFFC", "#E1F4EB", "#BCE5D4", "#123D35", ""],
        vertical: false,
        flags: [true, true, false],
    },
    Theme {
        name: "Lino",
        colors: [
            "#F0E6D7", "#FFFCF6", "#F7F2EB", "#E8D6BE", "#44352B", "#C7B7A1",
        ],
        vertical: false,
        flags: [false, false, true],
    },
    Theme {
        name: "Coral",
        colors: [
            "#AE402C", "#FFFFFF", "#FFF0E9", "#FFD2C2", "#58281D", "#F0B5A3",
        ],
        vertical: true,
        flags: [true, false, true],
    },
    Theme {
        name: "Iris",
        colors: ["#5F479D", "#FFFEFF", "#F3EFFF", "#E0D6FF", "#392966", ""],
        vertical: false,
        flags: [true, false, false],
    },
    Theme {
        name: "Grafito",
        colors: [
            "#252A33", "#FFFFFF", "#F2F3F5", "#DEDFE4", "#1F232A", "#A9B0BA",
        ],
        vertical: true,
        flags: [false, true, false],
    },
    Theme {
        name: "Boreal",
        colors: ["#84E3DD", "#142338", "#1F354C", "#295069", "#EAF6FF", ""],
        vertical: false,
        flags: [true, false, true],
    },
    Theme {
        name: "Eclipse",
        colors: [
            "#39344D", "#211F30", "#302D42", "#504668", "#FAF7FF", "#625A7A",
        ],
        vertical: true,
        flags: [true, true, false],
    },
];

impl Default for Look {
    fn default() -> Self {
        Self::new(0)
    }
}
pub struct Paint<'a> {
    pub bg: &'a str,
    pub ink: &'a str,
    pub bold: bool,
}
impl Look {
    fn new(preset: u8) -> Self {
        let [stripes, first, total] = THEMES[preset as usize].flags;
        Self {
            preset,
            header: true,
            stripes,
            first,
            total,
            keep_colors: true,
        }
    }
    pub fn original(&self) -> bool {
        *self == Self::default()
    }
    fn theme(self) -> &'static Theme {
        THEMES.get(self.preset as usize).unwrap_or(&THEMES[0])
    }
    pub fn line(self, border: &str, side: usize) -> &str {
        if self.preset == 0 {
            return if border.is_empty() { "ink" } else { border };
        }
        if side % 2 == 1 && !self.theme().vertical {
            return "";
        }
        self.theme().colors[5]
    }
    pub fn paint<'a>(self, d: &Deck, r: usize, k: usize, n: usize, custom: &'a str) -> Paint<'a> {
        let [head, base, band, highlight, text, _] = self.theme().colors;
        let header = self.header && r == 0;
        let emphasis = (self.first && k == 0) || (self.total && r + 1 == n);
        let bg = if self.keep_colors && !custom.is_empty() {
            custom
        } else if header {
            head
        } else if emphasis {
            highlight
        } else if self.stripes && r % 2 == usize::from(self.header) {
            if self.preset == 0 { "#E4EBF3" } else { band }
        } else {
            base
        };
        let ink = if self.original() {
            if header { "paper" } else { "ink" }
        } else {
            let luma = |color: &str| {
                let (r, g, b) = render::rgb(d.color(color));
                let f = |v: f64| {
                    if v <= 0.04045 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
                };
                0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
            };
            let a = luma(bg) + 0.05;
            let b = luma(text) + 0.05;
            if a.max(b) / a.min(b) >= 4.5 {
                text
            } else if a > 0.229 {
                "#000000"
            } else {
                "#FFFFFF"
            }
        };
        Paint {
            bg,
            ink,
            bold: header || emphasis,
        }
    }
}

fn miniature(style: Rc<Deck>, look: Look) -> DrawingArea {
    let area = DrawingArea::builder()
        .content_width(110)
        .content_height(65)
        .build();
    area.set_draw_func(move |_, c, w, h| {
        let (w, h) = (w as f64, h as f64);
        shapes::path(c, "roundRect", w, h);
        c.clip();
        let cw = w / 4.;
        let rh = h / 5.;
        for r in 0..5 {
            for k in 0..4 {
                let cell = look.paint(&style, r, k, 5, "");
                let (x, y) = (cw * k as f64, rh * r as f64);
                render::color(c, style.color(cell.bg));
                c.rectangle(x, y, cw + 0.5, rh);
                c.fill().unwrap();
                for side in [0, 3] {
                    let edge = look.line("", side);
                    if edge.is_empty() {
                        continue;
                    }
                    render::color(c, style.color(edge));
                    c.set_line_width(0.8);
                    if side == 0 && r > 0 {
                        c.move_to(x, y);
                        c.line_to(x + cw, y);
                    }
                    if side == 3 && k > 0 {
                        c.move_to(x, y);
                        c.line_to(x, y + rh);
                    }
                    c.stroke().unwrap();
                }
                let (red, green, blue) = render::rgb(style.color(cell.ink));
                c.set_source_rgba(red, green, blue, if cell.bold { 0.85 } else { 0.48 });
                c.set_line_width(if cell.bold { 2.6 } else { 1.8 });
                c.set_line_cap(cairo::LineCap::Round);
                let length = cw
                    * if k == 0 {
                        0.62
                    } else {
                        0.22 + 0.09 * ((k + r * 2) % 4) as f64
                    };
                let start = if k == 0 { x + 5. } else { x + cw - length - 5. };
                c.move_to(start, y + rh / 2.);
                c.line_to(start + length, y + rh / 2.);
                c.stroke().unwrap();
            }
        }
    });
    area
}
