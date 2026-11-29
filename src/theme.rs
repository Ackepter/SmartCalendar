use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Rect, Response, RichText, Sense, Shape, Stroke, Ui,
};
use egui::emath::GuiRounding;

pub const INK: Color32 = Color32::BLACK;
pub const EDGE: Color32 = rgb(121, 155, 170);
pub const PAPER: Color32 = Color32::WHITE;
pub const GROUND: Color32 = rgb(239, 247, 249);
pub const SIDE: Color32 = rgb(222, 240, 244);
pub const PLAN: Color32 = rgb(106, 175, 190);
pub const FACT: Color32 = rgb(205, 99, 147);
pub const ROSE: Color32 = rgb(250, 231, 241);
pub const SOFT_EDGE: Color32 = rgb(212, 228, 233);
pub const PALETTE: [(&str, Color32, Color32); 10] = [
    ("Морская", rgb(183, 226, 233), rgb(58, 118, 132)),
    ("Абрикосовая", rgb(250, 222, 187), rgb(147, 101, 58)),
    ("Сиреневая", rgb(222, 214, 245), rgb(109, 92, 156)),
    ("Мятная", rgb(195, 231, 210), rgb(63, 122, 96)),
    ("Ягодная", rgb(244, 200, 223), rgb(153, 69, 112)),
    ("Небесная", rgb(199, 223, 248), rgb(67, 111, 156)),
    ("Лимонная", rgb(246, 234, 175), rgb(137, 111, 43)),
    ("Коралловая", rgb(249, 208, 196), rgb(156, 83, 70)),
    ("Фиалковая", rgb(236, 214, 240), rgb(135, 83, 145)),
    ("Ивовая", rgb(224, 234, 185), rgb(94, 114, 47)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn swatch(id: i64, choice: Option<usize>) -> (Color32, Color32) {
    if let Some((_, fill, edge)) = choice
        .or_else(|| usize::try_from(id - 1).ok())
        .and_then(|i| PALETTE.get(i))
    {
        return (*fill, *edge);
    }
    let hue = ((id.max(1) as f32 * 0.618_034).fract() + 0.13).fract();
    let fill = egui::ecolor::HsvaGamma {
        h: hue,
        s: 0.22,
        v: 0.94,
        a: 1.,
    };
    let edge = egui::ecolor::HsvaGamma {
        h: hue,
        s: 0.50,
        v: 0.53,
        a: 1.,
    };
    (fill.into(), edge.into())
}

pub fn install(ctx: &egui::Context) {
    use egui::{CornerRadius, FontFamily, Margin, TextStyle};
    let mut fonts = egui::FontDefinitions::default();
    let bold_family = FontFamily::Name("bold".into());
    if let Some(root) = std::env::var_os("WINDIR") {
        let dir = std::path::PathBuf::from(root).join("Fonts");
        for (file, family) in [
            ("segoeui.ttf", FontFamily::Proportional),
            ("consola.ttf", FontFamily::Monospace),
            ("segoeuib.ttf", bold_family.clone()),
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                let entries = fonts.families.entry(family).or_default();
                fonts
                    .font_data
                    .insert(file.into(), egui::FontData::from_owned(bytes).into());
                entries.insert(0, file.into());
            }
        }
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .entry(bold_family.clone())
        .or_default()
        .extend(fallback);
    if let Some(bytes) = modula_font() {
        fonts
            .font_data
            .insert("Modula".into(), egui::FontData::from_owned(bytes).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace, bold_family] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "Modula".into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.tessellation_options_mut(|options| {
        options.feathering = false;
        options.prerasterized_discs = false;
    });
    ctx.on_end_pass("crisp font atlas", std::sync::Arc::new(upload_crisp_font));

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    let v = &mut style.visuals;
    v.panel_fill = GROUND;
    v.window_fill = PAPER;
    v.extreme_bg_color = PAPER;
    v.faint_bg_color = GROUND;
    v.override_text_color = Some(INK);
    v.selection.bg_fill = PLAN;
    v.selection.stroke = Stroke::new(1_f32, INK);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    for (widget, fill) in [
        (&mut v.widgets.noninteractive, GROUND),
        (&mut v.widgets.inactive, PAPER),
        (&mut v.widgets.hovered, SIDE),
        (&mut v.widgets.active, PLAN),
        (&mut v.widgets.open, SIDE),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1_f32, EDGE);
        widget.fg_stroke = Stroke::new(1_f32, INK);
        widget.corner_radius = CornerRadius::ZERO;
        widget.expansion = 0.;
    }
    style.spacing.item_spacing = vec2(9., 8.);
    style.spacing.button_padding = vec2(10., 5.);
    style.spacing.interact_size = vec2(38., 30.);
    style.spacing.window_margin = Margin::same(16);
    style.text_styles.insert(TextStyle::Heading, bold(23.));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(14.));
    ctx.set_style(style);
}

fn upload_crisp_font(ctx: &egui::Context) {
    // Upload only new glyphs and preserve the atlas coordinates used by egui.
    if let Some(mut delta) = ctx.fonts(egui::text::Fonts::font_image_delta) {
        if let egui::ImageData::Font(image) = &mut delta.image {
            for pixel in &mut image.pixels {
                *pixel = if *pixel >= 0.40 { 1. } else { 0. };
            }
        }
        delta.options = egui::TextureOptions::NEAREST;
        ctx.tex_manager()
            .write()
            .set(egui::TextureId::default(), delta);
    }
}

fn modula_font() -> Option<Vec<u8>> {
    use std::{env, fs, path::PathBuf};
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let windows = env::var_os("WINDIR").map(PathBuf::from);
    let folders = [
        env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(PathBuf::from)),
        local
            .as_ref()
            .map(|p| p.join("SmartCalendar").join("Fonts")),
        local
            .as_ref()
            .map(|p| p.join("Microsoft").join("Windows").join("Fonts")),
        windows.as_ref().map(|p| p.join("Fonts")),
    ];
    folders
        .into_iter()
        .flatten()
        .flat_map(|p| ["Modula.otf", "Modula.ttf"].map(|name| p.join(name)))
        .find_map(|path| fs::read(path).ok())
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}
pub fn label(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold(size)).color(INK)
}

