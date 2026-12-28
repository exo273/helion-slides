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
pub fn open(u: &Rc<Ui>, key: &'static str) {
    let i = u.index.get();
    let mut d = u.deck.borrow().style_only();
    let mut index = i;
    if key == "Temas" && u.deck.borrow().slides[i].local.is_some() {
        index = u
            .deck
            .borrow()
            .slides
            .iter()
            .position(|s| s.local.is_none())
            .unwrap_or(i);
    }
    d.slides.push(u.deck.borrow().slides[index].clone());
    if key == "Nueva diapositiva" {
        index += 1
    }
    let mut items = vec![];
    let mut selected = 0;
    match key {
        "Temas" => {
            d.slides[0].local = None;
            for (j, (name, p)) in THEMES.iter().enumerate() {
                let mut t = d.clone();
                t.palette = p.map(String::from);
                if t.palette == d.palette {
                    selected = j
                }
                items.push((name.to_string(), Rc::new(t)))
            }
        }
        "Abrir plantilla" => {
            for (j, layouts) in [(0, [0, 1, 2, 6]), (1, [0, 3, 7, 4]), (5, [0, 7, 2, 6])] {
                let (name, p) = THEMES[j];
                let t = Deck {
                    palette: p.map(String::from),
                    slides: layouts.map(Slide::layout).to_vec(),
                    ..Default::default()
                };
                items.push((name.into(), Rc::new(t)))
            }
            let mut paths = fs::read_dir(data().join("templates"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|v| v == "mslide"))
                .collect::<Vec<_>>();
            paths.sort();
            for p in paths {
                match office::read(&p) {
                    Ok(t) => items.push((
                        p.file_stem().unwrap_or_default().to_string_lossy().into(),
                        Rc::new(t),
                    )),
                    Err(e) => u.error(&e),
                }
            }
        }
        _ => {
            if key == "Cambiar diseño" {
                selected = d.slides[0].layout_id.unwrap_or(1)
            }
            for (j, name) in LAYOUTS.iter().enumerate() {
                let mut t = d.clone();
                if key == "Cambiar diseño" {
                    t.relayout(0, j, false)
                } else {
                    t.slides[0] = t.layout(j)
                }
                items.push((tr(name).to_owned(), Rc::new(t)))
            }
        }
    }
    let (w, col) = tools::dialog(u, key);
    w.set_default_size(940, 600);
    let body = Row::new(Horizontal, 18);
    let grid = gtk::Grid::builder()
        .column_spacing(6)
        .row_spacing(6)
        .build();
    let left = scroll(&grid);
    left.set_width_request(402);
    body.append(&left);
    let right = Row::new(Vertical, 10);
    right.set_hexpand(true);
    body.append(&right);
    col.append(&body);
    let title = label("", "title-3");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    right.append(&title);
    let area = DrawingArea::builder().vexpand(true).build();
    right.append(&area);
    let bar = Row::new(Horizontal, 6);
    right.append(&bar);
    let variants = gtk::DropDown::from_strings(&[tr("Original"), tr("Acento"), tr("Invertir")]);
    if matches!(key, "Temas" | "Abrir plantilla") {
        bar.append(&variants)
    }
    let items = Rc::new(items);
    let current = Rc::new(Cell::new(selected));
    let page = Rc::new(Cell::new(0usize));
    let count = label("", "dim-label");
    count.set_hexpand(true);
    let update = Rc::new({
        let items = items.clone();
        let current = current.clone();
        let page = page.clone();
        let area = area.clone();
        let count = count.clone();
        move || {
            let (name, t) = &items[current.get()];
            title.set_text(name);
            count.set_text(&format!("{} / {}", page.get() + 1, t.slides.len()));
            area.queue_draw()
        }
    });
    if key == "Abrir plantilla" {
        bar.append(&count);
        for (sym, step) in [("go-previous-symbolic", -1isize), ("go-next-symbolic", 1)] {
            let items = items.clone();
            let current = current.clone();
            let page = page.clone();
            let update = update.clone();
            bar.append(&icon(u, sym, key, move |_| {
                let len = items[current.get()].1.slides.len();
                page.set((page.get() as isize + step).rem_euclid(len as isize) as usize);
                update()
            }))
        }
    }
    {
        let items = items.clone();
        let current = current.clone();
        let variants = variants.downgrade();
        let page = page.clone();
        area.set_draw_func(move |_, c, w, h| {
            let t = &items[current.get()].1;
            let mut d = t.style_only();
            d.slides.push(t.slides[page.get()].clone());
            variant(&mut d, variants.upgrade().map_or(0, |v| v.selected()));
            canvas::fit(c, &d, w, h, 2.);
            render::numbered_scene(
                c,
                &d,
                0,
                if key == "Abrir plantilla" {
                    page.get()
                } else {
                    index
                },
                None,
            )
        });
    }
    variants.connect_selected_notify(move |_| area.queue_draw());
    let mut first = None;
    for (j, (name, t)) in items.iter().enumerate() {
        let b = gtk::ToggleButton::new();
        b.set_group(first.as_ref());
        if j == 0 {
            first = Some(b.clone())
        }
        let cell = Row::new(Vertical, 6);
        cell.append(&thumb(t.clone(), 0, 158));
        let l = label(name, "heading");
        l.set_max_width_chars(18);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        cell.append(&l);
        b.set_child(Some(&cell));
        b.set_tooltip_text(Some(name));
        let current = current.clone();
        let update = update.clone();
        let page = page.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                current.set(j);
                page.set(0);
                update()
            }
        });
        b.set_active(j == selected);
        grid.attach(&b, j as i32 % 2, j as i32 / 2, 1, 1)
    }
    update();
    tools::apply(u, &w, &col, move |u| {
        let n = current.get();
        let mut t = items[n].1.as_ref().clone();
        variant(&mut t, variants.selected());
        match key {
            "Temas" => u.change(|d, _| d.palette = t.palette),
            "Abrir plantilla" => files::use_template(u, t),
            "Cambiar diseño" => {
                u.sel.take();
                u.change(|d, i| d.relayout(i, n, false))
            }
            _ => u.add(Some(n)),
        }
    })
}
