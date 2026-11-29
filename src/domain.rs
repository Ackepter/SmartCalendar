use chrono::{Datelike, Local, NaiveDate, TimeDelta};
use std::collections::{BTreeMap, BTreeSet};

pub const DAY: i64 = 1440;
pub const DAYS: [&str; 7] = [
    "Понедельник",
    "Вторник",
    "Среда",
    "Четверг",
    "Пятница",
    "Суббота",
    "Воскресенье",
];
pub const SHORT_DAYS: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
pub const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn monday(date: NaiveDate) -> NaiveDate {
    date - TimeDelta::days(i64::from(date.weekday().num_days_from_monday()))
}

pub fn at(date: NaiveDate, minute: i64) -> i64 {
    i64::from(date.num_days_from_ce()) * DAY + minute
}

pub fn date_at(minute: i64) -> NaiveDate {
    NaiveDate::from_num_days_from_ce_opt(minute.div_euclid(DAY) as i32).unwrap()
}

pub fn clock(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}
pub fn time_at(minute: i64) -> String {
    clock(minute.rem_euclid(DAY))
}
pub fn date_label(date: NaiveDate) -> String {
    format!("{} {}", date.day(), MONTHS[date.month0() as usize])
}
pub fn week_label(week: NaiveDate) -> String {
    let end = week + TimeDelta::days(6);
    if week.month() == end.month() {
        format!("{}–{}  {}", week.day(), date_label(end), end.year())
    } else {
        format!("{} — {}  {}", date_label(week), date_label(end), end.year())
    }
}

pub fn parse_point(date: &str, time: &str) -> Option<i64> {
    let date = NaiveDate::parse_from_str(date.trim(), "%d.%m.%Y").ok()?;
    let (h, m) = time.trim().split_once(':')?;
    let (hour, minute) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (hour < 24 && minute < 60 || hour == 24 && minute == 0)
        .then(|| at(date, i64::from(hour * 60 + minute)))
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub id: i64,
    pub name: String,
    pub icon: usize,
    pub swatch: Option<usize>,
    pub parent: Option<i64>,
    pub archived: bool,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub id: i64,
    pub activity: i64,
    pub start: i64,
    pub end: i64,
    pub note: String,
    pub fact: bool,
    pub source: Option<i64>,
}

#[derive(Default)]
pub struct Stats {
    pub busy: i64,
    pub overlap: i64,
    pub totals: BTreeMap<i64, i64>,
    pub days: BTreeMap<i64, [i64; 7]>,
    pub pairs: BTreeMap<(i64, i64), i64>,
}

pub fn contains_activity(activities: &[Activity], child: i64, ancestor: i64) -> bool {
    let mut current = Some(child);
    for _ in activities {
        if current == Some(ancestor) {
            return true;
        }
        current = current.and_then(|id| activities.iter().find(|a| a.id == id)?.parent);
        if current.is_none() {
            return false;
        }
    }
    false
}

pub fn stats(events: &[Event], activities: &[Activity], start: i64, end: i64, fact: bool) -> Stats {
    let mut edges: BTreeMap<i64, Vec<(i64, i32)>> = BTreeMap::new();
    for event in events.iter().filter(|e| e.fact == fact) {
        let (a, b) = (event.start.max(start), event.end.min(end));
        if a < b {
            edges.entry(a).or_default().push((event.activity, 1));
            edges.entry(b).or_default().push((event.activity, -1));
        }
    }
    let lineages: BTreeMap<_, Vec<_>> = activities
        .iter()
        .map(|a| {
            (
                a.id,
                activities
                    .iter()
                    .filter(|b| contains_activity(activities, a.id, b.id))
                    .map(|b| b.id)
                    .collect(),
            )
        })
        .collect();
    let mut active = BTreeMap::<i64, i32>::new();
    let mut result = Stats::default();
    let mut last = start;
    for (time, changes) in edges {
        if !active.is_empty() {
            let minutes = time - last;
            result.busy += minutes;
            if active.len() > 1 {
                result.overlap += minutes;
            }
            let ids: Vec<_> = active.keys().copied().collect();
            let mut pairs = BTreeSet::new();
            for (i, &a) in ids.iter().enumerate() {
                for &b in &ids[i + 1..] {
                    for &left in &lineages[&a] {
                        for &right in &lineages[&b] {
                            if left != right {
                                pairs.insert((left.min(right), left.max(right)));
                            }
                        }
                    }
                }
            }
            for pair in pairs {
                *result.pairs.entry(pair).or_default() += minutes;
            }
            let grouped: BTreeSet<_> = ids.iter().flat_map(|id| &lineages[id]).copied().collect();
            for id in grouped {
                *result.totals.entry(id).or_default() += minutes;
                let days = result.days.entry(id).or_default();
                let mut t = last;
                while t < time {
                    let boundary = ((t.div_euclid(DAY) + 1) * DAY).min(time);
                    days[date_at(t).weekday().num_days_from_monday() as usize] += boundary - t;
                    t = boundary;
                }
            }
        }
        for (id, delta) in changes {
            let count = active.entry(id).or_default();
            *count += delta;
            if *count == 0 {
                active.remove(&id);
            }
        }
        last = time;
    }
    result
}

pub fn duration(value: i64) -> String {
    let m = value.unsigned_abs();
    let sign = if value < 0 { "−" } else { "" };
    match (m / 60, m % 60) {
        (0, 0) => "0 ч".into(),
        (0, n) => format!("{sign}{n} мин"),
        (h, 0) => format!("{sign}{h} ч"),
        (h, n) => format!("{sign}{h} ч {n:02} мин"),
    }
}
