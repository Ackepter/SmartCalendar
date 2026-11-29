use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Rect, Response, RichText, Sense, Shape, Stroke, Ui,
};

pub const INK: Color32 = rgb(36, 53, 65);
pub const MUTED: Color32 = rgb(73, 98, 109);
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
    if let Some(root) = std::env::var_os("WINDIR") {
        let dir = std::path::PathBuf::from(root).join("Fonts");
        let mut fonts = egui::FontDefinitions::default();
        for (file, family) in [
            ("segoeui.ttf", FontFamily::Proportional),
            ("consola.ttf", FontFamily::Monospace),
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                fonts
                    .font_data
                    .insert(file.into(), egui::FontData::from_owned(bytes).into());
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, file.into());
            }
        }
        if let Ok(bytes) = std::fs::read(dir.join("segoeuib.ttf")) {
            fonts
                .font_data
                .insert("bold".into(), egui::FontData::from_owned(bytes).into());
            let mut bold = vec!["bold".into()];
            bold.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
            fonts.families.insert(FontFamily::Name("bold".into()), bold);
        } else {
            fonts.families.insert(
                FontFamily::Name("bold".into()),
                fonts.families[&FontFamily::Proportional].clone(),
            );
        }
        ctx.set_fonts(fonts);
    } else {
        let mut fonts = egui::FontDefinitions::default();
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            fonts.families[&FontFamily::Proportional].clone(),
        );
        ctx.set_fonts(fonts);
    }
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

pub fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}
pub fn label(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold(size)).color(INK)
}

pub fn line(painter: &egui::Painter, bounds: Rect, text: &str, font: FontId) {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, INK, bounds.width().max(1.));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = painter.layout_job(job);
    let origin = pos2(bounds.left(), bounds.center().y - galley.size().y / 2.);
    painter.galley(origin, galley, INK);
}

pub fn pixel_shapes(r: Rect, fill: Color32, border: Color32, unit: f32) -> Shape {
    if !r.is_positive() {
        return Shape::Noop;
    }
    let s = unit.min(r.width().min(r.height()) / 7.);
    let (l, t, a, b) = (r.left(), r.top(), r.right(), r.bottom());
    let spots = vec![
        pos2(l + 2. * s, t),
        pos2(a - 2. * s, t),
        pos2(a - 2. * s, t + s),
        pos2(a - s, t + s),
        pos2(a - s, t + 2. * s),
        pos2(a, t + 2. * s),
        pos2(a, b - 2. * s),
        pos2(a - s, b - 2. * s),
        pos2(a - s, b - s),
        pos2(a - 2. * s, b - s),
        pos2(a - 2. * s, b),
        pos2(l + 2. * s, b),
        pos2(l + 2. * s, b - s),
        pos2(l + s, b - s),
        pos2(l + s, b - 2. * s),
        pos2(l, b - 2. * s),
        pos2(l, t + 2. * s),
        pos2(l + s, t + 2. * s),
        pos2(l + s, t + s),
        pos2(l + 2. * s, t + s),
    ];
    Shape::Vec(vec![
        Shape::rect_filled(r.shrink2(vec2(2. * s, 0.)), 0., fill),
        Shape::rect_filled(r.shrink2(vec2(s, s)), 0., fill),
        Shape::rect_filled(r.shrink2(vec2(0., 2. * s)), 0., fill),
        Shape::closed_line(
            spots,
            Stroke::new(if unit >= 3. { 2_f32 } else { 1_f32 }, border),
        ),
    ])
}

pub fn pixel(p: &egui::Painter, r: Rect, fill: Color32, edge: Color32, unit: f32) {
    p.add(pixel_shapes(r, fill, edge, unit));
}

pub fn panel<R>(ui: &mut Ui, fill: Color32, run: impl FnOnce(&mut Ui) -> R) -> R {
    let shadow = ui.painter().add(Shape::Noop);
    let bg = ui.painter().add(Shape::Noop);
    let response = egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            run(ui)
        });
    let r = response.response.rect.shrink(1.);
    ui.painter().set(
        shadow,
        pixel_shapes(r.translate(vec2(2., 3.)), SOFT_EDGE, SOFT_EDGE, 4.),
    );
    ui.painter().set(bg, pixel_shapes(r, fill, EDGE, 4.));
    response.inner
}

pub fn button(ui: &mut Ui, text: &str, fill: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.into(), bold(14.), INK);
    let (r, response) = ui.allocate_exact_size(vec2(galley.size().x + 22., 32.), Sense::click());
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
        .galley(r.center() - galley.size() / 2., galley, INK);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response
}

pub fn tabs(ui: &mut Ui, labels: &[&str], selected: &mut usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        for (i, &text) in labels.iter().enumerate() {
            let galley = ui.painter().layout_no_wrap(text.into(), bold(15.), INK);
            let (r, response) =
                ui.allocate_exact_size(vec2(galley.size().x + 26., 37.), Sense::click());
            if response.clicked() {
                *selected = i;
            }
            let active = *selected == i;
            let fill = if active {
                PAPER
            } else if response.hovered() {
                SIDE
            } else {
                GROUND
            };
            let border = if active { EDGE } else { SOFT_EDGE };
            pixel(ui.painter(), r.shrink(1.), fill, border, 4.);
            if active {
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        pos2(r.left() + 2., r.bottom() - 9.),
                        pos2(r.right() - 2., r.bottom() + 2.),
                    ),
                    0.,
                    PAPER,
                );
                ui.painter().line_segment(
                    [
                        pos2(r.left() + 1., r.bottom() - 9.),
                        pos2(r.left() + 1., r.bottom() + 1.),
                    ],
                    Stroke::new(2_f32, EDGE),
                );
                ui.painter().line_segment(
                    [
                        pos2(r.right() - 1., r.bottom() - 9.),
                        pos2(r.right() - 1., r.bottom() + 1.),
                    ],
                    Stroke::new(2_f32, EDGE),
                );
                ui.painter().rect_filled(
                    Rect::from_center_size(pos2(r.center().x, r.top() + 2.), vec2(18., 4.)),
                    0.,
                    if i == 1 { FACT } else { PLAN },
                );
            }
            ui.painter()
                .galley(r.center() - galley.size() / 2., galley, INK);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, text)
            });
        }
    });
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
    let origin = origin.round();
    for (y, bits) in bits.into_iter().enumerate() {
        for x in 0..8 {
            if bits & (128 >> x) != 0 {
                p.rect_filled(
                    Rect::from_min_size(
                        origin + vec2(x as f32 * size, y as f32 * size),
                        vec2(size, size),
                    ),
                    0.,
                    color,
                );
            }
        }
    }
}

pub fn nav(ui: &mut Ui, i: usize, text: &str, selected: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
    if selected || response.hovered() || response.has_focus() {
        pixel(ui.painter(), r.translate(vec2(2., 3.)), PLAN, PLAN, 3.);
        pixel(
            ui.painter(),
            r,
            if selected { PAPER } else { GROUND },
            if selected { INK } else { EDGE },
            3.,
        );
    }
    bit_icon(
        ui.painter(),
        r.left_center() + vec2(11., -8.),
        NAV[i],
        2.,
        INK,
    );
    ui.painter().text(
        r.left_center() + vec2(36., 0.),
        Align2::LEFT_CENTER,
        text,
        bold(15.),
        INK,
    );
    if selected {
        ui.painter().rect_filled(
            Rect::from_center_size(r.right_center() - vec2(12., 0.), vec2(4., 9.)),
            0.,
            FACT,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text)
    });
    response
}
