use crate::{
    domain::{self, Activity, Event, DAY},
    theme, App,
};
use chrono::TimeDelta;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, PointerButton, Rect, Sense, Stroke, Ui,
};

const NOW: Color32 = Color32::from_rgb(250, 232, 241);
const EVEN: Color32 = Color32::from_rgb(245, 251, 252);
const WEEKEND: Color32 = Color32::from_rgb(250, 246, 250);
const TIME_BG: Color32 = Color32::from_rgb(228, 242, 245);

#[derive(Default)]
pub struct Calendar {
    pub tab: usize,
    viewport: Viewport,
    vertical: f32,
    drag: Option<Drag>,
    landing: Option<(i64, f64)>,
}

struct Drag {
    event: Event,
    grab: i64,
}

struct Viewport {
    scale: f32,
    offset: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            scale: 1.,
            offset: 0.,
        }
    }
}

impl Viewport {
    fn span(&self) -> f32 {
        DAY as f32 / self.scale
    }
    fn clamp(&mut self) {
        self.offset = self.offset.clamp(0., DAY as f32 - self.span());
    }
    fn zoom(&mut self, multiplier: f32, fraction_from_right: f32) {
        let minute = self.offset + self.span() * fraction_from_right;
        self.scale = (self.scale * multiplier).clamp(1., 8.);
        self.offset = minute - self.span() * fraction_from_right;
        self.clamp();
    }
    fn minute(&self, x: f32, track: Rect) -> f32 {
        self.offset + ((track.right() - x) / track.width()).clamp(0., 1.) * self.span()
    }
    fn x(&self, minute: f32, track: Rect) -> f32 {
        track.right() - track.width() * (minute - self.offset) / self.span()
    }
}

fn lanes(events: &[Event], from: i64, to: i64) -> (Vec<(&Event, usize)>, usize) {
    let mut ends = Vec::new();
    let mut items = Vec::new();
    for event in events.iter().filter(|e| e.start < to && e.end > from) {
        let lane = ends
            .iter()
            .position(|end| *end <= event.start)
            .unwrap_or(ends.len());
        if lane == ends.len() {
            ends.push(event.end);
        } else {
            ends[lane] = event.end;
        }
        items.push((event, lane));
    }
    (items, ends.len().max(1))
}

fn legend(ui: &mut Ui, activities: &[Activity]) {
    for a in activities.iter().filter(|a| !a.archived).take(5) {
        let (fill, edge) = theme::swatch(a.id, a.swatch);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            theme::pixel(ui.painter(), r, fill, edge, 1.5);
            ui.label(egui::RichText::new(&a.name).size(12.).color(theme::MUTED));
        });
    }
}

