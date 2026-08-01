use super::*;

pub fn wire(u: &Rc<Ui>, body: &Row, bar: &gtk::HeaderBar) {
    let panel = &u.layers;
    panel.set_orientation(Vertical);
    panel.set_hexpand(false);
    panel.set_width_request(268);
    panel.add_css_class("layer-panel");
    let head = Row::new(Horizontal, 4);
    let title = label(tr("Capas"), "heading");
    title.set_hexpand(true);
    head.append(&title);
    head.append(&icon(u, "window-close-symbolic", "Cerrar", toggle));
    panel.append(&head);
    let order = Row::new(Horizontal, 3);
    for (sym, key) in [
        ("go-top-symbolic", "Al frente"),
        ("go-up-symbolic", "Subir"),
        ("go-down-symbolic", "Bajar"),
        ("go-bottom-symbolic", "Al fondo"),
    ] {
        let b = icon(u, sym, key, move |u| tools::command(u, key));
        b.set_hexpand(true);
        order.append(&b);
    }
    panel.append(&order);
    panel.append(&gtk::Separator::new(Horizontal));
    let list = scroll(&u.layer_rows);
    list.set_policy(gtk::PolicyType::External, gtk::PolicyType::Automatic);
    panel.append(&list);
    panel.set_visible(false);
    body.append(panel);
    bar.pack_end(&icon(u, "view-list-symbolic", "Capas", toggle));
}
pub fn toggle(u: &Rc<Ui>) {
    u.layers.set_visible(!u.layers.is_visible());
    refresh(u)
}

fn title(o: &Obj, j: usize) -> String {
    if !o.name.trim().is_empty() {
        return o.name.clone();
    }
    if o.kind == "text" && !o.text.trim().is_empty() {
        return o
            .text
            .trim()
            .lines()
            .next()
            .unwrap()
            .chars()
            .take(60)
            .collect();
    }
    let name = match o.kind.as_str() {
        "rect" => "Rectángulo",
        "ellipse" => "Elipse",
        "bubble" => "Bocadillo",
        "arrow" => "Flecha",
        "polygon" => "Polígono",
        "line" if o.connector.is_some() => "Conector",
        "line" => "Línea",
        "image" => "Imagen",
        "table" => "Tabla",
        "number" => "Número",
        "media" => "Audio y vídeo",
        "bar" | "pie" | "column" | "plot" => "Gráfico",
        "text" => "Texto",
        k => k,
    };
    format!("{} {}", tr(name), j + 1)
}

fn reorder(slide: &mut Slide, ids: &mut Vec<usize>, order: &[usize]) {
    for id in ids.iter_mut() {
        *id = order.iter().position(|i| i == id).unwrap()
    }
    slide.remap(order)
}
pub fn step(u: &Rc<Ui>, up: bool) {
    u.change(|d, i| {
        let s = &mut d.slides[i];
        let mut order: Vec<_> = (0..s.objects.len()).collect();
        let mut ids = u.sel.borrow_mut();
        let n = order.len();
        for k in 1..n {
            let (a, b) = if up { (n - k - 1, n - k) } else { (k, k - 1) };
            if ids.contains(&order[a]) && !ids.contains(&order[b]) {
                order.swap(a, b)
            }
        }
        reorder(s, &mut ids, &order)
    })
}

pub fn refresh(u: &Rc<Ui>) {
    if !u.layers.is_visible() {
        return;
    }
    let col = &u.layer_rows;
    while let Some(row) = col.first_child() {
        col.remove(&row)
    }
    let d = u.deck.borrow();
    let slide = &d.slides[u.index.get()];
    for (j, o) in slide.objects.iter().enumerate().rev() {
        let row = Row::new(Horizontal, 0);
        row.add_css_class("layer");
        if u.sel.borrow().contains(&j) {
            row.add_css_class("chosen")
        }
        let name = title(o, j);
        let item = btn(u, "", move |u| {
            editor::finish(u, false);
            let s = &u.deck.borrow().slides[u.index.get()];
            if s.objects[j].hidden {
                return;
            }
            u.sel.replace(s.group_ids(j));
            u.canvas.grab_focus();
            u.canvas.queue_draw();
            editor::sync(u);
            refresh(u)
        });
        let text = label(&name, "layer-title");
        if o.hidden {
            text.add_css_class("dim-label")
        }
        text.set_ellipsize(gtk::pango::EllipsizeMode::End);
        text.set_width_chars(1);
        text.set_max_width_chars(13);
        item.set_child(Some(&text));
        item.set_hexpand(true);
        item.set_tooltip_text(Some(&name));
        row.append(&item);
        row.append(&icon(u, "document-edit-symbolic", "Renombrar", move |u| {
            editor::finish(u, false);
            tools::prompt(u, "Renombrar", &name, move |u, s| {
                u.change(|d, i| d.slides[i].objects[j].name = s.trim().into())
            })
        }));
        row.append(&icon(
            u,
            if o.locked {
                "changes-allow-symbolic"
            } else {
                "changes-prevent-symbolic"
            },
            if o.locked { "Desbloquear" } else { "Bloquear" },
            move |u| {
                u.change(|d, i| {
                    let s = &mut d.slides[i];
                    let lock = !s.objects[j].locked;
                    for k in s.group_ids(j) {
                        s.objects[k].locked = lock
                    }
                })
            },
        ));
        row.append(&icon(
            u,
            if o.hidden {
                "view-conceal-symbolic"
            } else {
                "view-reveal-symbolic"
            },
            if o.hidden { "Mostrar" } else { "Ocultar" },
            move |u| {
                u.change(|d, i| {
                    let s = &mut d.slides[i];
                    let hide = !s.objects[j].hidden;
                    for k in s.group_ids(j) {
                        s.objects[k].hidden = hide;
                    }
                    u.sel.borrow_mut().retain(|&k| s.visible(&s.objects[k]));
                })
            },
        ));
        let src = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .build();
        src.connect_prepare(move |_, _, _| {
            Some(gdk::ContentProvider::for_value(&(j as i32).to_value()))
        });
        row.add_controller(src);
        let dst = gtk::DropTarget::new(i32::static_type(), gdk::DragAction::MOVE);
        let weak = Rc::downgrade(u);
        dst.connect_drop(move |_, value, _, _| {
            let (Some(u), Ok(from)) = (weak.upgrade(), value.get::<i32>()) else {
                return false;
            };
            u.change(|d, i| {
                let s = &mut d.slides[i];
                let mut order: Vec<_> = (0..s.objects.len()).collect();
                if from < 0 || from as usize >= order.len() {
                    return;
                }
                let id = order.remove(from as usize);
                order.insert(j, id);
                reorder(s, &mut u.sel.borrow_mut(), &order)
            });
            true
        });
        row.add_controller(dst);
        col.append(&row);
    }
}
