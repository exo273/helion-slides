use super::*;
use serde::{Deserialize, Serialize};
pub const THEMES: [(&str, [&str; 4]); 8] = [
    ("Meridian", ["#fff9f2", "#292236", "#e44c34", "#f6b452"]),
    ("Atlas", ["#f6f9ff", "#122342", "#2365cd", "#60cbcf"]),
    ("Oliva", ["#f6f4e9", "#17342d", "#237461", "#b3bc6f"]),
    ("Órbita", ["#19172c", "#faf8ff", "#9c89ff", "#fa9bc0"]),
    ("Tinta", ["#ffffff", "#181c23", "#434953", "#9ca6b5"]),
    ("Océano", ["#082737", "#edffff", "#2bc6bb", "#96d6f5"]),
    ("Arcilla", ["#f5e7db", "#432f29", "#a64332", "#d78d5b"]),
    ("Lavanda", ["#faf8ff", "#341c52", "#7852d6", "#e8a4d1"]),
];
pub const LAYOUTS: [&str; 7] = [
    "Portada",
    "Título y contenido",
    "Dos columnas",
    "Comparación",
    "Solo título",
    "En blanco",
    "Cita",
];
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Obj {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub text: String,
    pub font: String,
    pub size: f64,
    pub ink: String,
    pub fill: String,
    pub border: String,
    pub gradient: String,
    pub stroke: f64,
    pub angle: f64,
    pub opacity: f64,
    pub spacing: f64,
    pub gap: f64,
    pub columns: usize,
    pub list: usize,
    pub align: usize,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub script: i32,
    pub fit: bool,
    pub dashed: bool,
    pub shadow: bool,
    pub locked: bool,
    pub group: usize,
    pub crop: f64,
    pub oval: bool,
    pub data: Rc<String>,
    pub effect: usize,
    pub order: usize,
    pub trigger: usize,
    pub connector: Option<(usize, usize)>,
    pub cells: Vec<(usize, usize, usize, String)>,
}
impl Default for Obj {
    fn default() -> Self {
        Self {
            kind: "text".into(),
            x: 100.,
            y: 100.,
            w: 380.,
            h: 90.,
            text: String::new(),
            font: String::new(),
            size: 32.,
            ink: "ink".into(),
            fill: String::new(),
            gradient: String::new(),
            border: String::new(),
            stroke: 2.,
            angle: 0.,
            opacity: 1.,
            spacing: 1.,
            gap: 0.,
            columns: 1,
            list: 0,
            align: 0,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            script: 0,
            fit: true,
            dashed: false,
            shadow: false,
            locked: false,
            group: 0,
            crop: 1.,
            oval: false,
            data: Rc::default(),
            effect: 0,
            order: 1,
            trigger: 0,
            connector: None,
            cells: vec![],
        }
    }
}
impl Obj {
    pub fn new(kind: &str, x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            kind: kind.into(),
            x,
            y,
            w,
            h,
            ..Default::default()
        }
    }
    pub fn text(s: &str, x: f64, y: f64, w: f64, h: f64, size: f64, bold: bool) -> Self {
        Self {
            text: s.into(),
            size,
            bold,
            ..Self::new("text", x, y, w, h)
        }
    }
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    pub fn hit(&self, x: f64, y: f64) -> bool {
        let (cx, cy) = self.center();
        let (s, c) = self.angle.to_radians().sin_cos();
        ((x - cx) * c + (y - cy) * s).abs() <= self.w / 2.
            && ((y - cy) * c - (x - cx) * s).abs() <= self.h / 2.
    }
    pub fn rows(&self) -> Vec<Vec<String>> {
        self.text
            .lines()
            .take(80)
            .map(|l| l.split('\t').take(32).map(str::to_owned).collect())
            .collect()
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Slide {
    pub objects: Vec<Obj>,
    pub notes: String,
    pub comment: String,
    pub section: String,
    pub hidden: bool,
    pub bg: String,
    pub transition: usize,
    pub duration: f64,
    pub note_style: usize,
}