impl App {
    pub fn calendar_ui(&mut self, ui: &mut Ui) {
        let before = self.calendar.tab;
        theme::tabs(ui, &["Запланировано", "Сделано"], &mut self.calendar.tab);
        if before != self.calendar.tab {
            self.reload_week();
        }
        ui.add_space(-8.);
        theme::panel(ui, theme::PAPER, |ui| {
            let previous = self.week;
            let now = domain::today();
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::label(domain::week_label(self.week), 24.));
                ui.add_space(7.);
                if theme::button(ui, "‹", theme::PAPER)
                    .on_hover_text("Предыдущая неделя")
                    .clicked()
                {
                    self.week -= TimeDelta::weeks(1);
                }
                if theme::button(ui, "Сегодня", theme::SIDE).clicked() {
                    self.week = domain::monday(now);
                    self.calendar.viewport = Viewport::default();
                    self.calendar.vertical = 0.;
                }
                if theme::button(ui, "›", theme::PAPER)
                    .on_hover_text("Следующая неделя")
                    .clicked()
                {
                    self.week += TimeDelta::weeks(1);
                }
                ui.add_space(6.);
                let zoom = &mut self.calendar.viewport;
                if theme::button(ui, "−", theme::PAPER)
                    .on_hover_text("Отдалить")
                    .clicked()
                {
                    zoom.zoom(0.75, 0.5);
                }
                let scale = if zoom.scale == 1. {
                    "1×".into()
                } else {
                    format!("{:.1}×", zoom.scale).replace('.', ",")
                };
                if theme::button(ui, &scale, theme::PAPER)
                    .on_hover_text("Вид на все сутки")
                    .clicked()
                {
                    *zoom = Viewport::default();
                }
                if theme::button(ui, "+", theme::PAPER)
                    .on_hover_text("Приблизить")
                    .clicked()
                {
                    zoom.zoom(1.35, 0.5);
                }
                ui.add_space(4.);
                let new = if self.calendar.tab == 0 {
                    "+ Событие"
                } else {
                    "+ Записать факт"
                };
                if theme::button(
                    ui,
                    new,
                    if self.calendar.tab == 0 {
                        theme::SIDE
                    } else {
                        theme::ROSE
                    },
                )
                .clicked()
                {
                    let day = if previous == domain::monday(now) {
                        now
                    } else {
                        previous
                    };
                    self.open_event(None, domain::at(day, 9 * 60));
                }
            });
            if self.week != previous {
                self.reload_week();
            }
            ui.horizontal_wrapped(|ui| {
                legend(ui, &self.activities);
                if self.calendar.tab == 1 {
                    ui.label(
                        egui::RichText::new("·   ? По плану     ✓ Подтверждено")
                            .size(12.)
                            .color(theme::MUTED),
                    );
                }
            });
            let height = (ui.available_height() - 22.).max(154.);
            self.grid(ui, height);
            ui.label(egui::RichText::new("Колесо — масштаб  ·  Shift + колесо или средняя кнопка — перемещение  ·  Alt + колесо — дорожки").size(12.).color(theme::MUTED));
        });
    }

    fn grid(&mut self, ui: &mut Ui, height: f32) {
        let fact = self.calendar.tab == 1;
        let (frame, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let date_width = if frame.width() >= 760. { 124. } else { 78. };
        let left = frame.left() + date_width + 18.;
        let right = frame.right() - 25.;
        let time_top = frame.top() + 32.;
        let track = Rect::from_min_max(
            pos2(left, frame.top()),
            pos2(right.max(left + 2.), frame.bottom()),
        );
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let zoom = &mut self.calendar.viewport;
        if let Some(p) = pointer.filter(|p| track.contains(*p)) {
            let (scroll, shift, alt, gesture) = ui.input(|i| {
                (
                    i.raw_scroll_delta,
                    i.modifiers.shift,
                    i.modifiers.alt,
                    i.zoom_delta(),
                )
            });
            if alt {
                self.calendar.vertical -= scroll.y;
            } else if shift || scroll.x.abs() > scroll.y.abs() {
                let movement = if scroll.x != 0. { scroll.x } else { scroll.y };
                zoom.offset += movement * zoom.span() / track.width();
            } else if scroll.y != 0. || gesture != 1. {
                // egui already interprets Ctrl + wheel as a zoom gesture.
                let by = if gesture != 1. {
                    gesture
                } else {
                    (scroll.y * 0.008).exp()
                };
                zoom.zoom(by, (track.right() - p.x) / track.width());
            }
        }
        let pan = ui.input(|i| {
            if i.pointer.middle_down()
                && i.pointer.press_origin().is_some_and(|p| track.contains(p))
            {
                i.pointer.delta().x
            } else {
                0.
            }
        });
        if pan != 0. {
            zoom.offset += pan * zoom.span() / track.width();
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        zoom.clamp();

        let painter = ui.painter_at(frame);
        theme::pixel(&painter, frame, theme::PAPER, theme::EDGE, 4.);
        painter.rect_filled(
            Rect::from_min_max(frame.min + vec2(2., 5.), pos2(frame.right() - 2., time_top)),
            0.,
            TIME_BG,
        );
        painter.text(
            pos2(frame.left() + 11., frame.top() + 16.),
            Align2::LEFT_CENTER,
            "День",
            theme::bold(13.),
            theme::MUTED,
        );

        let pixels_per_hour = track.width() * 60. / zoom.span();
        let increment = [15, 30, 60, 120, 180, 240, 360, 480]
            .into_iter()
            .find(|m| pixels_per_hour * *m as f32 / 60. >= 50.)
            .unwrap_or(720);
        let ticks: Vec<_> = (0..=DAY)
            .step_by(increment)
            .filter_map(|m| {
                let x = zoom.x(m as f32, track);
                (x >= left - 0.01 && x <= right + 0.01).then_some((m, x))
            })
            .collect();
        for &(m, x) in &ticks {
            painter.text(
                pos2(x, frame.top() + 16.),
                Align2::CENTER_CENTER,
                domain::clock(m),
                FontId::monospace(12.),
                theme::INK,
            );
        }

        let now = ui.input(|i| i.time);
        if self.calendar.landing.is_some_and(|(_, t)| now - t >= 0.22) {
            self.calendar.landing = None;
        }
        let base_height = ((frame.bottom() - time_top - 3.) / 7.).max(17.);
        let today = domain::today();
        let mut open = None;
        let mut destination = None;
        let body = Rect::from_min_max(
            pos2(frame.left() + 2., time_top),
            pos2(frame.right() - 2., frame.bottom() - 2.),
        );
        let rows: Vec<_> = (0..7)
            .map(|i| {
                let date = self.week + TimeDelta::days(i as i64);
                let start = domain::at(date, 0);
                let (cards, count) = lanes(&self.week_events, start, start + DAY);
                (
                    date,
                    start,
                    cards,
                    count,
                    base_height.max(8. + count as f32 * 15.),
                )
            })
            .collect();
        let total: f32 = rows.iter().map(|row| row.4).sum();
        self.calendar.vertical = self
            .calendar
            .vertical
            .clamp(0., (total - body.height()).max(0.));
        let mut y = body.top() - self.calendar.vertical;
        {
            let mut cells =
                ui.new_child(egui::UiBuilder::new().id_salt("grid-body").max_rect(body));
            cells.set_clip_rect(ui.clip_rect().intersect(body));
            let ui = &mut cells;
            for (i, (date, start, cards, count, row_height)) in rows.into_iter().enumerate() {
                let row = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), row_height));
                y += row_height;
                if !row.intersects(body) {
                    continue;
                }
                let time_row = Rect::from_min_max(pos2(left, row.top()), pos2(right, row.bottom()));
                let row_color = if date == today {
                    NOW
                } else if i >= 5 {
                    WEEKEND
                } else if i % 2 == 0 {
                    EVEN
                } else {
                    theme::PAPER
                };
                ui.painter().rect_filled(row, 0., row_color);
                let row_id = ui.id().with(("day", i));
                let cell = ui.interact(time_row.intersect(body), row_id, Sense::click());
                let to_time = |x| start + (zoom.minute(x, track).floor() as i64).clamp(0, DAY - 1);
                if let Some(p) = cell.interact_pointer_pos().filter(|_| cell.clicked()) {
                    open = Some((None, to_time(p.x)));
                }
                let label = if date_width >= 100. {
                    domain::DAYS[i]
                } else {
                    domain::SHORT_DAYS[i]
                };
                let date_x = row.left() + 9.;
                let center = row.center().y;
                if row_height >= 34. {
                    ui.painter().text(
                        pos2(date_x, center - 6.),
                        Align2::LEFT_CENTER,
                        label,
                        theme::bold(13.),
                        theme::INK,
                    );
                    ui.painter().text(
                        pos2(date_x, center + 9.),
                        Align2::LEFT_CENTER,
                        date.format("%d.%m").to_string(),
                        FontId::monospace(12.),
                        theme::MUTED,
                    );
                } else {
                    ui.painter().text(
                        pos2(date_x, center),
                        Align2::LEFT_CENTER,
                        format!("{}  {}", domain::SHORT_DAYS[i], date.format("%d.%m")),
                        theme::bold(12.),
                        theme::INK,
                    );
                }
                if date == today {
                    ui.painter().vline(
                        row.left() + 2.,
                        row.y_range().shrink(4.),
                        Stroke::new(3_f32, theme::FACT),
                    );
                }
                ui.painter()
                    .vline(left - 12., row.y_range(), (1., theme::SOFT_EDGE));
                for &(_, x) in &ticks {
                    ui.painter().vline(x, row.y_range(), (1., theme::SOFT_EDGE));
                }
                ui.painter()
                    .hline(row.x_range(), row.bottom() - 0.5, (1., theme::SOFT_EDGE));

                let lane_height = ((row.height() - 5.) / count as f32).clamp(14., 39.);
                for (event, lane) in cards {
                    let x1 = zoom.x((event.end - start).min(DAY) as f32, track);
                    let x2 = zoom.x((event.start - start).max(0) as f32, track);
                    if x2 <= left || x1 >= right {
                        continue;
                    }
                    let y = row.center().y - count as f32 * lane_height / 2.
                        + lane as f32 * lane_height
                        + 1.;
                    let card = Rect::from_min_max(
                        pos2(x1.max(left), y),
                        pos2(
                            x2.min(right).max(x1.max(left) + 2.).min(right),
                            y + lane_height - 2.,
                        ),
                    );
                    let visible = card.intersect(body);
                    if !visible.is_positive() {
                        continue;
                    }
                    let response =
                        ui.interact(visible, row_id.with(event.id), Sense::click_and_drag());
                    let Some(a) = self.activities.iter().find(|a| a.id == event.activity) else {
                        continue;
                    };
                    let lifted = self
                        .calendar
                        .landing
                        .filter(|(id, _)| *id == event.id)
                        .map_or(0., |(_, t)| (4. * (1. - (now - t) / 0.22)) as f32);
                    if lifted > 0. {
                        ui.ctx().request_repaint();
                    }
                    event_card(
                        &ui.painter()
                            .with_clip_rect(time_row.intersect(ui.clip_rect())),
                        card.translate(vec2(0., -lifted)),
                        a,
                        event,
                        fact,
                        response.hovered(),
                    );
                    if response.clicked() {
                        open = Some((Some(event.clone()), event.start));
                    }
                    if response.drag_started_by(PointerButton::Primary) {
                        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                            self.calendar.drag = Some(Drag {
                                event: event.clone(),
                                grab: to_time(p.x) - event.start,
                            });
                        }
                    }
                    let status = if event.fact {
                        "Подтверждено"
                    } else if fact {
                        "По плану · ждёт подтверждения"
                    } else {
                        "Запланировано"
                    };
                    response.on_hover_text(format!(
                        "{} · {} — {}\n{}{}",
                        a.name,
                        domain::time_at(event.start),
                        domain::time_at(event.end),
                        status,
                        if event.note.is_empty() {
                            String::new()
                        } else {
                            format!("\n{}", event.note)
                        }
                    ));
                }
                if let Some(drag) = self.calendar.drag.as_ref() {
                    if let Some(p) = ui
                        .input(|i| i.pointer.interact_pos())
                        .filter(|p| time_row.contains(*p) && body.contains(*p))
                    {
                        let new = to_time(p.x) - drag.grab;
                        let end = new + drag.event.end - drag.event.start;
                        destination = Some(new);
                        let x1 = zoom.x((end - start) as f32, track).clamp(left, right);
                        let x2 = zoom.x((new - start) as f32, track).clamp(left, right);
                        let preview = Rect::from_min_max(
                            pos2(x1, row.bottom() - 8.),
                            pos2(x2, row.bottom() - 3.),
                        );
                        ui.painter().rect_filled(preview, 0., theme::FACT);
                        let overlay = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::new("event-drag"),
                        ));
                        let title = format!("{} — {}", domain::time_at(new), domain::time_at(end));
                        let speed = ui.input(|i| i.pointer.velocity().x).clamp(-600., 600.) * 0.008;
                        let r = Rect::from_min_size(
                            pos2(
                                (p.x - 24. + speed).clamp(frame.left() + 2., frame.right() - 153.),
                                (p.y - 48.).max(frame.top() + 1.),
                            ),
                            vec2(148., 38.),
                        );
                        theme::pixel(
                            &overlay,
                            r.translate(vec2(3., 3.)),
                            theme::EDGE,
                            theme::EDGE,
                            3.,
                        );
                        if let Some(a) =
                            self.activities.iter().find(|a| a.id == drag.event.activity)
                        {
                            let (fill, edge) = theme::swatch(a.id, a.swatch);
                            theme::pixel(&overlay, r, fill, edge, 3.);
                            theme::bit_icon(
                                &overlay,
                                r.min + vec2(8., 7.),
                                theme::ICONS[a.icon].1,
                                1.,
                                theme::INK,
                            );
                            theme::line(
                                &overlay,
                                Rect::from_min_max(
                                    r.min + vec2(21., 3.),
                                    pos2(r.right() - 5., r.top() + 19.),
                                ),
                                &a.name,
                                theme::bold(12.),
                            );
                        }
                        overlay.text(
                            r.left_top() + vec2(21., 26.),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::monospace(12.),
                            theme::INK,
                        );
                    }
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked()) {
            self.calendar.drag = None;
        }
        if ui.input(|i| i.pointer.button_released(PointerButton::Primary)) {
            if let (Some(drag), Some(start)) = (self.calendar.drag.take(), destination) {
                if start != drag.event.start {
                    let mut record = drag.event;
                    record.end = start + record.end - record.start;
                    record.start = start;
                    if fact && !record.fact {
                        record.source = Some(record.id);
                        record.id = 0;
                        record.fact = true;
                    }
                    match self.db.save_event(&record, None) {
                        Ok(id) => {
                            self.calendar.landing = Some((id, now));
                            self.catalogue.invalidate();
                            self.reload_week();
                        }
                        Err(err) => self.fail(err),
                    }
                }
            }
        }
        if let Some((event, start)) = open {
            self.open_event(event, start);
        }
    }
}

