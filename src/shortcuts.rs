use super::*;
use gdk::{Key as K, ModifierType as M};
use glib::Propagation::{Proceed, Stop};

pub const C: u8 = 1;
pub const S: u8 = 2;
pub const A: u8 = 4;
pub fn mods(m: M) -> u8 {
    u8::from(m.contains(M::CONTROL_MASK))
        | (u8::from(m.contains(M::SHIFT_MASK)) << 1)
        | (u8::from(m.contains(M::ALT_MASK)) << 2)
}
type Binding = (u8, K, &'static str);
const GLOBAL: &[Binding] = &[
    (C, K::n, "Nueva presentación"),
    (C, K::o, "Abrir"),
    (C, K::s, "Guardar"),
    (C | S, K::s, "Guardar como"),
    (0, K::F12, "Guardar como"),
    (C, K::p, "Imprimir"),
    (C, K::w, "Cerrar"),
    (C, K::F4, "Cerrar"),
    (C, K::q, "Salir"),
    (C, K::z, "Deshacer"),
    (C, K::y, "Rehacer"),
    (C | S, K::z, "Rehacer"),
    (C, K::f, "Buscar y reemplazar"),
    (C, K::h, "Buscar y reemplazar"),
    (C, K::m, "Nueva diapositiva"),
    (C | S, K::d, "Duplicar diapositiva"),
    (C | A, K::m, "Comentario"),
    (C, K::F1, "Cinta"),
    (A, K::F10, "Capas"),
    (S, K::F9, "Cuadrícula"),
    (A, K::F9, "Guías"),
    (C, K::plus, "Acercar"),
    (C, K::KP_Add, "Acercar"),
    (C, K::minus, "Alejar"),
    (C, K::KP_Subtract, "Alejar"),
    (C | A, K::o, "Ajustar a la ventana"),
    (0, K::F5, "Desde el principio"),
    (S, K::F5, "Desde aquí"),
    (A, K::F5, "Vista del presentador"),
    (0, K::F1, "Atajos de teclado"),
];
const TEXT: &[Binding] = &[
    (C, K::b, "Negrita"),
    (C, K::i, "Cursiva"),
    (C, K::u, "Subrayado"),
    (C, K::k, "Enlace"),
    (C, K::t, "Fuente"),
    (C | S, K::f, "Fuente"),
    (C | S, K::greater, "Aumentar fuente"),
    (C | S, K::less, "Reducir fuente"),
    (C, K::l, "Izquierda"),
    (C, K::e, "Centro"),
    (C, K::r, "Derecha"),
];
const OBJECT: &[Binding] = &[
    (0, K::F2, "Editar"),
    (C, K::a, "Seleccionar todo"),
    (C, K::c, "Copiar"),
    (C, K::x, "Cortar"),
    (C, K::v, "Pegar"),
    (C, K::d, "Duplicar"),
    (C | S, K::c, "Copiar formato"),
    (C | S, K::v, "Pegar formato"),
    (C, K::g, "Agrupar"),
    (C | S, K::g, "Desagrupar"),
    (C | S, K::bracketleft, "Bajar"),
    (C | S, K::bracketright, "Subir"),
    (C, K::space, "Pausar / reanudar"),
    (C, K::equal, "Subíndice"),
    (C | S, K::plus, "Superíndice"),
];
fn lookup(list: &[Binding], m: u8, k: K) -> Option<&'static str> {
    list.iter()
        .find(|&&(mask, key, _)| mask == m && key == k.to_lower())
        .map(|b| b.2)
}
fn accel(m: u8, k: K) -> String {
    let mut flags = M::empty();
    for (bit, f) in [(C, M::CONTROL_MASK), (S, M::SHIFT_MASK), (A, M::ALT_MASK)] {
        if m & bit != 0 {
            flags |= f;
        }
    }
    gtk::accelerator_get_label(k, flags).to_string()
}
pub fn tip(name: &str) -> String {
    GLOBAL
        .iter()
        .chain(TEXT)
        .chain(OBJECT)
        .find(|b| b.2 == name)
        .map_or_else(
            || tr(name).into(),
            |&(m, k, _)| format!("{}   {}", tr(name), accel(m, k)),
        )
}
pub fn help(parent: &impl IsA<gtk::Window>, show: bool) {
    let w = gtk::Window::builder()
        .title(tr("Atajos de teclado"))
        .transient_for(parent)
        .modal(true)
        .default_width(510)
        .default_height(540)
        .build();
    let col = Row::new(Vertical, 10);
    col.add_css_class("connections");
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(tr("Atajos de teclado")));
    col.append(&search);
    let rows = gtk::ListBox::new();
    rows.add_css_class("boxed-list");
    rows.set_selection_mode(gtk::SelectionMode::None);
    let mut items = vec![];
    let mut add = |name: &str, keys: String| {
        let row = Row::new(Horizontal, 14);
        row.set_margin_top(7);
        row.set_margin_bottom(7);
        row.set_margin_start(12);
        row.set_margin_end(12);
        let title = Label::new(Some(tr(name)));
        title.set_wrap(true);
        title.set_xalign(0.);
        title.set_hexpand(true);
        row.append(&title);
        row.append(&label(&keys, "heading"));
        rows.append(&row);
        items.push((
            row.parent().unwrap(),
            format!("{} {}", tr(name), keys).to_lowercase(),
        ));
    };
    if show {
        for (name, key) in [
            ("Siguiente", "N   →   ↓   Enter   Space"),
            ("Anterior", "P   ←   ↑   Backspace"),
            ("Diapositiva", "123 + Enter"),
            ("Pantalla negra", "B   ."),
            ("Pantalla blanca", "W   ,"),
            ("Lápiz", "Ctrl+P"),
            ("Láser", "Ctrl+L"),
            ("Cursor", "Ctrl+A"),
            ("Resaltado", "H"),
            ("Diapositivas", "Ctrl+S"),
            ("Ocultar", "Ctrl+H"),
            ("Borrador", "Ctrl+E"),
            ("Tinta", "Ctrl+M"),
            ("Borrar trazos", "E"),
            ("Pausar / reanudar", "Alt+P   Ctrl+Space"),
            ("Audio y vídeo", "Alt+↑   Alt+↓   Alt+U   Alt+Q"),
            ("± 3 s", "Alt+Shift+PgUp   Alt+Shift+PgDown"),
            ("± 0,25 s", "Alt+Shift+←   Alt+Shift+→"),
            ("Salir", "Esc"),
        ] {
            add(name, key.into());
        }
    } else {
        for list in [GLOBAL, TEXT, OBJECT] {
            for (i, &(_, _, name)) in list.iter().enumerate() {
                if !list[..i].iter().any(|b| b.2 == name) {
                    add(
                        name,
                        list.iter()
                            .filter(|b| b.2 == name && !matches!(b.1, K::KP_Add | K::KP_Subtract))
                            .map(|b| accel(b.0, b.1))
                            .collect::<Vec<_>>()
                            .join("    "),
                    );
                }
            }
        }
        add("Notas del orador", "F6   Shift+F6".into());
        add("Diapositivas", "Ctrl+↑    Ctrl+↓".into());
        add("Siguiente", "Tab    PgDown".into());
        add("Anterior", "Shift+Tab    PgUp".into());
    }
    search.connect_search_changed(move |s| {
        let q = s.text().to_lowercase();
        for (r, t) in &items {
            r.set_visible(t.contains(q.trim()))
        }
    });
    col.append(&scroll(&rows));
    w.set_child(Some(&col));
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = w.downgrade();
    key.connect_key_pressed(move |_, k, _, _| {
        if matches!(k, K::Escape | K::F1)
            && let Some(w) = weak.upgrade()
        {
            w.close();
            return Stop;
        }
        Proceed
    });
    w.add_controller(key);
    w.present();
}

