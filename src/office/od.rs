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
