use crate::{activities::Period, domain, storage::Storage, theme, App};
use chrono::Local;
use eframe::egui::{self, Ui};
use std::fmt::Write;

#[derive(Default)]
pub struct Settings {
    tab: usize,
    period: Period,
    export: Option<[String; 2]>,
    format: usize,
    copies: Vec<Snapshot>,
    next_copy: u32,
    copy_action: Option<(usize, CopyAction)>,
    backup_schedule: Schedule,
    import_schedule: Schedule,
    group: String,
    subgroup: String,
    import_status: String,
    backup_status: String,
}
struct Snapshot {
    name: String,
    at: String,
    bytes: i64,
    db: Storage,
}
#[derive(Clone, Copy)]
enum CopyAction {
    Details,
    Restore,
    Delete,
}

struct Schedule {
    enabled: bool,
    time: String,
    status: String,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            time: "08:00".into(),
            status: String::new(),
        }
    }
}

impl Schedule {
    fn ui(&mut self, ui: &mut Ui) {
        ui.label(theme::label("Расписание", 20.));
        ui.horizontal_wrapped(|ui| {
            theme::checkbox(ui, &mut self.enabled, "Ежедневно");
            ui.add_enabled(
                self.enabled,
                theme::centered_field(&mut self.time, 66., "ЧЧ:ММ")
                    .font(egui::TextStyle::Monospace),
            );
            if theme::button(ui, "Применить", theme::SIDE).clicked() {
                self.status = if self.enabled {
                    match chrono::NaiveTime::parse_from_str(self.time.trim(), "%H:%M") {
                        Ok(t) => format!("Демо · ежедневно в {}", t.format("%H:%M")),
                        Err(_) => "Введите время в формате ЧЧ:ММ.".into(),
                    }
                } else {
                    "Демо · расписание выключено".into()
                };
            }
        });
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
    }
}

impl App {
    pub fn settings_ui(&mut self, ui: &mut Ui) {
        let active = theme::tabs(
            ui,
            &["Выгрузка для ИИ", "Бэкапы", "Импорт УлГТУ"],
            &mut self.settings.tab,
        );
        egui::ScrollArea::vertical()
            .id_salt(("settings", self.settings.tab))
            .show(ui, |ui| match self.settings.tab {
                0 => self.export_ui(ui, active),
                1 => self.backup_ui(ui, active),
                _ => self.import_ui(ui, active),
            });
    }

