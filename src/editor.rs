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
