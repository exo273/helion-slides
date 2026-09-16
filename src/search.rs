use super::*;
#[derive(Clone, Copy)]
struct Hit {
    slide: usize,
    id: Option<usize>,
    start: usize,
    end: usize,
}
fn find(d: &Deck, q: &str, case: bool, notes: bool) -> Vec<Hit> {
    let mut hits = vec![];
    if q.is_empty() {
        return hits;
    }
    let query = if case {
        q.to_string()
    } else {
        q.to_lowercase()
    };
    for (slide, s) in d.slides.iter().enumerate() {
        let mut scan = |id, text: &str| {
            let mut map = Vec::new();
            let mut search = String::new();
            for (i, c) in text.chars().enumerate() {
                if case {
                    search.push(c)
                } else {
                    search.extend(c.to_lowercase())
                }
                map.resize(search.len(), i);
            }
            for (start, v) in search.match_indices(&query) {
                hits.push(Hit {
                    slide,
                    id,
                    start: map[start],
                    end: map[start + v.len() - 1] + 1,
                })
            }
        };
        for (j, o) in s.objects.iter().enumerate() {
            if !o.locked
                && matches!(
                    o.kind.as_str(),
                    "text" | "rect" | "ellipse" | "bubble" | "arrow" | "polygon" | "table"
                )
            {
                scan(Some(j), &o.text)
            }
        }
        if notes {
            scan(None, &s.notes)
        }
    }
    hits
}
fn replace(d: &mut Deck, hits: &[Hit], value: &str) {
    for &Hit {
        slide,
        id,
        start,
        end,
    } in hits.iter().rev()
    {
        let s = &mut d.slides[slide];
        if let Some(j) = id {
            let o = &mut s.objects[j];
            let style = o.style_at(start);
            o.splice(start, end, value);
            if !value.is_empty() {
                o.format_range(start, start + value.chars().count(), |v| *v = style.clone())
            }
        } else {
            let at = |i| {
                s.notes
                    .char_indices()
                    .nth(i)
                    .map_or(s.notes.len(), |(n, _)| n)
            };
            s.notes.replace_range(at(start)..at(end), value)
        }
    }
}
