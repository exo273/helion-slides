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
