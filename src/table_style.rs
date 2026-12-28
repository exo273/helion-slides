use super::*;
use serde::{Deserialize, Serialize};

pub type Library = std::collections::BTreeMap<String, Look>;
type Colors = [Option<[u8; 3]>; 5];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<Colors>,
    pub preset: u8,
    pub header: bool,
    pub stripes: bool,
    pub first: bool,
    pub total: bool,
    pub keep_colors: bool,
}

struct Theme {
    name: &'static str,
    // Header, body, stripe, highlighted cells, body text, dividing lines.
    colors: [&'static str; 6],
    vertical: bool,
    flags: [bool; 3],
}
const THEMES: [Theme; 9] = [
    Theme {
        name: "Original",
        colors: ["accent", "paper", "paper", "accent", "ink", "ink"],
        vertical: true,
        flags: [false, false, false],
    },
    Theme {
        name: "Nord",
        colors: [
            "#21436B", "#FFFFFF", "#EDF4FD", "#D1E5FA", "#162F4D", "#CBD9EA",
        ],
        vertical: false,
        flags: [true, false, false],
    },
    Theme {
        name: "Salvia",
        colors: ["#14675B", "#FAFFFC", "#E1F4EB", "#BCE5D4", "#123D35", ""],
        vertical: false,
        flags: [true, true, false],
    },
    Theme {
        name: "Lino",
        colors: [
            "#F0E6D7", "#FFFCF6", "#F7F2EB", "#E8D6BE", "#44352B", "#C7B7A1",
        ],
        vertical: false,
        flags: [false, false, true],
    },
    Theme {
        name: "Coral",
        colors: [
            "#AE402C", "#FFFFFF", "#FFF0E9", "#FFD2C2", "#58281D", "#F0B5A3",
        ],
        vertical: true,
        flags: [true, false, true],
    },
    Theme {
        name: "Iris",
        colors: ["#5F479D", "#FFFEFF", "#F3EFFF", "#E0D6FF", "#392966", ""],
        vertical: false,
        flags: [true, false, false],
    },
    Theme {
        name: "Grafito",
        colors: [
            "#252A33", "#FFFFFF", "#F2F3F5", "#DEDFE4", "#1F232A", "#A9B0BA",
        ],
        vertical: true,
        flags: [false, true, false],
    },
    Theme {
        name: "Boreal",
        colors: ["#84E3DD", "#142338", "#1F354C", "#295069", "#EAF6FF", ""],
        vertical: false,
        flags: [true, false, true],
    },
    Theme {
        name: "Eclipse",
        colors: [
            "#39344D", "#211F30", "#302D42", "#504668", "#FAF7FF", "#625A7A",
        ],
        vertical: true,
        flags: [true, true, false],
    },
];

impl Default for Look {
    fn default() -> Self {
        Self::new(0)
    }
}
pub struct Paint<'a> {
    pub bg: String,
    pub ink: &'a str,
    pub bold: bool,
}
impl Look {
    fn new(preset: u8) -> Self {
        let [stripes, first, total] = THEMES[preset as usize].flags;
        Self {
            colors: None,
            preset,
            header: true,
            stripes,
            first,
            total,
            keep_colors: true,
        }
    }
    pub fn original(&self) -> bool {
        *self == Self::default()
    }
    fn theme(self) -> &'static Theme {
        THEMES.get(self.preset as usize).unwrap_or(&THEMES[0])
    }
    pub fn line(self, border: &str, side: usize) -> &str {
        if self.preset == 0 {
            return if border.is_empty() { "ink" } else { border };
        }
        if side % 2 == 1 && !self.theme().vertical {
            return "";
        }
        self.theme().colors[5]
    }
    // A missing override stays linked to the local slide palette, even after saving.
    fn swatch(self, d: &Deck, i: usize) -> String {
        let [r, g, b] = self.colors.unwrap_or_default()[i].unwrap_or_else(|| {
            let (key, mix) = [
                ("accent", 1.),
                ("accent", 0.10),
                ("paper", 1.),
                ("accent", 0.2),
                ("gold", 0.4),
            ][i];
            let (r, g, b) = render::rgb(d.color(key));
            let (x, y, z) = render::rgb(d.color("paper"));
            std::array::from_fn(|j| {
                (([r, g, b][j] * mix + [x, y, z][j] * (1. - mix)) * 255.).round() as u8
            })
        });
        format!("#{r:02x}{g:02x}{b:02x}")
    }
    pub fn paint<'a>(self, d: &Deck, r: usize, k: usize, n: usize, custom: &'a str) -> Paint<'a> {
        let [head, base, band, highlight, text, _] = self.theme().colors;
        let header = self.header && r == 0;
        let emphasis = (self.first && k == 0) || (self.total && r + 1 == n);
        let bg = if self.keep_colors && !custom.is_empty() {
            custom.to_owned()
        } else if self.colors.is_some() {
            let role = if header {
                0
            } else if self.total && r + 1 == n {
                4
            } else if self.first && k == 0 {
                3
            } else if self.stripes && r % 2 == 1 {
                1
            } else {
                2
            };
            self.swatch(d, role)
        } else {
            (if header {
                head
            } else if emphasis {
                highlight
            } else if self.stripes && r % 2 == usize::from(self.header) {
                if self.preset == 0 { "#E4EBF3" } else { band }
            } else {
                base
            })
            .to_owned()
        };
        let ink = if self.original() {
            if header { "paper" } else { "ink" }
        } else {
            let luma = |color: &str| {
                let (r, g, b) = render::rgb(d.color(color));
                let f = |v: f64| {
                    if v <= 0.04045 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
                };
                0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
            };
            let a = luma(&bg) + 0.05;
            let b = luma(text) + 0.05;
            if a.max(b) / a.min(b) >= 4.5 {
                text
            } else if a > 0.229 {
                "#000000"
            } else {
                "#FFFFFF"
            }
        };
        Paint {
            bg,
            ink,
            bold: header || emphasis,
        }
    }
}