pub fn fitted_text(
    painter: &egui::Painter,
    width: f32,
    text: &str,
    font: FontId,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, INK, width.max(1.));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

pub fn text_shape(at: egui::Pos2, align: Align2, galley: std::sync::Arc<egui::Galley>) -> Shape {
    let bounds = if galley.mesh_bounds.is_finite() && galley.mesh_bounds.is_positive() {
        galley.mesh_bounds
    } else {
        Rect::from_min_size(egui::Pos2::ZERO, galley.size())
    };
    let target = align.anchor_size(at, bounds.size()).min;
    egui::epaint::TextShape::new(target - bounds.min.to_vec2(), galley, INK).into()
}

pub fn pixel_shapes(
    p: &egui::Painter,
    r: Rect,
    fill: Color32,
    border: Color32,
    unit: f32,
) -> Shape {
    pixel_frame(p, r, fill, border, unit, None)
}

fn pixel_frame(
    p: &egui::Painter,
    r: Rect,
    fill: Color32,
    border: Color32,
    unit: f32,
    tab: Option<Rect>,
) -> Shape {
    let scale = p.pixels_per_point();
    let r = r.round_to_pixels(scale);
    if !r.is_positive() {
        return Shape::Noop;
    }

    let pixel = scale.recip();
    let max_step = (r.width().min(r.height()) / pixel / 7.).floor() * pixel;
    let step = unit.round_to_pixels(scale).max(pixel).min(max_step);
    let thickness = (if unit >= 3. { 2_f32 } else { 1_f32 })
        .round_to_pixels(scale)
        .max(pixel);
    let mut mesh = egui::Mesh::default();
    let square_left = tab.is_some();
    if border == Color32::TRANSPARENT {
        stepped_fill(&mut mesh, r, step, square_left, fill);
    } else {
        stepped_fill(&mut mesh, r, step, square_left, border);
        let inside = r.shrink(thickness);
        if inside.is_positive() {
            // Both fills use the same step, so the border touches the interior at each corner.
            let inside_step =
                step.min((inside.width().min(inside.height()) / pixel / 5.).floor() * pixel);
            stepped_fill(&mut mesh, inside, inside_step, square_left, fill);
        }
        if let Some(tab) = tab {
            let left = tab.left().round_to_pixels(scale).max(r.left());
            let right = tab
                .right()
                .round_to_pixels(scale)
                .min(r.right() - step * 2.);
            if left < right {
                mesh.add_colored_rect(
                    Rect::from_min_max(pos2(left, r.top()), pos2(right, r.top() + thickness)),
                    fill,
                );
            }
        }
    }
    Shape::mesh(mesh)
}

