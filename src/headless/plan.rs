use super::*;
use helion_core::cli::plan::{Build, color, matrix};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
enum Op {
    Deck {
        size: Option<[f64; 2]>,
        palette: Option<[String; 4]>,
        font: Option<String>,
        footer: Option<String>,
        numbers: Option<bool>,
    },
    Slide {
        title: Option<String>,
        subtitle: Option<String>,
        background: Option<String>,
        notes: Option<String>,
        transition: Option<usize>,
        duration: Option<f64>,
    },
    Select {
        index: usize,
    },
    Text {
        bounds: [f64; 4],
        text: String,
        size: Option<f64>,
        color: Option<String>,
        font: Option<String>,
        align: Option<String>,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
        #[serde(default)]
        underline: bool,
        #[serde(default)]
        bullets: bool,
    },
    Shape {
        bounds: [f64; 4],
        kind: String,
        fill: String,
        border: Option<String>,
        angle: Option<f64>,
        surface: Option<surface::Finish>,
    },
    Table {
        bounds: [f64; 4],
        rows: Vec<Vec<Value>>,
        size: Option<f64>,
    },
    Chart {
        bounds: [f64; 4],
        kind: String,
        rows: Vec<Vec<Value>>,
        surface: Option<surface::Finish>,
    },
    Image {
        bounds: [f64; 4],
        base64: String,
        alt: Option<String>,
    },
}
fn paint(s: String) -> Res<String> {
    color(&s)?;
    Ok(s)
}
fn finish(o: &mut Obj, s: Option<surface::Finish>) -> Res<()> {
    if let Some(s) = s {
        if s.depth > 100
            || s.light > 100
            || s.roughness > 100
            || s.transparency.unwrap_or(0) > 100
            || s.rounding.unwrap_or(0) > 100
            || s.palette > 3
            || s.angle.unsigned_abs() > 360
        {
            return Err("Invalid surface settings".into());
        }
        o.surface = s;
    }
    Ok(())
}
fn object(op: Op) -> Res<Obj> {
    let o = match op {
        Op::Text {
            bounds: [x, y, w, h],
            text,
            size,
            color,
            font,
            align,
            bold,
            italic,
            underline,
            bullets,
        } => {
            let mut o = Obj::text(&text, x, y, w, h, size.unwrap_or(32.), bold);
            if let Some(c) = color {
                o.ink = paint(c)?
            }
            o.font = font.unwrap_or_default();
            o.italic = italic;
            o.underline = underline;
            o.list = usize::from(bullets);
            o.align = match align.as_deref().unwrap_or("left") {
                "left" => 0,
                "center" => 1,
                "right" => 2,
                _ => return Err("Invalid text alignment".into()),
            };
            o
        }
        Op::Shape {
            bounds: [x, y, w, h],
            kind,
            fill,
            border,
            angle,
            surface,
        } => {
            if shapes::lookup(&kind).is_none() {
                return Err(format!("Unknown shape {kind}"));
            }
            let mut o = Obj::new(&kind, x, y, w, h);
            o.fill = paint(fill)?;
            if let Some(c) = border {
                o.border = paint(c)?;
                o.stroke = 2.
            }
            if kind == "line" && o.border.is_empty() {
                o.border = o.fill.clone();
                o.stroke = 2.
            }
            o.angle = angle.unwrap_or(0.);
            finish(&mut o, surface)?;
            o
        }
        Op::Table {
            bounds: [x, y, w, h],
            rows,
            size,
        } => {
            let mut o = Obj::new("table", x, y, w, h);
            o.size = size.unwrap_or(22.);
            o.text = matrix(rows, 80)?.join("\n");
            o
        }
        Op::Chart {
            bounds: [x, y, w, h],
            kind,
            rows,
            surface,
        } => {
            if !surface::chart(&kind) {
                return Err("Expected column, bar, pie or plot".into());
            }
            let mut o = Obj::new(&kind, x, y, w, h);
            o.text = matrix(rows, 80)?.join("\n");
            if sheet::chart(&o).is_none() {
                return Err("Expected a category and numeric series in each row".into());
            }
            finish(&mut o, surface)?;
            o
        }
        Op::Image {
            bounds: [x, y, w, h],
            base64,
            alt,
        } => {
            let mut o = Obj::new("image", x, y, w, h);
            o.data = base64.into();
            render::pix(&o.data).ok_or("Invalid embedded image")?;
            o.name = alt.unwrap_or_default();
            o
        }
        _ => return Err("Expected slide object".into()),
    };
    if o.w <= 0. || o.h <= 0. {
        return Err("Expected positive width and height".into());
    }
    Ok(o)
}

