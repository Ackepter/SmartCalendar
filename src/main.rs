#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod activities;
mod calendar;
mod domain;
mod editor;
mod settings;
mod storage;
mod theme;

use chrono::{NaiveDate, TimeDelta};
use domain::{Activity, Event, DAY};
use eframe::egui::{self, pos2, vec2, Frame, Margin, Rect, RichText, Sense, Ui};

struct App {
    db: storage::Storage,
    week: NaiveDate,
    activities: Vec<Activity>,
    week_events: Vec<Event>,
    section: usize,
    calendar: calendar::Calendar,
    editor: Option<editor::Editor>,
    catalogue: activities::Catalogue,
    settings: settings::Settings,
    error: Option<String>,
}

impl App {
    fn new() -> rusqlite::Result<Self> {
        let week = domain::monday(domain::today());
        let db = storage::Storage::demo(week)?;
        let mut app = Self {
            activities: db.activities()?,
            db,
            week,
            week_events: Vec::new(),
            section: 0,
            calendar: Default::default(),
            editor: None,
            catalogue: Default::default(),
            settings: Default::default(),
            error: None,
        };
        app.reload_week();
        Ok(app)
    }

    fn reload_week(&mut self) {
        let from = domain::at(self.week, 0);
        let to = from + 7 * DAY;
        let load = || -> rusqlite::Result<Vec<Event>> {
            let mut events = self.db.events(from, to)?;
            if self.calendar.tab == 1 {
                let confirmed = self.db.confirmed(from, to)?;
                events.retain(|e| e.fact || !confirmed.contains(&e.id));
            } else {
                events.retain(|e| !e.fact);
            }
            Ok(events)
        };
        match load() {
            Ok(events) => self.week_events = events,
            Err(err) => self.fail(err),
        }
    }

    fn reload_activities(&mut self) {
        match self.db.activities() {
            Ok(activities) => self.activities = activities,
            Err(err) => self.fail(err),
        }
        self.catalogue.invalidate();
    }

    fn fail(&mut self, error: impl std::fmt::Display) {
        self.error = Some(error.to_string());
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(5.);
        let (logo, _) = ui.allocate_exact_size(vec2(42., 42.), Sense::hover());
        theme::pixel(ui.painter(), logo, theme::PAPER, theme::INK, 4.);
        theme::bit_icon(
            ui.painter(),
            logo.min + vec2(9., 9.),
            theme::NAV[0],
            3.,
            theme::INK,
        );
        ui.painter().rect_filled(
            Rect::from_min_size(logo.min + vec2(23., 22.), vec2(6., 6.)),
            0.,
            theme::FACT,
        );
        ui.add_space(2.);
        ui.label(theme::label("Умное\nрасписание", 23.));
        ui.add_space(13.);
        for (i, name) in ["Календарь", "Активности", "Настройки"]
            .into_iter()
            .enumerate()
        {
            if theme::nav(ui, i, name, self.section == i).clicked() {
                self.section = i;
                self.error = None;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.label(RichText::new("Демо-данные").size(12.).color(theme::INK))
                .on_hover_text("Изменения доступны до закрытия приложения.");
            let (r, _) = ui.allocate_exact_size(vec2(125., 1.), Sense::hover());
            ui.painter().line_segment(
                [r.left_center(), pos2(r.right(), r.center().y)],
                (1., theme::EDGE),
            );
        });
    }
}

impl App {
    fn show(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sections")
            .resizable(false)
            .exact_width(168.)
            .frame(
                Frame::new()
                    .fill(theme::SIDE)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::GROUND)
                    .inner_margin(Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                if let Some(error) = self.error.as_deref() {
                    let mut close = false;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(error).color(egui::Color32::from_rgb(136, 42, 82)));
                        close = theme::button(ui, "×", theme::PAPER).clicked();
                    });
                    if close {
                        self.error = None;
                    }
                }
                match self.section {
                    0 if self.editor.is_some() => {
                        egui::ScrollArea::vertical()
                            .id_salt("event-form")
                            .show(ui, |ui| self.editor_ui(ui));
                    }
                    0 => self.calendar_ui(ui),
                    1 => self.activities_ui(ui),
                    _ => self.settings_ui(ui),
                }
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Умное расписание",
        eframe::NativeOptions {
            multisampling: 0,
            dithering: false,
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1250., 760.])
                .with_min_inner_size([820., 560.]),
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::new()?))
        }),
    )
}

