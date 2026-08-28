use super::*;
use serde::{Deserialize, Serialize};
pub const LIMIT: &str = "Máximo 80 filas y 32 columnas";
pub type Rows = Vec<Vec<String>>;
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Style {
    pub heights: Vec<f64>,
    pub widths: Vec<f64>,
    pub vertical: Vec<(usize, usize, usize)>,
    pub edges: Vec<(usize, usize, [String; 4])>,
    pub series: Vec<String>,
    pub legend: bool,
    pub axes: bool,
    pub unit: String,
    pub stacked: bool,
    pub hide_labels: bool,
}
impl Style {
    pub fn valid(&self) -> bool {
        self.widths
            .iter()
            .chain(&self.heights)
            .all(|v| (0.000001..=1e10).contains(v))
            && self
                .vertical
                .iter()
                .all(|&(r, k, h)| r < 80 && k < 32 && (1..=80).contains(&h))
    }
}
pub fn supported(o: &Obj) -> bool {
    matches!(o.kind.as_str(), "table" | "column" | "plot" | "bar" | "pie")
}
pub fn check(text: &str) -> Res<()> {
    if text.split('\n').count() > 80 || text.split('\n').any(|l| l.split('\t').count() > 32) {
        return Err(tr(LIMIT).into());
    }
    Ok(())
}
fn rectangular(mut rows: Rows) -> Rows {
    let n = rows.iter().map(Vec::len).max().unwrap_or(1);
    for row in &mut rows {
        row.resize(n, String::new())
    }
    rows
}
pub fn set(o: &mut Obj, rows: Rows) -> Res<()> {
    let rows = rectangular(rows);
    let h = rows.len();
    let w = rows[0].len();
    if h > 80 || w > 32 {
        return Err(tr(LIMIT).into());
    }
    if o.kind == "pie" && w > 2 {
        return Err(tr("El gráfico circular admite una serie").into());
    }
    o.text = rows
        .iter()
        .map(|r| r.join("\t"))
        .collect::<Vec<_>>()
        .join("\n");
    o.sheet.heights.truncate(h);
    o.sheet.widths.truncate(w);
    o.sheet.series.truncate(w.saturating_sub(1));
    o.cells.retain_mut(|(r, k, n, _)| {
        *n = (*n).min(w.saturating_sub(*k));
        *r < h && *n > 0
    });
    o.sheet.vertical.retain_mut(|(r, k, n)| {
        *n = (*n).min(h.saturating_sub(*r));
        *k < w && *n > 1
    });
    o.sheet.edges.retain(|(r, k, _)| *r < h && *k < w);
    Ok(())
}
pub fn resize(o: &mut Obj, key: &str) -> Res<()> {
    let mut rows = rectangular(o.rows());
    let n = rows[0].len();
    let table = o.kind == "table";
    match key {
        "+ Fila" => {
            let mut line = vec![if table { String::new() } else { "0".into() }; n];
            if !table {
                line[0] = "X".into()
            }
            rows.push(line)
        }
        "− Fila" if rows.len() > 1 => {
            rows.pop();
        }
        "+ Columna" => {
            for line in &mut rows {
                line.push(if table { String::new() } else { "0".into() })
            }
        }
        "− Columna" if n > if table { 1 } else { 2 } => {
            for line in &mut rows {
                line.pop();
            }
        }
        _ => return Ok(()),
    }
    set(o, rows)
}
fn tsv(s: &str) -> Rows {
    let clean = s.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows = vec![];
    let mut line = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = clean
        .strip_suffix('\n')
        .unwrap_or(&clean)
        .chars()
        .peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"')
            }
            '"' if field.is_empty() || quoted => quoted = !quoted,
            '\t' | '\n' if quoted => field.push(' '),
            '\t' | '\n' => {
                line.push(std::mem::take(&mut field));
                if ch == '\n' {
                    rows.push(std::mem::take(&mut line))
                }
            }
            _ => field.push(ch),
        }
    }
    line.push(field);
    rows.push(line);
    rows
}
fn paste(o: &mut Obj, r: usize, k: usize, s: &str) -> Res<()> {
    let mut v = tsv(s);
    let chart = o.kind != "table";
    let header = chart
        && r == 0
        && k == 0
        && v.len() > 1
        && v[0].len() > 1
        && v[0][1..].iter().all(|a| number(a).is_none());
    let names = if header {
        Some(v.remove(0)[1..].to_vec())
    } else {
        None
    };
    let w = k + v.iter().map(Vec::len).max().unwrap_or(1);
    let h = r + v.len();
    if h > 80 || w > 32 {
        return Err(tr(LIMIT).into());
    }
    let mut rows = if chart && r == 0 && k == 0 && w >= 2 && h > 1 {
        vec![]
    } else {
        o.rows()
    };
    rows.resize_with(h.max(rows.len()), Vec::new);
    for row in &mut rows {
        row.resize_with(w.max(row.len()), || {
            if chart { "0".into() } else { String::new() }
        })
    }
    for (i, line) in v.into_iter().enumerate() {
        for (j, value) in line.into_iter().enumerate() {
            rows[r + i][k + j] = value
        }
    }
    set(o, rows)?;
    if let Some(names) = names {
        o.sheet.series = names;
        o.sheet.legend = true
    }
    Ok(())
}
pub fn lengths(v: &[f64], n: usize, total: f64) -> Vec<f64> {
    let mut sizes = v.to_vec();
    sizes.resize(n, 1.);
    let sum = sizes.iter().sum::<f64>();
    for x in &mut sizes {
        *x = total * (*x / sum)
    }
    sizes
}
pub struct CellBox {
    pub r: usize,
    pub k: usize,
    pub h: usize,
    pub w: usize,
    pub xywh: [f64; 4],
    pub bg: String,
    pub edges: Option<[String; 4]>,
}
impl CellBox {
    pub fn contains(&self, r: usize, k: usize) -> bool {
        (self.r..self.r + self.h).contains(&r) && (self.k..self.k + self.w).contains(&k)
    }
    pub fn content(&self, rows: &Rows) -> String {
        rows.iter()
            .skip(self.r)
            .take(self.h)
            .flat_map(|row| row.iter().skip(self.k).take(self.w))
            .filter(|v| !v.trim().is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }
}
pub fn boxes(o: &Obj, rows: &Rows) -> Vec<CellBox> {
    let n = rows.len();
    let m = rows.iter().map(Vec::len).max().unwrap_or(1);
    let ws = lengths(&o.sheet.widths, m, o.w);
    let hs = lengths(&o.sheet.heights, n, o.h);
    let mut seen = vec![vec![false; m]; n];
    let mut cells = vec![];
    for r in 0..n {
        for k in 0..m {
            if seen[r][k] {
                continue;
            }
            let info = o.cells.iter().find(|v| v.0 == r && v.1 == k);
            let w = info.map_or(1, |v| v.2.clamp(1, m - k));
            let h = o
                .sheet
                .vertical
                .iter()
                .find(|v| v.0 == r && v.1 == k)
                .map_or(1, |v| v.2.clamp(1, n - r));
            for line in &mut seen[r..r + h] {
                line[k..k + w].fill(true)
            }
            let bg = info.map(|v| v.3.clone()).unwrap_or_default();
            let edges = o
                .sheet
                .edges
                .iter()
                .find(|v| v.0 == r && v.1 == k)
                .map(|v| v.2.clone());
            cells.push(CellBox {
                r,
                k,
                h,
                w,
                xywh: [
                    ws[..k].iter().sum(),
                    hs[..r].iter().sum(),
                    ws[k..k + w].iter().sum(),
                    hs[r..r + h].iter().sum(),
                ],
                bg,
                edges,
            })
        }
    }
    cells
}
fn number(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}
pub struct Chart {
    pub names: Vec<String>,
    pub categories: Vec<String>,
    pub values: Vec<Vec<f64>>,
}
pub fn chart(o: &Obj) -> Option<Chart> {
    if !supported(o) || o.kind == "table" {
        return None;
    }
    let rows = o.rows();
    let n = rows[0].len().checked_sub(1)?;
    if n == 0 || o.kind == "pie" && n > 1 {
        return None;
    }
    let mut values = vec![];
    let mut categories = vec![];
    for row in rows {
        if row.len() != n + 1 {
            return None;
        }
        let nums = row[1..]
            .iter()
            .map(|v| number(v))
            .collect::<Option<Vec<_>>>()?;
        if nums
            .iter()
            .any(|v| v.abs() > 1e100 || o.kind == "pie" && *v < 0.)
        {
            return None;
        }
        categories.push(row[0].clone());
        values.push(nums)
    }
    let names = (0..n).map(|j| series_name(o, j)).collect();
    Some(Chart {
        names,
        categories,
        values,
    })
}
fn series_name(o: &Obj, j: usize) -> String {
    o.sheet
        .series
        .get(j)
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("{} {}", tr("Serie"), j + 1))
}