fn stepped_fill(mesh: &mut egui::Mesh, rect: Rect, step: f32, square_left: bool, color: Color32) {
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let u = if square_left { 0. } else { step };
    for (left, top, right, bottom) in [
        (l + 2. * u, t, r - 2. * step, t + step),
        (l + u, t + step, r - step, t + 2. * step),
        (l, t + 2. * step, r, b - 2. * step),
        (l + step, b - 2. * step, r - step, b - step),
        (l + 2. * step, b - step, r - 2. * step, b),
    ] {
        let band = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
        if band.is_positive() {
            mesh.add_colored_rect(band, color);
        }
    }
}

pub fn pixel(p: &egui::Painter, r: Rect, fill: Color32, edge: Color32, unit: f32) {
    p.add(pixel_shapes(p, r, fill, edge, unit));
}

pub fn panel<R>(ui: &mut Ui, fill: Color32, run: impl FnOnce(&mut Ui) -> R) -> R {
    panel_frame(ui, fill, None, run)
}

pub fn page_panel<R>(ui: &mut Ui, tab: Rect, run: impl FnOnce(&mut Ui) -> R) -> R {
    panel_frame(ui, PAPER, Some(tab), run)
}

fn panel_frame<R>(
    ui: &mut Ui,
    fill: Color32,
    tab: Option<Rect>,
    run: impl FnOnce(&mut Ui) -> R,
) -> R {
    let bg = ui.painter().add(Shape::Noop);
    let response = egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            run(ui)
        });
    let r = if tab.is_some() {
        response.response.rect
    } else {
        response.response.rect.shrink(1.)
    };
    let p = ui.painter();
    p.set(bg, pixel_frame(p, r, fill, EDGE, 4., tab));
    response.inner
}

pub fn button(ui: &mut Ui, text: &str, fill: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.into(), bold(14.), INK);
    let (r, response) =
        ui.allocate_exact_size(vec2((galley.size().x + 22.).max(32.), 32.), Sense::click());
    let active = response.hovered() || response.has_focus();
    let fill = if active {
        fill.lerp_to_gamma(PLAN, 0.25)
    } else {
        fill
    };
    pixel(
        ui.painter(),
        r.shrink(1.),
        fill,
        if active { INK } else { EDGE },
        3.,
    );
    ui.painter()
        .add(text_shape(r.center(), Align2::CENTER_CENTER, galley));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}

pub fn tabs(ui: &mut Ui, labels: &[&str], selected: &mut usize) -> Rect {
    let mut entries = Vec::with_capacity(labels.len());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        for (i, &text) in labels.iter().enumerate() {
            let galley = ui.painter().layout_no_wrap(text.into(), bold(15.), INK);
            let (r, response) =
                ui.allocate_exact_size(vec2(galley.size().x + 26., 37.), Sense::click());
            if response.clicked() {
                *selected = i;
            }
            entries.push((text, galley, r, response));
        }
    });
    let active_rect = entries[*selected].2;
    for (i, (text, galley, r, response)) in entries.into_iter().enumerate() {
        let active = *selected == i;
        let fill = if active {
            PAPER
        } else if response.hovered() || response.has_focus() {
            SIDE
        } else {
            GROUND
        };
        let bottom = r.bottom() + if active { 1. } else { -3. };
        let p = ui.painter();
        p.rect_filled(Rect::from_min_max(r.min, pos2(r.right(), bottom)), 0., fill);
        if active {
            p.rect_filled(
                Rect::from_center_size(pos2(r.center().x, r.top() + 2.), vec2(18., 4.)),
                0.,
                if i == 1 { FACT } else { PLAN },
            );
        }
        p.add(text_shape(r.center(), Align2::CENTER_CENTER, galley));
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, text)
        });
    }
    ui.add_space(-ui.spacing().item_spacing.y);
    active_rect
}

pub const CHECK: [u8; 8] = [0, 0, 0x03, 0x06, 0x8c, 0xd8, 0x70, 0x20];
pub const PENDING: [u8; 8] = [0x38, 0x6c, 0x0c, 0x18, 0x30, 0x30, 0, 0x30];

