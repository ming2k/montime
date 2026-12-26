mod art;
mod bell;
mod desktop;
mod history;
mod timer;

use art::{Art, accent, muted, paper};
use history::{History, Stats};
use optics_app::{
    Application, Config, Frame, Input, RunError,
    ui::{Align::Center, Color, IconId, TextBuf, key},
    window,
};
use std::{
    cell::OnceCell,
    sync::{Mutex, mpsc},
    thread,
    time::Instant,
};
use timer::{Cue, Phase, Settings, Timer};

const WIDTH: i32 = 360;
const HEIGHT: i32 = 510;

#[derive(Default)]
enum Screen {
    #[default]
    Home,
    Settings([TextBuf; 4]),
    Statistics {
        rows: [Stats; 3],
        next: Instant,
    },
}

#[derive(Default)]
struct View {
    screen: Screen,
    save_error: bool,
}

fn fields(s: Settings) -> [TextBuf; 4] {
    s.fields().map(|v| TextBuf::new(32, &v))
}

fn icon_button(f: &mut Frame, id: &str, label: &str, icon: IconId) -> bool {
    let (response, ()) = f
        .row()
        .id_label(id, label)
        .tooltip(label)
        .width(40.)
        .height(40.)
        .corner_radii(20.)
        .align(Center)
        .cross(Center)
        .show(|f| f.icon(icon, f.theme().icon_size()));
    response.clicked
}

impl View {
    fn frame(&mut self, f: &mut Frame, input: &Input, t: &mut Timer, art: &Art) {
        let now = Instant::now();
        tick(t, now);
        let (w, h) = input.display_size();
        let width = (w - 60.).min(420.);
        let before = (t.phase, t.running, t.settings);
        let back = input
            .pressed_keys()
            .any(|k| k.key == key::ESCAPE && k.pressed);
        let next = f
            .column()
            .width(w)
            .height(h)
            .bg(paper())
            .align(Center)
            .cross(Center)
            .gap(0.)
            .show_flat(|f| {
                let next = match &mut self.screen {
                    Screen::Home => self.home(f, t, art, now, width, h < 600.),
                    Screen::Statistics { rows, next } => {
                        let close = Self::statistics(f, t, art, width, now, rows, next);
                        (back || close).then_some(Screen::Home)
                    }
                    Screen::Settings(draft) => {
                        let close = Self::settings(f, t, width, draft, &mut self.save_error);
                        (back || close).then_some(Screen::Home)
                    }
                };
                if self.save_error {
                    f.label("无法保存设置，本次运行仍然有效");
                }
                next
            });
        if next.is_some() || before != (t.phase, t.running, t.settings) {
            Application::request_frame();
        }
        if let Some(screen) = next {
            self.screen = screen;
        }
        if t.running {
            let ms = t.remaining.as_millis() as u32;
            window::schedule_wake_ms(ms.saturating_sub(1) % 1000 + 1);
        }
    }

