use crate::{
    domain::{self, Activity, Stats, DAY},
    theme, App,
};
use chrono::{Datelike, NaiveDate, TimeDelta};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Catalogue {
    tab: usize,
    editor: Option<ActivityEditor>,
    expanded: BTreeSet<i64>,
    range: Period,
    cached: Option<(i64, i64, [Stats; 2])>,
    selected: Option<i64>,
    mode: usize,
    pair: Option<i64>,
}

struct ActivityEditor {
    draft: Activity,
    search: String,
}

impl Catalogue {
    pub fn invalidate(&mut self) {
        self.cached = None;
    }
}

#[derive(Default)]
pub struct Period {
    start: String,
    end: String,
}
impl Period {
    pub fn ui(&mut self, ui: &mut Ui, week: NaiveDate) {
        if self.start.is_empty() && self.end.is_empty() {
            self.set(week, crate::week_end(week));
        }
        ui.label(theme::label("Период", 14.));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                theme::centered_field(&mut self.start, 108., "ДД.ММ.ГГГГ")
                    .font(egui::TextStyle::Monospace),
            );
            ui.label("—");
            ui.add(
                theme::centered_field(&mut self.end, 108., "ДД.ММ.ГГГГ")
                    .font(egui::TextStyle::Monospace),
            );
            if theme::button(ui, "Неделя", theme::SIDE).clicked() {
                self.set(week, crate::week_end(week));
            }
            if theme::button(ui, "Месяц", theme::PAPER).clicked() {
                let first = week.with_day(1).unwrap();
                let last = (first + TimeDelta::days(32)).with_day(1).unwrap() - TimeDelta::days(1);
                self.set(first, last);
            }
        });
    }
    fn set(&mut self, first: NaiveDate, last: NaiveDate) {
        self.start = first.format("%d.%m.%Y").to_string();
        self.end = last.format("%d.%m.%Y").to_string();
    }
    pub fn bounds(&self) -> Option<(i64, i64)> {
        let parse = |s: &str| NaiveDate::parse_from_str(s.trim(), "%d.%m.%Y").ok();
        let (a, b) = (parse(&self.start)?, parse(&self.end)?);
        (b >= a).then(|| (domain::at(a, 0), domain::at(b, DAY)))
    }
}

impl App {
    pub fn activities_ui(&mut self, ui: &mut Ui) {
        let active = theme::tabs(ui, &["Управление", "Статистика"], &mut self.catalogue.tab);
        let tab = self.catalogue.tab;
        egui::ScrollArea::vertical()
            .id_salt(("activity-pages", tab))
            .show(ui, |ui| {
                if tab == 0 {
                    self.manage_ui(ui, active);
                } else {
                    self.stats_ui(ui, active);
                }
            });
    }

