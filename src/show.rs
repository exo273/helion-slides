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
            .filter(|o| !o.hidden && o.effect > 0 && o.order > self.step.get())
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
                K::Home => {
                    if let Some(i) = r.deck.slides.iter().position(|s| !s.hidden) {
                        r.go(i)
                    }
                }
                K::End => {
                    if let Some(i) = r.deck.slides.iter().rposition(|s| !s.hidden) {
                        r.go(i)
                    }
                }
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
pub fn start(u: &Rc<Ui>, index: usize, console: bool) {
    editor::finish(u, false);
    let deck = u.deck.borrow().clone();
    let Some(first) = (index..deck.slides.len()).find(|&i| !deck.slides[i].hidden) else {
        u.error(tr("No hay diapositivas visibles"));
        return;
    };
    let screen = gtk::Window::builder()
        .application(&u.win.application().unwrap())
        .title("Meridian Slides")
        .build();
    let area = DrawingArea::new();
    screen.set_child(Some(&area));
    let presenter = gtk::Window::builder()
        .title(tr("Vista del presentador"))
        .default_width(880)
        .default_height(610)
        .build();
    let r = Rc::new(Run {
        deck,
        screen: screen.clone(),
        area: area.clone(),
        index: Cell::new(first),
        step: Cell::new(0),
        last: Cell::new(first),
        since: Cell::new(Instant::now()),
        mask: Cell::new(0),
        tool: Cell::new(0),
        laser: Cell::new(None),
        ink: Default::default(),
        digits: Default::default(),
        preview: DrawingArea::new(),
        next: DrawingArea::new(),
        notes: label("", "notes"),
        clock: label("", "title-2"),
        started: Instant::now(),
        console: presenter.clone(),
    });
    let weak = Rc::downgrade(&r);
    area.set_draw_func(move |_, c, w, h| {
        if let Some(r) = weak.upgrade() {
            r.render(c, w, h)
        }
    });
    let weak = Rc::downgrade(&r);
    let click = gtk::GestureClick::new();
    click.set_button(0);
    click.connect_pressed(move |g, _, x, y| {
        if let Some(r) = weak.upgrade() {
            if r.tool.get() == 1 || r.tool.get() == 2 {
                return;
            }
            if g.current_button() == 3 {
                if let Some(i) = r.adjacent(-1) {
                    r.go(i)
                }
                return;
            }
            let z = (r.area.width() as f64 / r.deck.w).min(r.area.height() as f64 / r.deck.h);
            let x = (x - r.area.width() as f64 / 2.) / z + r.deck.w / 2.;
            let y = (y - r.area.height() as f64 / 2.) / z + r.deck.h / 2.;
            if let Some(url) = r.deck.slides[r.index.get()]
                .objects
                .iter()
                .rev()
                .filter(|o| {
                    !o.hidden
                        && !(o.order > r.step.get() && (1..=3).contains(&o.effect)
                            || o.order <= r.step.get() && o.effect == 4)
                })
                .find_map(|o| render::link_at(&r.deck, o, x, y))
            {
                gtk::UriLauncher::new(&url).launch(Some(&r.screen), gio::Cancellable::NONE, |_| {});
                return;
            }
            if let Some(o) = r.deck.slides[r.index.get()]
                .objects
                .iter()
                .find(|o| o.kind == "media" && o.hit(x, y))
            {
                play(&r.screen, &o.text)
            } else {
                r.advance()
            }
        }
    });
    area.add_controller(click);
    let drag = gtk::GestureDrag::new();
    let weak = Rc::downgrade(&r);
    drag.connect_drag_begin(move |_, x, y| {
        if let Some(r) = weak.upgrade()
            && matches!(r.tool.get(), 1 | 2)
        {
            r.ink.borrow_mut().push((r.tool.get(), vec![(x, y)]))
        }
    });
    let weak = Rc::downgrade(&r);
    drag.connect_drag_update(move |g, dx, dy| {
        if let Some(r) = weak.upgrade()
            && matches!(r.tool.get(), 1 | 2)
            && let Some((x, y)) = g.start_point()
            && let Some((_, p)) = r.ink.borrow_mut().last_mut()
        {
            p.push((x + dx, y + dy));
            r.area.queue_draw()
        }
    });
    area.add_controller(drag);
    let motion = gtk::EventControllerMotion::new();
    let weak = Rc::downgrade(&r);
    motion.connect_motion(move |_, x, y| {
        if let Some(r) = weak.upgrade()
            && r.tool.get() == 3
        {
            r.laser.set(Some((x, y)));
            r.area.queue_draw()
        }
    });
    area.add_controller(motion);
    r.keys(&screen);
    let display = gtk::prelude::WidgetExt::display(&screen);
    let monitors = display.monitors();
    let current = u.win.surface().and_then(|s| display.monitor_at_surface(&s));
    let other = monitors
        .iter::<gdk::Monitor>()
        .flatten()
        .find(|m| Some(m) != current.as_ref());
    if let Some(m) = other.as_ref() {
        screen.fullscreen_on_monitor(m)
    } else {
        screen.fullscreen()
    }
    screen.present();
    if console {
        let col = Row::new(Vertical, 16);
        col.add_css_class("connections");
        presenter.set_child(Some(&col));
        col.append(&r.clock);
        let row = Row::new(Horizontal, 12);
        col.append(&row);
        for (next, pic) in [(false, &r.preview), (true, &r.next)] {
            pic.set_size_request(370, 240);
            pic.set_hexpand(true);
            let weak = Rc::downgrade(&r);
            pic.set_draw_func(move |_, c, w, h| {
                if let Some(r) = weak.upgrade()
                    && let Some(i) = if next {
                        r.adjacent(1)
                    } else {
                        Some(r.index.get())
                    }
                {
                    canvas::fit(c, &r.deck, w, h, 0.);
                    render::scene(c, &r.deck, i, None)
                }
            });
            row.append(pic)
        }
        r.notes.set_wrap(true);
        r.notes.set_valign(gtk::Align::Start);
        col.append(&scroll(&r.notes));
        let size = gtk::Scale::with_range(Horizontal, 12., 42., 1.);
        let notes = r.notes.clone();
        size.connect_value_changed(move |s| {
            let l = gtk::pango::AttrList::new();
            l.insert(gtk::pango::AttrSize::new((s.value() * 1024.) as i32));
            notes.set_attributes(Some(&l))
        });
        size.set_value(20.);
        col.append(&size);
        r.keys(&presenter);
        if other.is_some()
            && let Some(m) = current
        {
            presenter.fullscreen_on_monitor(&m)
        }
        presenter.present();
    }
    r.update();
    let weak = Rc::downgrade(&r);
    area.add_tick_callback(move |_, _| {
        let Some(r) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let dt = r.since.get().elapsed().as_secs_f64();
        let duration = r.deck.slides[r.index.get()].duration.max(0.05);
        if dt < duration + 0.12 {
            r.area.queue_draw()
        }
        if let Some(e) = r.next_effect()
            && (e.trigger == 1 || e.trigger == 2 && dt > duration + 0.15)
        {
            r.advance()
        }
        if console {
            let seconds = r.started.elapsed().as_secs();
            let clock = glib::DateTime::now_local()
                .unwrap()
                .format("%H:%M")
                .unwrap();
            r.clock.set_text(&format!(
                "{} / {}                  {:02}:{:02}              {clock}",
                r.index.get() + 1,
                r.deck.slides.len(),
                seconds / 60,
                seconds % 60
            ))
        }
        glib::ControlFlow::Continue
    });
    let keep = RefCell::new(Some(r));
    screen.connect_close_request(move |_| {
        if let Some(r) = keep.take() {
            r.console.close()
        }
        glib::Propagation::Proceed
    });
}