    fn home(
        &mut self,
        f: &mut Frame,
        t: &mut Timer,
        art: &Art,
        now: Instant,
        width: f32,
        compact: bool,
    ) -> Option<Screen> {
        let mut next = None;
        f.row().width(width).cross(Center).gap(4.).show(|f| {
            f.text("番茄钟").size(18.).weight(600.).flex(1.).show();
            if icon_button(
                f,
                "sound",
                if t.settings.sound {
                    "静音"
                } else {
                    "开启铃声"
                },
                art.sound[t.settings.sound as usize],
            ) {
                if let Some(phase) = t.toggle_sound() {
                    f.emit_feedback(bell::feedback(Cue::Stage(phase)));
                } else {
                    f.emit_feedback(bell::silence_feedback());
                }
                self.save_error = t.settings.save().is_err();
            }
            if icon_button(f, "settings", "设置", art.settings) {
                next = Some(Screen::Settings(fields(t.settings)))
            }
        });
        f.spacer(if compact { 20. } else { 44. });
        f.icon(art.landscape, if compact { 108. } else { 144. });
        f.spacer(24.);
        f.text(t.phase.name()).size(19.).color(accent()).show();
        f.text(&t.clock())
            .size(if compact { 76. } else { 88. })
            .weight(300.)
            .show();
        f.spacer(8.);
        f.row().gap(9.).cross(Center).show(|f| {
            for i in 0..t.settings.rounds {
                let color = if i < t.completed || t.phase == Phase::Long {
                    accent()
                } else if t.phase == Phase::Focus && i == t.completed {
                    Color::rgb(210, 113, 80)
                } else {
                    Color::rgb(211, 218, 207)
                };
                f.column()
                    .width(8.)
                    .height(8.)
                    .corner_radii(4.)
                    .bg(color)
                    .show(|_| {});
            }
        });
        f.spacer(if compact { 26. } else { 44. });
        f.row().gap(16.).cross(Center).show(|f| {
            if icon_button(f, "reset", "重置本轮", art.reset) {
                t.reset()
            }
            let label = if t.running {
                "暂停"
            } else if t.started {
                "继续"
            } else {
                "开始"
            };
            if f.action(label)
                .id("toggle")
                .primary()
                .size(152., 50.)
                .show()
                .clicked
            {
                if let Some(cue) = t.toggle(now) {
                    f.emit_feedback(bell::feedback(cue));
                }
            }
            if icon_button(f, "skip", "跳过此阶段", art.skip) {
                t.advance(None);
            }
        });
        f.spacer(if compact { 12. } else { 22. });
        let label = if t.history.error {
            format!("记录未保存 · 本地计数 {}", t.history.total.count)
        } else {
            format!("累计专注 {} 次  ›", t.history.total.count)
        };
        if f.action(&label)
            .id("history")
            .subtle()
            .tooltip("查看专注统计")
            .height(34.)
            .show()
            .clicked
        {
            next = Some(Screen::Statistics {
                rows: [Stats::default(); 3],
                next: now,
            });
        }
        next
    }

    fn statistics(
        f: &mut Frame,
        t: &mut Timer,
        art: &Art,
        width: f32,
        now: Instant,
        rows: &mut [Stats; 3],
        next: &mut Instant,
    ) -> bool {
        if now >= *next || rows[2] != t.history.total {
            match t.history.summary() {
                Ok(summary) => *rows = summary,
                Err(e) => {
                    eprintln!("读取统计失败 {e}");
                    t.history.error = true;
                    rows[2] = t.history.total;
                }
            }
            *next = now + std::time::Duration::from_secs(60);
        }
        window::schedule_wake_ms(60_000);
        let close = f.row().width(width).cross(Center).show_flat(|f| {
            f.text("专注统计").size(22.).weight(600.).flex(1.).show();
            f.action("返回").subtle().show().clicked
        });
        f.spacer(32.);
        f.icon(art.landscape, 84.);
        f.spacer(28.);
        for (title, stat) in ["今日", "近 7 天", "累计"].iter().zip(rows.iter()) {
            f.row().width(width).cross(Center).gap(8.).show(|f| {
                f.text(title).size(16.).flex(1.).show();
                f.text(&format!("{} 次", stat.count))
                    .size(16.)
                    .weight(600.)
                    .show();
                let s = stat.seconds;
                let time = if s >= 3600 {
                    format!("{} 小时 {} 分", s / 3600, s / 60 % 60)
                } else if s % 60 > 0 {
                    format!("{} 分 {} 秒", s / 60, s % 60)
                } else {
                    format!("{} 分钟", s / 60)
                };
                f.text(&time)
                    .width(130.)
                    .align(Center)
                    .size(15.)
                    .color(muted())
                    .show();
            });
            f.spacer(22.);
        }
        f.spacer(12.);
        f.text(if t.history.error {
            "历史记录不可用，统计可能不完整"
        } else {
            "按完成日期统计，仅计入完整专注"
        })
        .color(muted())
        .size(14.)
        .show();
        close
    }

