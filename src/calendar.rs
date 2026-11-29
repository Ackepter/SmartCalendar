use crate::{
    domain::{self, Activity, Event, DAY},
    theme, App,
};
use chrono::{NaiveDate, TimeDelta};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui,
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
    landing: Option<Landing>,
}

struct Drag {
    event: Event,
    grab: i64,
    day: NaiveDate,
    origin: Rect,
    anchor: Pos2,
    began: f64,
    frame_time: f64,
    angle: f32,
    motion: f32,
}

struct Landing {
    id: i64,
    day: NaiveDate,
    began: f64,
    from: Rect,
    angle: f32,
}

const LIFT_TIME: f64 = 0.24;
const LAND_TIME: f64 = 0.32;

fn ease_out(fraction: f64) -> f32 {
    let t = fraction.clamp(0., 1.) as f32;
    1. - (1. - t).powi(3)
}

impl Drag {
    fn pose(&mut self, pointer: Pos2, speed: f32, now: f64) -> (Rect, f32, f32) {
        let phase = (now - self.began) / LIFT_TIME;
        let lift = ease_out(phase);
        let dt = (now - self.frame_time).clamp(0., 0.05) as f32;
        self.frame_time = now;
        let target = (speed / 700.).clamp(-1., 1.);
        let approach = 1. - (-dt * 11.).exp();
        self.motion += (target - self.motion) * approach;
        let rocking = (((now - self.began) * 19.).sin() as f32) * self.motion.abs() * 0.024;
        self.angle += (lift * (self.motion * 0.068 + rocking) - self.angle) * approach;
        let follow = pointer - self.anchor;
        let rect = self.origin.translate(follow - vec2(0., 14. * lift));
        (rect, self.angle, lift)
    }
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
    fn zoom(&mut self, multiplier: f32, fraction_from_left: f32) {
        let minute = self.offset + self.span() * fraction_from_left;
        self.scale = (self.scale * multiplier).clamp(1., 8.);
        self.offset = minute - self.span() * fraction_from_left;
        self.clamp();
    }
    fn minute(&self, x: f32, track: Rect) -> f32 {
        self.offset + ((x - track.left()) / track.width()).clamp(0., 1.) * self.span()
    }
    fn x(&self, minute: f32, track: Rect) -> f32 {
        track.left() + track.width() * (minute - self.offset) / self.span()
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
        let active = theme::tabs(ui, &["Запланировано", "Сделано"], &mut self.calendar.tab);
        if before != self.calendar.tab {
            self.calendar.drag = None;
            self.calendar.landing = None;
            self.reload_week();
        }
        theme::page_panel(ui, active, |ui| {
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
                self.calendar.drag = None;
                self.calendar.landing = None;
                self.reload_week();
            }
            ui.horizontal_wrapped(|ui| {
                legend(ui, &self.activities);
                if self.calendar.tab == 1 {
                    status_legend(ui, theme::PENDING, "По плану");
                    status_legend(ui, theme::CHECK, "Подтверждено");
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
                zoom.offset -= movement * zoom.span() / track.width();
            } else if scroll.y != 0. || gesture != 1. {
                // egui already interprets Ctrl + wheel as a zoom gesture.
                let by = if gesture != 1. {
                    gesture
                } else {
                    (scroll.y * 0.008).exp()
                };
                zoom.zoom(by, (p.x - track.left()) / track.width());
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
            zoom.offset -= pan * zoom.span() / track.width();
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        zoom.clamp();

        let painter = ui.painter_at(frame);
        painter.rect_filled(
            Rect::from_min_max(frame.min, pos2(frame.right(), time_top)),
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
        let ticks: Vec<_> = (0..DAY)
            .step_by(increment)
            .filter(|m| DAY - m >= increment as i64 / 2)
            .chain(std::iter::once(DAY))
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
        if self
            .calendar
            .landing
            .as_ref()
            .is_some_and(|landing| now - landing.began >= LAND_TIME)
        {
            self.calendar.landing = None;
        }
        let base_height = ((frame.bottom() - time_top - 3.) / 7.).max(17.);
        let today = domain::today();
        let mut open = None;
        let mut destination = None;
        let body = Rect::from_min_max(pos2(frame.left(), time_top), frame.right_bottom());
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
                    let x1 = zoom.x((event.start - start).max(0) as f32, track);
                    let x2 = zoom.x((event.end - start).min(DAY) as f32, track);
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
                    if response.clicked() {
                        open = Some((Some(event.clone()), event.start));
                    }
                    if response.drag_started_by(PointerButton::Primary) {
                        if let Some(anchor) = ui.input(|i| i.pointer.press_origin()) {
                            self.calendar.landing = None;
                            self.calendar.drag = Some(Drag {
                                event: event.clone(),
                                grab: to_time(anchor.x) - event.start,
                                day: date,
                                origin: card,
                                anchor,
                                began: now,
                                frame_time: now,
                                angle: 0.,
                                motion: 0.,
                            });
                        }
                    }
                    let held = self
                        .calendar
                        .drag
                        .as_ref()
                        .is_some_and(|drag| drag.event.id == event.id && drag.day == date);
                    let clip = ui
                        .painter()
                        .with_clip_rect(time_row.intersect(ui.clip_rect()));
                    if let Some(landing) = self
                        .calendar
                        .landing
                        .as_ref()
                        .filter(|landing| landing.id == event.id && landing.day == date)
                    {
                        let eased = ease_out((now - landing.began) / LAND_TIME);
                        let area = Rect::from_min_max(
                            landing.from.min.lerp(card.min, eased),
                            landing.from.max.lerp(card.max, eased),
                        );
                        let overlay = drag_layer(ui, frame);
                        paint_moving_card(
                            &overlay,
                            area,
                            a,
                            event,
                            fact,
                            landing.angle * (1. - eased),
                            1. - eased,
                        );
                        ui.ctx().request_repaint();
                    } else if !held {
                        clip.add(event_card(&clip, card, a, event, fact, response.hovered()));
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
                        destination = Some((new, date));
                        let end = new + drag.event.end - drag.event.start;
                        let x1 = zoom.x((new - start) as f32, track).clamp(left, right);
                        let x2 = zoom.x((end - start) as f32, track).clamp(left, right);
                        let preview = Rect::from_min_max(
                            pos2(x1, row.bottom() - 7.),
                            pos2(x2, row.bottom() - 3.),
                        );
                        ui.painter().rect_filled(preview, 0., theme::FACT);
                    }
                }
            }
        }
        let (pointer, speed, released, canceled) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.velocity().x,
                i.pointer.button_released(PointerButton::Primary),
                i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked() || !i.focused,
            )
        });
        if let Some(mut drag) = self.calendar.drag.take() {
            let (area, angle, lift) = drag.pose(pointer.unwrap_or(drag.anchor), speed, now);
            if released || canceled {
                let mut target_id = drag.event.id;
                let mut target_day = drag.day;
                if let Some((start, day)) = destination.filter(|_| !canceled) {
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
                                target_id = id;
                                target_day = day;
                                self.catalogue.invalidate();
                                self.reload_week();
                            }
                            Err(err) => self.fail(err),
                        }
                    }
                }
                self.calendar.landing = Some(Landing {
                    id: target_id,
                    day: target_day,
                    began: now,
                    from: area,
                    angle,
                });
                ui.ctx().request_repaint();
            } else {
                let overlay = drag_layer(ui, frame);
                if let Some(activity) = self.activities.iter().find(|a| a.id == drag.event.activity)
                {
                    paint_moving_card(&overlay, area, activity, &drag.event, fact, angle, lift);
                }
                if let Some((start, _)) = destination {
                    let end = start + drag.event.end - drag.event.start;
                    let title = format!("{} — {}", domain::time_at(start), domain::time_at(end));
                    let galley = overlay.layout_no_wrap(title, FontId::monospace(12.), theme::INK);
                    let width = galley.size().x + 21.;
                    let x = area
                        .center()
                        .x
                        .clamp(frame.left() + width / 2., frame.right() - width / 2.);
                    let y = (area.top() - 15.).max(frame.top() + 12.);
                    let badge = Rect::from_center_size(pos2(x, y), vec2(width, 23.));
                    theme::pixel(&overlay, badge, theme::PAPER, theme::EDGE, 2.);
                    overlay.add(theme::text_shape(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        galley,
                    ));
                }
                if lift < 1. || angle.abs() > 0.001 || drag.motion.abs() > 0.015 {
                    ui.ctx().request_repaint();
                }
                self.calendar.drag = Some(drag);
            }
        }
        if let Some((event, start)) = open {
            self.open_event(event, start);
        }
    }
}