fn event_card(
    painter: &egui::Painter,
    card: Rect,
    activity: &Activity,
    event: &Event,
    fact_tab: bool,
    hover: bool,
) {
    let (color, border) = theme::swatch(activity.id, activity.swatch);
    let pending = fact_tab && !event.fact;
    let fill = if pending {
        color.lerp_to_gamma(theme::PAPER, 0.62)
    } else if hover {
        color.lerp_to_gamma(theme::PAPER, 0.28)
    } else {
        color
    };
    let outline = if hover { theme::INK } else { border };
    theme::pixel(painter, card, fill, outline, 2.5);
    if card.width() >= 9. {
        let bar = if event.fact { theme::FACT } else { border };
        painter.rect_filled(
            Rect::from_min_max(
                card.left_top() + vec2(3., 4.),
                pos2(card.left() + 5., card.bottom() - 4.),
            ),
            0.,
            bar,
        );
    }
    if pending && card.width() >= 16. {
        for x in (card.left() as i32 + 6..card.right() as i32 - 4).step_by(6) {
            painter.hline(x as f32..=x as f32 + 3., card.bottom() - 2., (1., outline));
        }
    }
    let clip = painter.with_clip_rect(card.shrink(2.).intersect(painter.clip_rect()));
    if card.width() >= 22. {
        let center = card.left_center() + vec2(8., 0.);
        if fact_tab {
            clip.text(
                center,
                Align2::LEFT_CENTER,
                if pending { "?" } else { "✓" },
                FontId::proportional(13.),
                theme::INK,
            );
        } else {
            theme::bit_icon(
                &clip,
                center - vec2(0., 4.),
                theme::ICONS[activity.icon].1,
                1.,
                theme::INK,
            );
        }
        if card.width() >= 43. {
            let second_line = card.height() >= 32. && card.width() > 83.;
            let y = center.y + if second_line { -5. } else { 0. };
            theme::line(
                &clip,
                Rect::from_min_max(
                    pos2(center.x + 13., y - 8.),
                    pos2(card.right() - 4., y + 8.),
                ),
                &activity.name,
                theme::bold(12.),
            );
            if second_line {
                clip.text(
                    center + vec2(13., 9.),
                    Align2::LEFT_CENTER,
                    format!(
                        "{}–{}",
                        domain::time_at(event.start),
                        domain::time_at(event.end)
                    ),
                    FontId::monospace(10.),
                    theme::INK,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_keeps_minute_beneath_cursor_and_full_day_has_reversed_axis() {
        let mut view = Viewport::default();
        let track = Rect::from_min_max(pos2(100., 0.), pos2(700., 400.));
        assert_eq!(
            [0., 720., 1440.].map(|m| view.x(m, track)),
            [700., 400., 100.]
        );
        let x = 460.;
        let before = view.minute(x, track);
        view.zoom(3., (track.right() - x) / track.width());
        assert!((view.minute(x, track) - before).abs() < 0.001);
        view.zoom(0.01, 0.5);
        assert_eq!((view.scale, view.offset), (1., 0.));
    }
}
