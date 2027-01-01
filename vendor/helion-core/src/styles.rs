// Style selection is shared across suite applications. Keep action handlers,
// accelerators and focus on their original buttons when switching layouts.
use super::*;
use gtk::{
    Box as Row,
    Orientation::{Horizontal, Vertical},
};
use std::cell::{Cell, RefCell};
thread_local! {
 static ACTIVE:Cell<Option<bool>>=const{Cell::new(None)};
 static PROVIDER:gtk::CssProvider=gtk::CssProvider::new();
 static COMMANDS:RefCell<Vec<(glib::WeakRef<gtk::Button>,String,String,Option<String>)>>=const{RefCell::new(Vec::new())};
}
const RIBBON: &str = r#"
.tabs {padding: 4px 10px 0;}
.tabs button, .tabs button:checked {border-radius: 4px 4px 0 0; padding: 5px 10px; box-shadow:none;}
.tabs button:checked, .tabs button.selected-tab {background:alpha(@accent_color,0.08);box-shadow:inset 0 -3px @accent_color;font-weight:bold;}
.ribbon {padding:5px 10px; background:alpha(@window_fg_color,0.038);border-bottom:1px solid alpha(@window_fg_color,0.14);}
.ribbon button {border-radius:4px;}
.ribbon button.helion-command {padding:5px 8px;font-size:0.92em;}
.ribbon button.helion-command image {-gtk-icon-size:22px;color:@accent_color;}
.ribbon separator {margin:2px 6px;background:alpha(@window_fg_color,0.20);}
.helion-notes-tabs button {padding:5px 4px;}
.helion-notes-tabs button.helion-command image {color:@accent_color;}
"#;
fn render(b: &gtk::Button, title: &str, symbol: &str, original: Option<&str>, ribbon: bool) {
    if ribbon {
        let col = Row::new(Vertical, 3);
        col.set_valign(gtk::Align::Center);
        col.append(&gtk::Image::from_icon_name(symbol));
        col.append(&gtk::Label::new(Some(title)));
        b.add_css_class("helion-command");
        b.set_child(Some(&col));
    } else {
        b.remove_css_class("helion-command");
        if let Some(name) = original {
            b.set_icon_name(name)
        } else {
            b.set_label(title)
        }
    }
}
fn activate(enabled: bool) {
    if ACTIVE.replace(Some(enabled)) == Some(enabled) {
        return;
    }
    PROVIDER.with(|p| {
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_remove_provider_for_display(&display, p);
            if enabled {
                p.load_from_string(RIBBON);
                gtk::style_context_add_provider_for_display(
                    &display,
                    p,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
            }
        }
    });
    COMMANDS.with_borrow_mut(|all| {
        all.retain(|(weak, t, i, old)| {
            if let Some(b) = weak.upgrade() {
                render(&b, t, i, old.as_deref(), enabled);
                true
            } else {
                false
            }
        })
    });
}
fn selected() -> bool {
    std::fs::read_to_string(cfg().join("toolbar-style")).is_ok_and(|s| s.trim() == "ribbon")
}
pub fn init() {
    activate(selected());
}
pub fn command(b: &gtk::Button, key: &str) {
    let original = b.icon_name().map(|s| s.to_string());
    let symbol = match key {
        "Pegar" => "edit-paste-symbolic",
        "Copiar" => "edit-copy-symbolic",
        "Cortar" => "edit-cut-symbolic",
        "Abrir" => "document-open-symbolic",
        "Guardar" => "document-save-symbolic",
        "Guardar como" => "document-save-as-symbolic",
        "Imprimir" => "document-print-symbolic",
        "Imagen" => "image-x-generic-symbolic",
        "Tabla" => "view-grid-symbolic",
        "Gráfico" => "office-chart-bar-symbolic",
        "Texto" => "insert-text-symbolic",
        "Enlace" => "insert-link-symbolic",
        "Buscar" => "edit-find-symbolic",
        "Reemplazar" => "edit-find-replace-symbolic",
        "Ortografía" => "tools-check-spelling-symbolic",
        "Formato" => "format-text-bold-symbolic",
        "Estilo" | "Estilos" => "applications-graphics-symbolic",
        "Info" => "dialog-information-symbolic",
        "Insertar" | "Nueva diapositiva" => "list-add-symbolic",
        "Editar" => "document-edit-symbolic",
        "Ordenar" => "view-sort-ascending-symbolic",
        "Filtro" => "view-filter-symbolic",
        "Eliminar" => "user-trash-symbolic",
        "Deshacer" => "edit-undo-symbolic",
        "Rehacer" => "edit-redo-symbolic",
        "Duplicar" => "edit-copy-symbolic",
        _ => return,
    };
    if original.is_none() && b.label().is_none() {
        return;
    }
    let title = b
        .label()
        .map(|s| s.to_string())
        .unwrap_or_else(|| tr(key).to_owned());
    let icon = original.as_deref().unwrap_or(symbol);
    let icon = if gtk::IconTheme::for_display(&b.display()).has_icon(icon) {
        icon
    } else {
        "view-grid-symbolic"
    }
    .to_owned();
    if ACTIVE.get() == Some(true) {
        render(b, &title, &icon, original.as_deref(), true)
    }
    COMMANDS.with_borrow_mut(|all| {
        if all.len() >= 128 {
            all.retain(|(weak, ..)| weak.upgrade().is_some())
        }
        all.push((b.downgrade(), title, icon, original));
    });
}
pub struct Picker(gtk::ToggleButton);
impl Picker {
    pub fn append(stack: &gtk::Stack) -> Self {
        let page = Row::new(Vertical, 10);
        stack.add_titled(&page, Some("styles"), tr("Estilos"));
        let cards = Row::new(Horizontal, 10);
        cards.set_homogeneous(true);
        page.append(&cards);
        let compact = gtk::ToggleButton::new();
        let ribbon = gtk::ToggleButton::new();
        ribbon.set_group(Some(&compact));
        for (button, label, tall) in [(&compact, "Compacto", false), (&ribbon, "Cinta", true)] {
            let col = Row::new(Vertical, 8);
            let preview = gtk::DrawingArea::new();
            preview.set_content_width(126);
            preview.set_content_height(84);
            preview.set_draw_func(move |_, c, w, h| {
                c.scale(f64::from(w) / 160., f64::from(h) / 84.);
                c.set_source_rgb(0.93, 0.95, 0.98);
                c.rectangle(4., 4., 152., 76.);
                let _ = c.fill();
                c.set_source_rgb(0.16, 0.37, 0.71);
                c.rectangle(4., 4., 152., 10.);
                let _ = c.fill();
                for x in [12., 46., 80., 114.] {
                    c.rectangle(x, 18., 24., 3.);
                }
                let _ = c.fill();
                if tall {
                    c.rectangle(12., 23., 24., 2.);
                    let _ = c.fill();
                }
                for i in 0..5 {
                    let x = 14. + i as f64 * 28.;
                    c.set_source_rgb(0.22, 0.46, 0.8);
                    c.rectangle(
                        x,
                        30.,
                        if tall { 13. } else { 6. },
                        if tall { 13. } else { 6. },
                    );
                    let _ = c.fill();
                    c.set_source_rgb(0.4, 0.45, 0.53);
                    c.rectangle(
                        if tall { x - 3. } else { x + 8. },
                        if tall { 46. } else { 32. },
                        if tall { 19. } else { 13. },
                        3.,
                    );
                    let _ = c.fill();
                }
                let top = if tall { 54. } else { 41. };
                c.set_source_rgb(1., 1., 1.);
                c.rectangle(10., top, 140., 76. - top);
                let _ = c.fill();
            });
            col.append(&preview);
            col.append(&gtk::Label::new(Some(tr(label))));
            button.set_child(Some(&col));
            cards.append(button);
        }
        if selected() {
            ribbon.set_active(true)
        } else {
            compact.set_active(true)
        }
        Self(ribbon)
    }
    pub fn changed(&self, f: impl Fn() + 'static) {
        self.0.connect_toggled(move |_| f());
    }
    pub fn apply(&self) -> Res<()> {
        let enabled = self.0.is_active();
        save(
            &cfg().join("toolbar-style"),
            if enabled { b"ribbon" } else { b"compact" },
        )?;
        activate(enabled);
        Ok(())
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires GTK display"]
fn style_switch_preserves_actions() {
    gtk::init().unwrap();
    let stack = gtk::Stack::new();
    let picker = Picker::append(&stack);
    let button = gtk::Button::from_icon_name("edit-copy-symbolic");
    command(&button, "Copiar");
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    button.connect_clicked(move |_| n.set(n.get() + 1));
    picker.0.set_active(true);
    picker.apply().unwrap();
    assert!(selected() && button.has_css_class("helion-command"));
    button.emit_clicked();
    picker.0.set_active(false);
    picker.apply().unwrap();
    assert!(!selected() && !button.has_css_class("helion-command"));
    assert_eq!(button.icon_name().as_deref(), Some("edit-copy-symbolic"));
    button.emit_clicked();
    assert_eq!(calls.get(), 2);
}