fn apply(d: &mut Deck, current: &mut Option<usize>, op: Op) -> Res<()> {
    match op {
        Op::Deck {
            size,
            palette,
            font,
            footer,
            numbers,
        } => {
            if let Some([w, h]) = size {
                if ![w, h].iter().all(|n| (10.0..=8192.).contains(n)) {
                    return Err("Invalid slide size".into());
                }
                d.size(w, h)
            }
            if let Some(p) = palette {
                for c in &p {
                    color(c)?;
                }
                d.palette = p
            }
            if let Some(f) = font {
                d.font = f
            }
            if let Some(f) = footer {
                d.footer = f
            }
            if let Some(n) = numbers {
                d.numbers = n
            }
        }
        Op::Slide {
            title,
            subtitle,
            background,
            notes,
            transition,
            duration,
        } => {
            let mut slide = Slide {
                bg: background.map(paint).transpose()?.unwrap_or_default(),
                notes: notes.unwrap_or_default(),
                transition: transition.unwrap_or(0),
                duration: duration.unwrap_or(0.5),
                ..Default::default()
            };
            for (t, y, size, b) in [(title, 0.07, 0.072, true), (subtitle, 0.21, 0.04, false)] {
                if let Some(t) = t {
                    slide.objects.push(Obj::text(
                        &t,
                        d.w * 0.06,
                        d.h * y,
                        d.w * 0.88,
                        d.h * 0.13,
                        d.h * size,
                        b,
                    ))
                }
            }
            *current = Some(d.slides.len());
            d.slides.push(slide);
        }
        Op::Select { index } => {
            if !(1..=d.slides.len()).contains(&index) {
                return Err("Slide index out of range".into());
            }
            *current = Some(index - 1)
        }
        op => {
            let i = current.ok_or("Add or select a slide before placing objects")?;
            d.slides[i].objects.push(object(op)?)
        }
    }
    Ok(())
}
pub(super) fn build(input: Option<&Path>, ext: &str, data: &[u8]) -> Build {
    let ops: Vec<Op> = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    if ops.is_empty() {
        return Err("Empty plan".into());
    }
    let mut d = if let Some(p) = input {
        office::read(p)?
    } else {
        Deck {
            slides: vec![],
            ..Deck::default()
        }
    };
    let mut current = None;
    for (i, op) in ops.into_iter().enumerate() {
        apply(&mut d, &mut current, op).map_err(|e| format!("Operation {}: {e}", i + 1))?
    }
    let d = d.validate()?;
    let bytes = match ext {
        "pptx" => office::encode(&d, false)?,
        "odp" => office::encode(&d, true)?,
        "mslide" => files::native(&d)?,
        "pdf" => files::pdf_bytes(&d)?,
        _ => return Err("Expected PPTX, ODP, MSLIDE or PDF".into()),
    };
    Ok((
        bytes,
        json!({"slides":d.slides.len(),"objects":d.slides.iter().map(|s|s.objects.len()).sum::<usize>(),"width":d.w,"height":d.h}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_bad_objects() {
        for plan in [
            r#"[{"op":"select","index":0}]"#,
            r#"[{"op":"slide"},{"op":"chart","kind":"pie","bounds":[1,1,40,20],"rows":[["A",-2]]}]"#,
            r#"[{"op":"slide"},{"op":"text","bounds":[0,0,0,20],"text":"x"}]"#,
            r#"[{"op":"slide"},{"op":"shape","bounds":[0,0,10,20],"kind":"bad","fill":"red"}]"#,
            r#"[{"op":"slide","transition":9}]"#,
        ] {
            assert!(build(None, "mslide", plan.as_bytes()).is_err(), "{plan}");
        }
    }
    #[test]
    fn selected_slide_receives_editable_chart() {
        let mut d = Deck {
            slides: vec![],
            ..Default::default()
        };
        let mut i = None;
        for op in serde_json::from_str::<Vec<Op>>(r#"[{"op":"slide"},{"op":"slide"},{"op":"select","index":1},{"op":"chart","kind":"column","bounds":[1,2,300,200],"rows":[["A",10],["B",20]]}]"#).unwrap(){apply(&mut d,&mut i,op).unwrap()}
        assert!(d.slides[1].objects.is_empty());
        let chart = &d.slides[0].objects[0];
        assert!(sheet::chart(chart).is_some());
        assert_eq!(chart.rows()[1][1], "20");
    }
}