fn status_legend(ui: &mut Ui, icon: [u8; 8], label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let (r, _) = ui.allocate_exact_size(vec2(10., 10.), Sense::hover());
        theme::bit_icon(
            ui.painter(),
            r.center() - vec2(4., 4.),
            icon,
            1.,
            theme::MUTED,
        );
        ui.label(egui::RichText::new(label).size(12.).color(theme::MUTED));
    });
}

fn drag_layer(ui: &Ui, frame: Rect) -> egui::Painter {
    ui.ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("event-drag"),
        ))
        .with_clip_rect(frame)
}

fn paint_moving_card(
    p: &egui::Painter,
    rect: Rect,
    activity: &Activity,
    event: &Event,
    fact: bool,
    angle: f32,
    lift: f32,
) {
    let mut shadow = theme::pixel_shapes(
        rect.translate(vec2(4., 5.) * lift),
        Color32::from_black_alpha((38. * lift) as u8),
        Color32::TRANSPARENT,
        2.5,
    );
    let mut card = event_card(p, rect, activity, event, fact, false);
    let origin = rect.center();
    let rotation = egui::emath::Rot2::from_angle(angle);
    rotate_card(&mut shadow, origin, rotation, angle);
    rotate_card(&mut card, origin, rotation, angle);
    p.extend([shadow, card]);
}