    fn export_ui(&mut self, ui: &mut Ui, active: egui::Rect) {
        let state = &mut self.settings;
        let mut generate = false;
        theme::page_panel(ui, active, |ui| {
            ui.label(theme::label("Выгрузка для ИИ", 26.));
            state.period.ui(ui, self.week);
            ui.columns(2, |columns| {
                for (column, (format, details, fill)) in columns.iter_mut().zip([
                    (
                        "Markdown",
                        "Сводка, занятое время и совмещения",
                        theme::SIDE,
                    ),
                    (
                        "CSV",
                        "Интервалы плана и факта, статус и заметки",
                        theme::ROSE,
                    ),
                ]) {
                    theme::panel(column, fill, |ui| {
                        ui.label(theme::label(format, 17.));
                        ui.label(details);
                    });
                }
            });
            generate = theme::button(ui, "Сформировать выгрузку", theme::SIDE).clicked();
        });
        if generate {
            if let Some((from, to)) = self.settings.period.bounds() {
                match self.export_demo(from, to) {
                    Ok(text) => {
                        self.settings.export = Some(text);
                        self.error = None;
                    }
                    Err(err) => self.fail(err),
                }
            } else {
                self.fail("Проверьте даты и порядок границ периода.");
            }
        }
        let state = &mut self.settings;
        if let Some(export) = state.export.as_ref() {
            theme::panel(ui, theme::PAPER, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::label("Предпросмотр", 21.));
                    for (i, name) in ["Markdown", "CSV"].into_iter().enumerate() {
                        if theme::button(
                            ui,
                            name,
                            if state.format == i {
                                theme::SIDE
                            } else {
                                theme::PAPER
                            },
                        )
                        .clicked()
                        {
                            state.format = i;
                        }
                    }
                    if theme::button(ui, "Копировать", theme::SIDE).clicked() {
                        ui.ctx().copy_text(export[state.format].clone());
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("export-preview")
                    .max_height(290.)
                    .show(ui, |ui| {
                        let mut text = export[state.format].as_str();
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(ui.available_width()),
                        );
                    });
            });
        }
    }

    fn export_demo(&self, from: i64, to: i64) -> rusqlite::Result<[String; 2]> {
        let events = self.db.events(from, to)?;
        let confirmed = self.db.confirmed(from, to)?;
        let mut summary = format!("# Сводка · {} — {}\n\nЧасовой пояс: локальное время Windows ({})\n\nЕдиницы: минуты.\n",
            domain::date_at(from).format("%d.%m.%Y"),domain::date_at(to-1).format("%d.%m.%Y"),Local::now().format("%:z"));
        let path = |id| {
            let mut parts = Vec::new();
            let mut current = self.activities.iter().find(|a| a.id == id);
            while let Some(a) = current {
                parts.push(a.name.as_str());
                current = a
                    .parent
                    .and_then(|p| self.activities.iter().find(|a| a.id == p));
            }
            parts.reverse();
            parts.join(" → ")
        };
        for (fact, name) in [(false, "План"), (true, "Факт")] {
            let stats = domain::stats(&events, &self.activities, from, to, fact);
            let _ = writeln!(
                summary,
                "\n## {name}\n\n- Занято: {} мин\n- Совмещение: {} мин",
                stats.busy, stats.overlap
            );
            for (activity, minutes) in stats.totals {
                let _ = writeln!(summary, "- {}: {minutes} мин", path(activity));
            }
            if !stats.pairs.is_empty() {
                let _ = writeln!(summary, "\n### Пересечения\n");
                for ((a, b), minutes) in stats.pairs {
                    let _ = writeln!(summary, "- {} + {}: {minutes} мин", path(a), path(b));
                }
            }
        }
        let mut csv = String::from("режим,статус,активность,начало,конец,минуты,заметка\n");
        let stamp = |t| {
            format!(
                "{}T{}",
                domain::date_at(t).format("%Y-%m-%d"),
                domain::time_at(t)
            )
        };
        for event in events {
            let start = event.start.max(from);
            let end = event.end.min(to);
            let mode = if event.fact { "факт" } else { "план" };
            let status = if event.fact || confirmed.contains(&event.id) {
                "подтверждено"
            } else {
                "по плану"
            };
            let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let _ = writeln!(
                csv,
                "{mode},{status},{},{},{},{},{}",
                quote(&path(event.activity)),
                stamp(start),
                stamp(end),
                end - start,
                quote(&event.note)
            );
        }
        Ok([summary, csv])
    }

    fn backup_ui(&mut self, ui: &mut Ui, active: egui::Rect) {
        let state = &mut self.settings;
        let mut create = false;
        theme::page_panel(ui, active, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::label("Резервные копии", 26.));
                create = theme::button(ui, "+ Создать копию", theme::SIDE).clicked();
            });
            if !state.backup_status.is_empty() {
                ui.label(&state.backup_status);
            }
            state.backup_schedule.ui(ui);
        });
        if create {
            match self
                .db
                .snapshot()
                .and_then(|db| db.size().map(|bytes| (db, bytes)))
            {
                Ok((db, bytes)) => {
                    state.next_copy += 1;
                    state.copies.push(Snapshot {
                        name: format!("Копия {}", state.next_copy),
                        at: Local::now().format("%d.%m.%Y · %H:%M:%S").to_string(),
                        bytes,
                        db,
                    });
                    state.backup_status = "Копия создана в текущем сеансе.".into();
                }
                Err(err) => self.fail(err),
            }
        }
        let state = &mut self.settings;
        let mut action = None;
        theme::panel(ui, theme::PAPER, |ui| {
            ui.label(theme::label("Список копий", 20.));
            if state.copies.is_empty() {
                ui.label("Копий пока нет.");
            }
            for (i, copy) in state.copies.iter().enumerate().rev() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::label(&copy.name, 15.));
                        ui.label(format!("{}  ·  {} КиБ", copy.at, copy.bytes / 1024));
                        if theme::button(ui, "Сведения", theme::PAPER).clicked() {
                            state.copy_action = Some((i, CopyAction::Details));
                        }
                        if theme::button(ui, "Удалить", theme::PAPER).clicked() {
                            state.copy_action = Some((i, CopyAction::Delete));
                        }
                    })
                });
            }
            if let Some((i, selected)) = state.copy_action {
                let copy = &state.copies[i];
                theme::panel(ui, theme::GROUND, |ui| {
                    match selected {
                        CopyAction::Details => {
                            ui.label(format!(
                                "{} · {} · копия демонстрационной базы",
                                copy.name, copy.at
                            ));
                            if theme::button(ui, "Восстановить", theme::SIDE).clicked()
                            {
                                state.copy_action = Some((i, CopyAction::Restore));
                            }
                        }
                        CopyAction::Restore | CopyAction::Delete => {
                            let restore = matches!(selected, CopyAction::Restore);
                            ui.label(if restore {
                                format!("Заменить данные сеанса на «{}»?", copy.name)
                            } else {
                                format!("Удалить «{}»?", copy.name)
                            });
                            if theme::button(ui, "Подтвердить", theme::ROSE).clicked() {
                                action = Some((i, restore));
                            }
                        }
                    }
                    if theme::button(ui, "Закрыть", theme::PAPER).clicked() {
                        state.copy_action = None;
                    }
                });
            }
        });
        if let Some((i, restore)) = action {
            self.settings.copy_action = None;
            if restore {
                match self.settings.copies[i].db.snapshot() {
                    Ok(db) => {
                        self.db = db;
                        self.editor = None;
                        self.catalogue = Default::default();
                        self.settings.export = None;
                        self.reload_activities();
                        self.reload_week();
                        self.settings.backup_status = "Копия восстановлена.".into();
                    }
                    Err(err) => self.fail(err),
                }
            } else {
                self.settings.copies.remove(i);
                self.settings.backup_status = "Копия удалена.".into();
            }
        }
    }

    fn import_ui(&mut self, ui: &mut Ui, active: egui::Rect) {
        let state = &mut self.settings;
        theme::page_panel(ui, active, |ui| {
            ui.label(theme::label("Расписание УлГТУ", 26.));
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(theme::label("Группа", 14.));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.group)
                            .desired_width(146.)
                            .hint_text("Например, ПИбд-22"),
                    );
                });
                ui.vertical(|ui| {
                    ui.label(theme::label("Подгруппа", 14.));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.subgroup)
                            .desired_width(105.)
                            .hint_text("Все"),
                    );
                });
            });
            ui.horizontal_wrapped(|ui| {
                if theme::button(ui,"Сохранить параметры",theme::PAPER).clicked() {
                    state.import_status=if state.group.trim().is_empty() {"Укажите группу.".into()} else {"Параметры сохранены для текущего сеанса.".into()};
                }
                if theme::button(ui,"Импортировать сейчас",theme::SIDE).clicked() {
                    state.import_status=if state.group.trim().is_empty() {"Укажите группу.".into()} else {format!("Демо · проверены параметры группы {}. Для загрузки нужен адаптер УлГТУ.",state.group.trim())};
                }
            });
            if !state.import_status.is_empty() {
                ui.label(&state.import_status);
            }
        });
        theme::panel(ui, theme::PAPER, |ui| {
            state.import_schedule.ui(ui);
            ui.label("Последняя успешная загрузка · —");
        });
    }
}