fn miniature(style: Rc<Deck>, look: Look) -> DrawingArea {
    let area = DrawingArea::builder()
        .content_width(110)
        .content_height(65)
        .build();
    area.set_draw_func(move |_, c, w, h| {
        let (w, h) = (w as f64, h as f64);
        shapes::path(c, "roundRect", w, h);
        c.clip();
        let cw = w / 4.;
        let rh = h / 5.;
        for r in 0..5 {
            for k in 0..4 {
                let cell = look.paint(&style, r, k, 5, "");
                let (x, y) = (cw * k as f64, rh * r as f64);
                render::color(c, style.color(&cell.bg));
                c.rectangle(x, y, cw + 0.5, rh);
                c.fill().unwrap();
                for side in [0, 3] {
                    let edge = look.line("", side);
                    if edge.is_empty() {
                        continue;
                    }
                    render::color(c, style.color(edge));
                    c.set_line_width(0.8);
                    if side == 0 && r > 0 {
                        c.move_to(x, y);
                        c.line_to(x + cw, y);
                    }
                    if side == 3 && k > 0 {
                        c.move_to(x, y);
                        c.line_to(x, y + rh);
                    }
                    c.stroke().unwrap();
                }
                let (red, green, blue) = render::rgb(style.color(cell.ink));
                c.set_source_rgba(red, green, blue, if cell.bold { 0.85 } else { 0.48 });
                c.set_line_width(if cell.bold { 2.6 } else { 1.8 });
                c.set_line_cap(cairo::LineCap::Round);
                let length = cw
                    * if k == 0 {
                        0.62
                    } else {
                        0.22 + 0.09 * ((k + r * 2) % 4) as f64
                    };
                let start = if k == 0 { x + 5. } else { x + cw - length - 5. };
                c.move_to(start, y + rh / 2.);
                c.line_to(start + length, y + rh / 2.);
                c.stroke().unwrap();
            }
        }
    });
    area
}