fn on_paste(entry: &gtk::Entry, f: impl Fn(&str) + 'static) {
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let f = Rc::new(f);
    key.connect_key_pressed(move |ctrl, k, _, mods| {
        if k == gdk::Key::v && mods.contains(gdk::ModifierType::CONTROL_MASK) {
            let w = ctrl.widget().unwrap();
            let f = f.clone();
            gtk::prelude::WidgetExt::clipboard(&w).read_text_async(
                gio::Cancellable::NONE,
                move |res| {
                    if let Ok(Some(t)) = res
                        && w.is_mapped()
                    {
                        if t.contains(['\t', '\n']) {
                            f(&t)
                        } else if let Ok(e) = w.downcast::<gtk::Entry>() {
                            e.delete_selection();
                            let mut pos = e.position();
                            e.insert_text(&t, &mut pos);
                            e.set_position(pos)
                        }
                    }
                },
            );
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    entry.add_controller(key)
}
pub fn paste_selected(u: &Rc<Ui>, cb: &gdk::Clipboard) -> bool {
    let Some((j, o)) = tools::selected(u) else {
        return false;
    };
    if !supported(&o)
        || !cb.formats().contain_mime_type("text/plain")
            && !cb.formats().contain_mime_type("text/plain;charset=utf-8")
    {
        return false;
    }
    let index = u.index.get();
    let weak = Rc::downgrade(u);
    cb.read_text_async(gio::Cancellable::NONE, move |v| {
        if let Ok(Some(text)) = v
            && let Some(u) = weak.upgrade()
            && u.index.get() == index
            && u.deck.borrow().slides[index].objects.get(j) == Some(&o)
        {
            if !text.contains(['\t', '\n']) {
                u.insert(Obj::text(&text, 120., 120., 600., 240., 32., false));
                return;
            }
            let mut obj = o;
            if let Err(e) = paste(&mut obj, 0, 0, &text) {
                u.error(&e);
                return;
            }
            if obj.kind != "table" && chart(&obj).is_none() {
                u.error(tr("Datos no válidos"));
                return;
            }
            u.change(|d, i| d.slides[i].objects[j] = obj)
        }
    });
    true
}
pub fn direct(u: &Rc<Ui>, j: usize, x: f64, y: f64, a: f64, b: f64) {
    let o = u.deck.borrow().slides[u.index.get()].objects[j].clone();
    let (cx, cy) = o.center();
    let (dx, dy) = geometry::turn(a - cx, b - cy, -o.angle);
    let (px, py) = (dx + o.w / 2., dy + o.h / 2.);
    let rows = o.rows();
    let Some(cell) = boxes(&o, &rows).into_iter().find(|v| {
        let [l, t, w, h] = v.xywh;
        px >= l && px <= l + w && py >= t && py <= t + h
    }) else {
        return;
    };
    let (r, k) = (cell.r, cell.k);
    let pop = gtk::Popover::new();
    pop.set_parent(&u.canvas);
    pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let body = Row::new(Horizontal, 5);
    let field = gtk::Entry::builder()
        .text(rows[r].get(k).cloned().unwrap_or_default())
        .width_chars(22)
        .build();
    body.append(&field);
    let save = Rc::new({
        let weak = Rc::downgrade(u);
        let pop = pop.downgrade();
        move |t: &str, style: bool| {
            let (Some(u), Some(pop)) = (weak.upgrade(), pop.upgrade()) else {
                return;
            };
            let mut obj = o.clone();
            if let Err(e) = paste(&mut obj, r, k, t) {
                u.error(&e);
                return;
            }
            pop.popdown();
            u.change(|d, i| d.slides[i].objects[j] = obj);
            if style {
                properties(&u, j, r, k)
            }
        }
    });
    for (sym, tip, style) in [
        ("emblem-ok-symbolic", "Aplicar", false),
        ("preferences-system-symbolic", "Celda", true),
    ] {
        let save = save.clone();
        let field = field.clone();
        body.append(&icon(u, sym, tip, move |_| save(&field.text(), style)))
    }
    let action = save.clone();
    field.connect_activate(move |e| action(&e.text(), false));
    on_paste(&field, move |t| save(t, false));
    pop.set_child(Some(&body));
    pop.connect_closed(|p| p.unparent());
    pop.popup();
    field.grab_focus();
    field.select_region(0, -1)
}
