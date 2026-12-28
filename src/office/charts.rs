use super::*;
pub(super) const NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
type Series = Vec<(String, f64)>;

pub(super) fn series(o: &Obj) -> Option<Series> {
    if !matches!(o.kind.as_str(), "bar" | "column" | "plot" | "pie") {
        return None;
    }
    let mut points = vec![];
    for row in o.rows() {
        let value = row.get(1)?.replace(',', ".").parse::<f64>().ok()?;
        if !value.is_finite() || (o.kind == "pie" && value < 0.) {
            return None;
        }
        points.push((row[0].clone(), value));
    }
    (!points.is_empty()).then_some(points)
}

fn workbook(rows: &Series) -> Res<Vec<u8>> {
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    put(
        &mut z,
        "[Content_Types].xml",
        format!(
            r#"<Types xmlns="{TYPES}">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#
        ),
    )?;
    put(
        &mut z,
        "_rels/.rels",
        rels(relation(1, "officeDocument", "xl/workbook.xml")),
    )?;
    put(
        &mut z,
        "xl/_rels/workbook.xml.rels",
        rels(relation(1, "worksheet", "worksheets/sheet1.xml")),
    )?;
    put(
        &mut z,
        "xl/workbook.xml",
        format!(
            r#"<workbook xmlns="{SHEET}" xmlns:r="{REL}"><sheets><sheet name="Datos" sheetId="1" r:id="rId1"/></sheets></workbook>"#
        ),
    )?;
    let mut cells = String::from(
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Categoría</t></is></c><c r="B1" t="inlineStr"><is><t>Valor</t></is></c></row>"#,
    );
    for (i, (name, value)) in rows.iter().enumerate() {
        let n = i + 2;
        cells += &format!(
            r#"<row r="{n}"><c r="A{n}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c><c r="B{n}"><v>{value}</v></c></row>"#,
            esc(name)
        );
    }
    put(
        &mut z,
        "xl/worksheets/sheet1.xml",
        format!(r#"<worksheet xmlns="{SHEET}"><sheetData>{cells}</sheetData></worksheet>"#),
    )?;
    Ok(z.finish().map_err(msg)?.into_inner())
}

pub(super) fn write_chart(
    z: &mut Archive,
    d: &Deck,
    kind: &str,
    key: &str,
    rows: &Series,
) -> Res<()> {
    put(z, &format!("ppt/embeddings/{key}.xlsx"), workbook(rows)?)?;
    put(
        z,
        &format!("ppt/charts/_rels/{key}.xml.rels"),
        rels(relation(1, "package", &format!("../embeddings/{key}.xlsx"))),
    )?;
    let mut cats = String::new();
    let mut vals = String::new();
    let mut colors = String::new();
    for (i, (label, value)) in rows.iter().enumerate() {
        cats += &format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, esc(label));
        vals += &format!(r#"<c:pt idx="{i}"><c:v>{value}</c:v></c:pt>"#);
        if kind != "plot" {
            let color = fill(d, ["accent", "gold", "ink", "#649b99", "#a879ba"][i % 5]);
            colors += &format!(r#"<c:dPt><c:idx val="{i}"/><c:spPr>{color}</c:spPr></c:dPt>"#)
        }
    }
    let count = rows.len();
    let end = count + 1;
    let (tag, options) = match kind {
        "pie" => ("pieChart", ""),
        "plot" => ("lineChart", r#"<c:grouping val="standard"/>"#),
        "bar" => (
            "barChart",
            r#"<c:barDir val="bar"/><c:grouping val="clustered"/>"#,
        ),
        _ => (
            "barChart",
            r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
        ),
    };
    let (mut ids, mut axes) = ("", String::new());
    if kind != "pie" {
        ids = r#"<c:axId val="1"/><c:axId val="2"/>"#;
        let (cat, val) = if kind == "bar" {
            ("l", "b")
        } else {
            ("b", "l")
        };
        axes = format!(
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="{cat}"/><c:crossAx val="2"/></c:catAx>
<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="{val}"/><c:crossAx val="1"/></c:valAx>"#
        );
    }
    let line = if kind == "plot" {
        format!(
            r#"<c:spPr><a:ln w="28575">{}</a:ln></c:spPr>"#,
            fill(d, "accent")
        )
    } else {
        String::new()
    };
    let labels = if kind == "pie" {
        r#"<c:showCatName val="1"/>"#
    } else {
        ""
    };
    let chart = format!(
        r#"<c:chartSpace xmlns:c="{NS}" xmlns:r="{REL}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
<c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>
<c:{tag}>{options}<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Valor</c:v></c:tx>{line}{colors}
<c:cat><c:strRef><c:f>Datos!$A$2:$A${end}</c:f><c:strCache><c:ptCount val="{count}"/>{cats}</c:strCache></c:strRef></c:cat>
<c:val><c:numRef><c:f>Datos!$B$2:$B${end}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{count}"/>{vals}</c:numCache></c:numRef></c:val>
</c:ser><c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/>{labels}<c:showSerName val="0"/><c:showPercent val="0"/></c:dLbls>{ids}</c:{tag}>{axes}</c:plotArea></c:chart>
<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#
    );
    put(z, &format!("ppt/charts/{key}.xml"), chart)
}

pub(super) fn read_chart(src: &str, o: &mut Obj) -> Res<()> {
    let doc = parse(src)?;
    let err = || tr("Datos no válidos").to_owned();
    let mut series = doc.descendants().filter(|n| n.has_tag_name("ser"));
    let s = series.next().ok_or_else(err)?;
    let chart = s.parent().ok_or_else(err)?;
    if series.next().is_some() {
        return Err("PPTX · Solo se admiten gráficos de una serie".into());
    }
    o.kind = match chart.tag_name().name() {
        "lineChart" => "plot",
        "pieChart" => "pie",
        "barChart" if find(chart, "barDir").is_some_and(|v| attr(v, "val") == "bar") => "bar",
        "barChart" => "column",
        _ => return Err(err()),
    }
    .into();
    let points = |key: &str| {
        let mut map = std::collections::BTreeMap::new();
        if let Some(node) = find(s, key) {
            for pt in node.descendants().filter(|v| v.has_tag_name("pt")) {
                let i = attr(pt, "idx").parse::<usize>().map_err(msg)?;
                let v = find(pt, "v").and_then(|v| v.text()).unwrap_or("");
                map.insert(i, v.replace(['\t', '\n', '\r'], " "));
            }
        }
        Ok::<_, String>(map)
    };
    let names = points("cat")?;
    let values = points("val")?;
    if values.is_empty() || values.len() > 80 {
        return Err(err());
    }
    let mut lines = vec![];
    for (i, v) in values {
        if !v.parse::<f64>().is_ok_and(f64::is_finite) {
            return Err(err());
        }
        let label = names
            .get(&i)
            .cloned()
            .unwrap_or_else(|| i.saturating_add(1).to_string());
        lines.push(format!("{label}\t{v}"));
    }
    o.text = lines.join("\n");
    o.size = 20.;
    Ok(())
}
