use crate::timer::{Phase, Timer};
use dbus::{
    arg::{PropMap, Variant, prop_cast},
    blocking::{Connection, stdintf::org_freedesktop_dbus::RequestNameReply},
    channel::{MatchingReceiver, Sender},
    message::MatchRule,
};
use optics_app::window;
use std::{env, thread, time::Duration};

pub const APP_ID: &str = "io.github.ming2k.pomodoro";
const OBJECT: &str = "/io/github/ming2k/pomodoro";
const APPLICATION: &str = "org.freedesktop.Application";
const TIMEOUT: Duration = Duration::from_secs(2);

fn token() -> Option<String> {
    env::var("XDG_ACTIVATION_TOKEN")
        .ok()
        .filter(|s| !s.is_empty())
}

pub fn activate_on_start() {
    if let Some(token) = token() {
        window::window_activate_with_token(&token);
    }
}

// Claim the session name before opening the history database or creating a window.
pub fn primary_instance() -> Result<bool, dbus::Error> {
    let bus = Connection::new_session()?;
    if bus.request_name(APP_ID, false, false, true)? != RequestNameReply::PrimaryOwner {
        let mut data = PropMap::new();
        if let Some(token) = token() {
            data.insert("activation-token".into(), Variant(Box::new(token)));
        }
        let proxy = bus.with_proxy(APP_ID, OBJECT, TIMEOUT);
        let result: Result<(), _> = proxy.method_call(APPLICATION, "Activate", (data,));
        if let Err(err) = result {
            eprintln!("番茄钟已运行，无法激活窗口：{err}");
        }
        return Ok(false);
    }

    let rule = MatchRule::new_method_call()
        .with_path(OBJECT)
        .with_interface(APPLICATION)
        .with_member("Activate");
    bus.start_receive(
        rule,
        Box::new(|msg, bus| {
            if let Ok(data) = msg.read1::<PropMap>() {
                if let Some(token) = prop_cast::<String>(&data, "activation-token").cloned() {
                    window::post_to_main_thread(move || {
                        window::window_activate_with_token(&token);
                    });
                }
            }
            let _ = bus.send(msg.method_return());
            true
        }),
    );
    thread::spawn(
        move || {
            while bus.process(Duration::from_secs(60)).is_ok() {}
        },
    );
    Ok(true)
}

pub fn title(t: &Timer) -> String {
    if !t.started && t.phase == Phase::Focus {
        return "番茄钟".into();
    }
    let paused = if t.started && !t.running {
        "已暂停 · "
    } else {
        ""
    };
    format!("{paused}{} · {} · 番茄钟", t.clock(), t.phase.name())
}

// A slow or unavailable notification daemon must never hold the timer lock.
pub fn notify(phase: Phase, clock: String) {
    thread::spawn(move || {
        if let Err(err) = send_notification(phase, &clock) {
            eprintln!("无法发送桌面通知：{err}");
        }
    });
}

fn send_notification(phase: Phase, clock: &str) -> Result<(), dbus::Error> {
    let bus = Connection::new_session()?;
    let proxy = bus.with_proxy(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        TIMEOUT,
    );
    let summary = match phase {
        Phase::Focus => "休息结束，开始专注",
        Phase::Short => "专注完成，休息一下",
        Phase::Long => "本轮完成，开始长休息",
    };
    let body = format!("{} · {clock}", phase.name());
    let mut hints = PropMap::new();
    hints.insert("desktop-entry".into(), Variant(Box::new(APP_ID.to_owned())));
    hints.insert("suppress-sound".into(), Variant(Box::new(true)));
    let _: (u32,) = proxy.method_call(
        "org.freedesktop.Notifications",
        "Notify",
        (
            "番茄钟",
            0u32,
            APP_ID,
            summary,
            body,
            Vec::<String>::new(),
            hints,
            -1i32,
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::Settings;
    use std::time::Instant;

    #[test]
    fn title_tracks_pause_phase_and_reset() {
        let mut t = Timer::new(Settings::default());
        let now = Instant::now();
        assert_eq!(title(&t), "番茄钟");
        t.toggle(now);
        assert_eq!(title(&t), "25:00 · 专注 · 番茄钟");
        let later = now + Duration::from_millis(1250);
        t.tick(later);
        t.toggle(later);
        assert_eq!(title(&t), "已暂停 · 24:59 · 专注 · 番茄钟");
        t.toggle(later);
        t.advance(None);
        assert_eq!(title(&t), "05:00 · 短休息 · 番茄钟");
        t.reset();
        assert_eq!(title(&t), "番茄钟");
    }

    #[test]
    #[ignore = "run under dbus-run-session with a private session bus"]
    fn desktop_session() {
        assert!(primary_instance().unwrap());
        assert!(!primary_instance().unwrap());

        let bus = Connection::new_session().unwrap();
        assert_eq!(
            bus.request_name("org.freedesktop.Notifications", false, false, true)
                .unwrap(),
            RequestNameReply::PrimaryOwner
        );
        let mut t = Timer::new(Settings::default());
        t.toggle_sound();
        let now = Instant::now();
        t.toggle(now);
        let deadline = now + Duration::from_secs(1500);
        crate::tick(&mut t, deadline);
        crate::tick(&mut t, deadline);
        loop {
            let msg = bus
                .channel()
                .blocking_pop_message(TIMEOUT)
                .unwrap()
                .expect("missing notification");
            if msg.member().as_deref() != Some("Notify") {
                continue;
            }
            let (_, _, icon, summary, body, _, hints, _): (
                String,
                u32,
                String,
                String,
                String,
                Vec<String>,
                PropMap,
                i32,
            ) = msg.read_all().unwrap();
            assert_eq!(icon, APP_ID);
            assert_eq!(summary, "专注完成，休息一下");
            assert_eq!(body, "短休息 · 05:00");
            assert_eq!(
                prop_cast::<String>(&hints, "desktop-entry").unwrap(),
                APP_ID
            );
            assert_eq!(prop_cast::<bool>(&hints, "suppress-sound"), Some(&true));
            bus.send(msg.method_return().append1(1u32)).unwrap();
            bus.channel().flush();
            break;
        }
        assert!(
            bus.channel()
                .blocking_pop_message(Duration::from_millis(100))
                .unwrap()
                .is_none()
        );
    }
}