struct Customizer {
    style: Rc<Deck>,
    draft: Rc<RefCell<Obj>>,
    saved: Rc<RefCell<Library>>,
    view: glib::WeakRef<DrawingArea>,
    stack: glib::WeakRef<gtk::Stack>,
    checks: Vec<glib::WeakRef<gtk::CheckButton>>,
    buttons: Vec<glib::WeakRef<gtk::ToggleButton>>,
}
const ROLES: [&str; 5] = [
    "Encabezado",
    "Filas pares",
    "Filas impares",
    "Primera columna",
    "Fila de totales",
];
impl Customizer {
    fn look(&self) -> Look {
        self.draft.borrow().sheet.look
    }
    fn apply(&self, look: Look) {
        self.draft.borrow_mut().sheet.look = look;
        for b in &self.buttons {
            if let Some(b) = b.upgrade() {
                b.set_active(false);
            }
        }
        for (b, value) in self.checks.iter().zip([
            look.header,
            look.stripes,
            look.first,
            look.total,
            look.keep_colors,
        ]) {
            if let Some(b) = b.upgrade() {
                b.set_active(value)
            }
        }
        if let Some(a) = self.view.upgrade() {
            a.queue_draw();
        }
    }
    fn change_color(&self, i: usize, color: Option<[u8; 3]>) {
        let mut look = self.look();
        look.colors.get_or_insert_default()[i] = color;
        if color.is_some() {
            match i {
                0 => look.header = true,
                1 | 2 => look.stripes = true,
                3 => look.first = true,
                _ => look.total = true,
            }
        }
        self.apply(look);
    }
    fn open(self: &Rc<Self>, look: Look, name: &str) {
        let Some(stack) = self.stack.upgrade() else {
            return;
        };
        if let Some(old) = stack.child_by_name("custom") {
            stack.remove(&old);
        }
        self.apply(look);
        let body = Row::new(Vertical, 6);
        let head = Row::new(Horizontal, 8);
        let back = Button::builder()
            .icon_name("go-previous-symbolic")
            .tooltip_text(tr("Estilos"))
            .css_classes(["flat"])
            .build();
        let weak = stack.downgrade();
        back.connect_clicked(move |_| {
            if let Some(stack) = weak.upgrade() {
                stack.set_visible_child_name("tiles");
            }
        });
        head.append(&back);
        head.append(&label(tr("Personalizar"), "heading"));
        body.append(&head);
        let status = label("", "dim-label");
        let status_ref = status.downgrade();
        for (i, role) in ROLES.iter().enumerate() {
            let line = Row::new(Horizontal, 8);
            let l = label(tr(role), "");
            l.set_hexpand(true);
            line.append(&l);
            let reset = Button::builder()
                .icon_name("edit-undo-symbolic")
                .tooltip_text(tr("Usar color del tema"))
                .css_classes(["flat"])
                .build();
            let inherited = label(tr("Tema"), "dim-label");
            let dialog = gtk::ColorDialog::builder()
                .with_alpha(false)
                .title(tr(role))
                .build();
            let picker = gtk::ColorDialogButton::new(Some(dialog));
            picker.set_size_request(88, 32);
            picker.update_property(&[gtk::accessible::Property::Label(tr(role))]);
            let refresh = {
                let picker = picker.downgrade();
                let inherited = inherited.downgrade();
                let reset = reset.downgrade();
                let this = self.clone();
                move || {
                    let (Some(picker), Some(inherited), Some(reset)) =
                        (picker.upgrade(), inherited.upgrade(), reset.upgrade())
                    else {
                        return;
                    };
                    let look = this.look();
                    let hex = look.swatch(&this.style, i);
                    let manual = look.colors.unwrap_or_default()[i].is_some();
                    reset.set_sensitive(manual);
                    inherited.set_text(if manual { &hex } else { tr("Tema") });
                    if let Ok(rgb) = gdk::RGBA::parse(&hex) {
                        picker.set_rgba(&rgb);
                    }
                }
            };
            refresh();
            let this = self.clone();
            let update = refresh.clone();
            let msg = status_ref.clone();
            picker.connect_rgba_notify(move |b| {
                let rgba = b.rgba();
                if tools::hex(rgba) == this.look().swatch(&this.style, i) {
                    return;
                }
                this.change_color(
                    i,
                    Some([rgba.red(), rgba.green(), rgba.blue()].map(|v| (v * 255.).round() as u8)),
                );
                if let Some(l) = msg.upgrade() {
                    l.set_text("")
                }
                update();
            });
            let this = self.clone();
            let msg = status_ref.clone();
            reset.connect_clicked(move |_| {
                this.change_color(i, None);
                refresh();
                if let Some(l) = msg.upgrade() {
                    l.set_text("")
                }
            });
            line.append(&inherited);
            line.append(&picker);
            line.append(&reset);
            body.append(&line);
        }
        let save_line = Row::new(Horizontal, 6);
        let entry = gtk::Entry::builder()
            .placeholder_text(tr("Nombre del estilo"))
            .max_length(60)
            .hexpand(true)
            .text(name)
            .build();
        let save = Button::with_label(tr("Guardar estilo"));
        save.set_sensitive(false);
        let weak = save.downgrade();
        let this = self.clone();
        let msg = status_ref.clone();
        entry.connect_changed(move |e| {
            let name = e.text();
            let name = name.trim();
            let duplicate = this
                .saved
                .borrow()
                .keys()
                .any(|s| s.to_lowercase() == name.to_lowercase());
            if let Some(b) = weak.upgrade() {
                b.set_sensitive(!name.is_empty() && !duplicate);
            }
            if let Some(l) = msg.upgrade() {
                l.set_text(if duplicate {
                    tr("Ese nombre ya está en uso.")
                } else {
                    ""
                })
            }
        });
        let weak = entry.downgrade();
        let this = self.clone();
        save.connect_clicked(move |b| {
            if let Some(e) = weak.upgrade() {
                let name = e.text().trim().to_owned();
                if name.is_empty() {
                    return;
                }
                this.saved.borrow_mut().insert(name, this.look());
                b.set_sensitive(false);
                if let Some(l) = status_ref.upgrade() {
                    l.set_text(tr("Guardado"))
                }
            }
        });
        save_line.append(&entry);
        save_line.append(&save);
        body.append(&save_line);
        body.append(&status);
        stack.add_named(&body, Some("custom"));
        stack.set_visible_child_name("custom");
    }
    fn build(self: Rc<Self>, stack: &gtk::Stack) -> Row {
        let actions = Row::new(Horizontal, 8);
        let new = Button::with_label(&format!("+  {}", tr("Personalizar")));
        new.set_hexpand(true);
        let this = self.clone();
        new.connect_clicked(move |_| {
            let mut look = this.look();
            if look.colors.is_none() {
                look = Look {
                    colors: Some(Default::default()),
                    stripes: true,
                    ..look
                }
            }
            this.open(look, "");
        });
        let menu = gtk::MenuButton::builder()
            .label(tr("Mis estilos"))
            .hexpand(true)
            .build();
        let popup = gtk::Popover::new();
        menu.set_popover(Some(&popup));
        let this = self.clone();
        popup.connect_show(move |pop| {
            let list = Row::new(Vertical, 4);
            let saved = this.saved.borrow();
            if saved.is_empty() {
                list.append(&label(tr("Sin estilos guardados"), "dim-label"));
            }
            for (name, &look) in saved.iter() {
                let row = Row::new(Horizontal, 10);
                let sample = miniature(this.style.clone(), look);
                sample.set_content_width(85);
                sample.set_content_height(45);
                row.append(&sample);
                let text = label(name, "heading");
                text.set_max_width_chars(24);
                text.set_width_chars(16);
                text.set_hexpand(true);
                text.set_ellipsize(gtk::pango::EllipsizeMode::End);
                row.append(&text);
                let b = Button::builder()
                    .child(&row)
                    .css_classes(["flat"])
                    .tooltip_text(name)
                    .build();
                let weak = pop.downgrade();
                let this = this.clone();
                let name = name.clone();
                b.connect_clicked(move |_| {
                    if let Some(pop) = weak.upgrade() {
                        pop.popdown()
                    }
                    this.open(look, &name);
                });
                list.append(&b);
            }
            let scroll = gtk::ScrolledWindow::builder()
                .width_request(320)
                .propagate_natural_height(true)
                .max_content_height(280)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .child(&list)
                .build();
            pop.set_child(Some(&scroll));
        });
        actions.append(&new);
        actions.append(&menu);
        let weak = new.downgrade();
        stack.connect_visible_child_name_notify(move |s| {
            if let Some(b) = weak.upgrade() {
                b.set_visible(s.visible_child_name().as_deref() != Some("custom"));
            }
        });
        actions
    }
}

