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
pub fn fields(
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
    spell::attach(&view, &head, &status, None);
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
        "text" => editor::start(u, Some(j), None, None),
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
pub fn paint(u: &Rc<Ui>, key: &'static str) {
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
        if editor::active(&u) && matches!(key, "Color" | "Resaltado") {
            editor::format(&u, key, &s);
            return;
        }
        match key {
            "Fondo" => u.change(|d, i| d.slides[i].bg = s),
            "Acento" => u.change(|d, _| d.palette[2] = s),
            _ => u.objects(|o| match key {
                "Color" => {
                    o.ink = s.clone();
                    for r in &mut o.runs {
                        r.style.ink = None
                    }
                }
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
pub fn font(u: &Rc<Ui>, master: bool) {
    let weak = Rc::downgrade(u);
    gtk::FontDialog::new().choose_font(Some(&u.win), None, gio::Cancellable::NONE, move |res| {
        if let Ok(desc) = res
            && let Some(name) = desc.family()
            && let Some(u) = weak.upgrade()
        {
            if !master && editor::active(&u) {
                editor::format(&u, "Fuente", name.as_str());
                return;
            }
            if master {
                u.change(|d, _| d.font = name.into())
            } else {
                u.objects(|o| {
                    o.font = name.to_string();
                    for r in &mut o.runs {
                        r.style.font = None
                    }
                })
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
pub fn command(u: &Rc<Ui>, key: &'static str) {
    if editor::command(u, key) {
        return;
    }
    if matches!(key, "Resaltado" | "Enlace" | "Quitar resaltado") {
        if let Some((j, o)) = selected(u)
            && o.kind == "text"
        {
            editor::start(u, Some(j), None, None);
            let b = u.editor.view.buffer();
            b.select_range(&b.start_iter(), &b.end_iter());
            editor::command(u, key);
        }
        return;
    }
    match key {
        "Guardar como" => files::save(u, true),
        "Exportar" => files::export(u),
        "Plantilla" => files::save_template(u),
        "Abrir plantilla" => files::templates(u),
        "Nueva diapositiva" => choice(u, key, &LAYOUTS, |u, n| u.add(Some(n))),
        "Duplicar diapositiva" => u.add(None),
        "Sección" => {
            let s = u.deck.borrow().slides[u.index.get()].section.clone();
            prompt(u, key, &s, |u, v| u.change(|d, i| d.slides[i].section = v))
        }
        "Editar" => edit(u),
        "Copiar" | "Cortar" | "Duplicar" => {
            let mut ids = u.sel.borrow().clone();
            ids.sort();
            let mut s = u.deck.borrow().slides[u.index.get()].clone();
            s.remap(&ids);
            if s.objects.is_empty() {
                return;
            }
            if key == "Duplicar" {
                paste_objects(u, &s.objects);
                return;
            }
            let text = s
                .objects
                .iter()
                .map(|o| o.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let provider = gdk::ContentProvider::for_value(&text.to_value());
            let cb = gtk::prelude::WidgetExt::clipboard(&u.win);
            if cb.set_content(Some(&provider)).is_ok() {
                u.clip.replace(Some((provider, s.objects)));
                if key == "Cortar" {
                    arrange(u, "Eliminar")
                }
            }
        }
        "Pegar" => {
            let cb = gtk::prelude::WidgetExt::clipboard(&u.win);
            if let Some((owner, objects)) = u.clip.borrow().as_ref()
                && cb.content().as_ref() == Some(owner)
            {
                paste_objects(u, objects);
                return;
            }
            let weak = Rc::downgrade(u);
            cb.read_text_async(gio::Cancellable::NONE, move |v| {
                if let Ok(Some(s)) = v
                    && let Some(u) = weak.upgrade()
                {
                    u.insert(Obj::text(&s, 120., 120., 600., 240., 32., false))
                }
            });
        }
        "Fuente" => font(u, false),
        "Fuente maestra" => font(u, true),
        "Tamaño" => {
            let s = selected(u).map_or(32., |v| v.1.size);
            fields(u, key, &[("Tamaño", s, 6., 400.)], |u, v| {
                u.objects(|o| {
                    o.size = v[0];
                    for r in &mut o.runs {
                        r.style.size = None
                    }
                })
            })
        }
        "Color" | "Relleno" | "Borde" | "Degradado" | "Fondo" | "Acento" => paint(u, key),
        "Paleta" => {
            let (w, col) = dialog(u, key);
            let mut colors = vec![];
            for (k, s) in u.deck.borrow().palette.iter().enumerate() {
                let b = gtk::ColorDialogButton::new(Some(
                    gtk::ColorDialog::builder().with_alpha(false).build(),
                ));
                b.set_rgba(&gdk::RGBA::parse(s).unwrap_or(gdk::RGBA::BLACK));
                let row = Row::new(Horizontal, 10);
                row.append(&b);
                row.append(&label(
                    tr(["Fondo", "Texto", "Acento", "Color"][k]),
                    "heading",
                ));
                col.append(&row);
                colors.push(b)
            }
            apply(u, &w, &col, move |u| {
                u.change(|d, _| {
                    for (i, b) in colors.iter().enumerate() {
                        d.palette[i] = hex(b.rgba())
                    }
                })
            })
        }
        "Estilos" => choice(
            u,
            key,
            &["Título", "Subtítulo", "Texto", "Acento", "Sombra"],
            |u, k| {
                u.objects(|o| {
                    o.size = [60., 42., 30., 32., 32.][k];
                    o.bold = k == 0 || k == 3;
                    o.shadow = k == 4;
                    o.ink = if k == 3 { "paper" } else { "ink" }.into();
                    o.fill = if k == 3 { "accent" } else { "" }.into()
                })
            },
        ),
        "Comprimir imágenes" => u.objects(|o| {
            if o.kind == "image"
                && let Some(p) = render::pix(&o.data)
            {
                let f = (1600. / p.width().max(p.height()) as f64).min(1.);
                if let Some(scaled) = p.scale_simple(
                    (p.width() as f64 * f).max(1.) as i32,
                    (p.height() as f64 * f).max(1.) as i32,
                    gtk::gdk_pixbuf::InterpType::Bilinear,
                ) && let Ok(b) = scaled.save_to_bufferv("png", &[])
                {
                    let v = glib::base64_encode(&b).to_string();
                    if v.len() < o.data.len() {
                        o.data = Rc::new(v)
                    }
                }
            }
        }),
        "Propiedades" => {
            if let Some((_, o)) = selected(u) {
                fields(
                    u,
                    key,
                    &[
                        ("Rotación", o.angle, -360., 360.),
                        ("Opacidad", o.opacity, 0., 1.),
                        ("Borde", o.stroke, 0., 30.),
                        ("Recorte", o.crop, 1., 5.),
                        ("Interlineado", o.spacing, 0.5, 4.),
                        ("Párrafos", o.gap, 0., 64.),
                        ("Columnas", o.columns as f64, 1., 4.),
                    ],
                    |u, v| {
                        u.objects(|o| {
                            o.angle = v[0];
                            o.opacity = v[1];
                            o.stroke = v[2];
                            o.crop = v[3];
                            o.spacing = v[4];
                            o.gap = v[5];
                            o.columns = v[6] as usize
                        })
                    },
                )
            }
        }
        "Texto" => editor::start(u, None, None, None),
        "Forma" => choice(
            u,
            key,
            &[
                "Rectángulo",
                "Elipse",
                "Línea",
                "Flecha",
                "Polígono",
                "Bocadillo",
            ],
            |u, n| {
                shape(
                    u,
                    ["rect", "ellipse", "line", "arrow", "polygon", "bubble"][n],
                )
            },
        ),
        "Imagen" | "Logo" | "Audio y vídeo" => files::media(u, key),
        "Mermaid" | "TeX" | "Pizarrón" => studio::launch(u, key, "", None),
        "Número" => u.insert(Obj::new("number", 1100., 610., 100., 65.)),
        "Tabla" => fields(
            u,
            key,
            &[("Filas", 4., 1., 80.), ("Columnas", 3., 1., 32.)],
            |u, v| {
                let mut o = Obj::new("table", 180., 180., 800., 320.);
                o.size = 23.;
                o.text = (0..v[0] as usize)
                    .map(|r| {
                        (0..v[1] as usize)
                            .map(|k| {
                                format!(
                                    "{} {}",
                                    if r == 0 { tr("Columna") } else { tr("Celda") },
                                    k + 1
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\t")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                u.insert(o);
                edit(u)
            },
        ),
        "Celda" => cell(u),
        "+ Fila" | "− Fila" | "+ Columna" | "− Columna" => u.objects(|o| {
            if o.kind == "table"
                || matches!(o.kind.as_str(), "bar" | "column" | "pie" | "plot")
                    && key.ends_with("Fila")
            {
                let mut rows = o.rows();
                let n = rows.first().map_or(1, Vec::len);
                match key {
                    "+ Fila" if rows.len() < 80 => rows.push(if o.kind == "table" {
                        vec![" ".into(); n]
                    } else {
                        vec!["X".into(), "10".into()]
                    }),
                    "− Fila" if rows.len() > 1 => {
                        rows.pop();
                    }
                    "+ Columna" if n < 32 => {
                        for r in &mut rows {
                            r.push(" ".into())
                        }
                    }
                    "− Columna" if n > 1 => {
                        for r in &mut rows {
                            r.pop();
                        }
                    }
                    _ => return,
                }
                o.text = rows
                    .into_iter()
                    .map(|r| r.join("\t"))
                    .collect::<Vec<_>>()
                    .join("\n");
                o.cells.retain(|a| {
                    a.0 < o.text.lines().count()
                        && a.1 < o.text.lines().next().unwrap_or("").split('\t').count()
                })
            }
        }),
        "Gráfico" => choice(
            u,
            key,
            &["Columnas", "Barras", "Líneas", "Circular"],
            |u, n| {
                let mut o = Obj::new(["column", "bar", "plot", "pie"][n], 220., 190., 720., 360.);
                o.size = 20.;
                o.text = "A\t25\nB\t50\nC\t40\nD\t70".into();
                u.insert(o);
                edit(u)
            },
        ),
        "Temas" => {
            let (w, col) = dialog(u, key);
            for (n, (name, p)) in THEMES.iter().enumerate() {
                let weak = w.downgrade();
                let b = btn(u, "", move |u| {
                    u.change(|d, _| {
                        d.palette = THEMES[n].1.map(str::to_owned);
                        for s in &mut d.slides {
                            s.bg.clear()
                        }
                    });
                    if let Some(w) = weak.upgrade() {
                        w.close()
                    }
                });
                let l = Label::new(None);
                l.set_markup(&format!("<span foreground='{}'>●</span> <span foreground='{}'>●</span> <span foreground='{}'>●</span>    {}",p[1],p[2],p[3],name));
                b.set_child(Some(&l));
                col.append(&b)
            }
            w.present()
        }
        "16∶9" | "16∶10" | "4∶3" => u.change(|d, _| {
            d.size(
                1280.,
                match key {
                    "16∶9" => 720.,
                    "16∶10" => 800.,
                    _ => 960.,
                },
            )
        }),
        "Personalizado" => fields(
            u,
            key,
            &[("Ancho", 1280., 320., 4096.), ("Alto", 720., 240., 4096.)],
            |u, v| u.change(|d, _| d.size(v[0], v[1])),
        ),
        "Pie de página" => {
            let s = u.deck.borrow().footer.clone();
            prompt(u, key, &s, |u, v| u.change(|d, _| d.footer = v))
        }
        "Numeración" => u.change(|d, _| d.numbers ^= true),
        "Ninguna" | "Desvanecer" | "Deslizar" | "Empujar" => u.change(|d, i| {
            d.slides[i].transition = ["Ninguna", "Desvanecer", "Deslizar", "Empujar"]
                .iter()
                .position(|k| *k == key)
                .unwrap()
        }),
        "Duración" => fields(u, key, &[("Segundos", 0.45, 0.05, 5.)], |u, v| {
            u.change(|d, i| d.slides[i].duration = v[0])
        }),
        "Aplicar a todas" => u.change(|d, i| {
            let (t, h) = (d.slides[i].transition, d.slides[i].duration);
            for s in &mut d.slides {
                s.transition = t;
                s.duration = h
            }
        }),
        "Orden" => fields(
            u,
            key,
            &[(
                "Orden",
                selected(u).map_or(1., |p| p.1.order as f64),
                1.,
                100.,
            )],
            |u, v| u.objects(|o| o.order = v[0] as usize),
        ),
        "Desde el principio" => show::start(u, 0, false),
        "Desde aquí" => show::start(u, u.index.get(), false),
        "Vista del presentador" => show::start(u, u.index.get(), true),
        "Ocultar" => u.change(|d, i| d.slides[i].hidden ^= true),
        "Comentario" => {
            let s = u.deck.borrow().slides[u.index.get()].comment.clone();
            string_editor(u, key, &s, |u, v| u.change(|d, i| d.slides[i].comment = v))
        }
        "Cuadrícula" | "Reglas" | "Guías" => {
            let b = match key {
                "Reglas" => &u.rulers,
                "Guías" => &u.snap,
                _ => &u.grid,
            };
            b.set(!b.get());
            u.canvas.queue_draw();
            u.status
                .set_text(&format!("{}  {}", tr(key), if b.get() { "✓" } else { "—" }))
        }
        "Claro" | "Oscuro" | "Sistema" => {
            scheme(key);
            if let Err(e) = atomic(&data().join("theme"), key.as_bytes()) {
                u.error(&e.to_string())
            }
        }
        "Eliminar" | "Al frente" | "Al fondo" | "Agrupar" | "Desagrupar" | "Centrar H"
        | "Centrar V" | "Alinear borde" | "Distribuir H" | "Distribuir V" | "Conector" => {
            arrange(u, key)
        }
        _ => u.objects(|o| match key {
            "Negrita" => {
                o.bold ^= true;
                for r in &mut o.runs {
                    r.style.bold = None
                }
            }
            "Cursiva" => {
                o.italic ^= true;
                for r in &mut o.runs {
                    r.style.italic = None
                }
            }
            "Subrayado" => {
                o.underline ^= true;
                for r in &mut o.runs {
                    r.style.underline = None
                }
            }
            "Tachado" => o.strike ^= true,
            "Autoajuste" => o.fit ^= true,
            "Superíndice" => o.script = if o.script == 1 { 0 } else { 1 },
            "Subíndice" => o.script = if o.script == 2 { 0 } else { 2 },
            "Izquierda" => o.align = 0,
            "Centro" => o.align = 1,
            "Derecha" => o.align = 2,
            "Viñetas" => {
                o.list = if o.para(0).list == 1 { 0 } else { 1 };
                for p in &mut o.paras {
                    p.list = o.list
                }
            }
            "Lista numerada" => {
                o.list = if o.para(0).list == 2 { 0 } else { 2 };
                for p in &mut o.paras {
                    p.list = o.list
                }
            }
            "Bloquear" => o.locked ^= true,
            "Punteado" => o.dashed ^= true,
            "Sombra" => o.shadow ^= true,
            "Recorte circular" => o.oval ^= true,
            "Sin relleno" => o.fill.clear(),
            "Al hacer clic" => o.trigger = 0,
            "Con la anterior" => o.trigger = 1,
            "Después de la anterior" => o.trigger = 2,
            _ => {
                if let Some(n) = [
                    "Sin efecto",
                    "Aparecer",
                    "Fundido",
                    "Entrar",
                    "Salir",
                    "Énfasis",
                ]
                .iter()
                .position(|k| *k == key)
                {
                    o.effect = n
                }
            }
        }),
    }
}
const TABS: &[(&str, &[&str])] = &[
    (
        "Inicio",
        &[
            "Nueva diapositiva",
            "|",
            "Pegar",
            "Copiar",
            "Cortar",
            "|",
            "Fuente",
            "Tamaño",
            "Negrita",
            "Cursiva",
            "Subrayado",
            "Color",
            "Resaltado",
            "Enlace",
            "|",
            "Izquierda",
            "Centro",
            "Derecha",
            "Viñetas",
            "Lista numerada",
            "|",
            "Forma",
            "Relleno",
            "Estilos",
            "Editar",
        ],
    ),
    (
        "Insertar",
        &[
            "Texto",
            "Imagen",
            "Forma",
            "Conector",
            "|",
            "Tabla",
            "Gráfico",
            "Mermaid",
            "Pizarrón",
            "TeX",
            "|",
            "Audio y vídeo",
            "Número",
        ],
    ),
    (
        "Formato",
        &[
            "Propiedades",
            "Relleno",
            "Sin relleno",
            "Degradado",
            "Borde",
            "Punteado",
            "Sombra",
            "Recorte circular",
            "Comprimir imágenes",
            "|",
            "Quitar resaltado",
            "Tachado",
            "Superíndice",
            "Subíndice",
            "Autoajuste",
        ],
    ),
    (
        "Organizar",
        &[
            "Al frente",
            "Al fondo",
            "Bloquear",
            "Agrupar",
            "Desagrupar",
            "|",
            "Centrar H",
            "Centrar V",
            "Alinear borde",
            "Distribuir H",
            "Distribuir V",
        ],
    ),
    (
        "Diseño",
        &[
            "Temas",
            "Paleta",
            "Acento",
            "Fondo",
            "|",
            "16∶9",
            "16∶10",
            "4∶3",
            "Personalizado",
            "|",
            "Logo",
            "Pie de página",
            "Fuente maestra",
            "Numeración",
        ],
    ),
    (
        "Transiciones",
        &[
            "Ninguna",
            "Desvanecer",
            "Deslizar",
            "Empujar",
            "|",
            "Duración",
            "Aplicar a todas",
            "Desde aquí",
        ],
    ),
    (
        "Animaciones",
        &[
            "Sin efecto",
            "Aparecer",
            "Fundido",
            "Entrar",
            "Énfasis",
            "Salir",
            "|",
            "Orden",
            "Al hacer clic",
            "Con la anterior",
            "Después de la anterior",
        ],
    ),
    (
        "Presentación",
        &[
            "Desde el principio",
            "Desde aquí",
            "Vista del presentador",
            "Ocultar",
            "Sección",
            "Duplicar diapositiva",
        ],
    ),
    (
        "Revisar y vista",
        &[
            "Comentario",
            "Reglas",
            "Cuadrícula",
            "Guías",
            "|",
            "Sistema",
            "Claro",
            "Oscuro",
        ],
    ),
    (
        "Tabla",
        &[
            "Editar",
            "Celda",
            "+ Fila",
            "− Fila",
            "+ Columna",
            "− Columna",
            "Borde",
            "Propiedades",
        ],
    ),
    (
        "Archivo",
        &["Guardar como", "Exportar", "Plantilla", "Abrir plantilla"],
    ),
];
fn action(u: &Rc<Ui>, key: &'static str) -> Button {
    let sym = match key {
        "Negrita" => "format-text-bold-symbolic",
        "Cursiva" => "format-text-italic-symbolic",
        "Subrayado" => "format-text-underline-symbolic",
        "Copiar" => "edit-copy-symbolic",
        "Cortar" => "edit-cut-symbolic",
        "Pegar" => "edit-paste-symbolic",
        "Izquierda" => "format-justify-left-symbolic",
        "Centro" => "format-justify-center-symbolic",
        "Derecha" => "format-justify-right-symbolic",
        "Viñetas" => "view-list-bullet-symbolic",
        "Lista numerada" => "view-list-ordered-symbolic",
        _ => "",
    };
    let f = move |u: &Rc<Ui>| command(u, key);
    if !sym.is_empty() {
        let button = icon(u, sym, key, f);
        u.editor.buttons.borrow_mut().push((key, button.clone()));
        return button;
    }
    let b = btn(u, key, f);
    if key == "Tamaño" {
        b.set_tooltip_text(Some(tr(key)));
        b.set_width_request(78)
    }
    u.editor.buttons.borrow_mut().push((key, b.clone()));
    if key == "Nueva diapositiva" {
        b.set_label(&format!("＋  {}  ▾", tr(key)));
        b.add_css_class("heading")
    }
    b
}
pub fn ribbon(u: &Rc<Ui>, root: &Row) {
    let tabs = Row::new(Horizontal, 3);
    tabs.add_css_class("tabs");
    let tools = Row::new(Horizontal, 2);
    tools.add_css_class("ribbon");
    for row in [&tabs, &tools] {
        root.append(
            &gtk::ScrolledWindow::builder()
                .vscrollbar_policy(gtk::PolicyType::Never)
                .propagate_natural_height(true)
                .child(row)
                .build(),
        )
    }
    let mut group = None;
    for &(name, items) in TABS {
        let t = gtk::ToggleButton::with_label(tr(name));
        t.add_css_class("flat");
        t.set_group(group.as_ref());
        group.get_or_insert_with(|| t.clone());
        tabs.append(&t);
        let row = tools.clone();
        let weak = Rc::downgrade(u);
        t.connect_toggled(move |b| {
            if b.is_active()
                && let Some(u) = weak.upgrade()
            {
                u.editor.buttons.borrow_mut().clear();
                while let Some(c) = row.first_child() {
                    row.remove(&c)
                }
                for &key in items {
                    if key == "|" {
                        row.append(&gtk::Separator::new(Vertical))
                    } else {
                        row.append(&action(&u, key))
                    }
                }
                editor::sync(&u);
            }
        });
        if name == "Inicio" {
            t.set_active(true)
        }
    }
}
pub fn context(u: &Rc<Ui>, x: f64, y: f64) {
    let p = gtk::Popover::new();
    let col = Row::new(Vertical, 2);
    p.set_child(Some(&col));
    p.set_parent(&u.canvas);
    p.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    for key in [
        "Editar",
        "Propiedades",
        "Cortar",
        "Copiar",
        "Pegar",
        "Duplicar",
        "Al frente",
        "Al fondo",
        "Agrupar",
        "Desagrupar",
        "Bloquear",
        "Eliminar",
    ] {
        let pop = p.downgrade();
        let b = btn(u, key, move |u| {
            if let Some(p) = pop.upgrade() {
                p.popdown()
            }
            command(u, key)
        });
        col.append(&b)
    }
    p.connect_closed(|p| p.unparent());
    p.popup()
}

pub fn scheme(key: &str) {
    adw::StyleManager::default().set_color_scheme(match key {
        "Claro" => adw::ColorScheme::ForceLight,
        "Oscuro" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::Default,
    })
}

fn paste_objects(u: &Rc<Ui>, items: &[Obj]) {
    u.change(|d, i| {
        let objects = &mut d.slides[i].objects;
        let start = objects.len();
        append_copy(objects, items);
        u.sel.replace((start..objects.len()).collect());
    })
}
fn append_copy(objects: &mut Vec<Obj>, items: &[Obj]) {
    let start = objects.len();
    let mut groups = std::collections::HashMap::new();
    let mut next = 1;
    for mut o in items.iter().cloned() {
        o.x += 20.;
        o.y += 20.;
        if o.group != 0 {
            o.group = *groups.entry(o.group).or_insert_with(|| {
                while objects.iter().any(|o| o.group == next) {
                    next += 1
                }
                next
            });
        }
        o.connector = o.connector.map(|(a, b)| (a + start, b + start));
        objects.push(o)
    }
}
#[test]
fn copied_groups_are_independent() {
    let mut objs: Vec<_> = [1, 1, 3, 3, 0]
        .into_iter()
        .map(|group| Obj {
            group,
            ..Obj::default()
        })
        .collect();
    objs[4].connector = Some((0, 2));
    let items = objs.clone();
    append_copy(&mut objs, &items);
    assert_eq!(objs[9].connector, Some((5, 7)));
    assert_eq!(objs[5].group, objs[6].group);
    assert_eq!(objs[7].group, objs[8].group);
    assert_ne!(objs[5].group, objs[7].group);
    assert!(![0, 1, 3].contains(&objs[5].group));
}