fn rotate_card(shape: &mut Shape, center: Pos2, rotation: egui::emath::Rot2, angle: f32) {
    if angle.abs() < 0.0001 {
        return;
    }
    let turn = |p| center + rotation * (p - center);
    match shape {
        Shape::Vec(items) => {
            for item in items {
                rotate_card(item, center, rotation, angle);
            }
        }
        Shape::Rect(original) => {
            let r = original.rect;
            let points = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ]
            .map(turn);
            *shape = Shape::convex_polygon(points.into(), original.fill, Stroke::NONE);
        }
        Shape::Mesh(mesh) => std::sync::Arc::make_mut(mesh)
            .vertices
            .iter_mut()
            .for_each(|vertex| vertex.pos = turn(vertex.pos)),
        Shape::Path(path) => path.points.iter_mut().for_each(|p| *p = turn(*p)),
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(|p| *p = turn(*p)),
        Shape::Text(text) => {
            text.pos = turn(text.pos);
            text.angle = angle;
        }
        _ => {}
    }
}

fn event_card(
    p: &egui::Painter,
    card: Rect,
    activity: &Activity,
    event: &Event,
    fact_tab: bool,
    hover: bool,
) -> Shape {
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
    let mut shapes = vec![theme::pixel_shapes(card, fill, outline, 2.5)];
    if card.width() >= 9. {
        let bar = if event.fact { theme::FACT } else { border };
        shapes.push(Shape::rect_filled(
            Rect::from_min_max(
                card.left_top() + vec2(3., 4.),
                pos2(card.left() + 5., card.bottom() - 4.),
            ),
            0.,
            bar,
        ));
    }
    if pending && card.width() >= 16. {
        for x in (card.left() as i32 + 6..card.right() as i32 - 4).step_by(6) {
            let y = card.bottom() - 2.;
            shapes.push(Shape::line_segment(
                [pos2(x as f32, y), pos2(x as f32 + 3., y)],
                Stroke::new(1_f32, outline),
            ));
        }
    }
    if card.width() >= 15. {
        let center = card.center();
        let icon_size = if card.height() > 23. && card.width() >= 42. {
            1.5
        } else {
            1.
        };
        let icon_width = icon_size * 8.;
        let status = fact_tab && card.width() >= 33.;
        let status_width = if status { 11. } else { 0. };
        let room = card.width() - icon_width - status_width - 15.;
        let name = (room >= 22.).then(|| {
            theme::fitted_text(
                p,
                room,
                &activity.name,
                theme::bold(if card.width() >= 108. { 13. } else { 12. }),
            )
        });
        let times = format!(
            "{}—{}",
            domain::time_at(event.start),
            domain::time_at(event.end)
        );
        let time = p.layout_no_wrap(times, FontId::monospace(11.), theme::INK);
        let two_lines =
            name.is_some() && card.height() >= 30. && time.size().x < card.width() - 14.;
        let title_y = center.y - if two_lines { 7. } else { 0. };
        let title_width = name
            .as_ref()
            .map_or(0., |g| g.mesh_bounds.width().max(0.) + 5.);
        let group = icon_width + title_width + status_width;
        let left = center.x - group / 2.;
        shapes.push(theme::bit_shape(
            pos2(left, title_y - icon_width / 2.),
            theme::ICONS[activity.icon].1,
            icon_size,
            theme::INK,
        ));
        if let Some(name) = name {
            shapes.push(theme::text_shape(
                pos2(left + icon_width + 5., title_y),
                Align2::LEFT_CENTER,
                name,
            ));
        }
        if two_lines {
            shapes.push(theme::text_shape(
                center + vec2(0., 8.),
                Align2::CENTER_CENTER,
                time,
            ));
        }
        if status {
            let (bits, ink) = if pending {
                (theme::PENDING, outline)
            } else {
                (theme::CHECK, theme::INK)
            };
            shapes.push(theme::bit_shape(
                pos2(left + group - 8., title_y - 4.),
                bits,
                1.,
                ink,
            ));
        }
    }
    Shape::Vec(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_keeps_minute_beneath_cursor_and_full_day_reads_left_to_right() {
        let mut view = Viewport::default();
        let track = Rect::from_min_max(pos2(100., 0.), pos2(700., 400.));
        assert_eq!(
            [0., 720., 1440.].map(|m| view.x(m, track)),
            [100., 400., 700.]
        );
        let x = 460.;
        let before = view.minute(x, track);
        view.zoom(3., (x - track.left()) / track.width());
        assert!((view.minute(x, track) - before).abs() < 0.001);
        view.zoom(0.01, 0.5);
        assert_eq!((view.scale, view.offset), (1., 0.));
    }

    #[test]
    fn drag_lifts_rocks_lands_and_preserves_duration() {
        use egui::{Event as Input, Modifiers, RawInput};

        fn frame(
            ctx: &egui::Context,
            app: &mut App,
            time: f64,
            events: Vec<Input>,
        ) -> egui::FullOutput {
            ctx.run(
                RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 760.))),
                    ..Default::default()
                },
                |ctx| app.show(ctx),
            )
        }

        fn card_title(shape: &Shape) -> Option<Pos2> {
            match shape {
                Shape::Vec(children) => children.iter().find_map(card_title),
                Shape::Text(text) if text.galley.job.text == "Работа" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            }
        }

        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = App::new().unwrap();
        let date = app.week;
        let original = app
            .week_events
            .iter()
            .find(|e| e.activity == 5 && e.start == domain::at(date, 810))
            .unwrap()
            .clone();
        let view = frame(&ctx, &mut app, 0., vec![]);
        let origin = view
            .shapes
            .iter()
            .find_map(|item| {
                if let Shape::Vec(_) = &item.shape {
                    card_title(&item.shape)
                } else {
                    None
                }
            })
            .unwrap();
        let click = |pos, pressed| Input::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut app,
            0.01,
            vec![Input::PointerMoved(origin), click(origin, true)],
        );
        let first = origin + vec2(20., 0.);
        frame(&ctx, &mut app, 0.04, vec![Input::PointerMoved(first)]);
        let held = app.calendar.drag.as_ref().expect("карточка захвачена");
        assert_eq!(held.event.id, original.id);
        assert_eq!(held.angle, 0.);
        let second = origin + vec2(52., 12.);
        frame(&ctx, &mut app, 0.09, vec![Input::PointerMoved(second)]);
        let held = app.calendar.drag.as_mut().unwrap();
        let (pos, angle, lift) = held.pose(second, 0., 0.09);
        assert!(angle.abs() > 0.001);
        assert!(lift > 0. && lift < 1.);
        assert!(pos.top() < held.origin.top() + 12.);

        frame(&ctx, &mut app, 0.14, vec![click(second, false)]);
        assert!(app.calendar.drag.is_none());
        assert!(app.calendar.landing.is_some());
        let moved = app
            .week_events
            .iter()
            .find(|e| e.id == original.id)
            .unwrap();
        assert!(moved.start > original.start);
        assert_eq!(moved.end - moved.start, original.end - original.start);
        frame(&ctx, &mut app, 0.59, vec![]);
        assert!(app.calendar.landing.is_none());
    }
}
