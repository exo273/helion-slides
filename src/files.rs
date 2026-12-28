use super::*;
pub fn native(d: &Deck) -> Res<Vec<u8>> {
    use std::io::{Cursor, Write};
    let mut out = zip::ZipWriter::new(Cursor::new(vec![]));
    out.start_file(
        "presentation.json",
        zip::write::SimpleFileOptions::default(),
    )
    .map_err(msg)?;
    out.write_all(&serde_json::to_vec(d).map_err(msg)?)
        .map_err(msg)?;
    for (i, s) in d.slides.iter().enumerate() {
        for (j, o) in s.objects.iter().enumerate() {
            if o.embedded && o.kind == "media" {
                if o.payload.is_empty() || o.payload.len() as u64 > media::LIMIT {
                    return Err(tr("Archivo no válido").into());
                }
                out.start_file(
                    format!("media/{i}-{j}"),
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .map_err(msg)?;
                out.write_all(&o.payload).map_err(msg)?;
            }
        }
    }
    Ok(out.finish().map_err(msg)?.into_inner())
}
pub fn msg(e: impl ToString) -> String {
    e.to_string()
}
pub fn clear_recovery() {
    let _ = fs::remove_file(recovery());
}
fn recovery() -> PathBuf {
    data().join("recovery.mslide")
}
fn load(u: &Rc<Ui>, d: Deck, path: Option<PathBuf>, dirty: bool) {
    u.deck.replace(d);
    u.sel.take();
    u.index.set(0);
    u.path.replace(path);
    u.undo.take();
    u.redo.take();
    u.collapsed.take();
    u.dirty.set(dirty);
    u.autosave.set(dirty);
    u.refresh();
    if !dirty {
        let _ = fs::remove_file(recovery());
    }
}
fn ask(u: &Rc<Ui>, ok: impl FnOnce(&Rc<Ui>) + 'static) {
    editor::finish(u, false);
    if !u.dirty.get() {
        ok(u);
        return;
    }
    let u = u.clone();
    glib::spawn_future_local(async move {
        let alert = gtk::AlertDialog::builder()
            .message(tr("Hay cambios sin guardar"))
            .buttons([tr("Cancelar"), tr("Descartar"), tr("Guardar")])
            .default_button(2)
            .cancel_button(0)
            .build();
        match alert.choose_future(Some(&u.win)).await {
            Ok(1) => ok(&u),
            Ok(2) => {
                if save_as(&u, false).await {
                    ok(&u)
                }
            }
            _ => {}
        }
    });
}
pub fn new(u: &Rc<Ui>) {
    ask(u, |u| load(u, Deck::default(), None, false))
}
pub fn open(u: &Rc<Ui>) {
    ask(u, |u| {
        let u = u.clone();
        glib::spawn_future_local(async move {
            if let Ok(file) = gtk::FileDialog::new().open_future(Some(&u.win)).await
                && let Some(path) = file.path()
            {
                match office::read(&path) {
                    Ok(d) => {
                        let native = path.extension().is_some_and(|s| s == "mslide");
                        load(&u, d, native.then_some(path), false)
                    }
                    Err(e) => u.error(&e),
                }
            }
        });
    })
}
async fn destination(u: &Ui, name: &str, ext: &str) -> Option<PathBuf> {
    let f = gtk::FileDialog::builder()
        .initial_name(format!("{name}.{ext}"))
        .build()
        .save_future(Some(&u.win))
        .await
        .ok()?;
    let mut p = f.path()?;
    if p.extension().is_none_or(|v| !v.eq_ignore_ascii_case(ext)) {
        p.set_extension(ext);
        if p.exists()
            && !matches!(
                gtk::AlertDialog::builder()
                    .message(tr("¿Reemplazar el archivo?"))
                    .buttons([tr("Cancelar"), tr("Reemplazar")])
                    .cancel_button(0)
                    .build()
                    .choose_future(Some(&u.win))
                    .await,
                Ok(1)
            )
        {
            return None;
        }
    }
    Some(p)
}
async fn save_as(u: &Rc<Ui>, force: bool) -> bool {
    editor::finish(u, false);
    let path = u.path.borrow().clone().filter(|_| !force);
    let path = match path {
        Some(p) => p,
        None => {
            let Some(p) = destination(u, tr("Presentación"), "mslide").await else {
                return false;
            };
            p
        }
    };
    let result = native(&u.deck.borrow()).and_then(|b| model::atomic(&path, &b).map_err(msg));
    if let Err(e) = result {
        u.error(&e);
        return false;
    }
    u.path.replace(Some(path));
    u.dirty.set(false);
    u.autosave.set(false);
    let _ = fs::remove_file(recovery());
    u.caption();
    u.status.set_text(tr("Guardado"));
    true
}
pub fn save(u: &Rc<Ui>, force: bool) {
    let u = u.clone();
    glib::spawn_future_local(async move {
        save_as(&u, force).await;
    });
}
pub fn requested(u: &Rc<Ui>, path: PathBuf) {
    if u.recovering.get() {
        u.pending.replace(Some(path));
        return;
    }
    ask(u, move |u| match office::read(&path) {
        Ok(d) => {
            let native = path.extension().is_some_and(|s| s == "mslide");
            load(u, d, native.then_some(path), false)
        }
        Err(e) => u.error(&e),
    })
}
pub fn watch(u: &Rc<Ui>) {
    let weak = Rc::downgrade(u);
    glib::timeout_add_local(Duration::from_secs(5), move || {
        let Some(u) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if u.autosave.get() {
            match native(&editor::autosave(&u))
                .and_then(|b| model::atomic(&recovery(), &b).map_err(msg))
            {
                Ok(()) => u.autosave.set(false),
                Err(e) => u.status.set_text(&e),
            }
        }
        glib::ControlFlow::Continue
    });
    let weak = Rc::downgrade(u);
    u.win.connect_close_request(move |_| {
        if let Some(u) = weak.upgrade()
            && u.dirty.get()
        {
            ask(&u, |u| {
                u.dirty.set(false);
                let _ = fs::remove_file(recovery());
                u.win.close()
            });
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    if recovery().exists() {
        u.recovering.set(true);
        let u = u.clone();
        glib::spawn_future_local(async move {
            let alert = gtk::AlertDialog::builder()
                .message(tr("¿Recuperar la presentación?"))
                .buttons([tr("Descartar"), tr("Recuperar")])
                .default_button(1)
                .build();
            match alert.choose_future(Some(&u.win)).await {
                Ok(0) => {
                    let _ = fs::rename(recovery(), data().join("previous.mslide"));
                }
                _ => match office::read(&recovery()) {
                    Ok(d) => load(&u, d, None, true),
                    Err(e) => u.error(&e),
                },
            }
            u.recovering.set(false);
            if let Some(path) = u.pending.take() {
                requested(&u, path)
            }
        });
    }
}
pub fn save_template(u: &Rc<Ui>) {
    tools::prompt(u, "Plantilla", "", |u, name| {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            return;
        }
        let path = data().join("templates").join(format!("{name}.mslide"));
        if path.exists() {
            u.error(tr("Ese nombre ya está en uso."));
            return;
        }
        if let Err(e) = native(&u.deck.borrow()).and_then(|b| model::atomic(&path, &b).map_err(msg))
        {
            u.error(&e)
        } else {
            u.status.set_text(tr("Guardado"))
        }
    })
}
pub fn use_template(u: &Rc<Ui>, d: Deck) {
    ask(u, move |u| load(u, d, None, true))
}
pub fn media(u: &Rc<Ui>, key: &str) {
    picture(u, key, None)
}
pub fn picture(u: &Rc<Ui>, key: &str, slot: Option<usize>) {
    let key = key.to_owned();
    let u = u.clone();
    glib::spawn_future_local(async move {
        if let Ok(f) = gtk::FileDialog::new().open_future(Some(&u.win)).await
            && let Some(path) = f.path()
        {
            if key == "Audio y vídeo" {
                let mut o = Obj::new("media", 140., 160., 670., 360.);
                o.text = path.to_string_lossy().into();
                o.fill = "accent".into();
                o.ink = "paper".into();
                media::options(&u, None, o);
                return;
            }
            let Ok(bytes) = fs::read(path) else {
                u.error(tr("No se pudo abrir"));
                return;
            };
            let data = Rc::new(glib::base64_encode(&bytes).to_string());
            let Some(p) = render::pix(&data) else {
                u.error(tr("Imagen no válida"));
                return;
            };
            if let Some(j) = slot {
                u.change(|d, i| {
                    let o = &mut d.slides[i].objects[j];
                    o.kind = "image".into();
                    o.text.clear();
                    o.fill.clear();
                    o.data = data;
                    o.framed = true
                });
                return;
            }
            if key == "Logo" {
                u.change(|d, _| d.logo = data);
                return;
            }
            let scale = (760. / p.width() as f64).min(450. / p.height() as f64);
            u.insert(Obj {
                data,
                ..Obj::new(
                    "image",
                    140.,
                    130.,
                    p.width() as f64 * scale,
                    p.height() as f64 * scale,
                )
            })
        }
    });
}
pub fn pdf(d: &Deck, path: &Path, n: usize) -> Res<()> {
    let (w, h) = if n == 0 {
        (d.w * 0.75, d.h * 0.75)
    } else {
        (595., 842.)
    };
    let surface = cairo::PdfSurface::new(w, h, path).map_err(msg)?;
    let c = cairo::Context::new(&surface).map_err(msg)?;
    let count = n.max(1);
    for first in (0..d.slides.len()).step_by(count) {
        for i in first..(first + count).min(d.slides.len()) {
            let cell = h / count as f64;
            let y = (i - first) as f64 * cell;
            let (sw, sh) = match n {
                0 => (w, h),
                1 => (w - 56., h * 0.55),
                _ => (w * 0.55, cell - 24.),
            };
            let z = (sw / d.w).min(sh / d.h);
            c.save().map_err(msg)?;
            c.translate(
                if n == 0 { 0. } else { 28. },
                y + if n == 1 { 28. } else { (cell - z * d.h) / 2. },
            );
            c.scale(z, z);
            render::scene(&c, d, i, None);
            c.restore().map_err(msg)?;
            if n == 1 {
                let mut t = Obj::text(
                    &d.slides[i].notes,
                    28.,
                    56. + z * d.h,
                    w - 56.,
                    h - 90. - z * d.h,
                    14.,
                    false,
                );
                t.ink = "#161620".into();
                t.bold = d.slides[i].note_style == 1;
                t.italic = d.slides[i].note_style == 2;
                render::draw(&c, d, &t, i)
            }
            if n >= 2 {
                c.set_source_rgb(0.7, 0.7, 0.7);
                c.set_line_width(0.6);
                for j in 1..=5 {
                    let line = y + cell * j as f64 / 6.;
                    c.move_to(w * 0.63, line);
                    c.line_to(w - 25., line);
                    c.stroke().map_err(msg)?;
                }
            }
        }
        c.show_page().map_err(msg)?
    }
    surface.finish();
    surface.status().map_err(msg)
}
fn image(d: &Deck, i: usize, path: &Path, ext: &str) -> Res<()> {
    if ext == "svg" {
        let s = cairo::SvgSurface::new(d.w, d.h, Some(path)).map_err(msg)?;
        let c = cairo::Context::new(&s).map_err(msg)?;
        render::scene(&c, d, i, None);
        s.finish();
        return s.status().map_err(msg);
    }
    let bytes = render::bitmap(d, i)
        .save_to_bufferv(if ext == "jpg" { "jpeg" } else { "png" }, &[])
        .map_err(msg)?;
    model::atomic(path, &bytes).map_err(msg)
}
pub fn export(u: &Rc<Ui>) {
    editor::finish(u, false);
    tools::choice(
        u,
        "Exportar",
        &[
            "PowerPoint · PPTX",
            "Impress · ODP",
            "PDF",
            "PDF · Notas",
            "PDF · 2",
            "PDF · 4",
            "PDF · 6",
            "PNG",
            "JPG",
            "SVG",
        ],
        |u, n| {
            let ext = [
                "pptx", "odp", "pdf", "pdf", "pdf", "pdf", "pdf", "png", "jpg", "svg",
            ][n];
            let u = u.clone();
            glib::spawn_future_local(async move {
                let all = n >= 7
                    && matches!(
                        gtk::AlertDialog::builder()
                            .message(tr("Diapositivas"))
                            .buttons([tr("Actual"), tr("Todas")])
                            .build()
                            .choose_future(Some(&u.win))
                            .await,
                        Ok(1)
                    );
                let count = u.deck.borrow().slides.iter().filter(|s| s.hidden).count();
                let exclude = if count > 0 && (all || (2..=6).contains(&n)) {
                    match gtk::AlertDialog::builder()
                        .message(format!("{} ({count})", tr("Diapositivas ocultas")))
                        .buttons([tr("Cancelar"), tr("Excluir"), tr("Incluir")])
                        .cancel_button(0)
                        .default_button(1)
                        .build()
                        .choose_future(Some(&u.win))
                        .await
                    {
                        Ok(1) => true,
                        Ok(2) => false,
                        _ => return,
                    }
                } else {
                    false
                };
                let d = match export_deck(&u.deck.borrow(), exclude) {
                    Ok(d) => d,
                    Err(err) => {
                        u.error(&err);
                        return;
                    }
                };
                let Some(path) = destination(&u, tr("Presentación"), ext).await else {
                    return;
                };

                let res = match n {
                    0 | 1 => office::write(&d, &path, n == 1),
                    2..=6 => pdf(&d, &path, [0, 1, 2, 4, 6][n - 2]),
                    _ if all => {
                        let dir = path.with_extension("");
                        fs::create_dir(&dir).map_err(msg).and_then(|_| {
                            (0..d.slides.len()).try_for_each(|i| {
                                image(&d, i, &dir.join(format!("{:03}.{ext}", i + 1)), ext)
                            })
                        })
                    }
                    _ => image(&d, u.index.get(), &path, ext),
                };
                match res {
                    Ok(()) => u.status.set_text(tr("Exportado")),
                    Err(e) => u.error(&e),
                }
            });
        },
    )
}

#[test]
fn sample_exports() {
    let dir = std::env::temp_dir().join(glib::uuid_string_random().as_str());
    fs::create_dir_all(&dir).unwrap();
    let d = office::read(Path::new("assets/Bienvenida.mslide")).unwrap();
    assert_eq!(d.slides.len(), 4);
    for mode in [0, 1, 2, 4, 6] {
        let p = dir.join(format!("test{mode}.pdf"));
        pdf(&d, &p, mode).unwrap();
        assert!(fs::read(p).unwrap().starts_with(b"%PDF"));
    }
    for ext in ["png", "jpg", "svg"] {
        let p = dir.join(format!("image.{ext}"));
        image(&d, 2, &p, ext).unwrap();
        assert!(p.metadata().unwrap().len() > 500);
    }
    fs::remove_dir_all(dir).unwrap();
}

fn export_deck(deck: &Deck, exclude: bool) -> Res<Deck> {
    let mut d = deck.clone();
    if exclude {
        d.slides.retain(|s| !s.hidden)
    }
    if d.slides.is_empty() {
        return Err(tr("No hay diapositivas visibles").into());
    }
    Ok(d)
}
#[test]
fn hidden_export_preserves_original() {
    let mut deck = office::read(Path::new("assets/Bienvenida.mslide")).unwrap();
    deck.slides[0].hidden = true;
    deck.slides[2].hidden = true;
    let filtered = export_deck(&deck, true).unwrap();
    assert_eq!(
        filtered.slides,
        vec![deck.slides[1].clone(), deck.slides[3].clone()]
    );
    assert_eq!(export_deck(&deck, false).unwrap(), deck);
    for s in &mut deck.slides {
        s.hidden = true
    }
    assert!(export_deck(&deck, true).is_err())
}
