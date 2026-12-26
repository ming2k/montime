use crate::history::{History, xdg_paths};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Short,
    Long,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Stage(Phase),
    Pause,
    Resume,
}
impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Focus => "专注",
            Self::Short => "短休息",
            Self::Long => "长休息",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub seconds: [u64; 3],
    pub rounds: u32,
    pub sound: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            seconds: [1500, 300, 900],
            rounds: 4,
            sound: true,
        }
    }
}
impl Settings {
    pub fn fields(self) -> [String; 4] {
        let [a, b, c] = self
            .seconds
            .map(|s| (((s * 100 + 30) / 60) as f64 / 100.).to_string());
        [a, b, c, self.rounds.to_string()]
    }
    pub fn parse(fields: [&str; 4], sound: bool) -> Option<Self> {
        let mut seconds = [0; 3];
        for (i, max) in [90., 30., 60.].into_iter().enumerate() {
            let n = fields[i].trim().parse::<f64>().ok()?;
            if !(1.0..=max).contains(&n) {
                return None;
            }
            seconds[i] = (n * 60.).round() as u64;
        }
        let rounds = fields[3].trim().parse().ok()?;
        (2..=8).contains(&rounds).then_some(Self {
            seconds,
            rounds,
            sound,
        })
    }
    fn paths() -> Option<(PathBuf, PathBuf)> {
        xdg_paths("XDG_CONFIG_HOME", ".config", "settings")
    }
    pub fn load() -> Option<Self> {
        let (path, legacy) = Self::paths()?;
        Self::load_from(&path, &legacy)
    }
    fn load_from(path: &std::path::Path, legacy: &std::path::Path) -> Option<Self> {
        if path.exists() {
            return Self::read(path);
        }
        let settings = Self::read(legacy)?;
        if let Err(err) = settings.write(path) {
            eprintln!("无法导入旧版设置：{err}");
        }
        Some(settings)
    }
    fn read(path: &std::path::Path) -> Option<Self> {
        let s = fs::read_to_string(path).ok()?;
        let [a, b, c, d, e]: [&str; 5] =
            s.split_whitespace().collect::<Vec<_>>().try_into().ok()?;
        Self::parse([a, b, c, d], e.parse().ok()?)
    }
    pub fn save(self) -> std::io::Result<()> {
        let (path, _) =
            Self::paths().ok_or_else(|| std::io::Error::other("No config directory"))?;
        self.write(&path)
    }
    fn write(self, path: &std::path::Path) -> std::io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(
            &tmp,
            format!("{} {}\n", self.fields().join(" "), self.sound),
        )?;
        fs::rename(tmp, path)
    }
}

