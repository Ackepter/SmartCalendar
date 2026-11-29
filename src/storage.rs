use crate::domain::{self, Activity, Event, DAY};
use chrono::NaiveDate;
use rusqlite::{params, Connection, Result};

pub struct Storage(Connection);

impl Storage {
    pub fn demo(week: NaiveDate) -> Result<Self> {
        let mut db = Self(Connection::open_in_memory()?);
        db.0.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE activity(id INTEGER PRIMARY KEY, name TEXT NOT NULL, icon INTEGER NOT NULL,
                 swatch INTEGER, parent INTEGER REFERENCES activity(id), archived INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE event(id INTEGER PRIMARY KEY AUTOINCREMENT, activity INTEGER NOT NULL REFERENCES activity(id),
                 start INTEGER NOT NULL, end INTEGER NOT NULL CHECK(end > start), note TEXT NOT NULL,
                 fact INTEGER NOT NULL, source INTEGER REFERENCES event(id) ON DELETE SET NULL);
             CREATE INDEX event_start ON event(start);
             CREATE INDEX event_source ON event(source);
             INSERT INTO activity(id,name,icon,parent) VALUES
                 (1,'Учёба',0,NULL),(2,'Дорога',1,NULL),(3,'Сон',2,NULL),(4,'Отдых',3,NULL),
                 (5,'Работа',4,NULL),(6,'Математика',5,1),(7,'Прогулка',6,4);"
        )?;
        let base = domain::at(week, 0);
        let preceding_night = Event {
            id: 0,
            activity: 3,
            start: base - 50,
            end: base + 440,
            note: String::new(),
            fact: false,
            source: None,
        };
        let night_id = db.save_event(&preceding_night, None)?;
        db.save_event(
            &Event {
                fact: true,
                source: Some(night_id),
                ..preceding_night
            },
            None,
        )?;
        for day in 0..7 {
            let start = base + day * DAY;
            let mut blocks = vec![(3, 1390, DAY + 440), (4, 1190, 1310)];
            if day < 5 {
                blocks.extend([(2, 470, 525), (5, 810, 1080)]);
            }
            match day {
                0 => blocks.extend([(1, 540, 735), (6, 885, 975)]),
                1 => blocks.extend([(6, 535, 685), (7, 1100, 1180)]),
                2 => blocks.extend([(1, 548, 746), (6, 910, 1030)]),
                3 => blocks.extend([(6, 545, 705), (7, 1110, 1160)]),
                4 => blocks.extend([(1, 545, 700), (6, 980, 1040)]),
                5 => blocks.extend([(7, 660, 820), (1, 925, 1065)]),
                _ => blocks.extend([(7, 720, 840), (6, 950, 1090)]),
            }
            for (idx, (activity, a, b)) in blocks.into_iter().enumerate() {
                let plan = Event {
                    id: 0,
                    activity,
                    start: start + a,
                    end: start + b,
                    note: String::new(),
                    fact: false,
                    source: None,
                };
                let id = db.save_event(&plan, None)?;
                if day < 5 && (idx + day as usize) % 4 != 1 {
                    let shift = if idx % 3 == 2 { 10 } else { 0 };
                    db.save_event(
                        &Event {
                            source: Some(id),
                            fact: true,
                            start: plan.start + shift,
                            ..plan
                        },
                        None,
                    )?;
                }
            }
        }
        Ok(db)
    }

    pub fn activities(&self) -> Result<Vec<Activity>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,name,icon,swatch,parent,archived FROM activity ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok(Activity {
                id: r.get(0)?,
                name: r.get(1)?,
                icon: r.get(2)?,
                swatch: r.get(3)?,
                parent: r.get(4)?,
                archived: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn events(&self, from: i64, to: i64) -> Result<Vec<Event>> {
        let mut stmt = self.0.prepare(
            "SELECT id,activity,start,end,note,fact,source FROM event
             WHERE start < ?2 AND end > ?1 ORDER BY start,id",
        )?;
        let rows = stmt.query_map([from, to], |r| {
            Ok(Event {
                id: r.get(0)?,
                activity: r.get(1)?,
                start: r.get(2)?,
                end: r.get(3)?,
                note: r.get(4)?,
                fact: r.get(5)?,
                source: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn confirmed(&self, from: i64, to: i64) -> Result<Vec<i64>> {
        let mut stmt = self.0.prepare(
            "SELECT DISTINCT p.id FROM event p JOIN event f ON f.source=p.id
             WHERE p.start < ?2 AND p.end > ?1",
        )?;
        let ids = stmt.query_map([from, to], |r| r.get(0))?;
        ids.collect()
    }

    pub fn save_activity(&self, a: &Activity) -> Result<()> {
        self.0.execute(
            "INSERT INTO activity(id,name,icon,swatch,parent,archived) VALUES(nullif(?1,0),?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET name=?2,icon=?3,swatch=?4,parent=?5,archived=?6",
            params![a.id, a.name.trim(), a.icon, a.swatch, a.parent, a.archived],
        )?;
        Ok(())
    }

    pub fn save_event(&mut self, e: &Event, split: Option<(i64, i64)>) -> Result<i64> {
        let tx = self.0.transaction()?;
        if e.id == 0 {
            if let Some(source) = e.source {
                if let Some(existing) =
                    tx.query_row("SELECT min(id) FROM event WHERE source=?1", [source], |r| {
                        r.get::<_, Option<i64>>(0)
                    })?
                {
                    return Ok(existing);
                }
            }
        }
        tx.execute(
            "INSERT INTO event(id,activity,start,end,note,fact,source) VALUES(nullif(?1,0),?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET activity=?2,start=?3,end=?4,note=?5",
            params![e.id, e.activity, e.start, split.map_or(e.end, |s| s.0), e.note, e.fact, e.source],
        )?;
        let id = if e.id == 0 {
            tx.last_insert_rowid()
        } else {
            e.id
        };
        if let Some((at, activity)) = split {
            tx.execute(
                "INSERT INTO event(activity,start,end,note,fact,source) VALUES(?1,?2,?3,?4,1,?5)",
                params![activity, at, e.end, e.note, e.source],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_event(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM event WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn snapshot(&self) -> Result<Self> {
        let mut target = Connection::open_in_memory()?;
        rusqlite::backup::Backup::new(&self.0, &mut target)?.run_to_completion(
            16,
            std::time::Duration::ZERO,
            None,
        )?;
        target.execute_batch("PRAGMA foreign_keys = ON;")?;
        Ok(Self(target))
    }

    pub fn size(&self) -> Result<i64> {
        self.0.query_row(
            "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |r| r.get(0),
        )
    }
}