pub fn checkbox(ui: &mut Ui, value: &mut bool, caption: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(caption.into(), FontId::proportional(15.), INK);
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(29. + galley.size().x, 30.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let p = ui.painter();
    let mark = Rect::from_center_size(rect.left_center() + vec2(10., 0.), vec2(18., 18.));
    let fill = if *value || response.hovered() {
        SIDE
    } else {
        PAPER
    };
    pixel(
        p,
        mark,
        fill,
        if response.has_focus() { INK } else { EDGE },
        2.,
    );
    if *value {
        bit_icon(p, mark.center() - vec2(6., 6.), CHECK, 1.5, INK);
    }
    p.add(text_shape(
        rect.left_center() + vec2(26., 0.),
        Align2::LEFT_CENTER,
        galley,
    ));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, caption)
    });
    response
}

pub fn centered_field<'a>(value: &'a mut String, width: f32, hint: &str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(value)
        .desired_width(width)
        .min_size(vec2(width, 32.))
        .horizontal_align(egui::Align::Center)
        .vertical_align(egui::Align::Center)
        .hint_text(hint)
}

pub fn select<'a, T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    caption: &str,
    value: &mut T,
    choices: impl IntoIterator<Item = (T, &'a str)>,
) {
    let popup = ui.make_persistent_id(id);
    let (r, response) = ui.allocate_exact_size(vec2(width, 32.), Sense::click());
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(popup));
    }
    let open = ui.memory(|memory| memory.is_popup_open(popup));
    let p = ui.painter();
    pixel(
        p,
        r.shrink(1.),
        if open || response.hovered() {
            SIDE
        } else {
            PAPER
        },
        if open || response.has_focus() {
            INK
        } else {
            EDGE
        },
        3.,
    );
    p.add(text_shape(
        r.center(),
        Align2::CENTER_CENTER,
        fitted_text(p, width - 43., caption, bold(14.)),
    ));
    bit_icon(
        p,
        r.right_center() - vec2(19., 4.),
        [0, 0, 0x7e, 0x3c, 0x18, 0, 0, 0],
        1.,
        INK,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, caption));
    let direction = if r.bottom() + 160. > ui.ctx().screen_rect().bottom() {
        egui::AboveOrBelow::Above
    } else {
        egui::AboveOrBelow::Below
    };
    egui::popup::popup_above_or_below_widget(
        ui,
        popup,
        &response,
        direction,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            egui::ScrollArea::vertical()
                .max_height(200.)
                .show(ui, |ui| {
                    for (choice, label) in choices {
                        let (row, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::click());
                        let p = ui.painter();
                        let selected = *value == choice;
                        if selected || response.hovered() || response.has_focus() {
                            p.rect_filled(row, 0., SIDE);
                        }
                        p.add(text_shape(
                            row.center(),
                            Align2::CENTER_CENTER,
                            fitted_text(p, row.width() - 10., label, bold(14.)),
                        ));
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                selected,
                                label,
                            )
                        });
                        if response.clicked() {
                            *value = choice;
                            ui.memory_mut(|memory| memory.close_popup());
                        }
                    }
                });
        },
    );
}

pub const NAV: [[u8; 8]; 3] = [
    [0x24, 0x7e, 0x42, 0x7e, 0x52, 0x4a, 0x42, 0x7e],
    [0x0c, 0x18, 0x30, 0x7e, 0x0c, 0x18, 0x30, 0x20],
    [0x18, 0x5a, 0x7e, 0xe7, 0xe7, 0x7e, 0x5a, 0x18],
];