    fn manage_ui(&mut self, ui: &mut Ui, active: egui::Rect) {
        if let Some(mut editor) = self.catalogue.editor.take() {
            let mut save = false;
            let mut cancel = false;
            theme::page_panel(ui, active, |ui| {
                ui.label(theme::label(
                    if editor.draft.id == 0 {
                        "Новая активность"
                    } else {
                        "Редактирование активности"
                    },
                    26.,
                ));
                let a = &mut editor.draft;
                ui.label(theme::label("Название", 14.));
                ui.add(
                    egui::TextEdit::singleline(&mut a.name)
                        .desired_width(290.)
                        .hint_text("Например, чтение"),
                );
                ui.label(theme::label("Родительская группа", 14.));
                let name = a
                    .parent
                    .and_then(|id| self.activities.iter().find(|other| other.id == id))
                    .map_or("Без группы", |other| &other.name);
                let choices: Vec<_> = self
                    .activities
                    .iter()
                    .filter(|other| {
                        !other.archived
                            && !domain::contains_activity(&self.activities, other.id, a.id)
                    })
                    .collect();
                theme::select(
                    ui,
                    "group",
                    220.,
                    name,
                    &mut a.parent,
                    std::iter::once((None, "Без группы")).chain(
                        choices
                            .into_iter()
                            .map(|other| (Some(other.id), other.name.as_str())),
                    ),
                );
                ui.label(theme::label("Цвет карточки", 14.));
                ui.horizontal_wrapped(|ui| {
                    if theme::button(
                        ui,
                        "Авто",
                        if a.swatch.is_none() {
                            theme::SIDE
                        } else {
                            theme::PAPER
                        },
                    )
                    .clicked()
                    {
                        a.swatch = None;
                    }
                    for (i, &(name, fill, edge)) in theme::PALETTE.iter().enumerate() {
                        let (r, response) = ui.allocate_exact_size(vec2(27., 26.), Sense::click());
                        theme::pixel(
                            ui.painter(),
                            r,
                            fill,
                            if a.swatch == Some(i) || response.hovered() {
                                theme::INK
                            } else {
                                edge
                            },
                            3.,
                        );
                        if a.swatch == Some(i) {
                            theme::bit_icon(
                                ui.painter(),
                                r.center() - vec2(6., 6.),
                                theme::CHECK,
                                1.5,
                                theme::INK,
                            );
                        }
                        if response.on_hover_text(name).clicked() {
                            a.swatch = Some(i);
                        }
                    }
                });
                ui.label(theme::label("Иконка", 14.));
                ui.add(
                    egui::TextEdit::singleline(&mut editor.search)
                        .desired_width(290.)
                        .hint_text("Поиск по названию"),
                );
                let search = editor.search.trim().to_lowercase();
                ui.horizontal_wrapped(|ui| {
                    for (i, &(name, icon)) in theme::ICONS
                        .iter()
                        .enumerate()
                        .filter(|(_, entry)| entry.0.to_lowercase().contains(&search))
                    {
                        let (r, response) = ui.allocate_exact_size(vec2(35., 35.), Sense::click());
                        theme::pixel(
                            ui.painter(),
                            r,
                            if i == a.icon || response.hovered() {
                                theme::SIDE
                            } else {
                                theme::PAPER
                            },
                            theme::EDGE,
                            3.,
                        );
                        theme::bit_icon(
                            ui.painter(),
                            r.center() - vec2(8., 8.),
                            icon,
                            2.,
                            theme::INK,
                        );
                        if response.on_hover_text(name).clicked() {
                            a.icon = i;
                        }
                    }
                });
                if a.id != 0 {
                    theme::checkbox(ui, &mut a.archived, "В архиве");
                }
                ui.horizontal(|ui| {
                    save = theme::button(ui, "Сохранить", theme::SIDE).clicked();
                    cancel = theme::button(ui, "Отмена", theme::PAPER).clicked();
                });
            });
            if cancel {
                self.error = None;
                return;
            }
            if save {
                if editor.draft.name.trim().is_empty() {
                    self.fail("Введите название активности.");
                } else {
                    match self.db.save_activity(&editor.draft) {
                        Ok(()) => {
                            let mut parent = editor.draft.parent;
                            while let Some(id) = parent {
                                self.catalogue.expanded.insert(id);
                                parent = self
                                    .activities
                                    .iter()
                                    .find(|a| a.id == id)
                                    .and_then(|a| a.parent);
                            }
                            self.error = None;
                            self.reload_activities();
                            return;
                        }
                        Err(err) => self.fail(err),
                    }
                }
            }
            self.catalogue.editor = Some(editor);
            return;
        }
        theme::page_panel(ui, active, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::label("Ваши активности", 26.));
                ui.add_space(12.);
                if theme::button(ui, "+ Новая активность", theme::SIDE).clicked() {
                    self.catalogue.editor = Some(new_activity(None));
                }
            });
            ui.add_space(5.);
            activity_tree(
                ui,
                &self.activities,
                None,
                0,
                &mut self.catalogue.expanded,
                &mut self.catalogue.editor,
            );
        });
    }

    fn stats_ui(&mut self, ui: &mut Ui, active: egui::Rect) {
        let state = &mut self.catalogue;
        let mut bounds = None;
        theme::page_panel(ui, active, |ui| {
            ui.label(theme::label("Статистика времени", 26.));
            state.range.ui(ui, self.week);
            bounds = state.range.bounds();
        });
        let Some((from, to)) = bounds else {
            ui.label("Проверьте даты и порядок границ периода.");
            return;
        };
        if !state
            .cached
            .as_ref()
            .is_some_and(|(a, b, _)| (*a, *b) == (from, to))
        {
            match self.db.events(from, to) {
                Ok(events) => {
                    state.cached = Some((
                        from,
                        to,
                        [
                            domain::stats(&events, &self.activities, from, to, false),
                            domain::stats(&events, &self.activities, from, to, true),
                        ],
                    ))
                }
                Err(err) => {
                    self.fail(err);
                    return;
                }
            }
        }
        let (_, _, [plan, fact]) = state.cached.as_ref().unwrap();
        ui.columns(3, |cols| {
            for (col, (name, value, fill)) in cols.iter_mut().zip([
                ("План · занято", plan.busy, theme::SIDE),
                ("Факт · занято", fact.busy, theme::ROSE),
                ("Разница", fact.busy - plan.busy, theme::PAPER),
            ]) {
                theme::panel(col, fill, |ui| {
                    ui.label(egui::RichText::new(name).size(13.).color(theme::INK));
                    ui.label(theme::label(domain::duration(value), 23.));
                });
            }
        });
        let visible: Vec<_> = self
            .activities
            .iter()
            .filter(|a| {
                !a.archived || plan.totals.contains_key(&a.id) || fact.totals.contains_key(&a.id)
            })
            .collect();
        if !visible.iter().any(|a| Some(a.id) == state.selected) {
            state.selected = visible.first().map(|a| a.id);
            state.pair = None;
        }
        let cols = (ui.available_width() / 205.).floor().clamp(2., 4.) as usize;
        for chunk in visible.chunks(cols) {
            ui.columns(cols, |columns| {
                for (col, a) in columns.iter_mut().zip(chunk) {
                    let p = total(plan, a.id);
                    let f = total(fact, a.id);
                    if summary_tile(col, a, p, f, state.selected == Some(a.id)).clicked() {
                        state.selected = Some(a.id);
                        state.pair = None;
                    }
                }
            });
        }
        if let Some(a) = visible.into_iter().find(|a| Some(a.id) == state.selected) {
            let mode = if state.mode == 0 { plan } else { fact };
            let value = total(mode, a.id);
            theme::panel(ui, theme::PAPER, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::label(format!("Подробности · {}", a.name), 21.));
                    for (i, name) in ["План", "Факт"].into_iter().enumerate() {
                        if theme::button(
                            ui,
                            name,
                            if state.mode == i {
                                if i == 0 {
                                    theme::SIDE
                                } else {
                                    theme::ROSE
                                }
                            } else {
                                theme::PAPER
                            },
                        )
                        .clicked()
                        {
                            state.mode = i;
                        }
                    }
                });
                ui.columns(2, |parts| {
                    parts[0].label(theme::label("Доля в занятом времени", 14.));
                    let sum = mode.busy.max(1);
                    ring(
                        &mut parts[0],
                        value as f32 / sum as f32,
                        if state.mode == 0 {
                            theme::PLAN
                        } else {
                            theme::FACT
                        },
                    );
                    parts[0].label(format!(
                        "{} из {}",
                        domain::duration(value),
                        domain::duration(mode.busy)
                    ));
                    parts[1].label(theme::label("План и факт по дням", 14.));
                    bars(
                        &mut parts[1],
                        plan.days.get(&a.id).copied().unwrap_or_default(),
                        fact.days.get(&a.id).copied().unwrap_or_default(),
                    );
                });
            });
        }
        let mode = if state.mode == 0 { plan } else { fact };
        theme::panel(ui, theme::PAPER, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::label("Совмещение", 22.));
                for (i, name) in ["План", "Факт"].into_iter().enumerate() {
                    if theme::button(
                        ui,
                        name,
                        if state.mode == i {
                            theme::ROSE
                        } else {
                            theme::PAPER
                        },
                    )
                    .clicked()
                    {
                        state.mode = i;
                    }
                }
            });
            let text = if mode.overlap == 0 {
                "В этом периоде нет пересечений".into()
            } else {
                format!("{} одновременно", domain::duration(mode.overlap))
            };
            let caption = ui
                .painter()
                .layout_no_wrap(text, theme::bold(14.), theme::INK);
            let (badge, _) =
                ui.allocate_exact_size(vec2(caption.size().x + 24., 31.), Sense::hover());
            theme::pixel(ui.painter(), badge.shrink(1.), theme::ROSE, theme::FACT, 3.);
            ui.painter().add(theme::text_shape(
                badge.center(),
                Align2::CENTER_CENTER,
                caption,
            ));
            let fraction = mode.overlap as f32 / mode.busy.max(1) as f32;
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.), Sense::hover());
            ui.painter().rect_filled(bar, 0., theme::SOFT_EDGE);
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())),
                0.,
                theme::FACT,
            );
            if let Some(id) = state.selected {
                let name = |id| {
                    self.activities
                        .iter()
                        .find(|a| a.id == id)
                        .map_or("", |a| a.name.as_str())
                };
                let caption = state.pair.map_or("Все сочетания", name);
                let choices = self.activities.iter().filter(|a| !a.archived && a.id != id);
                theme::select(
                    ui,
                    "overlap-filter",
                    190.,
                    caption,
                    &mut state.pair,
                    std::iter::once((None, "Все сочетания"))
                        .chain(choices.map(|a| (Some(a.id), a.name.as_str()))),
                );
                let mut pairs: Vec<_> = mode
                    .pairs
                    .iter()
                    .filter(|((a, b), _)| match state.pair {
                        Some(other) => *a == id.min(other) && *b == id.max(other),
                        None => true,
                    })
                    .collect();
                pairs.sort_by_key(|(_, minutes)| std::cmp::Reverse(**minutes));
                if pairs.is_empty() && state.pair.is_some() {
                    ui.label("У этой пары нет пересечений.");
                }
                for (&(a, b), &minutes) in pairs {
                    ui.label(format!(
                        "{} + {}  ·  {}",
                        name(a),
                        name(b),
                        domain::duration(minutes)
                    ));
                }
            }
        });
    }
}

