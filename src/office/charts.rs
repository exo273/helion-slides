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
