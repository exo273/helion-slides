use super::*;
pub(super) fn table(d: &Deck, o: &Obj, id: &str, styles: &mut String) -> String {
    let rows = o.rows();
    let n = rows.iter().map(Vec::len).max().unwrap_or(1);
    let boxes = sheet::boxes(o, &rows);
    let mut body = String::from("<table:table>");
    for (k, w) in sheet::lengths(&o.sheet.widths, n, o.w).iter().enumerate() {
        *styles += &format!(
            r#"<style:style style:name="{id}c{k}" style:family="table-column"><style:table-column-properties style:column-width="{}pt"/></style:style>"#,
            w * 0.75
        );
        body += &format!(r#"<table:table-column table:style-name="{id}c{k}"/>"#);
    }
    for (r, h) in sheet::lengths(&o.sheet.heights, rows.len(), o.h)
        .iter()
        .enumerate()
    {
        *styles += &format!(
            r#"<style:style style:name="{id}r{r}" style:family="table-row"><style:table-row-properties style:row-height="{}pt"/></style:style>"#,
            h * 0.75
        );
        body += &format!(r#"<table:table-row table:style-name="{id}r{r}">"#);
        for k in 0..n {
            let Some(c) = boxes.iter().find(|v| v.r == r && v.k == k) else {
                body += "<table:covered-table-cell/>";
                continue;
            };
            let bg = if !c.bg.is_empty() {
                &c.bg
            } else if r == 0 {
                "accent"
            } else {
                "paper"
            };
            let ink = if r == 0 { "paper" } else { &o.ink };
            let prefix = if c.edges.is_none() {
                "MeridianGrid"
            } else {
                "Cell"
            };
            let key = format!("{prefix}{id}x{r}_{k}");
            let mut border = String::new();
            for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                let v = c.edges.as_ref().map_or(
                    if o.border.is_empty() {
                        "ink"
                    } else {
                        &o.border
                    },
                    |e| e[i].as_str(),
                );
                let line = if v.is_empty() {
                    "none".into()
                } else {
                    format!("0.75pt solid #{}", hex(d, v))
                };
                border += &format!(r#" fo:border-{side}="{line}""#)
            }
            *styles += &format!(
                r##"<style:style style:name="{key}" style:family="table-cell"><style:table-cell-properties fo:background-color="#{}" {border} draw:textarea-vertical-align="middle"/><style:text-properties fo:color="#{}" fo:font-size="{}pt"/></style:style>"##,
                hex(d, bg),
                hex(d, ink),
                o.size * 0.75
            );
            *styles += &format!(
                r##"<style:style style:family="text" style:name="ink{key}"><style:text-properties fo:color="#{}" fo:font-size="{}pt"/></style:style>"##,
                hex(d, ink),
                o.size * 0.75
            );
            body += &format!(
                r#"<table:table-cell table:style-name="{key}" table:number-columns-spanned="{}" table:number-rows-spanned="{}">{}</table:table-cell>"#,
                c.w,
                c.h,
                format!(
                    r#"<text:p><text:span text:style-name="ink{key}">{}</text:span></text:p>"#,
                    esc(&c.content(&rows))
                )
            );
        }
        body += "</table:table-row>";
    }
    body + "</table:table>"
}
fn col(mut k: usize) -> String {
    let mut text = String::new();
    while k > 0 {
        k -= 1;
        text.insert(0, (b'A' + (k % 26) as u8) as char);
        k /= 26;
    }
    text
}
pub(super) fn chart(
    z: &mut Archive,
    manifest: &mut String,
    id: &str,
    o: &Obj,
    d: &Deck,
    data: sheet::Chart,
) -> Res<String> {
    let path = format!("Object_{id}");
    *manifest += &format!(
        r#"<manifest:file-entry manifest:full-path="{path}/" manifest:media-type="application/vnd.oasis.opendocument.chart"/><manifest:file-entry manifest:full-path="{path}/content.xml" manifest:media-type="text/xml"/>"#
    );
    let kind = match o.kind.as_str() {
        "pie" => "circle",
        "plot" => "line",
        _ => "bar",
    };
    let legend = if o.sheet.legend {
        r#"<chart:legend chart:style-name="clear" chart:legend-position="bottom"/>"#
    } else {
        ""
    };
    let last = data.categories.len() + 1;
    let mut series = String::new();
    let mut table = String::from(
        r#"<table:table table:name="local-table"><table:table-header-columns><table:table-column/></table:table-header-columns><table:table-columns>"#,
    );
    table += &"<table:table-column/>".repeat(data.names.len());
    table += "</table:table-columns><table:table-header-rows><table:table-row><table:table-cell/>";
    for (j, name) in data.names.iter().enumerate() {
        let c = col(j + 2);
        series += &format!(
            r#"<chart:series chart:class="chart:{kind}" chart:style-name="series{j}" chart:values-cell-range-address="local-table.{c}2:.{c}{last}" chart:label-cell-address="local-table.{c}1"/>"#
        );
        table += &format!(
            r#"<table:table-cell office:value-type="string">{}</table:table-cell>"#,
            odtext(name)
        );
    }
    table += "</table:table-row></table:table-header-rows><table:table-rows>";
    for (label, row) in data.categories.iter().zip(&data.values) {
        table += &format!(
            r#"<table:table-row><table:table-cell office:value-type="string">{}</table:table-cell>"#,
            odtext(label)
        );
        for v in row {
            table += &format!(
                r#"<table:table-cell office:value-type="float" office:value="{v}"><text:p>{v}</text:p></table:table-cell>"#
            );
        }
        table += "</table:table-row>";
    }
    table += "</table:table-rows></table:table>";
    let (w, h) = (o.w * 0.75, o.h * 0.75);
    let (vertical, stack, axes, labels) = (
        o.kind == "bar",
        o.sheet.stacked,
        o.sheet.axes && kind != "circle",
        if o.sheet.hide_labels { "none" } else { "value" },
    );
    let mut series_styles = String::new();
    for j in 0..data.names.len().max(if kind == "circle" {
        data.categories.len()
    } else {
        0
    }) {
        let color = hex(d, render::series_color(j));
        let stroke = if kind == "line" { "solid" } else { "none" };
        series_styles += &format!(
            r##"<style:style style:name="series{j}" style:family="chart" style:data-style-name="unit"><style:chart-properties chart:data-label-number="{labels}" chart:link-data-style-to-source="false"/><style:graphic-properties draw:stroke="{stroke}" svg:stroke-width="1.5pt" svg:stroke-color="#{color}" draw:fill="solid" draw:fill-color="#{color}"/></style:style>"##
        );
    }
    if kind == "circle" {
        let points = (0..data.categories.len())
            .map(|i| format!(r#"<chart:data-point chart:style-name="series{i}"/>"#))
            .collect::<String>();
        series = series.replace("/>", &format!(">{points}</chart:series>"));
    }
    let unit = esc(&o.sheet.unit);
    put(
        z,
        &format!("{path}/content.xml"),
        format!(
            r#"<office:document-content {NS}><office:automatic-styles>
 <style:style style:name="plot" style:family="chart"><style:chart-properties chart:vertical="{vertical}" chart:stacked="{stack}" chart:series-source="columns"/></style:style>
 <style:style style:name="axis" style:family="chart"><style:chart-properties chart:visible="{axes}" chart:display-label="{axes}"/></style:style>
 <number:number-style style:name="unit"><number:number number:min-integer-digits="1"/><number:text>{unit}</number:text></number:number-style>
 <style:style style:name="clear" style:family="chart"><style:graphic-properties draw:stroke="none" draw:fill="none"/></style:style>
 {series_styles}
 </office:automatic-styles><office:body><office:chart><chart:chart chart:style-name="clear" chart:class="chart:{kind}" svg:width="{w}pt" svg:height="{h}pt" xlink:href="." xlink:type="simple">{legend}<chart:plot-area chart:style-name="plot" chart:data-source-has-labels="both"><chart:axis chart:dimension="x" chart:name="primary-x" chart:style-name="axis"><chart:categories table:cell-range-address="local-table.A2:.A{last}"/></chart:axis><chart:axis chart:dimension="y" chart:name="primary-y" chart:style-name="axis"/>{series}<chart:wall chart:style-name="clear"/></chart:plot-area>{table}</chart:chart></office:chart></office:body></office:document-content>"#
        ),
    )?;
    Ok(format!(
        r#"<draw:object xlink:href="./{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>"#
    ))
}
fn prop<'a>(n: N<'a>, styles: &HashMap<&str, N<'a>>, key: &str, field: &str) -> &'a str {
    styles
        .get(attr(n, "style-name"))
        .and_then(|s| find(*s, key))
        .map_or("", |v| attr(v, field))
}
fn count(n: N, k: &str) -> usize {
    (num(n, k) as usize).max(1)
}