fn new_activity(parent: Option<i64>) -> ActivityEditor {
    ActivityEditor {
        draft: Activity {
            id: 0,
            name: String::new(),
            icon: 19,
            swatch: None,
            parent,
            archived: false,
        },
        search: String::new(),
    }
}

fn activity_tree(
    ui: &mut Ui,
    activities: &[Activity],
    parent: Option<i64>,
    depth: usize,
    expanded: &mut BTreeSet<i64>,
    editor: &mut Option<ActivityEditor>,
) {
    const ARROW_RIGHT: [u8; 8] = [0, 0x20, 0x30, 0x38, 0x38, 0x30, 0x20, 0];
    const ARROW_DOWN: [u8; 8] = [0, 0, 0x7e, 0x7e, 0x3c, 0x18, 0, 0];
    for a in activities.iter().filter(|a| a.parent == parent) {
        let has_children = activities.iter().any(|child| child.parent == Some(a.id));
        ui.push_id(a.id, |ui| {
            ui.horizontal(|ui| {
                if depth != 0 {
                    ui.add_space((depth as f32 * 21.).min(ui.available_width() / 3.));
                }
                let full = ui.available_width();
                let (r, response) =
                    ui.allocate_exact_size(vec2((full - 43.).max(80.), 42.), Sense::hover());
                let end_disclosure = pos2(r.left() + 32., r.bottom());
                let title_area = Rect::from_min_max(pos2(end_disclosure.x, r.top()), r.max);
                let response = ui.interact(
                    if has_children { title_area } else { r },
                    response.id.with("edit"),
                    Sense::click(),
                );
                let (fill, edge) = theme::swatch(a.id, a.swatch);
                theme::pixel(
                    ui.painter(),
                    r,
                    if response.hovered() {
                        theme::GROUND
                    } else {
                        theme::PAPER
                    },
                    theme::EDGE,
                    3.,
                );
                if has_children {
                    let button = Rect::from_min_max(
                        pos2(r.left() + 3., r.top() + 3.),
                        end_disclosure - vec2(1., 3.),
                    );
                    let disclosure =
                        ui.interact(button, response.id.with("disclosure"), Sense::click());
                    if disclosure.clicked() && !expanded.remove(&a.id) {
                        expanded.insert(a.id);
                    }
                    let open = expanded.contains(&a.id);
                    if disclosure.hovered() || disclosure.has_focus() {
                        theme::pixel(ui.painter(), button, theme::SIDE, theme::EDGE, 2.);
                    }
                    theme::bit_icon(
                        ui.painter(),
                        button.center() - vec2(8., 8.),
                        if open { ARROW_DOWN } else { ARROW_RIGHT },
                        2.,
                        theme::INK,
                    );
                    let caption = if open {
                        "Свернуть подактивности"
                    } else {
                        "Раскрыть подактивности"
                    };
                    disclosure.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, caption)
                    });
                    disclosure.on_hover_text(caption);
                }
                let icon_center = if depth > 0 && !has_children { 22. } else { 48. };
                let sq =
                    Rect::from_center_size(r.left_center() + vec2(icon_center, 0.), vec2(26., 26.));
                theme::pixel(ui.painter(), sq, fill, edge, 2.);
                theme::bit_icon(
                    ui.painter(),
                    sq.center() - vec2(8., 8.),
                    theme::ICONS[a.icon].1,
                    2.,
                    theme::INK,
                );
                let clip = ui
                    .painter()
                    .with_clip_rect(r.shrink(2.).intersect(ui.clip_rect()));
                let text = if a.archived {
                    format!("{} · в архиве", a.name)
                } else {
                    a.name.clone()
                };
                let caption = theme::fitted_text(&clip, r.width() - 128., &text, theme::bold(15.));
                clip.add(theme::text_shape(
                    r.center() + vec2(9., 0.),
                    Align2::CENTER_CENTER,
                    caption,
                ));
                if response.on_hover_text("Редактировать активность").clicked()
                {
                    *editor = Some(ActivityEditor {
                        draft: a.clone(),
                        search: String::new(),
                    });
                }
                if !a.archived
                    && theme::button(ui, "+", theme::PAPER)
                        .on_hover_text("Добавить в группу")
                        .clicked()
                {
                    *editor = Some(new_activity(Some(a.id)));
                }
            });
        });
        if expanded.contains(&a.id) && has_children {
            activity_tree(ui, activities, Some(a.id), depth + 1, expanded, editor);
        }
    }
}

