use super::*;
use std::collections::BTreeSet;

fn sections(slides: &[Slide]) -> Vec<std::ops::Range<usize>> {
    let mut starts: Vec<_> = slides
        .iter()
        .enumerate()
        .filter(|(i, s)| *i == 0 || !s.section.is_empty())
        .map(|(i, _)| i)
        .collect();
    starts.push(slides.len());
    starts.windows(2).map(|p| p[0]..p[1]).collect()
}
fn arrange(
    slides: &mut Vec<Slide>,
    ids: &BTreeSet<usize>,
    pos: usize,
    copy: bool,
) -> BTreeSet<usize> {
    if ids.is_empty() || (!copy && ids.iter().copied().eq(pos..pos + ids.len())) {
        return ids.clone();
    }
    let mut block: Vec<_> = ids.iter().map(|&i| slides[i].clone()).collect();
    // When only part of a section moves, its heading stays with the first remaining slide.
    for range in sections(slides) {
        let j = range.start;
        if !ids.contains(&j) || slides[j].section.is_empty() {
            continue;
        }
        if let Some(next) = range.into_iter().find(|k| !ids.contains(k)) {
            block[ids.range(..j).count()].section.clear();
            if !copy {
                slides[next].section = slides[j].section.clone()
            }
        }
    }
    if !copy {
        let mut idx = 0;
        slides.retain(|_| {
            idx += 1;
            !ids.contains(&(idx - 1))
        })
    }
    let start = pos.min(slides.len());
    let end = start + block.len();
    slides.splice(start..start, block);
    (start..end).collect()
}
struct Sorter {
    deck: RefCell<Rc<Deck>>,
    ids: RefCell<BTreeSet<usize>>,
    grid: gtk::Grid,
    position: gtk::SpinButton,
    count: Label,
}
impl Sorter {
    fn update(&self) {
        let ids = self.ids.borrow();
        let n = self.deck.borrow().slides.len();
        self.count.set_text(&format!("{} / {}", ids.len(), n));
        self.position.set_range(1., (n + 1 - ids.len()) as f64)
    }
    fn rebuild(self: &Rc<Self>) {
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c)
        }
        let d = self.deck.borrow().clone();
        let mut row = 0;
        for r in sections(&d.slides) {
            let start = r.start;
            let title = &d.slides[start].section;
            let head = Button::with_label(&format!(
                "{}   ·   {}",
                if title.is_empty() {
                    tr("Diapositiva")
                } else {
                    title
                },
                r.len()
            ));
            head.set_halign(gtk::Align::Start);
            head.add_css_class("flat");
            head.add_css_class("heading");
            let weak = Rc::downgrade(self);
            let range = r.clone();
            head.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    let mut ids = s.ids.borrow_mut();
                    let all = range.clone().all(|i| ids.contains(&i));
                    for i in range.clone() {
                        if all {
                            ids.remove(&i);
                        } else {
                            ids.insert(i);
                        }
                    }
                    drop(ids);
                    s.rebuild()
                }
            });
            self.grid.attach(&head, 0, row, 4, 1);
            row += 1;
            let rows = r.len().div_ceil(4);
            for (k, i) in r.enumerate() {
                let b = gtk::ToggleButton::new();
                b.set_active(self.ids.borrow().contains(&i));
                let col = Row::new(Vertical, 5);
                col.append(&gallery::thumb(d.clone(), i, 180));
                let info = Row::new(Horizontal, 6);
                let check = gtk::Image::from_icon_name("object-select-symbolic");
                check.set_visible(b.is_active());
                info.append(&label(&format!("{:02}", i + 1), "heading"));
                info.append(&check);
                if d.slides[i].hidden {
                    info.append(&gtk::Image::from_icon_name("view-conceal-symbolic"))
                }
                col.append(&info);
                b.set_child(Some(&col));
                let weak = Rc::downgrade(self);
                b.connect_toggled(move |b| {
                    if let Some(s) = weak.upgrade() {
                        check.set_visible(b.is_active());
                        if b.is_active() {
                            s.ids.borrow_mut().insert(i);
                        } else {
                            s.ids.borrow_mut().remove(&i);
                        }
                        s.update()
                    }
                });
                self.grid.attach(&b, k as i32 % 4, row + k as i32 / 4, 1, 1)
            }
            row += rows as i32;
        }
        self.update()
    }
}
