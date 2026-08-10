use super::*;
pub fn thumb(d: Rc<Deck>, i: usize, width: i32) -> DrawingArea {
    let a = DrawingArea::builder()
        .content_width(width)
        .content_height(width * 9 / 16)
        .build();
    a.set_draw_func(move |_, c, w, h| {
        canvas::fit(c, &d, w, h, 1.);
        render::scene(c, &d, i, None)
    });
    a
}
fn variant(d: &mut Deck, k: u32) {
    match k {
        1 => d.palette.swap(2, 3),
        2 => d.palette.swap(0, 1),
        _ => {}
    }
}