pub fn gallery(
    style: Rc<Deck>,
    draft: Rc<RefCell<Obj>>,
    view: &DrawingArea,
    keep: &gtk::CheckButton,
    saved: Rc<RefCell<Library>>,
) -> Row {
    let panel = Row::new(Vertical, 10);
    let tiles = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(8)
        .row_spacing(8)
        .build();
    let stack = gtk::Stack::new();
    stack.add_named(&tiles, Some("tiles"));
    panel.append(&stack);
    let options = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(6)
        .build();
    panel.append(&options);
    let initial = draft.borrow().sheet.look;
    let mut checks = vec![];
    for (i, (title, on)) in [
        ("Encabezado", initial.header),
        ("Filas alternas", initial.stripes),
        ("Primera columna", initial.first),
        ("Fila de totales", initial.total),
        ("Fondos de celda", initial.keep_colors),
    ]
    .into_iter()
    .enumerate()
    {
        let check = if i == 4 {
            keep.clone()
        } else {
            gtk::CheckButton::with_label(tr(title))
        };
        check.set_active(on);
        let obj = draft.clone();
        let area = view.downgrade();
        check.connect_toggled(move |b| {
            let look = &mut obj.borrow_mut().sheet.look;
            let v = b.is_active();
            match i {
                0 => look.header = v,
                1 => look.stripes = v,
                2 => look.first = v,
                3 => look.total = v,
                _ => look.keep_colors = v,
            }
            if let Some(a) = area.upgrade() {
                a.queue_draw()
            }
        });
        options.attach(&check, i as i32 % 2, i as i32 / 2, 1, 1);
        checks.push(check);
    }
    let mut group = None;
    let mut buttons = Vec::new();
    for (i, theme) in THEMES.iter().enumerate() {
        let look = Look::new(i as u8);
        let b = gtk::ToggleButton::builder()
            .css_classes(["flat", "sample-tile"])
            .build();
        let tile = Row::new(Vertical, 4);
        tile.append(&miniature(style.clone(), look));
        tile.append(&Label::new(Some(tr(theme.name))));
        b.set_child(Some(&tile));
        b.update_property(&[gtk::accessible::Property::Label(tr(theme.name))]);
        b.set_group(group.as_ref());
        group.get_or_insert_with(|| b.clone());
        b.set_active(initial.colors.is_none() && initial.preset == i as u8);
        buttons.push(b.downgrade());
        let obj = draft.clone();
        let area = view.downgrade();
        let checks = checks.clone();
        b.connect_clicked(move |b| {
            let mut look = look;
            if i != 0 {
                look.keep_colors = obj.borrow().sheet.look.keep_colors;
            }
            b.set_active(true);
            obj.borrow_mut().sheet.look = look;
            for (check, v) in checks.iter().zip([
                look.header,
                look.stripes,
                look.first,
                look.total,
                look.keep_colors,
            ]) {
                check.set_active(v)
            }
            if let Some(a) = area.upgrade() {
                a.queue_draw()
            }
        });
        tiles.attach(&b, i as i32 % 3, i as i32 / 3, 1, 1);
    }
    let custom = Customizer {
        style,
        draft,
        view: view.downgrade(),
        stack: stack.downgrade(),
        saved,
        checks: checks.iter().map(|c| c.downgrade()).collect(),
        buttons,
    };
    let actions = Rc::new(custom).build(&stack);
    panel.insert_child_after(&actions, Some(&stack));
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_overrides() {
        let d = Deck::default();
        let original: sheet::Style = serde_json::from_str("{}").unwrap();
        assert!(original.look.original());
        assert_eq!(original.look.paint(&d, 0, 0, 4, "").bg, "accent");
        for id in 0..THEMES.len() {
            let mut look = Look::new(id as u8);
            assert_eq!(look.paint(&d, 1, 0, 4, "#abcdef").bg, "#abcdef");
            look.keep_colors = false;
            assert_ne!(look.paint(&d, 1, 0, 4, "#abcdef").bg, "#abcdef");
            look.first = false;
            look.total = true;
            look.stripes = true;
            assert_ne!(
                look.paint(&d, 1, 1, 4, "").bg,
                look.paint(&d, 2, 1, 4, "").bg
            );
            assert!(look.paint(&d, 3, 1, 4, "").bold);
            assert!(!look.paint(&d, 3, 1, 5, "").bold);
        }
    }
    #[test]
    fn named_style_follows_theme_and_keeps_manual_overrides() {
        let mut d = Deck::default();
        let mut look = Look {
            colors: Some([None, Some([12, 34, 56]), None, None, None]),
            stripes: true,
            total: true,
            first: true,
            ..Look::default()
        };
        let original = look.swatch(&d, 0);
        d.table_styles.insert("Empresa".to_string(), look);
        d.slides[0].local = Some(d.brand());
        d.palette[2] = "#b12367".into();
        assert_eq!(look.paint(&d, 0, 0, 5, "").bg, "#b12367");
        assert_eq!(look.paint(&d, 1, 1, 5, "").bg, "#0c2238");
        assert_eq!(look.paint(&d, 2, 1, 5, "").bg, look.swatch(&d, 2));
        assert_eq!(look.paint(&d, 1, 0, 5, "").bg, look.swatch(&d, 3));
        assert_eq!(look.paint(&d, 4, 0, 5, "").bg, look.swatch(&d, 4));
        let local = d.local_style(0).unwrap();
        assert_eq!(local.table_styles["Empresa"].swatch(&local, 0), original);
        look.colors.as_mut().unwrap()[1] = None;
        assert_ne!(look.swatch(&d, 1), d.table_styles["Empresa"].swatch(&d, 1));
        let file = std::env::temp_dir().join(format!("{}.mslide", glib::uuid_string_random()));
        fs::write(&file, files::native(&d).unwrap()).unwrap();
        let back = office::read(&file).unwrap();
        fs::remove_file(file).unwrap();
        assert_eq!(back.table_styles, d.table_styles);
        assert_eq!(back.style_only().table_styles, d.table_styles);
    }
    #[test]
    fn styled_table_files() {
        let mut d = Deck::default();
        let mut o = Obj::new("table", 0., 0., 600., 240.);
        o.text = "A\tB\nQ1\t34\nQ2\t41".into();
        o.sheet.look = Look::new(7);
        d.slides[0].objects = vec![o];
        let dir = std::env::temp_dir().join(glib::uuid_string_random().as_str());
        fs::create_dir(&dir).unwrap();
        let native = dir.join("test.mslide");
        fs::write(&native, files::native(&d).unwrap()).unwrap();
        assert_eq!(office::read(&native).unwrap(), d);
        for od in [false, true] {
            let file = dir.join(if od { "test.odp" } else { "test.pptx" });
            office::write(&d, &file, od).unwrap();
            let back = office::read(&file).unwrap();
            let obj = &back.slides[0].objects[0];
            assert_eq!(obj.text, d.slides[0].objects[0].text);
            assert!(
                obj.cells
                    .iter()
                    .any(|v| v.3.eq_ignore_ascii_case("#84e3dd")),
                "{:?}",
                obj.cells
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