fn total(stats: &Stats, id: i64) -> i64 {
    stats.totals.get(&id).copied().unwrap_or(0)
}

fn summary_tile(ui: &mut Ui, a: &Activity, p: i64, f: i64, active: bool) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 79.), Sense::click());
    let (fill, edge) = theme::swatch(a.id, a.swatch);
    theme::pixel(
        ui.painter(),
        r,
        if active || response.hovered() {
            fill
        } else {
            theme::PAPER
        },
        if active { edge } else { theme::EDGE },
        4.,
    );
    let painter = ui
        .painter()
        .with_clip_rect(r.shrink(6.).intersect(ui.clip_rect()));
    let center = r.center();
    let title = theme::fitted_text(&painter, r.width() - 45., &a.name, theme::bold(15.));
    let left = center.x - (18. + title.mesh_bounds.width().max(0.)) / 2.;
    theme::bit_icon(
        &painter,
        pos2(left, r.top() + 12.),
        theme::ICONS[a.icon].1,
        1.5,
        theme::INK,
    );
    painter.add(theme::text_shape(
        pos2(left + 18., r.top() + 18.),
        Align2::LEFT_CENTER,
        title,
    ));
    for (dy, text) in [
        (
            40.,
            format!(
                "План {} · Факт {}",
                domain::duration(p),
                domain::duration(f)
            ),
        ),
        (61., format!("Разница {}", domain::duration(f - p))),
    ] {
        let caption =
            theme::fitted_text(&painter, r.width() - 14., &text, FontId::proportional(12.));
        painter.add(theme::text_shape(
            pos2(center.x, r.top() + dy),
            Align2::CENTER_CENTER,
            caption,
        ));
    }
    response
}

