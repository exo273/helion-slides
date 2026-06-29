use super::*;
fn transform(d: &Deck, w: i32, h: i32, m: f64) -> (f64, f64, f64) {
    let z = (((w as f64 - 2. * m) / d.w).min((h as f64 - 2. * m) / d.h)).max(0.01);
    ((w as f64 - z * d.w) / 2., (h as f64 - z * d.h) / 2., z)
}
pub fn fit(c: &cairo::Context, d: &Deck, w: i32, h: i32, m: f64) -> f64 {
    let (x, y, z) = transform(d, w, h, m);
    c.translate(x, y);
    c.scale(z, z);
    z
}
fn coords(u: &Ui, x: f64, y: f64) -> (f64, f64, f64) {
    let (a, b, z) = transform(&u.deck.borrow(), u.canvas.width(), u.canvas.height(), 30.);
    ((x - a) / z, (y - b) / z, z)
}
pub fn zoom(u: &Ui, z: f64) {
    u.zoom.set(z);
    let d = u.deck.borrow();
    let w = u.viewbox.width();
    let h = u.viewbox.height();
    let base = transform(&d, w, h, 30.).2 * z;
    u.canvas
        .set_size_request((base * d.w + 60.) as i32, (base * d.h + 60.) as i32);
    u.canvas.queue_draw()
}
fn line(c: &cairo::Context, x: f64, y: f64, u: f64, v: f64) {
    c.move_to(x, y);
    c.line_to(u, v);
    let _ = c.stroke();
}
fn draw(u: &Ui, c: &cairo::Context, w: i32, h: i32) {
    let d = u.deck.borrow();
    let i = u.index.get();
    let s = &d.slides[i];
    let dark = adw::StyleManager::default().is_dark();
    render::color(c, if dark { "#19191d" } else { "#e5e5e9" });
    let _ = c.paint();
    let z = fit(c, &d, w, h, 30.);
    for k in 1..10 {
        let a = k as f64 / z;
        c.rectangle(-a, 4. / z - a, d.w + 2. * a, d.h + 2. * a);
        c.set_source_rgba(0., 0., 0., 0.018);
        let _ = c.fill();
    }
    render::scene(c, &d, i, None);
    c.set_line_width(1. / z);
    if u.grid.get() {
        c.set_source_rgba(0.43, 0.48, 0.55, 0.34);
        for x in (0..d.w as usize).step_by(40) {
            line(c, x as f64, 0., x as f64, d.h)
        }
        for y in (0..d.h as usize).step_by(40) {
            line(c, 0., y as f64, d.w, y as f64)
        }
    }
    if u.rulers.get() {
        render::color(c, "#888990");
        c.set_font_size(10. / z);
        for k in (0..=(d.w.max(d.h) as usize)).step_by(20) {
            let p = k as f64;
            let h = if k % 100 == 0 { 10. } else { 4. } / z;
            if p <= d.w {
                line(c, p, -3. / z, p, -h);
                if k % 100 == 0 {
                    c.move_to(p, -14. / z);
                    let _ = c.show_text(&k.to_string());
                }
            }
            if p <= d.h {
                line(c, -3. / z, p, -h, p)
            }
        }
    }
    render::color(c, "#ef583a");
    let (gx, gy) = u.guides.get();
    if let Some(x) = gx {
        line(c, x, 0., x, d.h)
    }
    if let Some(y) = gy {
        line(c, 0., y, d.w, y)
    }
    if let Some([x, y, a, b]) = u.lasso.get() {
        c.rectangle(x, y, a, b);
        let _ = c.stroke();
    }
    for &j in u.sel.borrow().iter() {
        let Some(o) = s.objects.get(j) else { continue };
        c.set_line_width(2. / z);
        render::color(c, if o.locked { "#909090" } else { "#387eee" });
        c.rectangle(o.x, o.y, o.w, o.h);
        let _ = c.stroke();
        for (x, y) in [
            (o.x, o.y),
            (o.x + o.w, o.y),
            (o.x, o.y + o.h),
            (o.x + o.w, o.y + o.h),
        ] {
            let r = if x > o.x && y > o.y { 5. } else { 2.5 } / z;
            c.rectangle(x - r, y - r, 2. * r, 2. * r);
            let _ = c.fill();
        }
    }
}
fn snapping(
    d: &Deck,
    s: &Slide,
    ids: &[usize],
    axis: bool,
    pos: f64,
    size: f64,
    tol: f64,
) -> (f64, Option<f64>) {
    let max = if axis { d.w } else { d.h };
    let mut marks = vec![0., max / 2., max];
    let mut spans = vec![];
    for (j, o) in s.objects.iter().enumerate() {
        if !ids.contains(&j) {
            let (p, w) = if axis { (o.x, o.w) } else { (o.y, o.h) };
            marks.extend([p, p + w / 2., p + w]);
            spans.push((p, p + w))
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in spans.windows(2) {
        let gap = pair[1].0 - pair[0].1;
        if gap >= 0. {
            marks.extend([pair[1].1 + gap, pair[0].0 - gap]);
            if gap >= size {
                marks.push((pair[1].0 + pair[0].1) / 2.)
            }
        }
    }
    let mut best = (tol, None);
    for target in marks {
        for pt in [pos, pos + size * 0.5, pos + size] {
            if (target - pt).abs() < best.0.abs() {
                best = (target - pt, Some(target))
            }
        }
    }
    if best.1.is_some() { best } else { (0., None) }
}
