use super::*;
use serde::{Deserialize, Serialize};
use std::time::Instant;
const NAMES: [&str; 6] = [
    "Sin efecto",
    "Aparecer",
    "Fundido",
    "Entrar",
    "Salir",
    "Énfasis",
];
const STARTS: [&str; 3] = ["Al hacer clic", "Con la anterior", "Después de la anterior"];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Effect {
    pub kind: usize,
    pub order: usize,
    pub trigger: usize,
    pub duration: f64,
    pub delay: f64,
}
impl Effect {
    pub fn valid(&self) -> bool {
        (1..=5).contains(&self.kind)
            && self.trigger <= 2
            && (0.01..=60.).contains(&self.duration)
            && (0.0..=60.).contains(&self.delay)
    }
}
type Item = (usize, Effect);
fn sequence(s: &Slide) -> Vec<Item> {
    let mut rows = vec![];
    for (i, o) in s.objects.iter().enumerate() {
        if o.effects.is_empty() && o.effect > 0 {
            rows.push((
                i,
                Effect {
                    kind: o.effect,
                    order: o.order,
                    trigger: o.trigger,
                    duration: s.duration.clamp(0.05, 60.),
                    delay: 0.,
                },
            ))
        } else {
            rows.extend(o.effects.iter().cloned().map(|e| (i, e)))
        }
    }
    rows.sort_by_key(|(_, e)| e.order);
    // Pre-0.6 objects with equal order were triggered by the same click.
    for j in (1..rows.len()).rev() {
        if rows[j].1.order == rows[j - 1].1.order && rows[j].1.trigger == 0 {
            rows[j].1.trigger = 1
        }
    }
    rows
}
fn commit(s: &mut Slide, rows: &[Item]) {
    for o in &mut s.objects {
        o.effects.clear();
        o.effect = 0
    }
    for (k, (i, e)) in rows.iter().enumerate() {
        s.objects[*i].effects.push(Effect {
            order: k + 1,
            ..e.clone()
        })
    }
}
pub fn quick(u: &Rc<Ui>, key: &str) {
    let ids = u.sel.borrow().clone();
    if ids.is_empty() {
        u.status.set_text(tr("Selecciona un objeto"));
        return;
    }
    u.change(|d, i| {
        let s = &mut d.slides[i];
        let mut rows = sequence(s);
        if let Some(kind) = NAMES.iter().position(|n| *n == key) {
            if kind == 0 {
                rows.retain(|(id, _)| !ids.contains(id))
            } else {
                for (k, &id) in ids.iter().enumerate() {
                    rows.push((
                        id,
                        Effect {
                            kind,
                            order: 0,
                            trigger: if k == 0 { s.objects[id].trigger } else { 1 },
                            duration: 0.5,
                            delay: 0.,
                        },
                    ));
                    s.objects[id].trigger = 0;
                }
            }
        } else if let Some(t) = STARTS.iter().position(|n| *n == key) {
            for id in ids {
                if let Some((_, e)) = rows.iter_mut().rev().find(|(j, _)| *j == id) {
                    e.trigger = t
                } else {
                    s.objects[id].trigger = t
                }
            }
        }
        commit(s, &rows)
    })
}
#[derive(Clone, Debug)]
struct Cue {
    id: usize,
    kind: usize,
    step: usize,
    start: f64,
    end: f64,
}
#[derive(Default)]
pub struct Timeline {
    cues: Vec<Cue>,
    ends: Vec<f64>,
    initial: Vec<Pose>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub alpha: f64,
    pub offset: f64,
    pub zoom: f64,
}
impl Pose {
    pub fn apply(self, o: &Obj, width: f64) -> std::borrow::Cow<'_, Obj> {
        if self.alpha == 1. && self.offset == 0. && self.zoom == 1. {
            return std::borrow::Cow::Borrowed(o);
        }
        let mut v = o.clone();
        v.opacity *= self.alpha;
        v.x += self.offset * width + (1. - self.zoom) * o.w / 2.;
        v.y += (1. - self.zoom) * o.h / 2.;
        v.w *= self.zoom;
        v.h *= self.zoom;
        std::borrow::Cow::Owned(v)
    }
}
impl Timeline {
    pub fn new(s: &Slide) -> Self {
        Self::build(s, &sequence(s))
    }
    fn build(s: &Slide, rows: &[Item]) -> Self {
        let mut t = Self {
            cues: vec![],
            ends: vec![0.],
            initial: vec![
                Pose {
                    alpha: 1.,
                    offset: 0.,
                    zoom: 1.
                };
                s.objects.len()
            ],
        };
        let mut seen = vec![false; s.objects.len()];
        let (mut start, mut end) = (0., 0.);
        for (id, e) in rows {
            if !s.visible(&s.objects[*id]) {
                continue;
            }
            if !seen[*id] {
                if e.kind <= 3 {
                    t.initial[*id].alpha = 0.
                }
                seen[*id] = true;
            }
            match e.trigger {
                0 => {
                    t.ends.push(0.);
                    start = 0.
                }
                2 => start = end,
                _ => {}
            }
            start += e.delay;
            end = start + e.duration;
            let step = t.ends.len() - 1;
            t.ends[step] = t.ends[step].max(end);
            t.cues.push(Cue {
                id: *id,
                kind: e.kind,
                step,
                start,
                end,
            })
        }
        t
    }
    pub fn steps(&self) -> usize {
        self.ends.len() - 1
    }
    pub fn duration(&self, step: usize) -> f64 {
        self.ends[step]
    }
    pub fn frame(&self, step: usize, elapsed: f64) -> Vec<Pose> {
        let mut state = self.initial.clone();
        for c in &self.cues {
            if c.step > step {
                break;
            }
            if c.step == step && elapsed < c.start {
                continue;
            }
            let f = if c.step < step {
                1.
            } else {
                ((elapsed - c.start) / (c.end - c.start)).clamp(0., 1.)
            };
            let f = f * f * (3. - 2. * f);
            let v = &mut state[c.id];
            match c.kind {
                1 => v.alpha = 1.,
                2 => v.alpha = f,
                3 => {
                    v.alpha = 1.;
                    v.offset = f - 1.
                }
                4 => v.alpha = 1. - f,
                5 => v.zoom = 1. + (std::f64::consts::PI * f).sin() * 0.08,
                _ => {}
            }
        }
        state
    }
    fn preview(&self, mut elapsed: f64) -> Option<Vec<Pose>> {
        for (step, dur) in self.ends.iter().enumerate() {
            if elapsed < dur + 0.45 {
                return Some(self.frame(step, elapsed));
            }
            elapsed -= dur + 0.45
        }
        None
    }
}