pub const ICONS: [(&str, [u8; 8]); 20] = [
    ("Учёба книга", [0, 0x66, 0xff, 0xdb, 0xdb, 0xff, 0x7e, 0x18]),
    (
        "Дорога транспорт",
        [0, 0x3c, 0x66, 0x7e, 0xff, 0xff, 0x42, 0],
    ),
    ("Сон луна", [0x18, 0x30, 0x60, 0x60, 0x62, 0x7e, 0x3c, 0]),
    (
        "Отдых чай",
        [0x04, 0x20, 0x46, 0xfe, 0x86, 0xfc, 0x78, 0xfe],
    ),
    (
        "Работа портфель",
        [0x18, 0x3c, 0, 0x7e, 0xff, 0x99, 0xff, 0x7e],
    ),
    (
        "Математика калькулятор",
        [0x7e, 0x46, 0x7e, 0x5a, 0x42, 0x5a, 0x42, 0x7e],
    ),
    (
        "Прогулка дерево",
        [0x18, 0x3c, 0x7e, 0x3c, 0x7e, 0xff, 0x18, 0x18],
    ),
    ("Музыка нота", [0x1e, 0x13, 0x10, 0x10, 0xf0, 0xf0, 0x60, 0]),
    ("Игры геймпад", [0, 0x7e, 0xe7, 0x5a, 0xff, 0xbd, 0x81, 0]),
    (
        "Спорт мяч",
        [0x3c, 0x66, 0xc3, 0xdb, 0xdb, 0xc3, 0x66, 0x3c],
    ),
    (
        "Еда кухня",
        [0xaa, 0xaa, 0xea, 0x4e, 0x4a, 0x4a, 0x4a, 0x4a],
    ),
    (
        "Здоровье сердце",
        [0, 0x66, 0xff, 0xff, 0x7e, 0x3c, 0x18, 0],
    ),
    (
        "Компьютер код",
        [0x7e, 0x42, 0x5a, 0x42, 0x7e, 0x18, 0x3c, 0],
    ),
    ("Фото камера", [0, 0x18, 0x7e, 0xff, 0xe7, 0xe7, 0xff, 0x7e]),
    ("Дом", [0x18, 0x3c, 0x7e, 0xff, 0x66, 0x66, 0x7e, 0]),
    ("Встреча люди", [0, 0x66, 0x66, 0, 0xff, 0xff, 0, 0]),
    ("Кино видео", [0xff, 0x81, 0xb1, 0xb9, 0xb1, 0x81, 0xff, 0]),
    (
        "Рисование карандаш",
        [0x06, 0x0e, 0x14, 0x28, 0x50, 0xe0, 0xc0, 0],
    ),
    (
        "Задача список",
        [0x3c, 0x7e, 0x42, 0x5a, 0x46, 0x5a, 0x42, 0x7e],
    ),
    ("Другое ромб", [0, 0x18, 0x3c, 0x7e, 0x7e, 0x3c, 0x18, 0]),
];

pub fn bit_icon(p: &egui::Painter, origin: egui::Pos2, bits: [u8; 8], size: f32, color: Color32) {
    p.add(bit_shape(
        p,
        origin + vec2(size, size) * 4.,
        bits,
        size,
        color,
    ));
}

pub fn bit_shape(
    p: &egui::Painter,
    center: egui::Pos2,
    bits: [u8; 8],
    size: f32,
    color: Color32,
) -> Shape {
    let scale = p.pixels_per_point();
    let size = size.round_to_pixels(scale).max(scale.recip());
    let origin = (center - vec2(size, size) * 4.).round_to_pixels(scale);
    let mut mesh = egui::Mesh::default();
    for (y, row) in bits.into_iter().enumerate() {
        for x in 0..8 {
            if row & (128 >> x) != 0 {
                let rect =
                    Rect::from_min_size(origin + vec2(x as f32, y as f32) * size, vec2(size, size));
                mesh.add_colored_rect(rect, color);
            }
        }
    }
    Shape::mesh(mesh)
}

pub fn nav(ui: &mut Ui, i: usize, text: &str, selected: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
    if selected || response.hovered() || response.has_focus() {
        pixel(
            ui.painter(),
            r,
            if selected { PAPER } else { GROUND },
            if selected { INK } else { EDGE },
            3.,
        );
    }
    let p = ui.painter();
    let title = fitted_text(p, r.width() - 35., text, bold(14.));
    let group_width = 22. + title.mesh_bounds.width().max(0.);
    let left = r.center().x - group_width / 2.;
    bit_icon(p, pos2(left, r.center().y - 8.), NAV[i], 2., INK);
    p.add(text_shape(
        pos2(left + 22., r.center().y),
        Align2::LEFT_CENTER,
        title,
    ));
    if selected {
        p.rect_filled(
            Rect::from_center_size(pos2(r.center().x, r.bottom() - 4.), vec2(16., 3.)),
            0.,
            FACT,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text)
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_updates_remain_binary_at_integral_and_fractional_display_scales() {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            install(&ctx);
            ctx.set_pixels_per_point(scale);
            for text in ["00:00", "Модуль"] {
                let frame = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| ui.label(text));
                });
                let (_, delta) = frame
                    .textures_delta
                    .set
                    .iter()
                    .find(|(id, _)| *id == egui::TextureId::default())
                    .unwrap();
                assert_eq!(delta.options, egui::TextureOptions::NEAREST);
                let egui::ImageData::Font(image) = &delta.image else {
                    panic!("font texture expected");
                };
                assert!(image.pixels.iter().all(|&alpha| alpha == 0. || alpha == 1.));
            }
        }
    }
}
