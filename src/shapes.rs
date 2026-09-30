use super::*;
use cairo::Context;
use std::f64::consts::{PI, TAU};

// Internal identifier, translated label, editable DrawingML preset.
pub const ITEMS: [(&str, &str, &str); 28] = [
    ("rect", "Rectángulo", "rect"),
    ("roundRect", "Rectángulo redondeado", "roundRect"),
    ("ellipse", "Elipse", "ellipse"),
    ("triangle", "Triángulo", "triangle"),
    ("rtTriangle", "Triángulo rectángulo", "rtTriangle"),
    ("diamond", "Rombo", "diamond"),
    ("line", "Línea", "line"),
    ("pentagon", "Pentágono", "pentagon"),
    ("polygon", "Hexágono", "hexagon"),
    ("octagon", "Octágono", "octagon"),
    ("parallelogram", "Paralelogramo", "parallelogram"),
    ("trapezoid", "Trapecio", "trapezoid"),
    ("plus", "Cruz", "plus"),
    ("minus", "Menos", "mathMinus"),
    ("arrow", "Flecha", "rightArrow"),
    ("leftArrow", "Flecha izquierda", "leftArrow"),
    ("upArrow", "Flecha arriba", "upArrow"),
    ("downArrow", "Flecha abajo", "downArrow"),
    (
        "leftRightArrow",
        "Flecha horizontal doble",
        "leftRightArrow",
    ),
    ("upDownArrow", "Flecha vertical doble", "upDownArrow"),
    ("chevron", "Chevrón", "chevron"),
    ("bubble", "Bocadillo", "wedgeRectCallout"),
    ("star5", "Estrella", "star5"),
    ("star8", "Estrella de ocho puntas", "star8"),
    ("heart", "Corazón", "heart"),
    ("lightningBolt", "Rayo", "lightningBolt"),
    ("donut", "Anillo", "donut"),
    ("cloud", "Nube", "cloud"),
];
pub fn lookup(k: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    ITEMS.iter().find(|s| s.0 == k)
}