fn week_end(week: NaiveDate) -> NaiveDate {
    week + TimeDelta::days(6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event as Input, Pos2, Shape};

    fn frame(ctx: &egui::Context, app: &mut App, events: Vec<Input>) -> egui::FullOutput {
        frame_at(ctx, app, events, vec2(1250., 760.))
    }

    fn frame_at(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<Input>,
        size: egui::Vec2,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| app.show(ctx),
        )
    }

    fn position(out: &egui::FullOutput, text: &str) -> Pos2 {
        out.shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.job.text == text && shape.clip_rect.contains(t.pos) => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Не найдена надпись «{text}»"))
    }

    fn click(ctx: &egui::Context, app: &mut App, point: Pos2) {
        let button = |pressed| Input::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(ctx, app, vec![Input::PointerMoved(point), button(true)]);
        frame(ctx, app, vec![button(false)]);
    }

    #[test]
    fn calendar_and_other_sections_are_clickable() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = App::new().unwrap();
        let out = frame(&ctx, &mut app, vec![]);
        let midnight = position(&out, "00:00");
        let late = position(&out, "24:00");
        assert!(midnight.x < late.x);
        let sunday = position(&out, "Воскресенье");
        assert!(sunday.y > position(&out, "Понедельник").y);
        let count = app.week_events.len();
        let evening_gap = midnight.x + (late.x - midnight.x) * (1120. / 1440.);
        click(&ctx, &mut app, pos2(evening_gap, sunday.y));
        assert!(app.editor.is_some());
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Сохранить"));
        assert!(app.editor.is_none());
        assert_eq!(app.week_events.len(), count + 1);
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Сделано"));
        assert!(app.week_events.iter().any(|e| e.fact));
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Активности"));
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Статистика"));
        position(&frame(&ctx, &mut app, vec![]), "Статистика времени");
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Настройки"));
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Бэкапы"));
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Ежедневно"));
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "Применить"));
        position(&frame(&ctx, &mut app, vec![]), "Демо · ежедневно в 08:00");
        let out = frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, position(&out, "+ Создать копию"));
        position(&frame(&ctx, &mut app, vec![]), "Копия 1");
    }

    #[test]
    fn calendar_fits_minimum_window_and_wheel_only_changes_its_grid() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let size = vec2(820., 560.);
        let mut app = App::new().unwrap();
        let out = frame_at(&ctx, &mut app, vec![], size);
        let monday = position(&out, "Пн");
        let sunday = position(&out, "Вс");
        let midnight = position(&out, "00:00");
        let late = position(&out, "24:00");
        let nav = position(&out, "Календарь");
        assert!(sunday.y > monday.y && sunday.y < size.y);
        frame_at(
            &ctx,
            &mut app,
            vec![
                Input::PointerMoved(pos2((late.x + midnight.x) / 2., monday.y)),
                Input::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., 120.),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            size,
        );
        let zoomed = frame_at(&ctx, &mut app, vec![], size);
        assert_eq!(position(&zoomed, "Календарь"), nav);
        assert_eq!(position(&zoomed, "Пн"), monday);
        position(&zoomed, "2,6×");
    }

    #[test]
    fn activities_can_expand_and_collapse_without_opening_the_editor() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = App::new().unwrap();
        app.section = 1;
        let output = frame(&ctx, &mut app, vec![]);
        let visible = |output: &egui::FullOutput| {
            output.shapes.iter().any(|item|
            matches!(&item.shape, Shape::Text(text) if text.galley.job.text == "Математика")
        )
        };
        assert!(!visible(&output));
        let start = output
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                Shape::Text(text) if text.galley.job.text == "Ваши активности" => {
                    Some(text.pos.x)
                }
                _ => None,
            })
            .unwrap();
        let arrow = pos2(start + 17., position(&output, "Учёба").y);
        click(&ctx, &mut app, arrow);
        let output = frame(&ctx, &mut app, vec![]);
        assert!(visible(&output));
        let child_icon_fill = theme::swatch(6, None).0;
        let child_icon_left = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                Shape::Mesh(mesh) => mesh
                    .vertices
                    .iter()
                    .filter(|v| v.color == child_icon_fill)
                    .map(|v| v.pos.x)
                    .min_by(f32::total_cmp),
                _ => None,
            })
            .min_by(f32::total_cmp)
            .expect("фон иконки подактивности");
        assert!((child_icon_left - (start + 21. + 10.)).abs() < 2.);
        click(&ctx, &mut app, arrow);
        let output = frame(&ctx, &mut app, vec![]);
        assert!(!visible(&output));
        position(&output, "Ваши активности");
        click(&ctx, &mut app, position(&output, "Учёба"));
        position(&frame(&ctx, &mut app, vec![]), "Редактирование активности");
    }
}
