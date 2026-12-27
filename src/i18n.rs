use crate::timer::Phase;
use std::{env, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    En,
    Zh,
}

pub static LANG: LazyLock<Language> = LazyLock::new(|| detect(|key| env::var(key).ok()));

fn detect(get: impl Fn(&str) -> Option<String>) -> Language {
    let locale = ["MONTIME_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(get)
        .find(|value| !value.trim().is_empty())
        .unwrap_or_default();
    match locale.trim().split(['_', '-', '.', '@']).next() {
        Some(code) if code.eq_ignore_ascii_case("zh") => Language::Zh,
        _ => Language::En,
    }
}

// Each message must supply both translations.
macro_rules! messages {
    ($($key:ident: $en:literal, $zh:literal;)*) => {
        impl Language {
            $(pub fn $key(self) -> &'static str {
                match self {
                    Self::En => $en,
                    Self::Zh => $zh,
                }
            })*
        }
    };
}

messages! {
    app: "Montime", "山时";
    focus: "Focus", "专注";
    short: "Short break", "短休息";
    long: "Long break", "长休息";
    mute: "Mute", "静音";
    unmute: "Enable sounds", "开启铃声";
    settings: "Settings", "设置";
    reset: "Reset cycle", "重置本轮";
    skip: "Skip phase", "跳过此阶段";
    start: "Start", "开始";
    pause: "Pause", "暂停";
    resume: "Resume", "继续";
    paused: "Paused · ", "已暂停 · ";
    show_history: "View focus history", "查看专注统计";
    stats: "Focus history", "专注统计";
    back: "Back", "返回";
    today: "Today", "今日";
    week: "Last 7 days", "近 7 天";
    all: "All time", "累计";
    incomplete: "History unavailable. Totals may be partial.", "历史记录不可用，统计可能不完整";
    by_date: "Sessions are grouped by completion date.", "按完成日期统计，仅计入完整专注";
    timer_settings: "Timer settings", "计时设置";
    cancel: "Cancel", "取消";
    focus_range: "1–90 min", "1–90 分钟";
    short_range: "1–30 min", "1–30 分钟";
    long_range: "1–60 min", "1–60 分钟";
    interval: "Cycle length", "长休息间隔";
    rounds: "2–8 sessions", "2–8 轮";
    preview: "Preview", "试听";
    invalid: "Check ranges. Use whole session counts.", "请按范围填写，轮数需为整数";
    pending: "New times apply from the next phase.", "当前倒计时不变，下阶段使用新时长";
    decimal: "Decimal minutes round to whole seconds.", "分钟可填小数，计时精确到秒";
    defaults: "Defaults", "恢复默认";
    save: "Save", "保存";
    unsaved: "Settings apply only until you quit.", "无法保存设置，本次运行仍然有效";
    focus_notice: "Break over. Time to focus.", "休息结束，开始专注";
    short_notice: "Focus complete. Take a short break.", "专注完成，休息一下";
    long_notice: "Cycle complete. Take a long break.", "本轮完成，开始长休息";
    bad_path: "Invalid history path", "无效的历史记录路径";
    read_stats: "Could not read statistics", "读取统计失败";
    load_history: "Could not load focus history", "无法读取专注记录";
    save_history: "Could not save focus history", "无法保存专注记录";
    import_settings: "Could not import previous settings", "无法导入旧版设置";
    activation: "Could not activate the existing window", "山时已运行，无法激活窗口";
    notification: "Could not send notification", "无法发送桌面通知";
    session: "Desktop registration failed, running standalone", "无法注册桌面会话，继续独立运行";
    audio: "Could not play sound", "铃声播放失败";
}

impl Language {
    pub fn phase(self, phase: Phase) -> &'static str {
        match phase {
            Phase::Focus => self.focus(),
            Phase::Short => self.short(),
            Phase::Long => self.long(),
        }
    }

    pub fn preview_name(self, phase: Phase) -> &'static str {
        match (self, phase) {
            (Self::En, Phase::Short) => "Short",
            (Self::En, Phase::Long) => "Long",
            _ => self.phase(phase),
        }
    }

    pub fn history(self, count: u64, error: bool) -> String {
        match (self, error) {
            (Self::En, true) => format!("Unsaved · Local count {count}"),
            (Self::En, false) => format!("Focus sessions   {count}  ›"),
            (Self::Zh, true) => format!("记录未保存 · 本地计数 {count}"),
            (Self::Zh, false) => format!("累计专注 {count} 次  ›"),
        }
    }

    pub fn count(self, count: u64) -> String {
        match self {
            Self::En => count.to_string(),
            Self::Zh => format!("{count} 次"),
        }
    }

    pub fn duration(self, s: u64) -> String {
        let (hours, minutes, seconds) = (s / 3600, s / 60 % 60, s % 60);
        match self {
            Self::En if hours > 0 => format!("{hours} h {minutes} min"),
            Self::En if seconds > 0 => format!("{minutes} min {seconds} s"),
            Self::En => format!("{minutes} min"),
            Self::Zh if hours > 0 => format!("{hours} 小时 {minutes} 分"),
            Self::Zh if seconds > 0 => format!("{minutes} 分 {seconds} 秒"),
            Self::Zh => format!("{minutes} 分钟"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Language::*, detect};

    #[test]
    fn locale_precedence_and_fallback() {
        let select = |vars: &[(&str, &str)]| {
            detect(|key| {
                vars.iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_string())
            })
        };
        assert_eq!(select(&[]), En);
        assert_eq!(select(&[("LANG", "fr_FR")]), En);
        assert_eq!(select(&[("LANG", "zh_CN.UTF-8")]), Zh);
        assert_eq!(select(&[("LC_MESSAGES", "en_GB"), ("LANG", "zh")]), En);
        assert_eq!(select(&[("LC_ALL", ""), ("LC_MESSAGES", "ZH-Hans")]), Zh);
        assert_eq!(select(&[("LC_ALL", "C"), ("LC_MESSAGES", "zh")]), En);
        assert_eq!(select(&[("MONTIME_LANG", "zh"), ("LC_ALL", "C")]), Zh);
        assert_eq!(select(&[("MONTIME_LANG", "en"), ("LANG", "zh")]), En);
    }

    #[test]
    fn localized_history() {
        assert_eq!(En.history(1, false), "Focus sessions   1  ›");
        assert_eq!(Zh.history(1, false), "累计专注 1 次  ›");
        assert_eq!(En.duration(90), "1 min 30 s");
        assert_eq!(Zh.duration(90), "1 分 30 秒");
        assert_eq!(En.duration(3660), "1 h 1 min");
        assert_eq!(Zh.duration(0), "0 分钟");
    }
}
