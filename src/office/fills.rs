use super::*;
use sheet::CellFill;

// The same named texture can be referenced by many repeated cells.
pub(super) struct Library<'a> {
    gradients: HashMap<&'a str, N<'a>>,
    images: HashMap<&'a str, N<'a>>,
    cache: HashMap<String, Arc<String>>,
    budget: usize,
}
impl<'a> Library<'a> {
    pub fn new(shared: Option<&'a Document>, doc: &'a Document) -> Self {
        let resources = |tag: &'static str| {
            shared
                .into_iter()
                .chain([doc])
                .flat_map(|d| d.descendants())
                .filter(|n| n.has_tag_name(tag))
                .map(|n| (attr(n, "name"), n))
                .collect()
        };
        Self {
            gradients: resources("gradient"),
            images: resources("fill-image"),
            cache: HashMap::new(),
            budget: 16 * 1024 * 1024,
        }
    }
    pub fn resolve<'b>(&mut self, z: &mut Z, get: impl Fn(&str) -> &'b str) -> Option<CellFill> {
        let fill = match get("fill") {
            "none" => CellFill::Clear,
            "gradient" => {
                let g = *self.gradients.get(get("fill-gradient-name"))?;
                if attr(g, "style") != "linear"
                    || !matches!(attr(g, "border"), "" | "0%")
                    || ["start-intensity", "end-intensity"]
                        .iter()
                        .any(|k| !matches!(attr(g, k), "" | "100%"))
                {
                    return None;
                }
                let a = attr(g, "angle");
                let angle = if let Some(v) = a.strip_suffix("deg") {
                    v.parse::<f64>().ok()? * 10.
                } else if a.is_empty() {
                    0.
                } else {
                    a.parse().ok()?
                };
                if !angle.is_finite() {
                    return None;
                }
                CellFill::Linear {
                    start: attr(g, "start-color").into(),
                    end: attr(g, "end-color").into(),
                    angle: angle.round().rem_euclid(3600.) as u16,
                }
            }
            "bitmap"
                if matches!(get("repeat"), "" | "repeat")
                    && matches!(get("fill-image-ref-point"), "top-left" | "") =>
            {
                let image = *self.images.get(get("fill-image-name"))?;
                let key = attr(image, "href").trim_start_matches("./");
                if !key.starts_with("Pictures/") || !key.ends_with(".png") || key.contains("..") {
                    return None;
                }
                let png = if let Some(p) = self.cache.get(key) {
                    p.clone()
                } else {
                    let size = z.by_name(key).ok()?.size();
                    if size > 2 * 1024 * 1024 {
                        return None;
                    }

                    let data = bytes(z, key).ok()?;
                    if !sheet::valid_tile(&data) {
                        return None;
                    }
                    let p = Arc::new(glib::base64_encode(&data).to_string());
                    self.cache.insert(key.into(), p.clone());
                    p
                };
                self.budget = self.budget.checked_sub(png.len())?;
                CellFill::Tile {
                    png,
                    w: unit(get("fill-image-width")),
                    h: unit(get("fill-image-height")),
                }
            }
            _ => return None,
        };
        fill.valid().then_some(fill)
    }
}

pub(super) fn definitions(
    o: &Obj,
    id: &str,
    z: &mut Archive,
    manifest: &mut String,
    styles: &mut String,
) -> Res<()> {
    for m in &o.sheet.metrics {
        let name = format!("Fill{id}x{}_{}", m.row, m.col);
        match &m.fill {
            Some(CellFill::Linear { start, end, angle }) => {
                *styles += &format!(
                    r#"<draw:gradient draw:name="{name}" draw:style="linear" draw:start-color="{}" draw:end-color="{}" draw:start-intensity="100%" draw:end-intensity="100%" draw:angle="{angle}" draw:border="0%"/>"#,
                    esc(start),
                    esc(end)
                );
            }
            Some(CellFill::Tile { png, .. }) => {
                let path = format!("Pictures/{name}.png");
                put(z, &path, glib::base64_decode(png.as_str()))?;
                *manifest += &format!(
                    r#"<manifest:file-entry manifest:full-path="{path}" manifest:media-type="image/png"/>"#
                );
                *styles += &format!(
                    r#"<draw:fill-image draw:name="{name}" xlink:href="{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>"#
                );
            }
            _ => (),
        }
    }
    Ok(())
}

pub(super) fn properties(fill: &CellFill, name: &str) -> String {
    let attrs = match fill {
        // table-cell-properties already carries fo:background-color="transparent".
        CellFill::Clear => return String::new(),
        CellFill::Linear { .. } => {
            format!(r#"draw:fill="gradient" draw:fill-gradient-name="{name}""#)
        }
        CellFill::Tile { w, h, .. } => format!(
            r#"draw:fill="bitmap" draw:fill-image-name="{name}" draw:fill-image-width="{}pt" draw:fill-image-height="{}pt" style:repeat="repeat" draw:fill-image-ref-point="top-left" draw:fill-image-ref-point-x="0%" draw:fill-image-ref-point-y="0%""#,
            w * 0.75,
            h * 0.75
        ),
    };
    format!(
        r#"<loext:graphic-properties xmlns:loext="urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0" {attrs}/>"#
    )
}

#[test]
fn painted_cells_survive_odp() {
    use sheet::{CellFill, CellMetrics};
    let mut d = Deck::default();
    let mut obj = Obj::new("table", 12., 12., 250., 110.);
    sheet::set(&mut obj, vec![vec!["A".into(), "B".into(), "C".into()]]).unwrap();
    let data = glib::base64_encode(&glib::base64_decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
    ));
    let fills = [
        CellFill::Linear {
            start: "#123456".into(),
            end: "#abcdef".into(),
            angle: 600,
        },
        CellFill::Tile {
            png: Arc::new(data.into()),
            w: 40.,
            h: 50.,
        },
        CellFill::Clear,
    ];
    for (col, fill) in fills.iter().enumerate() {
        obj.sheet.metrics.push(CellMetrics {
            row: 0,
            col,
            fill: Some(fill.clone()),
            padding: [None; 4],
            widths: [None; 4],
        });
    }
    obj.sheet.odp_grid_width = Some(250.03);
    d.slides[0].objects = vec![obj];
    assert!(properties(&CellFill::Clear, "clear").is_empty());
    let path = super::exchange::dir().join("fills.odp");
    write(&d, &path, true).unwrap();
    let copy = read(&path).unwrap();
    let table = &copy.slides[0].objects[0].sheet;
    assert_eq!(
        table
            .metrics
            .iter()
            .filter_map(|m| m.fill.clone())
            .collect::<Vec<_>>(),
        fills
    );
    assert!((table.odp_grid_width.unwrap() - 250.03).abs() < 1e-6);
}
