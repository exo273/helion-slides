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

pub(super) fn write(o: &Obj, id: &str, styles: &mut String) -> String {
    let mut out = String::new();
    let mut stack = Vec::new();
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
                        r#"<text:list-level-style-{tag} text:level="{level}" {props}><style:list-level-properties text:space-before="{}pt" text:min-label-width="20pt"/></text:list-level-style-{tag}>"#,
                        (level - 1) * 20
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
        out += &format!(
            r#"<text:p><text:span text:style-name="t{id}">{}</text:span></text:p>"#,
            od_inline(line)
        );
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
    let body = write(&o, "A", &mut styles);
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