struct Panel {
    deck: Deck,
    index: usize,
    rows: RefCell<Vec<Item>>,
    list: Row,
    area: DrawingArea,
    play: RefCell<Option<(Instant, Timeline)>>,
    focus: Cell<usize>,
    object: gtk::DropDown,
    ids: Vec<usize>,
}
impl Panel {
    fn stop(&self) {
        self.play.take();
        self.area.queue_draw()
    }
    fn preview(&self) {
        self.play.replace(Some((
            Instant::now(),
            Timeline::build(&self.deck.slides[self.index], &self.rows.borrow()),
        )));
        self.area.queue_draw()
    }
    fn reorder(self: &Rc<Self>, from: usize, to: usize) {
        let mut rows = self.rows.borrow_mut();
        if from >= rows.len() || to >= rows.len() {
            return;
        }
        let item = rows.remove(from);
        rows.insert(to, item);
        drop(rows);
        self.rebuild()
    }
    fn rebuild(self: &Rc<Self>) {
        self.stop();
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c)
        }
        let rows = self.rows.borrow();
        if rows.is_empty() {
            self.list.append(&label(tr("Sin efecto"), "dim-label"))
        }
        let columns: Vec<_> = (0..9)
            .map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal))
            .collect();
        if !rows.is_empty() {
            let head = Row::new(Horizontal, 6);
            for (i, name) in [
                "Orden",
                "Objeto",
                "Efecto",
                "Inicio",
                "Duración",
                "Retraso",
                "",
                "",
                "",
            ]
            .iter()
            .enumerate()
            {
                let text = if i == 4 || i == 5 {
                    format!("{} (s)", tr(name))
                } else {
                    tr(name).to_owned()
                };
                let l = label(&text, "dim-label");
                l.set_hexpand(i == 1);
                columns[i].add_widget(&l);
                head.append(&l)
            }
            self.list.append(&head)
        }
        for (j, (id, e)) in rows.iter().enumerate() {
            let row = Row::new(Horizontal, 6);
            let handle = Button::with_label(&format!("⠿  {}", j + 1));
            handle.set_cursor_from_name(Some("grab"));
            handle.add_css_class("flat");
            let drag = gtk::DragSource::builder()
                .actions(gdk::DragAction::MOVE)
                .build();
            drag.connect_prepare(move |_, _, _| {
                Some(gdk::ContentProvider::for_value(&(j as u32).to_value()))
            });
            handle.add_controller(drag);
            let target = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
            let weak = Rc::downgrade(self);
            target.connect_drop(move |_, v, _, _| {
                if let (Some(p), Ok(from)) = (weak.upgrade(), v.get::<u32>()) {
                    p.reorder(from as usize, j);
                    true
                } else {
                    false
                }
            });
            row.add_controller(target);
            row.append(&handle);
            let name = layers::title(&self.deck.slides[self.index].objects[*id], *id);
            let title = label(&name, "heading");
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_max_width_chars(17);
            title.set_hexpand(true);
            title.set_tooltip_text(Some(&name));
            row.append(&title);
            let weak = Rc::downgrade(self);
            let id = *id;
            handle.connect_clicked(move |_| {
                if let Some(p) = weak.upgrade() {
                    if let Some(k) = p.ids.iter().position(|v| *v == id) {
                        p.object.set_selected(k as u32)
                    }
                    p.stop()
                }
            });
            for (kind, names, index) in [
                (true, &NAMES[1..], e.kind - 1),
                (false, &STARTS[..], e.trigger),
            ] {
                let items = names.iter().map(|v| tr(v)).collect::<Vec<_>>();
                let menu = gtk::DropDown::from_strings(&items);
                menu.set_selected(index as u32);
                let weak = Rc::downgrade(self);
                menu.connect_selected_notify(move |m| {
                    if let Some(p) = weak.upgrade() {
                        let n = m.selected() as usize;
                        let mut rows = p.rows.borrow_mut();
                        let e = &mut rows[j].1;
                        if kind {
                            e.kind = n + 1
                        } else {
                            e.trigger = n
                        }
                        if let Some(k) = p.ids.iter().position(|v| *v == id) {
                            p.object.set_selected(k as u32)
                        }
                        p.stop()
                    }
                });
                row.append(&menu)
            }
            for (dur, name, value) in [(true, "Duración", e.duration), (false, "Retraso", e.delay)]
            {
                let field = gtk::SpinButton::with_range(if dur { 0.01 } else { 0. }, 60., 0.05);
                field.set_digits(2);
                field.set_width_chars(4);
                field.set_value(value);
                field.set_tooltip_text(Some(tr(name)));
                let weak = Rc::downgrade(self);
                field.connect_value_changed(move |f| {
                    if let Some(p) = weak.upgrade() {
                        let mut rows = p.rows.borrow_mut();
                        let e = &mut rows[j].1;
                        if dur {
                            e.duration = f.value()
                        } else {
                            e.delay = f.value()
                        }
                        p.stop()
                    }
                });
                row.append(&field)
            }
            for (sym, tip, delta) in [
                ("go-up-symbolic", "Subir", -1),
                ("go-down-symbolic", "Bajar", 1),
                ("user-trash-symbolic", "Eliminar", 0),
            ] {
                let b = Button::from_icon_name(sym);
                b.add_css_class("flat");
                b.set_tooltip_text(Some(tr(tip)));
                b.set_sensitive(!(j == 0 && delta < 0 || j + 1 == rows.len() && delta > 0));
                let weak = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let Some(p) = weak.upgrade() {
                        if delta == 0 {
                            p.rows.borrow_mut().remove(j);
                            p.rebuild()
                        } else {
                            p.reorder(j, j.saturating_add_signed(delta))
                        }
                    }
                });
                row.append(&b)
            }
            let mut child = row.first_child();
            for group in &columns {
                if let Some(c) = child {
                    group.add_widget(&c);
                    child = c.next_sibling()
                }
            }
            self.list.append(&row)
        }
    }
}
