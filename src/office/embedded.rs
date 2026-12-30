use super::*;

const MATH: &str = "http://www.w3.org/1998/Math/MathML";
const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";

// Only reconstruct plain Writer paragraphs and linear MathML. Never retain scripts,
// foreign XML, object paths or active links from the embedded package.
pub(super) fn read(xml: &str, o: &mut Obj) -> Option<()> {
    let doc = Document::parse(xml).ok()?;
    let root = doc.root_element();
    let (text, kind) = if root.has_tag_name((MATH, "math")) {
        let mut value = String::new();
        for n in root.descendants().filter(Node::is_element) {
            if n.tag_name().namespace() != Some(MATH) {
                return None;
            }
            match n.tag_name().name() {
                "math" | "semantics" | "mrow" | "annotation" => (),
                "mi" | "mn" | "mo" => value.push_str(n.text()?),
                _ => return None,
            }
        }
        if !linear(&value) {
            return None;
        }
        (value, "formula")
    } else {
        let body = root.children().find(|n| n.has_tag_name((OFFICE, "body")))?;
        let text = body.children().find(|n| n.has_tag_name((OFFICE, "text")))?;
        if text.descendants().any(|n| {
            matches!(
                n.tag_name().name(),
                "table" | "frame" | "tracked-changes" | "section"
            )
        }) {
            return None;
        }
        (
            od_paragraphs(text, &HashMap::new(), &mut Vec::new()).ok()?,
            "text",
        )
    };
    if text.is_empty() || text.len() > 100_000 {
        return None;
    }
    o.kind = "text".into();
    o.size = (o.h * 0.65).clamp(6., 24.);
    o.odp_embedded = Some(kind.into());
    o.text = text;
    Some(())
}

fn linear(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || "+-=×÷".contains(c))
}

pub(super) fn write(
    z: &mut Archive,
    manifest: &mut String,
    id: &str,
    o: &Obj,
) -> Res<Option<String>> {
    if o.kind != "text" {
        return Ok(None);
    }
    let (kind, xml) = match o.odp_embedded.as_deref() {
        Some("text") => (
            "text",
            format!(
                r#"<office:document-content xmlns:office="{OFFICE}" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3"><office:body><office:text>{}</office:text></office:body></office:document-content>"#,
                odtext(&o.text)
            ),
        ),
        Some("formula") if linear(&o.text) => {
            let mut tokens = String::new();
            let mut prev = "";
            for c in o.text.chars() {
                let tag = if c.is_alphabetic() {
                    "mi"
                } else if c.is_numeric() {
                    "mn"
                } else {
                    "mo"
                };
                if tag != prev || tag == "mo" {
                    if !prev.is_empty() {
                        tokens += &format!("</{prev}>");
                    }
                    tokens += &format!("<{tag}>");
                    prev = tag;
                }
                tokens.push(c);
            }
            tokens += &format!("</{prev}>");
            (
                "formula",
                format!(
                    r#"<math xmlns="{MATH}" display="block"><semantics><mrow>{tokens}</mrow></semantics></math>"#
                ),
            )
        }
        _ => return Ok(None),
    };
    let path = format!("Embedded{id}");
    put(z, &format!("{path}/content.xml"), xml)?;
    *manifest += &format!(
        r#"<manifest:file-entry manifest:full-path="{path}/" manifest:media-type="application/vnd.oasis.opendocument.{kind}"/><manifest:file-entry manifest:full-path="{path}/content.xml" manifest:media-type="text/xml"/>"#
    );
    Ok(Some(format!(
        r#"<draw:object xlink:href="./{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>"#
    )))
}

#[test]
fn editable_objects() {
    let mut d = Deck::default();
    let mut o = Obj::new("text", 12., 14., 230., 80.);
    o.odp_embedded = Some("formula".into());
    o.text = "a=3".into();
    let mut t = o.clone();
    t.odp_embedded = Some("text".into());
    t.text = "A & B".into();
    d.slides[0].objects = vec![o, t];
    let path = std::env::temp_dir().join(format!("{}.odp", glib::uuid_string_random()));
    for expected in ["a=3", "b=27"] {
        super::write(&d, &path, true).unwrap();
        d = super::read(&path).unwrap();
        let objects = &mut d.slides[0].objects;
        assert_eq!(objects[0].text, expected);
        assert_eq!(objects[1].text, "A & B");
        objects[0].text = "b=27".into();
    }
    fs::remove_file(path).unwrap();
}
