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
pub fn edit(u: &Rc<Ui>) {
    let Some((j, o)) = selected(u) else { return };
    match o.kind.as_str() {
        "table" | "column" | "bar" | "plot" | "pie" => data_editor(u, j, o),
        "Mermaid" | "TeX" | "Pizarrón" => studio::launch(u, &o.kind, &o.text, Some(j)),
        "image" => command(u, "Propiedades"),
        "media" => show::media(u, &o.text),
        _ => string_editor(u, "Editar texto", &o.text, move |u, s| {
            u.change(|d, i| d.slides[i].objects[j].text = s)
        }),
    }
}
fn cell(u: &Rc<Ui>) {
    let Some((j, o)) = selected(u) else { return };
    if o.kind != "table" {
        return;
    }
    let rows = o.rows();
    let m = rows.first().map_or(1, Vec::len);
    let (w, col) = dialog(u, "Celda");
    let mut spins = vec![];
    for (key, max) in [
        ("Fila", rows.len()),
        ("Columna", m),
        ("Combinar columnas", m),
    ] {
        col.append(&label(tr(key), "heading"));
        let b = gtk::SpinButton::with_range(1., max.max(1) as f64, 1.);
        col.append(&b);
        spins.push(b)
    }
    let color = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    col.append(&label(tr("Fondo"), "heading"));
    col.append(&color);
    apply(u, &w, &col, move |u| {
        let mut v = spins.iter().map(|b| b.value_as_int() as usize);
        let (r, k, n) = (
            v.next().unwrap() - 1,
            v.next().unwrap() - 1,
            v.next().unwrap(),
        );
        let bg = hex(color.rgba());
        u.change(|d, i| {
            let o = &mut d.slides[i].objects[j];
            o.cells
                .retain(|a| a.0 != r || a.1 + a.2 <= k || a.1 >= k + n);
            o.cells.push((r, k, n, bg))
        })
    })
}
fn hex(c: gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.red() * 255.).round() as u8,
        (c.green() * 255.).round() as u8,
        (c.blue() * 255.).round() as u8
    )
}
fn paint(u: &Rc<Ui>, key: &'static str) {
    let dialog = gtk::ColorDialog::builder()
        .with_alpha(false)
        .title(tr(key))
        .build();
    let weak = Rc::downgrade(u);
    dialog.choose_rgba(Some(&u.win), None, gio::Cancellable::NONE, move |v| {
        let (Ok(c), Some(u)) = (v, weak.upgrade()) else {
            return;
        };
        let s = hex(c);
        match key {
            "Fondo" => u.change(|d, i| d.slides[i].bg = s),
            "Acento" => u.change(|d, _| d.palette[2] = s),
            _ => u.objects(|o| match key {
                "Color" => o.ink = s.clone(),
                "Borde" => o.border = s.clone(),
                "Degradado" => {
                    if o.fill.is_empty() {
                        o.fill = "accent".into()
                    }
                    o.gradient = s.clone()
                }
                _ => {
                    o.fill = s.clone();
                    o.gradient.clear()
                }
            }),
        }
    })
}
fn font(u: &Rc<Ui>, master: bool) {
    let weak = Rc::downgrade(u);
    gtk::FontDialog::new().choose_font(Some(&u.win), None, gio::Cancellable::NONE, move |res| {
        if let Ok(desc) = res
            && let Some(name) = desc.family()
            && let Some(u) = weak.upgrade()
        {
            if master {
                u.change(|d, _| d.font = name.into())
            } else {
                u.objects(|o| o.font = name.to_string())
            }
        }
    })
}
fn arrange(u: &Rc<Ui>, key: &str) {
    let mut ids = u.sel.borrow().clone();
    if ids.is_empty() {
        return;
    }
    u.change(|d, i| {
        let s = &mut d.slides[i];
        let objs = &mut s.objects;
        match key {
            "Eliminar" | "Al frente" | "Al fondo" => {
                let mut all: Vec<_> = (0..objs.len()).collect();
                if key == "Eliminar" {
                    all.retain(|j| !ids.contains(j));
                    u.sel.take();
                } else {
                    all.sort_by_key(|j| ids.contains(j) == (key == "Al frente"));
                    u.sel.replace(
                        ids.iter()
                            .filter_map(|j| all.iter().position(|k| k == j))
                            .collect(),
                    );
                }
                s.remap(&all)
            }
            "Agrupar" | "Desagrupar" => {
                let group = if key == "Agrupar" {
                    objs.iter()
                        .map(|o| o.group)
                        .max()
                        .unwrap_or(0)
                        .saturating_add(1)
                } else {
                    0
                };
                for j in ids {
                    objs[j].group = group
                }
            }
            "Conector" if ids.len() == 2 => {
                let mut o = Obj::new("line", 0., 0., 1., 1.);
                o.connector = Some((ids[0], ids[1]));
                o.stroke = 3.;
                objs.push(o)
            }
            "Distribuir H" | "Distribuir V" if ids.len() > 2 => {
                let hor = key == "Distribuir H";
                let axis = |o: &Obj| if hor { o.center().0 } else { o.center().1 };
                ids.sort_by(|a, b| axis(&objs[*a]).total_cmp(&axis(&objs[*b])));
                let first = axis(&objs[ids[0]]);
                let step = (axis(&objs[*ids.last().unwrap()]) - first) / (ids.len() - 1) as f64;
                for (n, &j) in ids.iter().enumerate() {
                    let o = &mut objs[j];
                    if o.locked {
                        continue;
                    }
                    let p = first + n as f64 * step;
                    if hor {
                        o.x = p - o.w / 2.
                    } else {
                        o.y = p - o.h / 2.
                    }
                }
            }
            _ => {
                let first = objs[ids[0]].clone();
                let multi = ids.len() > 1;
                for j in ids {
                    let o = &mut objs[j];
                    if o.locked {
                        continue;
                    }
                    match key {
                        "Centrar H" => {
                            o.x = (if multi { first.center().0 } else { d.w / 2. }) - o.w / 2.
                        }
                        "Centrar V" => {
                            o.y = (if multi { first.center().1 } else { d.h / 2. }) - o.h / 2.
                        }
                        "Alinear borde" => o.x = if multi { first.x } else { 0. },
                        _ => {}
                    }
                }
            }
        }
    })
}
