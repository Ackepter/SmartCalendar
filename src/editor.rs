use crate::{
    domain::{self, Activity, Event, DAY},
    theme, App,
};
use eframe::egui::{self, Ui};

#[derive(Default)]
struct Point {
    date: String,
    time: String,
}

impl Point {
    fn from_minute(minute: i64) -> Self {
        Self {
            date: domain::date_at(minute).format("%d.%m.%Y").to_string(),
            time: domain::time_at(minute),
        }
    }
    fn parse(&self) -> Option<i64> {
        domain::parse_point(&self.date, &self.time)
    }
    fn ui(&mut self, ui: &mut Ui, label: &str) {
        ui.label(theme::label(label, 14.));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.date)
                    .desired_width(100.)
                    .hint_text("ДД.ММ.ГГГГ"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.time)
                    .desired_width(60.)
                    .hint_text("ЧЧ:ММ"),
            );
        });
    }
}

pub struct Editor {
    original: Option<Event>,
    activity: i64,
    start: Point,
    end: Point,
    note: String,
    fact: bool,
    repeat: usize,
    split: bool,
    middle: Point,
    second_activity: i64,
    delete: bool,
}

impl App {
    pub fn open_event(&mut self, original: Option<Event>, start: i64) {
        let Some(activity) = original
            .as_ref()
            .map(|e| e.activity)
            .or_else(|| self.activities.iter().find(|a| !a.archived).map(|a| a.id))
        else {
            self.fail("Добавьте активность, чтобы создать событие.");
            return;
        };
        let end = original.as_ref().map_or(start + 60, |e| e.end);
        self.editor = Some(Editor {
            activity,
            start: Point::from_minute(start),
            end: Point::from_minute(end),
            note: original.as_ref().map_or(String::new(), |e| e.note.clone()),
            original,
            fact: self.calendar.tab == 1,
            repeat: 0,
            split: false,
            second_activity: activity,
            middle: Point::from_minute(start + (end - start) / 2),
            delete: false,
        });
        self.error = None;
    }

    pub fn editor_ui(&mut self, ui: &mut Ui) {
        let mut f = self.editor.take().unwrap();
        let pending = f.fact && f.original.as_ref().is_some_and(|e| !e.fact);
        if theme::button(ui, "‹ К календарю", theme::PAPER).clicked()
            || ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.error = None;
            return;
        }
        let mut submitted = false;
        let mut confirmed = false;
        let mut cancel = false;
        let mut delete = false;
        theme::panel(ui, theme::PAPER, |ui| {
            ui.label(theme::label(
                match (f.fact, f.original.is_some()) {
                    (true, true) => "Что было на самом деле",
                    (true, false) => "Записать факт",
                    (false, true) => "Редактирование события",
                    (false, false) => "Новое событие",
                },
                27.,
            ));
            if pending {
                theme::panel(ui, theme::ROSE, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Это событие из плана.");
                        confirmed = theme::button(ui, "Как в плане", theme::PAPER).clicked();
                    });
                });
            }
            ui.add_space(3.);
            ui.label(theme::label("Активность", 14.));
            activity_picker(ui, "first", &self.activities, &mut f.activity);
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| f.start.ui(ui, "Начало"));
                ui.add_space(10.);
                ui.vertical(|ui| f.end.ui(ui, "Конец"));
            });
            if !f.fact && f.original.is_none() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Повтор");
                    egui::ComboBox::from_id_salt("repeat")
                        .selected_text(["Однократно", "Ежедневно", "Еженедельно"][f.repeat])
                        .show_ui(ui, |ui| {
                            for (i, name) in ["Однократно", "Ежедневно", "Еженедельно"]
                                .into_iter()
                                .enumerate()
                            {
                                ui.selectable_value(&mut f.repeat, i, name);
                            }
                        });
                    if f.repeat != 0 {
                        ui.small("Демо · по одному интервалу на вхождение");
                    }
                });
            }
            if f.fact {
                ui.checkbox(&mut f.split, "Разбить на два занятия");
                if f.split {
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| f.middle.ui(ui, "Начало второй части"));
                        ui.vertical(|ui| {
                            ui.label(theme::label("Вторая активность", 14.));
                            activity_picker(ui, "second", &self.activities, &mut f.second_activity);
                        });
                    });
                }
            }
            ui.label(theme::label("Заметка", 14.));
            ui.add(
                egui::TextEdit::multiline(&mut f.note)
                    .desired_rows(3)
                    .desired_width(ui.available_width().min(630.))
                    .hint_text("Добавить заметку"),
            );
            ui.horizontal_wrapped(|ui| {
                submitted = theme::button(
                    ui,
                    "Сохранить",
                    if f.fact { theme::ROSE } else { theme::SIDE },
                )
                .clicked();
                cancel = theme::button(ui, "Отмена", theme::PAPER).clicked();
                if f.original.is_some()
                    && !pending
                    && theme::button(ui, "Удалить", theme::PAPER).clicked()
                {
                    f.delete = true;
                }
            });
            if f.delete {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Удалить этот интервал?");
                    delete = theme::button(ui, "Подтвердить удаление", theme::ROSE).clicked();
                    if theme::button(ui, "Оставить", theme::PAPER).clicked() {
                        f.delete = false;
                    }
                });
            }
        });
        if cancel {
            self.error = None;
            return;
        }
        if delete {
            let id = f.original.as_ref().unwrap().id;
            match self.db.delete_event(id) {
                Ok(()) => {
                    self.error = None;
                    self.catalogue.invalidate();
                    self.reload_week();
                    return;
                }
                Err(err) => self.fail(err),
            }
        }
        if confirmed || submitted {
            match f.commit(&mut self.db, confirmed) {
                Ok(start) => {
                    self.error = None;
                    self.week = domain::monday(domain::date_at(start));
                    self.catalogue.invalidate();
                    self.reload_week();
                    return;
                }
                Err(err) => self.fail(err),
            }
        }
        self.editor = Some(f);
    }
}

