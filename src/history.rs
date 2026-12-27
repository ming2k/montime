use crate::i18n::LANG;
use rusqlite::{Connection, OpenFlags};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn xdg_paths(variable: &str, fallback: &str, file: &str) -> Option<(PathBuf, PathBuf)> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    absolute(variable)
        .or_else(|| absolute("HOME").map(|p| p.join(fallback)))
        .map(|p| (p.join("montime").join(file), p.join("pomodoro").join(file)))
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub count: u64,
    pub seconds: u64,
}

#[derive(Default)]
pub struct History {
    db: Option<Connection>,
    pending: Vec<(u64, u64)>,
    pub total: Stats,
    pub error: bool,
}
impl History {
    pub fn load() -> Self {
        let Some((path, legacy)) = xdg_paths("XDG_DATA_HOME", ".local/share", "focus.sqlite3")
        else {
            return Self {
                error: true,
                ..Self::default()
            };
        };
        Self::import_legacy(&path, &legacy)
            .and_then(|()| Self::open(&path))
            .unwrap_or_else(|e| {
                eprintln!("{}: {e}", LANG.load_history());
                Self {
                    error: true,
                    ..Self::default()
                }
            })
    }
    fn import_legacy(path: &Path, legacy: &Path) -> Result<(), Box<dyn std::error::Error>> {
        if path.try_exists()? || !legacy.is_file() {
            return Ok(());
        }
        // Take a consistent SQLite snapshot even if the old app is still running.
        let source = Connection::open_with_flags(legacy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if !source.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='focus')",
            [],
            |row| row.get::<_, bool>(0),
        )? {
            return Ok(());
        }
        source.prepare("SELECT finished_at, seconds FROM focus LIMIT 0")?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let name = tmp.to_str().ok_or(LANG.bad_path())?;
        fs::File::create_new(&tmp)?;
        let result = source
            .execute("VACUUM INTO ?1", [name])
            .map(|_| fs::hard_link(&tmp, path));
        let _ = fs::remove_file(tmp);
        match result? {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            result => Ok(result?),
        }
    }
    fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        fs::create_dir_all(path.parent().unwrap())?;
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(250))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS focus (
            finished_at INTEGER NOT NULL, seconds INTEGER NOT NULL CHECK(seconds > 0)
        ); CREATE INDEX IF NOT EXISTS focus_time ON focus(finished_at);",
        )?;
        let mut history = Self {
            db: Some(db),
            ..Self::default()
        };
        history.total = history.query(None)?;
        Ok(history)
    }
    fn query(&self, days: Option<u32>) -> rusqlite::Result<Stats> {
        let Some(db) = &self.db else {
            return Ok(Stats::default());
        };
        let row = |r: &rusqlite::Row<'_>| {
            Ok(Stats {
                count: r.get(0)?,
                seconds: r.get(1)?,
            })
        };
        if let Some(n) = days {
            db.query_row(
                "SELECT count(*), coalesce(sum(seconds),0) FROM focus
                WHERE finished_at >= unixepoch('now','localtime','start of day',?1,'utc')
                AND finished_at < unixepoch('now','localtime','start of day','+1 day','utc')",
                [format!("-{} days", n - 1)],
                row,
            )
        } else {
            db.query_row(
                "SELECT count(*), coalesce(sum(seconds),0) FROM focus",
                [],
                row,
            )
        }
    }
    pub fn record(&mut self, finished: SystemTime, seconds: u64) {
        let timestamp = finished
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.pending.push((timestamp, seconds));
        self.total.count += 1;
        self.total.seconds += seconds;
        if let Err(e) = self.flush() {
            self.error = true;
            eprintln!("{}: {e}", LANG.save_history());
        }
    }
    fn flush(&mut self) -> rusqlite::Result<()> {
        let Some(db) = &mut self.db else {
            return Ok(());
        };
        if self.pending.is_empty() {
            return Ok(());
        }
        let tx = db.transaction()?;
        for &(time, seconds) in &self.pending {
            tx.execute(
                "INSERT INTO focus(finished_at,seconds) VALUES(?1,?2)",
                (time, seconds),
            )?;
        }
        tx.commit()?;
        self.pending.clear();
        self.error = false;
        Ok(())
    }
    pub fn summary(&mut self) -> rusqlite::Result<[Stats; 3]> {
        self.flush()?;
        if self.db.is_some() {
            self.total = self.query(None)?;
        }
        Ok([self.query(Some(1))?, self.query(Some(7))?, self.total])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Settings, Timer};
    use std::time::Instant;

    #[test]
    fn only_completed_sessions_survive_reset_and_restart() {
        let dir = std::env::temp_dir().join(format!(
            "montime-history-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("focus.sqlite3");
        let mut timer = Timer::new(Settings::default());
        timer.history = History::open(&path).unwrap();
        timer.advance(None);
        timer.reset();
        assert_eq!(timer.history.total.count, 0);
        let start = Instant::now();
        timer.toggle(start);
        timer.configure(Settings::parse(["1", "1", "1", "2"], false).unwrap());
        timer.tick(start + Duration::from_secs(1620));
        timer.reset();
        let expected = Stats {
            count: 2,
            seconds: 1560,
        };
        assert_eq!(timer.history.total, expected);
        drop(timer);
        let mut history = History::open(&path).unwrap();
        assert_eq!(history.total, expected);
        let now = SystemTime::now();
        history.record(now - Duration::from_secs(2 * 86400), 90);
        history.record(now - Duration::from_secs(8 * 86400), 120);
        let [today, week, total] = history.summary().unwrap();
        assert!(today.count <= 2);
        assert_eq!(
            week,
            Stats {
                count: 3,
                seconds: 1650
            }
        );
        assert_eq!(
            total,
            Stats {
                count: 4,
                seconds: 1770
            }
        );
        drop(history);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn import_preserves_old_database_and_never_overwrites_new_history() {
        let root = std::env::temp_dir().join(format!(
            "montime-import-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let old = root.join("pomodoro/focus.sqlite3");
        let new = root.join("montime/focus.sqlite3");
        let mut previous = History::open(&old).unwrap();
        previous.record(SystemTime::now(), 60);
        History::import_legacy(&new, &old).unwrap();
        let mut current = History::open(&new).unwrap();
        assert_eq!(current.total, previous.total);
        current.record(SystemTime::now(), 120);
        drop(current);
        drop(previous);
        History::import_legacy(&new, &old).unwrap();
        assert_eq!(History::open(&new).unwrap().total.seconds, 180);
        assert_eq!(History::open(&old).unwrap().total.seconds, 60);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn local_day_boundaries_and_retry() {
        let db = Connection::open_in_memory().unwrap();
        let mut history = History {
            db: Some(db),
            ..History::default()
        };
        history.record(SystemTime::now(), 900);
        assert!(history.error);
        history.db.as_ref().unwrap().execute_batch("
            CREATE TABLE focus(finished_at INTEGER, seconds INTEGER);
            INSERT INTO focus VALUES(unixepoch('now','localtime','start of day','-1 second','utc'),300);
            INSERT INTO focus VALUES(unixepoch('now','localtime','start of day','-6 days','utc'),600);
            INSERT INTO focus VALUES(unixepoch('now','localtime','start of day','-6 days','-1 second','utc'),1200);
        ").unwrap();
        let summary = history.summary().unwrap();
        assert!(!history.error);
        assert_eq!(
            summary,
            [
                Stats {
                    count: 1,
                    seconds: 900
                },
                Stats {
                    count: 3,
                    seconds: 1800
                },
                Stats {
                    count: 4,
                    seconds: 3000
                }
            ]
        );
        assert_eq!(summary, history.summary().unwrap());
    }
}