pub struct Timer {
    pub settings: Settings,
    pub phase: Phase,
    pub history: History,
    phase_length: Duration,
    pub completed: u32,
    pub remaining: Duration,
    pub running: bool,
    last: Instant,
    pub started: bool,
}
impl Timer {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            phase: Phase::Focus,
            history: History::default(),
            phase_length: Duration::from_secs(settings.seconds[0]),
            completed: 0,
            remaining: Duration::from_secs(settings.seconds[0]),
            running: false,
            last: Instant::now(),
            started: false,
        }
    }
    pub fn reset(&mut self) {
        let history = std::mem::take(&mut self.history);
        *self = Self::new(self.settings);
        self.history = history;
    }
    fn duration(&self) -> Duration {
        Duration::from_secs(self.settings.seconds[self.phase as usize])
    }
    pub fn configure(&mut self, s: Settings) {
        self.settings = s;
        if !self.started {
            self.phase_length = self.duration();
            self.remaining = self.phase_length
        }
    }
    pub fn toggle_sound(&mut self) -> Option<Phase> {
        self.settings.sound = !self.settings.sound;
        self.settings.sound.then_some(self.phase)
    }
    pub fn toggle(&mut self, now: Instant) -> Option<Cue> {
        let cue = if self.running {
            Cue::Pause
        } else if self.started {
            Cue::Resume
        } else {
            Cue::Stage(self.phase)
        };
        self.running = !self.running;
        self.last = now;
        self.started = true;
        self.settings.sound.then_some(cue)
    }
    pub fn advance(&mut self, finished: Option<SystemTime>) {
        self.phase = match self.phase {
            Phase::Focus => {
                if let Some(end) = finished {
                    self.history.record(end, self.phase_length.as_secs());
                    self.completed += 1;
                }
                if self.completed >= self.settings.rounds {
                    self.completed = 0;
                    Phase::Long
                } else {
                    Phase::Short
                }
            }
            _ => Phase::Focus,
        };
        self.phase_length = self.duration();
        self.remaining = self.phase_length;
        self.started = self.running;
    }
    pub fn tick(&mut self, now: Instant) -> Option<Phase> {
        if !self.running {
            return None;
        }
        let mut delta = now.saturating_duration_since(self.last);
        self.last = now;
        let mut cue = None;
        while delta >= self.remaining {
            delta -= self.remaining;
            self.advance(Some(SystemTime::now() - delta));
            cue = Some(self.phase);
        }
        self.remaining -= delta;
        cue
    }
    pub fn clock(&self) -> String {
        let s = self.remaining.as_nanos().div_ceil(1_000_000_000);
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_preferences_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "montime-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("settings");
        let settings = Settings::parse(["28.71", "4.2", "18", "5"], false).unwrap();
        settings.write(&path).unwrap();
        assert_eq!(Settings::read(&path), Some(settings));
        let new = dir.join("montime/settings");
        assert_eq!(Settings::load_from(&new, &path), Some(settings));
        assert_eq!(Settings::read(&new), Some(settings));
        Settings::default().write(&new).unwrap();
        assert_eq!(Settings::load_from(&new, &path), Some(Settings::default()));
        assert_eq!(Settings::read(&path), Some(settings));
        fs::remove_file(&new).unwrap();
        fs::remove_dir(new.parent().unwrap()).unwrap();
        fs::write(&path, "0 NaN 15 4 true").unwrap();
        assert_eq!(Settings::read(&path), None);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn toggle_cues_follow_state_and_mute() {
        let mut t = Timer::new(Settings::default());
        let now = Instant::now();
        assert_eq!(t.toggle_sound(), None);
        assert_eq!(t.toggle(now), None);
        assert_eq!(t.toggle_sound(), Some(Phase::Focus));
        assert_eq!(t.toggle(now), Some(Cue::Pause));
        assert_eq!(t.toggle(now), Some(Cue::Resume));
        assert_eq!(t.toggle_sound(), None);
        assert_eq!(t.toggle(now), None);
        assert_eq!(t.toggle(now), None);
        assert_eq!(t.tick(now + Duration::from_secs(1500)), Some(Phase::Short));
        assert_eq!(t.toggle_sound(), Some(Phase::Short));
        let mut fresh = Timer::new(Settings::default());
        assert_eq!(fresh.toggle(now), Some(Cue::Stage(Phase::Focus)));
    }
    #[test]
    fn full_cycle_and_late_frames() {
        let mut t = Timer::new(Settings::default());
        let start = Instant::now();
        t.toggle(start);
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(t.tick(at(1500)), Some(Phase::Short));
        assert_eq!(t.clock(), "05:00");
        assert_eq!(t.tick(at(1800)), Some(Phase::Focus));
        assert_eq!(t.tick(at(6901)), Some(Phase::Long));
        assert_eq!((t.completed, t.history.total.count), (0, 4));
        assert_eq!(t.clock(), "14:59");
        assert_eq!(t.tick(at(7800)), Some(Phase::Focus));
    }
    #[test]
    fn paused_time_is_excluded_and_current_duration_is_locked() {
        let mut t = Timer::new(Settings::default());
        let start = Instant::now();
        t.toggle(start);
        let pause = start + Duration::from_millis(1050);
        t.tick(pause);
        t.toggle(pause);
        t.configure(Settings::parse(["1", "2.5", "10", "3"], false).unwrap());
        let resume = pause + Duration::from_secs(2000);
        t.tick(resume);
        assert_eq!(t.clock(), "24:59");
        t.toggle(resume);
        assert_eq!(
            t.tick(resume + Duration::from_secs(1499)),
            Some(Phase::Short)
        );
        assert_eq!(t.phase, Phase::Short);
        assert_eq!(t.clock(), "02:30");
    }
    #[test]
    fn custom_settings_and_skip() {
        let mut t = Timer::new(Settings::default());
        let s = Settings::parse(["2.17", "1", "15", "2"], true).unwrap();
        t.configure(s);
        assert_eq!(t.clock(), "02:10");
        t.advance(None);
        assert_eq!(t.history.total.count, 0);
        assert_eq!(t.clock(), "01:00");
        assert_eq!(
            Settings::parse(s.fields().each_ref().map(String::as_str), true),
            Some(s)
        );
        for bad in ["NaN", "inf", "0", "-1", "91", ""] {
            assert!(Settings::parse([bad, "1", "1", "4"], true).is_none());
        }
        assert!(Settings::parse(["25", "5", "15", "1"], true).is_none());
    }
}
