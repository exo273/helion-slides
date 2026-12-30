use super::*;
// Rebuild standalone primitive drawings. Unsupported artwork keeps the PNG fallback.
pub(super) fn basic_svg(bytes: &[u8]) -> Option<Arc<[u8]>> {
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    let doc = Document::parse(std::str::from_utf8(bytes).ok()?).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return None;
    }
    let mut out = String::new();
    for node in root.descendants().filter(Node::is_element) {
        let tag = node.tag_name().name();
        if node != root
            && (node.parent() != Some(root)
                || !matches!(
                    tag,
                    "rect" | "circle" | "ellipse" | "path" | "line" | "polygon" | "polyline"
                ))
        {
            return None;
        }
        out += &format!("<{tag}");
        for a in node.attributes() {
            let key = a.name();
            let value = a.value();
            if a.namespace().is_some()
                || !matches!(
                    key,
                    "width"
                        | "version"
                        | "height"
                        | "viewBox"
                        | "x"
                        | "y"
                        | "cx"
                        | "cy"
                        | "rx"
                        | "ry"
                        | "r"
                        | "x1"
                        | "y1"
                        | "x2"
                        | "y2"
                        | "points"
                        | "d"
                        | "stroke"
                        | "stroke-width"
                        | "opacity"
                        | "fill"
                        | "style"
                        | "transform"
                )
                || value.to_ascii_lowercase().contains("url")
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" .,+-#%():;".contains(&b))
            {
                return None;
            }
            out += &format!(r#" {key}="{value}""#);
        }
        out += if node == root {
            r#" xmlns="http://www.w3.org/2000/svg">"#
        } else {
            "/>"
        };
    }
    out += "</svg>";
    Some(out.into_bytes().into())
}

#[test]
fn basic_vector_fallback() {
    assert!(basic_svg(br#"<svg><rect style="fill:none;stroke:rgb(0,0,0)"/></svg>"#).is_some());
    assert!(basic_svg(br#"<svg><image href="photo.png"/></svg>"#).is_none());
    assert!(basic_svg(br#"<svg><path fill="url(#pattern)"/></svg>"#).is_none());
}