    fn settings(
        f: &mut Frame,
        t: &mut Timer,
        width: f32,
        draft: &mut [TextBuf; 4],
        save_error: &mut bool,
    ) -> bool {
        let mut cancel = f.row().width(width).cross(Center).show_flat(|f| {
            f.text("计时设置").size(22.).weight(600.).flex(1.).show();
            f.action("取消").subtle().show().clicked
        });
        f.spacer(24.);
        for (i, (title, hint)) in [
            ("专注", "1–90 分钟"),
            ("短休息", "1–30 分钟"),
            ("长休息", "1–60 分钟"),
            ("长休息间隔", "2–8 轮"),
        ]
        .iter()
        .enumerate()
        {
            f.row().width(width).cross(Center).gap(8.).show(|f| {
                f.text(title).flex(1.).show();
                f.text(hint).size(14.).color(muted()).show();
                f.field(title, &mut draft[i])
                    .select_all_on_focus(true)
                    .size(86., 38.)
                    .radius(10.)
                    .show();
            });
            f.spacer(10.);
        }
        f.spacer(12.);
        f.row().width(width).cross(Center).gap(4.).show(|f| {
            f.text("试听").flex(1.).show();
            for p in [Phase::Focus, Phase::Short, Phase::Long] {
                if f.action(p.name()).subtle().show().clicked {
                    f.emit_feedback(bell::feedback(Cue::Stage(p)))
                }
            }
        });
        f.spacer(20.);
        let values = draft.each_ref().map(|v| v.as_str());
        let parsed = Settings::parse(values.each_ref().map(|v| v.as_ref()), t.settings.sound);
        let note = if parsed.is_none() {
            "请按范围填写，轮数需为整数"
        } else if t.started {
            "当前倒计时不变，下阶段使用新时长"
        } else {
            "分钟可填小数，计时精确到秒"
        };
        f.text(note).size(14.).color(muted()).show();
        f.spacer(22.);
        f.row().gap(16.).cross(Center).show(|f| {
            if f.action("恢复默认").subtle().show().clicked {
                *draft = fields(Settings::default())
            }
            if f.action("保存")
                .primary()
                .size(132., 46.)
                .disabled(parsed.is_none())
                .show()
                .clicked
            {
                if let Some(s) = parsed {
                    t.configure(s);
                    *save_error = s.save().is_err();
                    cancel = true;
                }
            }
        });
        cancel
    }
}

fn config() -> Result<Config, RunError> {
    Ok(Config::new("番茄钟")?
        .app_id(desktop::APP_ID)?
        .size(WIDTH, HEIGHT))
}

// The frame and worker paths share one locked timer. Only the first caller
// crossing a deadline gets the phase change, including when sound is muted.
fn tick(t: &mut Timer, now: Instant) {
    if let Some(phase) = t.tick(now) {
        if t.settings.sound {
            bell::ring(Cue::Stage(phase));
        }
        desktop::notify(phase, t.clock());
    }
}

// A hidden window may receive no frames. Keep the title current even then.
fn run_timer(timer: &Mutex<Timer>, changes: mpsc::Receiver<()>) {
    let mut previous = String::from("番茄钟");
    loop {
        let (title, wait) = {
            let mut t = timer.lock().unwrap();
            tick(&mut t, Instant::now());
            let wait = t.running.then(|| {
                let nanos = (t.remaining.as_nanos() - 1) % 1_000_000_000 + 1;
                std::time::Duration::from_nanos(nanos as u64)
            });
            (desktop::title(&t), wait)
        };
        if previous != title {
            previous.clone_from(&title);
            window::post_to_main_thread(move || window::set_title(&title));
        }
        let disconnected = match wait {
            Some(d) => changes.recv_timeout(d) == Err(mpsc::RecvTimeoutError::Disconnected),
            None => changes.recv().is_err(),
        };
        if disconnected {
            break;
        }
    }
}