fn ring(ui: &mut Ui, portion: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(96., 90.), Sense::hover());
    let painter = ui.painter();
    for y in -10..=10 {
        for x in -10..=10 {
            let radius = x * x + y * y;
            if !(59..=105).contains(&radius) {
                continue;
            }
            let angle = (x as f32)
                .atan2(-(y as f32))
                .rem_euclid(std::f32::consts::TAU);
            let shade = if angle < portion * std::f32::consts::TAU {
                color
            } else {
                theme::SOFT_EDGE
            };
            painter.rect_filled(
                Rect::from_center_size(
                    r.center().round() + vec2(x as f32 * 4., y as f32 * 4.),
                    vec2(4., 4.),
                ),
                0.,
                shade,
            );
        }
    }
    painter.text(
        r.center(),
        Align2::CENTER_CENTER,
        format!("{:.0}%", portion * 100.),
        theme::bold(17.),
        theme::INK,
    );
}

fn bars(ui: &mut Ui, p: [i64; 7], f: [i64; 7]) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 110.), Sense::hover());
    let w = r.width() / 7.;
    let base = r.bottom() - 24.;
    let max = p.into_iter().chain(f).max().unwrap_or(0).max(1) as f32;
    ui.painter()
        .hline(r.x_range(), base, Stroke::new(1_f32, theme::EDGE));
    for i in 0..7 {
        let x = r.left() + w * (i as f32 + 0.5);
        let bar = (w * 0.25).min(16.);
        for (k, value, color) in [(0, p[i], theme::PLAN), (1, f[i], theme::FACT)] {
            let h = value as f32 / max * 78.;
            let x1 = x + if k == 0 { -bar - 1. } else { 1. };
            let rect = Rect::from_min_max(pos2(x1, base - h), pos2(x1 + bar, base));
            ui.painter().rect_filled(rect, 0., color);
            ui.interact(rect, ui.id().with((i, k)), Sense::hover())
                .on_hover_text(domain::duration(value));
        }
        ui.painter().text(
            pos2(x, base + 12.),
            Align2::CENTER_CENTER,
            domain::SHORT_DAYS[i],
            FontId::monospace(12.),
            theme::INK,
        );
    }
}
