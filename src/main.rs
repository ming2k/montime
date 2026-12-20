mod art;
mod bell;
mod timer;

use art::*;
use optics_app::{
    ui::{Align::Center, Color, IconId, TextBuf, Theme},
    window, Application, Config, Frame, Input,
};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};
use timer::{Phase, Settings, Timer};

struct View {
    art: Option<Art>,
    edit: Option<[TextBuf; 4]>,
    save_error: bool,
}
fn fields(s: Settings) -> [TextBuf; 4] {
    s.fields().map(|v| TextBuf::new(32, &v))
}
fn button(f: &mut Frame, id: &str, icon: IconId) -> bool {
    f.icon_action(id, icon)
        .tooltip(id)
        .subtle()
        .size(40., 40.)
        .show()
        .clicked
}
fn space(f: &mut Frame) {
    f.flex(1.);
    f.spacer(0.);
}
impl View {
    fn new() -> Self {
        Self {
            art: None,
            edit: None,
            save_error: false,
        }
    }
    fn frame(&mut self, f: &mut Frame, input: &Input, t: &mut Timer) {
        let now = Instant::now();
        if let Some(p) = t.tick(now) {
            bell::ring(p)
        }
        if self.art.is_none() {
            f.set_theme(
                Theme::light()
                    .with_bg(paper())
                    .with_fg(ink())
                    .with_accent(accent())
                    .with_surface_sunken(Color::rgb(232, 236, 227))
                    .with_hover(Color::rgb(228, 234, 224))
                    .with_border(Color::rgb(204, 213, 202))
                    .with_corner_radius(22.)
                    .with_font_size(16.)
                    .with_icon_size(25.),
            );
            self.art = Some(Art::new(f));
        }
        let (w, h) = input.display_size();
        let editing = self.edit.is_some();
        let before = (t.phase, t.running, t.settings);
        f.column()
            .width(w)
            .height(h)
            .bg(paper())
            .cross(Center)
            .gap(0.)
            .show(|f| {
                space(f);
                f.column()
                    .width((w - 36.).min(420.))
                    .cross(Center)
                    .gap(0.)
                    .show(|f| {
                        if editing {
                            self.settings(f, input, t)
                        } else {
                            self.home(f, t, now, w, h)
                        }
                        if self.save_error {
                            f.label("无法保存设置，本次运行仍然有效");
                        }
                    });
                space(f);
            });
        if editing != self.edit.is_some() || before != (t.phase, t.running, t.settings) {
            window::request_animation_frame()
        }
        if t.running {
            let ms = t.remaining.as_millis() as u32;
            window::schedule_wake_ms(ms.saturating_sub(1) % 1000 + 1);
        }
    }
    fn home(&mut self, f: &mut Frame, t: &mut Timer, now: Instant, w: f32, h: f32) {
        let art = self.art.as_ref().unwrap();
        let compact = h < 600.;
        f.row()
            .width((w - 60.).min(420.))
            .cross(Center)
            .gap(4.)
            .show(|f| {
                f.text("番茄钟").size(18.).weight(600.).show();
                space(f);
                if button(
                    f,
                    if t.settings.sound {
                        "静音"
                    } else {
                        "开启铃声"
                    },
                    art.sound[t.settings.sound as usize],
                ) {
                    if let Some(phase) = t.toggle_sound() {
                        bell::ring(phase);
                    } else {
                        bell::silence();
                    }
                    self.save_error = t.settings.save().is_err();
                }
                if button(f, "设置", art.settings) {
                    self.edit = Some(fields(t.settings))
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
            if button(f, "重置全部", art.reset) {
                *t = Timer::new(t.settings)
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
                if let Some(phase) = t.toggle(now) {
                    bell::ring(phase);
                }
            }
            if button(f, "跳过此阶段", art.skip) {
                t.advance(false);
            }
        });
        f.spacer(28.);
        f.text(&format!("已完成 {} 次专注", t.total))
            .size(14.)
            .color(muted())
            .show();
    }
    fn settings(&mut self, f: &mut Frame, input: &Input, t: &mut Timer) {
        let w = input.display_size().0;
        let draft = self.edit.as_mut().unwrap();
        let mut cancel = input.pressed_keys().any(|k| k.key == 256 && k.pressed);
        f.row().width((w - 60.).min(420.)).cross(Center).show(|f| {
            f.text("计时设置").size(22.).weight(600.).show();
            space(f);
            cancel |= f.action("取消").subtle().show().clicked;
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
            f.row()
                .width((w - 60.).min(420.))
                .cross(Center)
                .gap(8.)
                .show(|f| {
                    f.label(title);
                    space(f);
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
        f.row()
            .width((w - 60.).min(420.))
            .cross(Center)
            .gap(4.)
            .show(|f| {
                f.label("试听");
                space(f);
                for p in [Phase::Focus, Phase::Short, Phase::Long] {
                    if f.action(p.name()).subtle().show().clicked {
                        bell::ring(p)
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
                    self.save_error = s.save().is_err();
                    cancel = true;
                }
            }
        });
        if cancel {
            self.edit = None
        }
    }
}

fn config() -> Config {
    Config::new("番茄钟").unwrap().size(480, 660)
}
fn main() -> Result<(), optics_app::RunError> {
    let timer = Arc::new(Mutex::new(Timer::new(Settings::load().unwrap_or_default())));
    // The compositor can stop delivering frames when the window is hidden.
    let background = timer.clone();
    let worker = thread::spawn(move || loop {
        let wait = {
            let mut t = background.lock().unwrap();
            if let Some(p) = t.tick(Instant::now()) {
                bell::ring(p)
            }
            t.running.then_some(t.remaining)
        };
        if let Some(d) = wait {
            thread::park_timeout(d)
        } else {
            thread::park()
        }
    });
    let mut view = View::new();
    Application::builder(config())
        .on_start(|_| {
            window::window_set_min_size(360, 510);
            true
        })
        .run(move |f, i| {
            let mut t = timer.lock().unwrap();
            let before = (t.running, t.phase);
            view.frame(f, i, &mut t);
            if before != (t.running, t.phase) {
                worker.thread().unpark()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use optics_app::{HeadlessApp, HeadlessConfig};

    use optics_app::ui::A11yRole::{Button, Label, TextField};

    #[test]
    fn timer_and_settings_interactions() {
        let mut view = View::new();
        let mut timer = Timer::new(Settings {
            sound: false,
            ..Settings::default()
        });
        let mut app = HeadlessApp::new(config(), HeadlessConfig::cpu(), |f, i| {
            view.frame(f, i, &mut timer)
        })
        .unwrap();
        let step = |app: &mut HeadlessApp| app.step_frames(3, 0.016).unwrap();
        step(&mut app);
        assert!(app.find(Label, "25:00").is_some());
        for action in ["开始", "暂停", "继续", "暂停"] {
            app.click(Button, action).unwrap();
            step(&mut app);
        }
        let settings = app
            .accessibility_nodes()
            .into_iter()
            .filter(|n| n.role == Button)
            .max_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x))
            .unwrap()
            .bounds;
        app.click_at(settings.x + settings.w / 2., settings.y + settings.h / 2.)
            .unwrap();
        step(&mut app);
        app.click(TextField, "专注").unwrap();
        app.type_text("0").unwrap();
        step(&mut app);
        assert!(app.find(Label, "请按范围填写，轮数需为整数").is_some());
        app.click(Button, "恢复默认").unwrap();
        step(&mut app);
        assert!(app
            .find(Label, "当前倒计时不变，下阶段使用新时长")
            .is_some());
        app.resize(360, 510).unwrap();
        step(&mut app);
        app.click(Button, "取消").unwrap();
        step(&mut app);
        assert!(app.find(Button, "继续").is_some());
    }
}
