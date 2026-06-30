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
    Ok(out.finish().map_err(msg)?.into_inner())
}
pub fn msg(e: impl ToString) -> String {
    e.to_string()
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
    if recovery().exists() && !u.dirty.get() {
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