fn ratio(k: &str) -> f64 {
    match k {
        "line" => 10.,
        "upArrow" | "downArrow" | "upDownArrow" | "lightningBolt" => 0.68,
        "star5" | "star8" | "plus" | "diamond" | "octagon" | "pentagon" | "donut" => 1.,
        "triangle" | "rtTriangle" | "heart" | "polygon" | "chevron" => 1.16,
        _ => 1.55,
    }
}
pub fn path(c: &Context, k: &str, w: f64, h: f64) {
    c.new_path();
    c.save().unwrap();
    c.scale(w, h);
    let poly = |pts: &[(f64, f64)]| {
        for &(x, y) in pts {
            c.line_to(x, y)
        }
        c.close_path();
    };
    match k {
        "line" => {
            c.move_to(0., 0.5);
            c.line_to(1., 0.5)
        }
        "ellipse" | "donut" => {
            c.arc(0.5, 0.5, 0.5, 0., TAU);
            c.close_path();
            if k == "donut" {
                c.new_sub_path();
                c.arc_negative(0.5, 0.5, 0.25, TAU, 0.);
                c.close_path();
            }
        }
        "roundRect" => {
            c.scale(1. / w, 1. / h);
            let r = w.min(h) / 6.;
            for (i, (x, y)) in [(w - r, r), (w - r, h - r), (r, h - r), (r, r)]
                .into_iter()
                .enumerate()
            {
                let a = (i as f64 - 1.) * PI / 2.;
                c.arc(x, y, r, a, a + PI / 2.);
            }
            c.close_path();
        }
        "triangle" => poly(&[(0., 1.), (0.5, 0.), (1., 1.)]),
        "rtTriangle" => poly(&[(0., 0.), (1., 1.), (0., 1.)]),
        "diamond" => poly(&[(0., 0.5), (0.5, 0.), (1., 0.5), (0.5, 1.)]),
        "polygon" => poly(&[
            (0.25, 0.),
            (0.75, 0.),
            (1., 0.5),
            (0.75, 1.),
            (0.25, 1.),
            (0., 0.5),
        ]),
        "octagon" => poly(&[
            (0.293, 0.),
            (0.707, 0.),
            (1., 0.293),
            (1., 0.707),
            (0.707, 1.),
            (0.293, 1.),
            (0., 0.707),
            (0., 0.293),
        ]),
        "parallelogram" => poly(&[(0.22, 0.), (1., 0.), (0.78, 1.), (0., 1.)]),
        "trapezoid" => poly(&[(0.22, 0.), (0.78, 0.), (1., 1.), (0., 1.)]),
        "plus" => poly(&[
            (0., 0.3),
            (0.3, 0.3),
            (0.3, 0.),
            (0.7, 0.),
            (0.7, 0.3),
            (1., 0.3),
            (1., 0.7),
            (0.7, 0.7),
            (0.7, 1.),
            (0.3, 1.),
            (0.3, 0.7),
            (0., 0.7),
        ]),
        "minus" => c.rectangle(0., 0.38, 1., 0.24),
        "arrow" | "upArrow" | "leftArrow" | "downArrow" | "leftRightArrow" | "upDownArrow" => {
            c.translate(0.5, 0.5);
            c.rotate(match k {
                "leftArrow" => PI,
                "upArrow" => -PI / 2.,
                "downArrow" | "upDownArrow" => PI / 2.,
                _ => 0.,
            });
            c.translate(-0.5, -0.5);
            if matches!(k, "leftRightArrow" | "upDownArrow") {
                poly(&[
                    (0., 0.5),
                    (0.28, 0.),
                    (0.28, 0.32),
                    (0.72, 0.32),
                    (0.72, 0.),
                    (1., 0.5),
                    (0.72, 1.),
                    (0.72, 0.68),
                    (0.28, 0.68),
                    (0.28, 1.),
                ])
            } else {
                poly(&[
                    (0., 0.35),
                    (0.65, 0.35),
                    (0.65, 0.),
                    (1., 0.5),
                    (0.65, 1.),
                    (0.65, 0.65),
                    (0., 0.65),
                ])
            }
        }
        "chevron" => poly(&[
            (0., 0.),
            (0.58, 0.),
            (1., 0.5),
            (0.58, 1.),
            (0., 1.),
            (0.42, 0.5),
        ]),
        "bubble" => poly(&[
            (0., 0.),
            (1., 0.),
            (1., 0.8),
            (0.4, 0.8),
            (0.17, 1.),
            (0.2, 0.8),
            (0., 0.8),
        ]),
        "pentagon" | "star5" | "star8" => {
            let n = match k {
                "pentagon" => 5,
                "star5" => 10,
                _ => 16,
            };
            let points: Vec<_> = (0..n)
                .map(|i| {
                    let a = TAU * i as f64 / n as f64;
                    let r = if n == 5 || i % 2 == 0 {
                        1.
                    } else if n == 10 {
                        0.39
                    } else {
                        0.65
                    };
                    (r * a.sin(), -r * a.cos())
                })
                .collect();
            let x = points.iter().map(|p| p.0).fold(0., f64::max);
            let y = points.iter().map(|p| p.1).fold(0., f64::max);
            for (a, b) in points {
                c.line_to(0.5 + 0.5 * a / x, (1. + b) / (1. + y))
            }
            c.close_path();
        }
        "heart" => {
            c.move_to(0.5, 1.);
            c.curve_to(0.39, 0.83, 0., 0.58, 0., 0.28);
            c.curve_to(0., -0.04, 0.34, -0.1, 0.5, 0.18);
            c.curve_to(0.66, -0.1, 1., -0.04, 1., 0.28);
            c.curve_to(1., 0.58, 0.61, 0.83, 0.5, 1.);
            c.close_path();
        }
        "lightningBolt" => poly(&[
            (0.46, 0.),
            (0.96, 0.),
            (0.61, 0.39),
            (1., 0.39),
            (0.17, 1.),
            (0.39, 0.55),
            (0., 0.55),
        ]),
        "cloud" => {
            c.move_to(0.22, 1.);
            c.curve_to(-0.06, 1., -0.07, 0.41, 0.18, 0.39);
            c.curve_to(0.21, -0.07, 0.61, -0.14, 0.7, 0.23);
            c.curve_to(0.83, 0.16, 0.92, 0.34, 0.89, 0.48);
            c.curve_to(1.07, 0.57, 1.01, 1., 0.81, 1.);
            c.close_path();
        }
        _ => c.rectangle(0., 0., 1., 1.),
    }
    c.restore().unwrap();
}

fn insert(u: &Rc<Ui>, kind: &str) {
    let d = u.deck.borrow();
    let side = d.w.min(d.h) * 0.25;
    let r = ratio(kind);
    let (w, h) = (side * r.clamp(1., 1.55), side * (1. / r).clamp(0.14, 1.4));
    let mut o = Obj::new(kind, (d.w - w) / 2., (d.h - h) / 2., w, h);
    drop(d);
    if kind == "line" {
        o.border = "accent".into();
        o.stroke = 5.
    } else {
        o.fill = "accent".into()
    }
    u.insert(o)
}