fn main() -> Result<(), RunError> {
    match desktop::primary_instance() {
        Ok(false) => return Ok(()),
        Ok(true) => {}
        Err(err) => eprintln!("无法注册桌面会话，继续独立运行：{err}"),
    }
    let config = config()?;
    let mut state = Timer::new(Settings::load().unwrap_or_default());
    state.history = History::load();
    let timer = Mutex::new(state);
    let mut view = View::default();
    let art = OnceCell::new();
    thread::scope(|scope| {
        let (wake, changes) = mpsc::sync_channel(1);
        scope.spawn(|| run_timer(&timer, changes));
        Application::builder(config)
            .on_start(|host| {
                window::window_set_min_size(WIDTH, HEIGHT);
                desktop::activate_on_start();
                Art::register(&mut host.ui()).is_some_and(|icons| art.set(icons).is_ok())
            })
            .on_feedback(bell::on_feedback)
            .run(|f, i| {
                let mut t = timer.lock().unwrap();
                let before = (t.running, t.phase, t.started, t.settings);
                view.frame(f, i, &mut t, art.get().expect("startup registered icons"));
                if before != (t.running, t.phase, t.started, t.settings) {
                    // A pending wake already covers the latest state.
                    let _ = wake.try_send(());
                }
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use optics_app::{
        FeedbackKind, HeadlessApp, HeadlessConfig,
        ui::A11yRole::{Button, Label, TextField},
    };
    use std::cell::{Cell, RefCell};

    // A semantic label can be correct even when the renderer paints identical
    // missing-glyph boxes. Exercise the actual host font fallback at HiDPI.
    #[test]
    #[ignore = "requires a Simplified Chinese font visible to Fontconfig"]
    fn chinese_glyphs_render_distinctly() {
        let glyph = Cell::new("番");
        let mut app = HeadlessApp::new(
            Config::new("字体").unwrap().size(96, 96),
            HeadlessConfig::cpu().with_scale(2.),
            |f, _| {
                f.text(glyph.get()).size(32.).show();
            },
        )
        .unwrap();
        let mut frames = Vec::new();
        for c in ["番", "茄", "钟", "专", "注", "开", "始"] {
            glyph.set(c);
            app.step_frames(2, 0.016).unwrap();
            let pixels = app.read_pixels().unwrap();
            assert!(
                !frames.contains(&pixels),
                "重复字形 {c}，请检查 Fontconfig 中文字体和 XDG_DATA_HOME"
            );
            frames.push(pixels);
        }
    }

    #[test]
    fn timer_and_settings_interactions() {
        check_interactions(true);
    }

    #[test]
    fn muted_timer_allows_explicit_previews() {
        check_interactions(false);
    }

    fn check_interactions(sound: bool) {
        let mut view = View::default();
        let art = OnceCell::new();
        let mut timer = Timer::new(Settings {
            sound,
            ..Settings::default()
        });
        let feedback = RefCell::new(Vec::new());
        let mut app = HeadlessApp::builder(config().unwrap(), HeadlessConfig::cpu())
            .on_start(|host| {
                Art::register(&mut host.ui()).is_some_and(|icons| art.set(icons).is_ok())
            })
            .on_feedback(|event| {
                if event.kind == FeedbackKind::Custom {
                    feedback.borrow_mut().push(event);
                }
            })
            .start(|f, i| {
                view.frame(f, i, &mut timer, art.get().unwrap());
            })
            .unwrap();
        let step = |app: &mut HeadlessApp| app.step_frames(3, 0.016).unwrap();
        step(&mut app);
        assert_eq!(app.pixel_size(), (360, 510));
        assert!(app.find(Label, "25:00").is_some());
        app.click(Button, "累计专注 0 次  ›").unwrap();
        step(&mut app);
        assert!(app.find(Label, "近 7 天").is_some());
        if sound {
            app.press_key(key::ESCAPE, 0).unwrap();
        } else {
            app.click(Button, "返回").unwrap();
        }
        step(&mut app);
        for action in ["开始", "暂停", "继续", "暂停"] {
            app.click(Button, action).unwrap();
            step(&mut app);
        }
        if sound {
            assert_eq!(
                feedback.take(),
                [
                    Cue::Stage(Phase::Focus),
                    Cue::Pause,
                    Cue::Resume,
                    Cue::Pause
                ]
                .map(bell::feedback)
            );
        } else {
            assert!(feedback.borrow().is_empty());
        }
        app.click(Button, "设置").unwrap();
        step(&mut app);
        app.activate(Button, "短休息").unwrap();
        step(&mut app);
        assert_eq!(
            *feedback.borrow(),
            [bell::feedback(Cue::Stage(Phase::Short))]
        );
        app.type_into(TextField, "专注", "0").unwrap();
        step(&mut app);
        assert!(app.find(Label, "请按范围填写，轮数需为整数").is_some());
        app.click(Button, "恢复默认").unwrap();
        step(&mut app);
        assert!(
            app.find(Label, "当前倒计时不变，下阶段使用新时长")
                .is_some()
        );
        app.resize(480, 660).unwrap();
        step(&mut app);
        if sound {
            app.click(Button, "取消").unwrap();
        } else {
            app.press_key(key::ESCAPE, 0).unwrap();
        }
        step(&mut app);
        assert!(app.find(Button, "继续").is_some());
    }
}
