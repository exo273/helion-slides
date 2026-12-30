use gtk::{gio, glib, prelude::*};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};
pub mod appearance;
pub mod cloud;
pub mod mcp;
pub mod panel;
pub mod providers;
type Res<T> = Result<T, String>;
static TRANSLATE: std::sync::OnceLock<fn(&str) -> &str> = std::sync::OnceLock::new();
pub fn localize(f: fn(&str) -> &str) {
    let _ = TRANSLATE.set(f);
}
fn tr(s: &str) -> &str {
    TRANSLATE.get().map_or(s, |f| f(s))
}
#[cfg(test)]
fn cfg() -> PathBuf {
    thread_local! {static TEMP:PathBuf=std::env::temp_dir().join(glib::uuid_string_random().as_str());}
    TEMP.with(Clone::clone)
}
#[cfg(not(test))]
fn cfg() -> PathBuf {
    glib::user_config_dir().join("helion-core")
}
fn save(path: &Path, bytes: &[u8]) -> Res<()> {
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    gio::File::for_path(path)
        .replace_contents(
            bytes,
            None,
            false,
            gio::FileCreateFlags::PRIVATE,
            gio::Cancellable::NONE,
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub mod home;
