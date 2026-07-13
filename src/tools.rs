use super::*;
fn dialog(u: &Rc<Ui>, title: &str) -> (gtk::Window, Row) {
    let win = gtk::Window::builder()
        .title(tr(title))
        .transient_for(&u.win)
        .modal(true)
        .default_width(420)
        .build();
    let col = Row::new(Vertical, 10);
    col.add_css_class("connections");
    win.set_child(Some(&col));
    (win, col)
}
fn apply(u: &Rc<Ui>, w: &gtk::Window, col: &Row, f: impl Fn(&Rc<Ui>) + 'static) {
    let weak = w.downgrade();
    let go = btn(u, "Aplicar", move |u| {
        f(u);
        if let Some(w) = weak.upgrade() {
            w.close()
        }
    });
    go.set_css_classes(&["suggested-action"]);
    col.append(&go);
    w.set_default_widget(Some(&go));
    w.present()
}
pub fn choice(u: &Rc<Ui>, name: &str, items: &[&str], f: impl Fn(&Rc<Ui>, usize) + 'static) {
    let (w, col) = dialog(u, name);
    let f = Rc::new(f);
    for (i, item) in items.iter().enumerate() {
        let f = f.clone();
        let win = w.downgrade();
        let b = btn(u, item, move |u| {
            if let Some(w) = win.upgrade() {
                w.close()
            }
            f(u, i)
        });
        b.remove_css_class("flat");
        col.append(&b)
    }
    w.present()
}
pub fn prompt(u: &Rc<Ui>, title: &str, value: &str, f: impl Fn(&Rc<Ui>, String) + 'static) {
    let (w, col) = dialog(u, title);
    let e = gtk::Entry::builder()
        .text(value)
        .activates_default(true)
        .build();
    col.append(&e);
    apply(u, &w, &col, move |u| f(u, e.text().to_string()))
}
fn fields(
    u: &Rc<Ui>,
    title: &str,
    items: &[(&str, f64, f64, f64)],
    f: impl Fn(&Rc<Ui>, Vec<f64>) + 'static,
) {
    let (w, col) = dialog(u, title);
    let mut fields = vec![];
    for &(name, value, min, max) in items {
        let row = Row::new(Horizontal, 8);
        let title = label(tr(name), "heading");
        title.set_hexpand(true);
        row.append(&title);
        let spin = gtk::SpinButton::with_range(min, max, if max <= 10. { 0.05 } else { 1. });
        spin.set_value(value);
        row.append(&spin);
        col.append(&row);
        fields.push(spin)
    }
    apply(u, &w, &col, move |u| {
        f(u, fields.iter().map(|s| s.value()).collect())
    })
}
fn selected(u: &Ui) -> Option<(usize, Obj)> {
    let j = *u.sel.borrow().last()?;
    Some((
        j,
        u.deck.borrow().slides[u.index.get()]
            .objects
            .get(j)?
            .clone(),
    ))
}
fn shape(u: &Rc<Ui>, kind: &str) {
    let mut o = Obj::new(
        kind,
        350.,
        240.,
        260.,
        if kind == "line" { 24. } else { 155. },
    );
    if kind == "line" {
        o.border = "accent".into();
        o.stroke = 5.
    } else {
        o.fill = "accent".into()
    }
    u.insert(o)
}
fn string_editor(u: &Rc<Ui>, title: &str, v: &str, f: impl Fn(&Rc<Ui>, String) + 'static) {
    let (w, col) = dialog(u, title);
    let head = gtk::HeaderBar::new();
    w.set_titlebar(Some(&head));
    let view = TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .build();
    let status = label("", "dim-label");
    spell::attach(&view, &head, &status);
    view.buffer().set_text(v);
    let p = scroll(&view);
    p.set_size_request(500, 220);
    col.append(&p);
    col.append(&status);
    let b = view.buffer();
    b.select_range(&b.start_iter(), &b.end_iter());
    apply(u, &w, &col, move |u| {
        f(u, b.text(&b.start_iter(), &b.end_iter(), true).into())
    })
}
fn data_editor(u: &Rc<Ui>, j: usize, o: Obj) {
    let (w, col) = dialog(
        u,
        if o.kind == "table" {
            "Tabla"
        } else {
            "Datos del gráfico"
        },
    );
    let grid = gtk::Grid::builder()
        .row_spacing(3)
        .column_spacing(3)
        .build();
    let pane = gtk::ScrolledWindow::builder()
        .child(&grid)
        .min_content_width(510)
        .min_content_height(260)
        .build();
    col.append(&pane);
    let mut fields = vec![];
    for (r, row) in o.rows().iter().enumerate() {
        let mut line = vec![];
        for (k, s) in row.iter().enumerate() {
            let e = gtk::Entry::builder().text(s).width_chars(13).build();
            grid.attach(&e, k as i32, r as i32, 1, 1);
            line.push(e)
        }
        fields.push(line)
    }
    let actions = Row::new(Horizontal, 4);
    if o.kind != "table" {
        for (name, mode) in [("Añadir dato", "+ Fila"), ("Quitar dato", "− Fila")] {
            let rows = fields.clone();
            let win = w.downgrade();
            let b = btn(u, name, move |u| {
                let text = rows
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|e| e.text().to_string())
                            .collect::<Vec<_>>()
                            .join("\t")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                u.change(|d, i| d.slides[i].objects[j].text = text);
                command(u, mode);
                if let Some(w) = win.upgrade() {
                    w.close()
                }
                edit(u)
            });
            actions.append(&b)
        }
        col.append(&actions)
    }
    apply(u, &w, &col, move |u| {
        let text = fields
            .iter()
            .map(|r| {
                r.iter()
                    .map(|e| e.text().replace(['\n', '\t'], " "))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n");
        u.change(|d, i| d.slides[i].objects[j].text = text)
    })
}
