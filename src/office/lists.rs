use super::*;

pub(super) fn paragraph(p: N, lists: &HashMap<&str, N>) -> Para {
    let Some(item) = p.parent_element().filter(|n| n.has_tag_name("list-item")) else {
        return Para::default();
    };
    let mut stack = item.ancestors().filter(|n| n.has_tag_name("list"));
    let Some(list) = stack.next() else {
        return Para::default();
    };
    let level = stack.clone().take(8).count();
    if p.prev_sibling_element().is_some() {
        return Para { list: 0, level };
    }
    let style = std::iter::once(list)
        .chain(stack)
        .find_map(|n| lists.get(attr(n, "style-name")));
    let kind = style
        .and_then(|s| {
            s.children()
                .find(|v| attr(*v, "level").parse::<usize>().ok() == Some(level + 1))
        })
        .map_or(1, |rule| {
            if rule.has_tag_name("list-level-style-number") {
                2
            } else {
                1
            }
        });
    Para { list: kind, level }
}

// Paragraphs with one text span can override the frame font independently.
pub(super) fn read_fonts(frame: N, styles: &HashMap<&str, N>, o: &mut Obj) {
    let mut start = 0;
    for (p, line) in frame
        .descendants()
        .filter(|v| v.has_tag_name("p") || v.has_tag_name("h"))
        .zip(o.text.split('\n'))
    {
        let end = start + line.chars().count();
        if end > start
            && let Some(span) = p
                .first_element_child()
                .filter(|v| v.has_tag_name("span") && v.next_sibling_element().is_none())
            && !p
                .children()
                .any(|n| n.is_text() && !n.text().unwrap_or("").is_empty())
            && let Some(def) = styles
                .get(attr(span, "style-name"))
                .and_then(|s| find(*s, "text-properties"))
        {
            let font = [attr(def, "font-family"), attr(def, "font-name")]
                .into_iter()
                .find(|f| !f.is_empty())
                .map(|f| f.trim_matches(['\'', '"']))
                .filter(|f| *f != o.font)
                .map(str::to_owned);
            let size = unit(attr(def, "font-size"));
            let ink = attr(def, "color");
            let flag = |name: &str, value: &str, base: bool| {
                let raw = attr(def, name);
                (!raw.is_empty() && (raw == value) != base).then_some(raw == value)
            };
            let style = Style {
                font,
                size: ((4.0..=1000.).contains(&size) && (size - o.size).abs() > 0.001)
                    .then_some(size),
                ink: (!ink.is_empty() && ink != o.ink).then(|| ink.to_owned()),
                italic: flag("font-style", "italic", o.italic),
                bold: flag("font-weight", "bold", o.bold),
                ..Default::default()
            };
            if style != Style::default() {
                o.runs.push(Run { start, end, style });
            }
        }
        start = end + 1;
    }
}
pub(super) fn write(o: &Obj, id: &str, styles: &mut String, d: &Deck) -> String {
    let mut out = String::new();
    let mut stack = Vec::new();
    let mut start = 0;
    let chars: Vec<_> = o.text.chars().collect();
    let mut defined = [false; 3];
    for (i, line) in o.text.split('\n').enumerate() {
        let para = o.para(i);
        let kind = para.list.min(2);
        let depth = if kind == 0 { 0 } else { para.level.min(8) + 1 };
        while stack.len() > depth
            || (depth > 0 && stack.len() == depth && stack.last() != Some(&kind))
        {
            out += "</text:list-item></text:list>";
            stack.pop();
        }
        if depth > 0 {
            let name = format!("List{id}_{kind}");
            if !defined[kind] {
                defined[kind] = true;
                *styles += &format!(r#"<text:list-style style:name="{name}">"#);
                for level in 1..=9 {
                    let mark = ["•", "◦", "▪"][(level - 1) % 3];
                    let (tag, props) = if kind == 2 {
                        (
                            "number",
                            r#"style:num-format="1" style:num-suffix=".""#.to_string(),
                        )
                    } else {
                        ("bullet", format!(r#"text:bullet-char="{mark}""#))
                    };
                    *styles += &format!(
                        r#"<text:list-level-style-{tag} text:level="{level}" {props}><style:list-level-properties text:space-before="{}pt" text:min-label-width="27pt"/><style:text-properties fo:font-family="Arial" fo:font-size="100%"/></text:list-level-style-{tag}>"#,
                        (level - 1) * 27
                    );
                }
                *styles += "</text:list-style>";
            }
            if stack.len() == depth {
                out += "</text:list-item><text:list-item>";
            }
            while stack.len() < depth {
                out += &format!(r#"<text:list text:style-name="{name}"><text:list-item>"#);
                stack.push(kind);
            }
        }
        let end = start + line.chars().count();
        out += "<text:p>";
        for (a, b, style) in o.segments(start, end) {
            let mut key = format!("t{id}");
            if style != Style::default() {
                key = format!("t{id}_{a}");
                let family = esc(style.font.as_deref().unwrap_or(if o.font.is_empty() {
                    &d.font
                } else {
                    &o.font
                }));
                let size = style.size.unwrap_or(o.size) * 0.75;
                let weight = if style.bold.unwrap_or(o.bold) {
                    "bold"
                } else {
                    "normal"
                };
                let slant = if style.italic.unwrap_or(o.italic) {
                    "italic"
                } else {
                    "normal"
                };
                let ink = hex(d, style.ink.as_deref().unwrap_or(&o.ink));
                *styles += &format!(
                    r##"<style:style style:name="{key}" style:family="text"><style:text-properties fo:font-family="{family}" fo:font-size="{size}pt" fo:font-weight="{weight}" fo:font-style="{slant}" fo:color="#{ink}"/></style:style>"##
                );
            }
            out += &format!(
                r#"<text:span text:style-name="{key}">{}</text:span>"#,
                od_inline(&chars[a..b].iter().collect::<String>())
            );
        }
        out += "</text:p>";
        start = end + 1;
    }
    for _ in stack {
        out += "</text:list-item></text:list>";
    }
    out
}

#[test]
fn mixed_levels_roundtrip() {
    let mut o = Obj::default();
    o.text = "Intro\nOne\nChild\nTwo\nEnd".into();
    o.paras = [(0, 0), (2, 0), (1, 1), (2, 0), (0, 0)]
        .map(|(list, level)| Para { list, level })
        .to_vec();
    let mut styles = String::new();
    let body = write(&o, "A", &mut styles, &Deck::default());
    let xml = format!(r#"<doc {NS}>{styles}<box>{body}</box></doc>"#);
    let doc = parse(&xml).unwrap();
    let lists = doc
        .descendants()
        .filter(|n| n.has_tag_name("list-style"))
        .map(|n| (attr(n, "name"), n))
        .collect();
    let mut paras = vec![];
    assert_eq!(
        od_paragraphs(find(doc.root(), "box").unwrap(), &lists, &mut paras).unwrap(),
        o.text
    );
    assert_eq!(paras, o.paras);
}

#[test]
fn second_item_preserves_its_font_and_unicode_range() {
    let doc=parse(r#"<doc><style name="small"><text-properties font-name="Arial Black" font-size="16pt"/></style><box><p>Árbol</p><p><span style-name="small">Dos</span></p></box></doc>"#).unwrap();
    let styles = HashMap::from([("small", find(doc.root(), "style").unwrap())]);
    let mut obj = Obj::default();
    obj.text = "Árbol\nDos".into();
    obj.size = 42.;
    read_fonts(find(doc.root(), "box").unwrap(), &styles, &mut obj);
    assert_eq!((obj.runs[0].start, obj.runs[0].end), (6, 9));
    let mut xml = String::new();
    let body = write(&obj, "A", &mut xml, &Deck::default());
    assert!(body.contains(">Dos</text:span>"));
    assert!(xml.contains("Arial Black") && xml.contains("16pt"));
}
