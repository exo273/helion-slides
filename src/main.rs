mod canvas;
mod files;
mod i18n;
mod model;
mod office;
mod render;
mod show;
mod spell;
mod studio;
mod tools;
use gtk::{
    ApplicationWindow, Box as Row, Button, DrawingArea, Label, Orientation::*, TextView, gdk, gio,
    glib, prelude::*,
};
use i18n::tr;
use model::*;
use std::{
    cell::{Cell, RefCell},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};
type Res<T> = Result<T, String>;
fn label(s: &str, style: &str) -> Label {
    Label::builder()
        .label(s)
        .xalign(0.)
        .css_classes([style])
        .build()
}
fn bind<T: 'static>(btn: &Button, u: &Rc<T>, f: impl Fn(&Rc<T>) + 'static) {
    let weak = Rc::downgrade(u);
    btn.connect_clicked(move |_| {
        if let Some(u) = weak.upgrade() {
            f(&u)
        }
    });
}
fn scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(child)
        .build()
}
fn btn(u: &Rc<Ui>, title: &str, f: impl Fn(&Rc<Ui>) + 'static) -> Button {
    let b = Button::with_label(tr(title));
    b.add_css_class("flat");
    bind(&b, u, f);
    b
}
fn icon(u: &Rc<Ui>, img: &str, tip: &str, f: impl Fn(&Rc<Ui>) + 'static) -> Button {
    let b = Button::builder()
        .icon_name(img)
        .tooltip_text(tr(tip))
        .css_classes(["flat"])
        .build();
    bind(&b, u, f);
    b
}
fn data() -> PathBuf {
    glib::user_data_dir().join("meridian-slides")
}
type Snapshot = (Deck, usize, Vec<usize>);
struct Ui {
    win: ApplicationWindow,
    deck: RefCell<Deck>,
    index: Cell<usize>,
    sel: RefCell<Vec<usize>>,
    undo: RefCell<Vec<Snapshot>>,
    redo: RefCell<Vec<Snapshot>>,
    clip: RefCell<Vec<Obj>>,
    rail: Row,
    canvas: DrawingArea,
    view: TextView,
    status: Label,
    title: Label,
    position: Label,
    zoom: Cell<f64>,
    grid: Cell<bool>,
    rulers: Cell<bool>,
    snap: Cell<bool>,
    guides: Cell<(Option<f64>, Option<f64>)>,
    lasso: Cell<Option<[f64; 4]>>,
    path: RefCell<Option<PathBuf>>,
    dirty: Cell<bool>,
    updating: Cell<bool>,
    typing: Cell<i64>,
    autosave: Cell<bool>,
    collapsed: RefCell<Vec<usize>>,
    viewbox: gtk::ScrolledWindow,
}
impl Ui {
    fn error(&self, s: &str) {
        gtk::AlertDialog::builder()
            .message(tr("Meridian Slides"))
            .detail(s)
            .build()
            .show(Some(&self.win))
    }
    fn snapshot(&self) -> Snapshot {
        (
            self.deck.borrow().clone(),
            self.index.get(),
            self.sel.borrow().clone(),
        )
    }
    fn remember(&self, s: Snapshot) {
        let mut h = self.undo.borrow_mut();
        if h.len() >= 80 {
            h.remove(0);
        }
        h.push(s);
        self.redo.borrow_mut().clear();
        self.typing.set(0);
        self.changed()
    }
    fn changed(&self) {
        self.dirty.set(true);
        self.autosave.set(true);
        self.caption()
    }
    fn caption(&self) {
        let name = self
            .path
            .borrow()
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| tr("Sin título").into());
        self.title.set_text(&format!(
            "{}{}   ·   Meridian Slides",
            if self.dirty.get() { "•  " } else { "" },
            name
        ));
        self.win
            .set_title(Some(&format!("{name} — Meridian Slides")))
    }
    fn change(self: &Rc<Self>, f: impl FnOnce(&mut Deck, usize)) {
        let old = self.snapshot();
        f(&mut self.deck.borrow_mut(), self.index.get());
        if self.deck.borrow().ne(&old.0) {
            self.remember(old)
        }
        self.refresh()
    }
    fn objects(self: &Rc<Self>, mut f: impl FnMut(&mut Obj)) {
        if self.sel.borrow().is_empty() {
            self.status.set_text(tr("Selecciona un objeto"));
            return;
        }
        self.change(|d, i| {
            for &j in self.sel.borrow().iter() {
                f(&mut d.slides[i].objects[j])
            }
        })
    }
    fn insert(self: &Rc<Self>, mut o: Obj) {
        self.change(|d, i| {
            let objs = &mut d.slides[i].objects;
            let n = objs.len();
            o.x = o.x.min((d.w - o.w).max(0.));
            o.y = o.y.min((d.h - o.h).max(0.));
            objs.push(o);
            self.sel.replace(vec![n]);
        })
    }
    fn history(self: &Rc<Self>, redo: bool) {
        let (a, b) = if redo {
            (&self.redo, &self.undo)
        } else {
            (&self.undo, &self.redo)
        };
        let Some((deck, i, ids)) = a.borrow_mut().pop() else {
            return;
        };
        b.borrow_mut().push(self.snapshot());
        self.deck.replace(deck);
        self.index.set(i);
        self.sel.replace(ids);
        self.collapsed.borrow_mut().clear();
        self.changed();
        self.refresh()
    }
    fn go(self: &Rc<Self>, i: usize) {
        if i >= self.deck.borrow().slides.len() {
            return;
        }
        self.sel.take();
        self.index.set(i);
        self.refresh();
        self.canvas.grab_focus();
    }
    fn add(self: &Rc<Self>, layout: Option<usize>) {
        self.change(|d, i| {
            let mut s = if let Some(n) = layout {
                d.layout(n)
            } else {
                d.slides[i].clone()
            };
            s.section.clear();
            d.slides.insert(i + 1, s);
            self.index.set(i + 1);
            self.sel.take();
            self.collapsed.take();
        })
    }
    fn remove(self: &Rc<Self>) {
        self.change(|d, i| {
            if d.slides.len() > 1 {
                d.slides.remove(i);
                self.index.set(i.min(d.slides.len() - 1));
                self.sel.take();
                self.collapsed.take();
            }
        })
    }
    fn refresh(self: &Rc<Self>) {
        self.typing.set(0);
        self.updating.set(true);
        let d = self.deck.borrow();
        let i = self.index.get();
        let s = &d.slides[i];
        self.sel.borrow_mut().retain(|&j| j < s.objects.len());
        let b = self.view.buffer();
        if b.text(&b.start_iter(), &b.end_iter(), true).as_str() != s.notes {
            b.set_text(&s.notes)
        }
        self.view.set_css_classes(&[
            "notes",
            ["plain", "strong", "em", "mono"][s.note_style.min(3)],
        ]);
        self.position.set_text(&format!(
            "{} {} / {}   ·   {} × {}",
            tr("Diapositiva"),
            i + 1,
            d.slides.len(),
            d.w as i32,
            d.h as i32
        ));
        self.status.set_text(if !s.comment.is_empty() {
            &s.comment
        } else if s.hidden {
            tr("Oculta")
        } else {
            tr("Doble clic para editar")
        });
        self.caption();
        self.canvas.queue_draw();
        while let Some(w) = self.rail.first_child() {
            self.rail.remove(&w)
        }
        let mut hide = false;
        for (n, slide) in d.slides.iter().enumerate() {
            if !slide.section.is_empty() {
                hide = self.collapsed.borrow().contains(&n);
                let sec = btn(
                    self,
                    &format!("{}  {}", if hide { "▸" } else { "▾" }, slide.section),
                    move |u| {
                        let mut list = u.collapsed.borrow_mut();
                        if list.contains(&n) {
                            list.retain(|&v| v != n)
                        } else {
                            list.push(n)
                        }
                        drop(list);
                        u.refresh()
                    },
                );
                self.rail.append(&sec)
            }
            if hide {
                continue;
            }
            let row = Row::new(Horizontal, 6);
            row.add_css_class("thumb");
            if n == i {
                row.add_css_class("active")
            }
            let no = label(
                &format!("{}{}", n + 1, if slide.hidden { " ×" } else { "" }),
                "dim-label",
            );
            no.set_width_chars(3);
            row.append(&no);
            let pic = DrawingArea::builder()
                .content_width(152)
                .content_height((152. * d.h / d.w).clamp(45., 210.) as i32)
                .build();
            let weak = Rc::downgrade(self);
            pic.set_draw_func(move |_, c, w, h| {
                if let Some(u) = weak.upgrade() {
                    let d = u.deck.borrow();
                    if n < d.slides.len() {
                        canvas::fit(c, &d, w, h, 0.);
                        render::scene(c, &d, n, None)
                    }
                }
            });
            row.append(&pic);
            let click = gtk::GestureClick::new();
            let weak = Rc::downgrade(self);
            click.connect_released(move |_, _, _, _| {
                if let Some(u) = weak.upgrade() {
                    u.go(n)
                }
            });
            row.add_controller(click);
            let src = gtk::DragSource::builder()
                .actions(gdk::DragAction::MOVE)
                .build();
            src.connect_prepare(move |_, _, _| {
                Some(gdk::ContentProvider::for_value(&(n as u32).to_value()))
            });
            row.add_controller(src);
            let dst = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
            let weak = Rc::downgrade(self);
            dst.connect_drop(move |_, value, _, _| {
                if let (Ok(from), Some(u)) = (value.get::<u32>(), weak.upgrade()) {
                    u.change(|d, _| {
                        let s = d.slides.remove(from as usize);
                        d.slides.insert(n, s);
                        u.index.set(n);
                        u.sel.take();
                        u.collapsed.take();
                    });
                    true
                } else {
                    false
                }
            });
            row.add_controller(dst);
            self.rail.append(&row)
        }
        self.updating.set(false)
    }
}
thread_local! {static ACTIVE:RefCell<std::rc::Weak<Ui>>=RefCell::new(std::rc::Weak::new());}