fn print(u: &Rc<Ui>) {
    editor::finish(u, false);
    let deck = u.deck.borrow().clone();
    let op = gtk::PrintOperation::new();
    let page = gtk::PageSetup::new();
    if deck.w > deck.h {
        page.set_orientation(gtk::PageOrientation::Landscape)
    }
    op.set_default_page_setup(Some(&page));
    op.set_n_pages(deck.slides.len() as i32);
    op.set_current_page(u.index.get() as i32);
    op.connect_draw_page(move |_, ctx, i| {
        let cr = ctx.cairo_context();
        canvas::fit(&cr, &deck, ctx.width() as i32, ctx.height() as i32, 0.);
        render::scene(&cr, &deck, i as usize, None)
    });
    if let Err(e) = op.run(gtk::PrintOperationAction::PrintDialog, Some(&u.win)) {
        u.error(&e.to_string())
    }
}
fn apply_format(src: &Obj, dst: &mut Obj) {
    if dst.locked {
        return;
    }
    dst.surface = src.surface.clone();
    dst.fill.clone_from(&src.fill);
    dst.border.clone_from(&src.border);
    dst.gradient.clone_from(&src.gradient);
    dst.stroke = src.stroke;
    dst.opacity = src.opacity;
    dst.shadow = src.shadow;
    dst.dashed = src.dashed;
    dst.font.clone_from(&src.font);
    dst.size = src.size;
    dst.ink.clone_from(&src.ink);
    dst.bold = src.bold;
    dst.italic = src.italic;
    dst.underline = src.underline;
    dst.align = src.align;
}
fn cycle(u: &Rc<Ui>, back: bool) {
    let d = u.deck.borrow();
    let slide = &d.slides[u.index.get()];
    let mut ids = vec![];
    let mut groups = std::collections::HashSet::new();
    for (i, o) in slide.objects.iter().enumerate() {
        if slide.visible(o) && (o.group == 0 || groups.insert(o.group)) {
            ids.push(i)
        }
    }
    if ids.is_empty() {
        return;
    }
    if back {
        ids.reverse()
    }
    let pos = ids
        .iter()
        .position(|j| u.sel.borrow().contains(j))
        .map_or(0, |n| (n + 1) % ids.len());
    u.sel.replace(slide.group_ids(ids[pos]));
    drop(d);
    layers::refresh(u);
    editor::sync(u);
    u.canvas.queue_draw();
}
