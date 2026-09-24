// GTK retains the two immutable textures across frames. Only slide transitions
// use this path. Live content and the presenter preview keep the Cairo path.
use super::*;
use gtk::{graphene::Rect, subclass::prelude::*};
#[derive(Default)]
pub struct Stage {
    run: std::cell::OnceCell<std::rc::Weak<Run>>,
    cache: RefCell<Option<Pair>>,
}
#[glib::object_subclass]
impl ObjectSubclass for Stage {
    const NAME: &'static str = "MeridianStage";
    type Type = DisplayArea;
    type ParentType = DrawingArea;
}
impl ObjectImpl for Stage {}
impl DrawingAreaImpl for Stage {}
impl WidgetImpl for Stage {
    fn snapshot(&self, snap: &gtk::Snapshot) {
        let widget = self.obj();
        let Some(r) = self.run.get().and_then(std::rc::Weak::upgrade) else {
            return;
        };
        let (w, h) = (widget.width(), widget.height());
        let native = widget.native();
        let renderer = native.as_ref().and_then(|n| n.renderer());
        let accelerated = renderer.is_some_and(|v| {
            matches!(
                v.type_().name(),
                "GskVulkanRenderer" | "GskGLRenderer" | "GskNglRenderer"
            )
        });
        let duration = r.transition();
        if accelerated
            && r.tick.get() < duration
            && r.mask.get() == 0
            && r.ink.borrow().is_empty()
            && r.laser.get().is_none()
            && !r.deck.slides[r.index.get()]
                .objects
                .iter()
                .any(|o| o.kind == "media")
            && std::env::var_os("MERIDIAN_CAIRO").is_none()
        {
            let scale = native.and_then(|n| n.surface()).map_or(1., |s| s.scale());
            let (x, y, z) = canvas::transform(&r.deck, w, h, 0.);
            let bounds = Rect::new(
                x as f32,
                y as f32,
                (z * r.deck.w) as f32,
                (z * r.deck.h) as f32,
            );
            let size = (
                (scale * z * r.deck.w).round() as i32,
                (scale * z * r.deck.h).round() as i32,
            );
            let mut cache = self.cache.borrow_mut();
            if cache
                .as_ref()
                .is_none_or(|c| c.start != r.since.get() || c.size != size)
            {
                *cache = Pair::new(
                    &r.deck,
                    r.since.get(),
                    size,
                    r.last.get(),
                    &r.previous.borrow(),
                    r.index.get(),
                    &r.frame(),
                );
            }
            if let Some(pair) = cache.as_ref() {
                snap.append_color(&gdk::RGBA::BLACK, &Rect::new(0., 0., w as f32, h as f32));
                let t = (r.tick.get() / duration).clamp(0., 1.);
                pair.paint(
                    snap,
                    bounds,
                    r.deck.slides[r.index.get()].transition,
                    (t * t * (3. - 2. * t)) as f32,
                );
                return;
            }
        }
        self.cache.take();
        self.parent_snapshot(snap);
    }
}
glib::wrapper! {
 pub struct DisplayArea(ObjectSubclass<Stage>) @extends gtk::DrawingArea,gtk::Widget,@implements gtk::Accessible,gtk::Buildable,gtk::ConstraintTarget;
}
pub(super) fn area() -> DrawingArea {
    glib::Object::new::<DisplayArea>().upcast()
}
pub(super) fn bind(area: &DrawingArea, r: &Rc<Run>) {
    if let Some(a) = area.downcast_ref::<DisplayArea>() {
        let _ = a.imp().run.set(Rc::downgrade(r));
    }
}
struct Pair {
    start: Instant,
    size: (i32, i32),
    outgoing: gdk::MemoryTexture,
    incoming: gdk::MemoryTexture,
}