impl Editor {
    fn commit(&self, db: &mut crate::storage::Storage, confirmed: bool) -> Result<i64, String> {
        let minutes = "Введите дату в формате ДД.ММ.ГГГГ и время в формате ЧЧ:ММ.";
        let original = self.original.as_ref();
        let linked = original.filter(|e| self.fact && !e.fact);
        let (start, end, activity, note) = if confirmed {
            let e = linked.unwrap();
            (e.start, e.end, e.activity, e.note.clone())
        } else {
            (
                self.start.parse().ok_or(minutes)?,
                self.end.parse().ok_or(minutes)?,
                self.activity,
                self.note.clone(),
            )
        };
        if end <= start {
            return Err("Конец интервала должен быть позже начала.".into());
        }
        let split = if self.fact && self.split && !confirmed {
            let time = self
                .middle
                .parse()
                .filter(|&t| t > start && t < end)
                .ok_or("Граница второй части должна быть внутри интервала.")?;
            Some((time, self.second_activity))
        } else {
            None
        };
        let event = Event {
            id: original.filter(|e| e.fact == self.fact).map_or(0, |e| e.id),
            activity,
            start,
            end,
            note,
            fact: self.fact,
            source: linked
                .map(|e| e.id)
                .or_else(|| original.and_then(|e| e.source)),
        };
        let repeats = match self.repeat {
            1 => (DAY, 7),
            2 => (7 * DAY, 4),
            _ => (0, 1),
        };
        for n in 0..repeats.1 {
            let shift = n * repeats.0;
            db.save_event(
                &Event {
                    start: start + shift,
                    end: end + shift,
                    ..event.clone()
                },
                split,
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(start)
    }
}

fn activity_picker(ui: &mut Ui, id: &str, activities: &[Activity], selected: &mut i64) {
    let name = activities
        .iter()
        .find(|a| a.id == *selected)
        .map_or("Выберите активность", |a| &a.name);
    egui::ComboBox::from_id_salt(id)
        .width(220.)
        .selected_text(name)
        .show_ui(ui, |ui| {
            for a in activities.iter().filter(|a| !a.archived) {
                ui.selectable_value(selected, a.id, &a.name);
            }
        });
}
