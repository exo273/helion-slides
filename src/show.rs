use super::*;
use std::time::Instant;
pub fn media(u: &Rc<Ui>, path: &str) {
    play(u.win.upcast_ref(), path)
}
fn play(parent: &gtk::Window, path: &str) {
    if !Path::new(path).is_file() {
        gtk::AlertDialog::builder()
            .message(tr("No se pudo abrir"))
            .build()
            .show(Some(parent));
        return;
    }
    let w = gtk::Window::builder()
        .transient_for(parent)
        .default_width(900)
        .default_height(530)
        .title("Meridian Slides")
        .modal(true)
        .build();
    let video = gtk::Video::for_filename(Some(path));
    video.set_autoplay(true);
    w.set_child(Some(&video));
    w.present()
}
type Stroke = (u8, Vec<(f64, f64)>);
struct Run {
    deck: Deck,
    screen: gtk::Window,
    area: DrawingArea,
    index: Cell<usize>,
    step: Cell<usize>,
    last: Cell<usize>,
    since: Cell<Instant>,
    mask: Cell<u8>,
    tool: Cell<u8>,
    laser: Cell<Option<(f64, f64)>>,
    ink: RefCell<Vec<Stroke>>,
    digits: RefCell<String>,
    preview: DrawingArea,
    next: DrawingArea,
    notes: Label,
    clock: Label,
    started: Instant,
    console: gtk::Window,
}
impl Run {
    fn adjacent(&self, dir: isize) -> Option<usize> {
        let mut i = self.index.get() as isize + dir;
        while let Some(s) = self.deck.slides.get(i as usize) {
            if !s.hidden {
                return Some(i as usize);
            }
            i += dir
        }
        None
    }
    fn next_effect(&self) -> Option<&Obj> {
        self.deck.slides[self.index.get()]
            .objects
            .iter()
            .filter(|o| o.effect > 0 && o.order > self.step.get())
            .min_by_key(|o| o.order)
    }
    fn go(&self, i: usize) {
        if i >= self.deck.slides.len() {
            return;
        }
        self.last.set(self.index.get());
        self.index.set(i);
        self.step.set(0);
        self.ink.take();
        self.mask.set(0);
        self.since.set(Instant::now());
        self.update()
    }
    fn advance(&self) {
        if let Some(o) = self.next_effect() {
            self.step.set(o.order);
            self.last.set(self.index.get());
            self.since.set(Instant::now());
            self.update()
        } else if let Some(i) = self.adjacent(1) {
            self.go(i)
        } else {
            self.screen.close()
        }
    }
    fn update(&self) {
        self.area.queue_draw();
        self.preview.queue_draw();
        self.next.queue_draw();
        self.notes
            .set_text(&self.deck.slides[self.index.get()].notes)
    }
    fn render(&self, c: &cairo::Context, w: i32, h: i32) {
        let i = self.index.get();
        let s = &self.deck.slides[i];
        let last = self.last.get();
        let mask = self.mask.get();
        let b = if mask == 2 { 1. } else { 0. };
        c.set_source_rgb(b, b, b);
        let _ = c.paint();
        if mask != 0 {
            return;
        }
        let t = (self.since.get().elapsed().as_secs_f64() / s.duration.max(0.05)).min(1.);
        let t = t * t * (3. - 2. * t);
        c.save().unwrap();
        canvas::fit(c, &self.deck, w, h, 0.);
        let width = self.deck.w;
        c.rectangle(0., 0., width, self.deck.h);
        c.clip();
        let trans = if last != i && t < 1. { s.transition } else { 0 };
        if trans > 0 {
            c.save().unwrap();
            if trans == 3 {
                c.translate(-width * t, 0.)
            }
            render::scene(c, &self.deck, last, None);
            c.restore().unwrap()
        }
        if trans == 1 {
            c.push_group()
        } else if trans > 1 {
            c.translate((1. - t) * width, 0.)
        }
        render::scene(c, &self.deck, i, Some((self.step.get(), t)));
        if trans == 1 {
            let _ = c.pop_group_to_source();
            let _ = c.paint_with_alpha(t);
        }
        c.restore().unwrap();
        for (tool, points) in self.ink.borrow().iter() {
            if *tool == 2 {
                c.set_source_rgba(1., 0.8, 0., 0.4);
                c.set_line_width(22.)
            } else {
                c.set_source_rgb(0.95, 0.14, 0.09);
                c.set_line_width(4.)
            }
            c.set_line_cap(cairo::LineCap::Round);
            for &(x, y) in points {
                c.line_to(x, y)
            }
            let _ = c.stroke();
        }
        if self.tool.get() == 3
            && let Some((x, y)) = self.laser.get()
        {
            for r in [12., 5.] {
                c.set_source_rgba(1., 0.03, 0., if r == 12. { 0.28 } else { 1. });
                c.arc(x, y, r, 0., std::f64::consts::TAU);
                let _ = c.fill();
            }
        }
    }
    fn keys(self: &Rc<Self>, win: &gtk::Window) {
        let key = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        key.connect_key_pressed(move |_, k, _, _| {
            let Some(r) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            use gdk::Key as K;
            match k {
                K::Escape => r.screen.close(),
                K::b | K::w => {
                    let v = if k == K::b { 1 } else { 2 };
                    r.mask.set(if v == r.mask.get() { 0 } else { v })
                }
                K::p | K::h | K::l | K::a => r.tool.set(match k {
                    K::p => 1,
                    K::h => 2,
                    K::l => 3,
                    _ => 0,
                }),
                K::e => {
                    r.ink.take();
                }
                K::Home => r.go(0),
                K::End => r.go(r.deck.slides.len() - 1),
                K::Return if !r.digits.borrow().is_empty() => {
                    let num = r.digits.take();
                    if let Ok(n) = num.parse::<usize>() {
                        r.go(n.saturating_sub(1))
                    }
                }
                K::space | K::Right | K::Down | K::Page_Down | K::Return => r.advance(),
                K::Left | K::Up | K::Page_Up | K::BackSpace => {
                    if let Some(i) = r.adjacent(-1) {
                        r.go(i)
                    }
                }
                _ => {
                    if let Some(ch) = k.to_unicode()
                        && ch.is_ascii_digit()
                    {
                        r.digits.borrow_mut().push(ch)
                    } else {
                        return glib::Propagation::Proceed;
                    }
                }
            }
            r.area.queue_draw();
            glib::Propagation::Stop
        });
        win.add_controller(key)
    }
}
