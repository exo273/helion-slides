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
