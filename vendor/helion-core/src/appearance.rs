//! Each executable registers its own two embedded SVGs. Never replace third-party artwork.
use super::*;
use std::{cell::RefCell, sync::OnceLock};
struct Artwork {
    id: &'static str,
    full: &'static [u8],
    sticker: &'static [u8],
}
static ART: OnceLock<Artwork> = OnceLock::new();
thread_local! {
    static IMAGES: RefCell<Vec<glib::WeakRef<gtk::Image>>> = const { RefCell::new(Vec::new()) };
}
pub fn register(id: &'static str, full: &'static [u8], sticker: &'static [u8]) {
    let _ = ART.set(Artwork { id, full, sticker });
}
const KEYS: [&str; 3] = ["auto", "full", "sticker"];
impl Artwork {
    fn file(&self) -> PathBuf {
        cfg().join(format!("{}.icon", self.id))
    }
    fn selected(&self) -> u32 {
        let current = std::fs::read_to_string(self.file()).unwrap_or_default();
        KEYS.iter().position(|k| *k == current.trim()).unwrap_or(0) as u32
    }
    fn svg(&self, choice: u32, themed: bool) -> &'static [u8] {
        match choice {
            1 => self.full,
            2 => self.sticker,
            _ if themed => self.sticker,
            _ => self.full,
        }
    }
    fn apply(&self, choice: u32, base: &Path) -> Res<()> {
        if choice == self.selected() {
            return Ok(());
        }
        let key = KEYS.get(choice as usize).ok_or("Icon")?;
        for theme in ["hicolor", "TahoeFino"] {
            let path = base
                .join("icons")
                .join(theme)
                .join("scalable/apps")
                .join(format!("{}.svg", self.id));
            if path.is_symlink() {
                continue;
            }
            if let Ok(old) = std::fs::read(&path)
                && (old == self.full || old == self.sticker)
            {
                save(&path, self.svg(choice, theme == "TahoeFino"))?;
            }
        }
        save(&self.file(), key.as_bytes())?;
        IMAGES.with_borrow_mut(|images| {
            images.retain(|weak| {
                let Some(im) = weak.upgrade() else {
                    return false;
                };
                paint(&im, self.svg(choice, true));
                true
            })
        });
        Ok(())
    }
}
fn paint(image: &gtk::Image, bytes: &'static [u8]) {
    image.set_from_gicon(&gio::BytesIcon::new(&glib::Bytes::from_static(bytes)));
}
pub fn bind(image: &gtk::Image) {
    if let Some(a) = ART.get() {
        paint(image, a.svg(a.selected(), true));
        IMAGES.with_borrow_mut(|images| {
            images.retain(|weak| weak.upgrade().is_some());
            images.push(image.downgrade());
        })
    }
}
pub struct Picker(gtk::DropDown);
impl Picker {
    pub fn append(parent: &gtk::Box) -> Option<Self> {
        let a = ART.get()?;
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let image = gtk::Image::new();
        image.set_pixel_size(36);
        let name = gtk::Label::new(Some(tr("Icono de la aplicación")));
        name.set_wrap(true);
        name.set_xalign(0.);
        name.set_hexpand(true);
        let choice = gtk::DropDown::from_strings(&[tr("Automático"), tr("Completo"), "Sticker"]);
        name.set_mnemonic_widget(Some(&choice));
        choice.set_selected(a.selected());
        paint(&image, a.svg(choice.selected(), true));
        line.append(&image);
        line.append(&name);
        line.append(&choice);
        parent.append(&line);
        choice.connect_selected_notify(move |c| paint(&image, a.svg(c.selected(), true)));
        Some(Self(choice))
    }
    pub fn changed(&self, f: impl Fn() + 'static) {
        self.0.connect_selected_notify(move |_| f());
    }
    pub fn apply(&self) -> Result<(), String> {
        ART.get()
            .unwrap()
            .apply(self.0.selected(), &glib::user_data_dir())
    }
}
#[test]
fn icon_choice_is_scoped_and_preserves_custom_art() {
    let a = Artwork {
        id: "test",
        full: b"full",
        sticker: b"small",
    };
    let base = cfg().join("test-icons");
    let path = base.join("icons/hicolor/scalable/apps/test.svg");
    save(&path, a.full).unwrap();
    a.apply(2, &base).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), a.sticker);
    assert_eq!(a.selected(), 2);
    save(&path, b"custom").unwrap();
    a.apply(1, &base).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"custom");
    assert!(a.apply(3, &base).is_err());
}
