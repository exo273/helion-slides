use super::*;
use gtk::pango;
pub struct Session {
    pub id: usize,
    pub draft: Obj,
    pending: Option<(usize, Style)>,
    undo: Vec<(Obj, i32)>,
    redo: Vec<(Obj, i32)>,
    original_dirty: bool,
    pub new: bool,
}
impl Session {
    fn remember(&mut self, pos: i32) {
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push((self.draft.clone(), pos));
        self.redo.clear()
    }
}
#[derive(Default)]
pub struct Editor {
    pub session: RefCell<Option<Session>>,
    pub layer: gtk::Overlay,
    pub thumb: RefCell<Option<glib::WeakRef<DrawingArea>>>,
    pub view: TextView,
    pub panel: gtk::ScrolledWindow,
    marks: DrawingArea,
    tags: RefCell<Vec<gtk::TextTag>>,
    pub buttons: RefCell<Vec<(&'static str, Button)>>,
    busy: Cell<bool>,
    zoom: Cell<f64>,
}
pub fn active(u: &Ui) -> bool {
    u.editor.session.borrow().is_some()
}
pub fn finish(u: &Rc<Ui>, cancel: bool) {
    let e = &u.editor;
    let Some(s) = e.session.take() else { return };
    e.panel.set_visible(false);
    if let Some(t) = e.thumb.borrow().as_ref().and_then(|w| w.upgrade()) {
        t.queue_draw()
    }
    u.canvas.grab_focus();
    u.canvas.queue_draw();
    if !cancel && !(s.new && s.draft.text.is_empty()) {
        if s.new {
            u.insert(s.draft)
        } else if s.draft != u.deck.borrow().slides[u.index.get()].objects[s.id] {
            u.change(|d, i| d.slides[i].objects[s.id] = s.draft)
        } else {
            u.dirty.set(s.original_dirty)
        }
    } else {
        u.dirty.set(s.original_dirty)
    }
    if !u.dirty.get() {
        u.autosave.set(false);
        files::clear_recovery()
    } else {
        u.autosave.set(true)
    }
    u.caption();
    sync(u);
}
pub fn autosave(u: &Ui) -> Deck {
    let mut d = u.deck.borrow().clone();
    if let Some(s) = u.editor.session.borrow().as_ref() {
        let objects = &mut d.slides[u.index.get()].objects;
        if s.new {
            objects.push(s.draft.clone())
        } else {
            objects[s.id] = s.draft.clone()
        }
    }
    d
}
pub fn start(u: &Rc<Ui>, id: Option<usize>, point: Option<(f64, f64)>, typed: Option<char>) {
    finish(u, false);
    let e = &u.editor;
    let obj = id
        .map(|i| u.deck.borrow().slides[u.index.get()].objects[i].clone())
        .unwrap_or_else(|| Obj::text("", 140., 140., 520., 135., 34., false));
    let pos = obj.text.chars().count() as i32;
    let b = e.view.buffer();
    e.busy.set(true);
    b.set_text(&obj.text);
    e.busy.set(false);
    e.session.replace(Some(Session {
        id: id.unwrap_or(usize::MAX),
        draft: obj,
        pending: None,
        original_dirty: u.dirty.get(),
        new: id.is_none(),
        undo: vec![],
        redo: vec![],
    }));
    e.panel.set_visible(true);
    e.layer.queue_allocate();
    u.canvas.queue_draw();
    e.view.grab_focus();
    style(u);
    b.place_cursor(&b.iter_at_offset(pos));
    if let Some(ch) = typed {
        b.select_range(&b.start_iter(), &b.end_iter());
        b.delete_selection(true, true);
        b.insert_at_cursor(&ch.to_string());
    } else if let Some((x, y)) = point {
        let weak = Rc::downgrade(u);
        let skip = Cell::new(true);
        e.view.add_tick_callback(move |view, _| {
            if skip.replace(false) {
                return glib::ControlFlow::Continue;
            }
            if let Some(u) = weak.upgrade()
                && let Some(s) = u.editor.session.borrow().as_ref()
            {
                let z = u.editor.zoom.get();
                let px = ((x - s.draft.x) * z) as i32;
                let py = ((y - s.draft.y) * z) as i32;
                if let Some((mut it, t)) = view.iter_at_position(px, py) {
                    it.forward_chars(t);
                    view.buffer().place_cursor(&it)
                } else if let Some(it) = view.iter_at_location(px, py) {
                    view.buffer().place_cursor(&it)
                }
            }
            glib::ControlFlow::Break
        });
    }
    sync(u)
}
fn scale(u: &Ui) -> f64 {
    canvas::transform(&u.deck.borrow(), u.canvas.width(), u.canvas.height(), 30.).2
}
fn style(u: &Ui) {
    let e = &u.editor;
    let session = e.session.borrow();
    let Some(s) = session.as_ref() else { return };
    let o = &s.draft;
    let d = u.deck.borrow();
    let b = e.view.buffer();
    let table = b.tag_table();
    for t in e.tags.take() {
        table.remove(&t)
    }
    let z = scale(u);
    e.zoom.set(z);
    let add = |tag: gtk::TextTag, a: i32, end: i32| {
        table.add(&tag);
        b.apply_tag(&tag, &b.iter_at_offset(a), &b.iter_at_offset(end));
        e.tags.borrow_mut().push(tag)
    };
    let family = if o.font.is_empty() { &d.font } else { &o.font };
    let size = (render::fitted_size(&d, o) * z).max(1.);
    e.view.set_left_margin((4. * z) as i32);
    e.view.set_right_margin((4. * z) as i32);
    e.view.set_justification(match o.align {
        1 => gtk::Justification::Center,
        2 => gtk::Justification::Right,
        _ => gtk::Justification::Left,
    });
    for (a, end, st) in o.segments(0, b.char_count() as usize) {
        let link = rich::url(&st.link);
        let color = d.color(
            st.ink
                .as_deref()
                .unwrap_or(if link { "#2877d3" } else { &o.ink }),
        );
        let mut font = pango::FontDescription::new();
        font.set_family(render::font(st.font.as_deref().unwrap_or(family)));
        font.set_absolute_size(st.size.unwrap_or(o.size) / o.size * size * 1024.);
        font.set_weight(if st.bold.unwrap_or(o.bold) {
            pango::Weight::Bold
        } else {
            pango::Weight::Normal
        });
        font.set_style(if st.italic.unwrap_or(o.italic) {
            pango::Style::Italic
        } else {
            pango::Style::Normal
        });
        let mut tag = gtk::TextTag::builder()
            .font_desc(&font)
            .foreground(color)
            .strikethrough(o.strike)
            .line_height(o.spacing as f32)
            .pixels_below_lines((o.gap * z) as i32);
        if st.underline.unwrap_or(o.underline) || link {
            tag = tag.underline(pango::Underline::Single)
        }
        if !st.highlight.is_empty() {
            tag = tag.background(d.color(&st.highlight))
        }
        add(tag.build(), a as i32, end as i32)
    }
    for i in 0..b.line_count() {
        let p = o.para(i as usize);
        if p.list == 0 && p.level == 0 {
            continue;
        }
        if let Some(a) = b.iter_at_line(i) {
            let end = b.iter_at_line(i + 1).unwrap_or_else(|| b.end_iter());
            add(
                gtk::TextTag::builder()
                    .left_margin(
                        (4. * z + size * (p.level as f64 * 1.3 + if p.list > 0 { 1.6 } else { 0. }))
                            as i32,
                    )
                    .build(),
                a.offset(),
                end.offset(),
            );
        }
    }
    e.marks.queue_draw();
}
fn selection(b: &gtk::TextBuffer) -> (usize, usize) {
    if let Some((a, z)) = b.selection_bounds() {
        (a.offset() as usize, z.offset() as usize)
    } else {
        let pos = b.cursor_position() as usize;
        (pos, pos)
    }
}
pub fn sync(u: &Ui) {
    let e = &u.editor;
    let ss = e.session.borrow();
    let d = u.deck.borrow();
    let current = ss.as_ref().map(|s| &s.draft).or_else(|| {
        u.sel
            .borrow()
            .last()
            .and_then(|j| d.slides[u.index.get()].objects.get(*j))
    });
    let b = e.view.buffer();
    let (a, end) = selection(&b);
    for (key, btn) in e.buttons.borrow().iter() {
        let on = current.is_some_and(|o| {
            let st = if ss.is_some() {
                ss.as_ref()
                    .and_then(|s| s.pending.as_ref())
                    .filter(|(at, _)| *at == a && a == end)
                    .map(|(_, style)| style.clone())
                    .unwrap_or_else(|| o.style_at(if a == end { a.saturating_sub(1) } else { a }))
            } else {
                Style::default()
            };
            let p = if ss.is_some() {
                o.para(b.iter_at_offset(a as i32).line() as usize)
            } else {
                o.para(0)
            };
            match *key {
                "Fuente" => {
                    let name = st.font.as_deref().unwrap_or(if o.font.is_empty() {
                        &d.font
                    } else {
                        &o.font
                    });
                    btn.set_tooltip_text(Some(name))
                }
                "Tamaño" => btn.set_label(&format!("{:.0}", st.size.unwrap_or(o.size))),
                "Color" => btn.set_tooltip_text(Some(d.color(st.ink.as_deref().unwrap_or(&o.ink)))),
                _ => {}
            }
            match *key {
                "Negrita" => st.bold.unwrap_or(o.bold),
                "Subrayado" => st.underline.unwrap_or(o.underline),
                "Cursiva" => st.italic.unwrap_or(o.italic),
                "Resaltado" => !st.highlight.is_empty(),
                "Enlace" => !st.link.is_empty(),
                "Viñetas" => p.list == 1,
                "Lista numerada" => p.list == 2,
                "Izquierda" => o.align == 0,
                "Centro" => o.align == 1,
                "Derecha" => o.align == 2,
                _ => false,
            }
        });
        if current.is_none() && matches!(*key, "Tamaño" | "Fuente" | "Color") {
            btn.set_tooltip_text(Some(tr(key)));
            if *key == "Tamaño" {
                btn.set_label(tr(key))
            }
        }
        if on {
            btn.add_css_class("chosen")
        } else {
            btn.remove_css_class("chosen")
        }
    }
}
fn changed(u: &Ui) {
    u.changed();
    style(u);
    sync(u);
    if let Some(t) = u.editor.thumb.borrow().as_ref().and_then(|w| w.upgrade()) {
        t.queue_draw()
    }
    u.editor.layer.queue_allocate();
    u.editor.marks.queue_draw();
}
