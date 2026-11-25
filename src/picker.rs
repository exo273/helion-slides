use super::*;
use gtk::cairo::Context;

pub fn grid() -> gtk::Grid {
    gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(8)
        .column_homogeneous(true)
        .build()
}
pub fn mark(b: &Button, active: bool) {
    if active {
        b.add_css_class("picked")
    } else {
        b.remove_css_class("picked")
    }
}
pub fn card(b: &Button, name: &str, active: bool, draw: impl Fn(&Context, f64, f64) + 'static) {
    let v = Row::new(Vertical, 5);
    let a = DrawingArea::builder()
        .content_width(78)
        .content_height(54)
        .build();
    a.set_draw_func(move |_, c, w, h| draw(c, w as f64, h as f64));
    v.append(&a);
    let t = Label::new(Some(tr(name)));
    t.set_wrap(true);
    t.set_max_width_chars(16);
    t.set_justify(gtk::Justification::Center);
    t.add_css_class("heading");
    v.append(&t);
    b.set_child(Some(&v));
    b.set_tooltip_text(Some(tr(name)));
    b.remove_css_class("flat");
    b.add_css_class("visual-card");
    mark(b, active);
}

// The selection model stays independent of the preview widgets.
pub fn menu(
    model: &gtk::DropDown,
    names: &[&str],
    cols: i32,
    paint: impl Fn(&Button, usize),
) -> gtk::MenuButton {
    let header = gtk::MenuButton::new();
    let pop = gtk::Popover::new();
    let grid = grid();
    pop.set_child(Some(&grid));
    header.set_popover(Some(&pop));
    model
        .bind_property("sensitive", &header, "sensitive")
        .sync_create()
        .build();
    for (i, name) in names.iter().enumerate() {
        let b = Button::new();
        paint(&b, i);
        b.add_css_class("visual-card");
        let i = i as i32;
        let caption = tr(name).to_owned();
        let top = header.downgrade();
        let weak = b.downgrade();
        let refresh = move |m: &gtk::DropDown| {
            let active = m.selected() == i as u32;
            if let Some(b) = weak.upgrade() {
                mark(&b, active)
            }
            if active && let Some(top) = top.upgrade() {
                top.set_label(&caption)
            }
        };
        refresh(model);
        model.connect_selected_notify(refresh);
        let pop = pop.downgrade();
        let model = model.clone();
        b.connect_clicked(move |_| {
            if let Some(p) = pop.upgrade() {
                p.popdown()
            }
            model.set_selected(i as u32);
        });
        grid.attach(&b, i % cols, i / cols, 1, 1)
    }
    header
}

pub fn languages(model: &gtk::DropDown) -> gtk::MenuButton {
    let names = i18n::LANGUAGES.map(|(_, name)| name);
    let header = menu(model, &names, 3, |b, i| {
        let v = Row::new(Vertical, 2);
        let code = Label::new(Some(&i18n::LANGUAGES[i].0.to_uppercase()));
        code.add_css_class("dim-label");
        code.add_css_class("caption");
        v.append(&code);
        v.append(&Label::new(Some(names[i])));
        b.set_child(Some(&v));
    });
    header.set_tooltip_text(Some(tr("Idioma de la interfaz")));
    header
}
pub fn sizes(body: &Row, spin: &gtk::SpinButton) {
    let g = grid();
    for (i, n) in [
        8, 10, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 44, 48, 60, 72,
    ]
    .into_iter()
    .enumerate()
    {
        let b = Button::new();
        card(&b, &format!("{n} pt"), false, move |c, w, h| {
            c.set_source_rgb(0.33, 0.58, 0.94);
            c.set_font_size(9. + n as f64 * 0.54);
            if let Ok(e) = c.text_extents("Aa") {
                c.move_to(
                    (w - e.width()) / 2. - e.x_bearing(),
                    (h - e.height()) / 2. - e.y_bearing(),
                );
                let _ = c.show_text("Aa");
            }
        });
        track(&b, spin, n);
        let s = spin.clone();
        b.connect_clicked(move |_| s.set_value(n as f64));
        g.attach(&b, i as i32 % 4, i as i32 / 4, 1, 1)
    }
    body.prepend(&g);
}
fn track(b: &Button, s: &gtk::SpinButton, n: i32) {
    mark(b, s.value() == n as f64);
    let weak = b.downgrade();
    s.connect_value_changed(move |s| {
        if let Some(b) = weak.upgrade() {
            mark(&b, s.value() == n as f64)
        }
    });
}
fn blank(cols: i32, rows: i32) -> String {
    vec!["\t".repeat(cols as usize - 1); rows as usize].join("\n")
}
fn cell(x: f64, y: f64, w: i32, h: i32) -> (i32, i32) {
    (
        ((x * 10. / w.max(1) as f64) as i32 + 1).clamp(1, 10),
        ((y * 8. / h.max(1) as f64) as i32 + 1).clamp(1, 8),
    )
}
