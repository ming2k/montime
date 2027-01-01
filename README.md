# <img src="data/icons/hicolor/scalable/apps/com.hihusky.montime.svg" width="40" alt=""> Montime

English · [简体中文](README.zh.md)

Montime is a Pomodoro timer for Linux desktops built with [Optics](https://github.com/ming2k/optics). Click **Start** to alternate automatically between focus sessions and breaks. The timer keeps running when another window covers it and stops when you quit.

![Montime timer, focus history and settings](docs/preview.en.png)

## Language

Montime supports English and Simplified Chinese. At startup it uses the first nonempty value of `MONTIME_LANG`, `LC_ALL`, `LC_MESSAGES` and `LANG`, in that order. Chinese locales such as `zh`, `zh_CN.UTF-8` and `zh-Hans` select Simplified Chinese. English is the default for all other locales and when no locale is set.

To override the language of the interface, window title and notifications, quit any running instance and use one of these commands.

```sh
MONTIME_LANG=en montime
MONTIME_LANG=zh montime
```

## Desktop integration

- The window title shows the remaining time, current phase and pause status, so you can check the timer in the window switcher.
- Montime sends a desktop notification when a phase ends on its own. Muting silences the chimes only. Skipping, pausing and previewing sounds never trigger notifications.
- Only one instance runs per D-Bus session. A second launch forwards the launcher's Wayland activation token to the existing window. The compositor decides whether to give it focus.
- Without a session bus, the timer still works, but single-instance handling and desktop notifications are unavailable. Notifications also require a desktop notification service.

## Sessions and sounds

The default schedule gives you 25 minutes of focus and a 5-minute break, with a 15-minute break after every fourth completed session. Fixed intervals save you from deciding when to stop each time. [Biwer et al.](https://doi.org/10.1111/bjep.12593) compared 24/6 and 12/3 schedules with self-directed breaks. The study does not establish a single best schedule for everyone. Adjust the intervals to suit your work.

- An orange dot marks the current focus session. Green dots mark completed sessions in this cycle. Skipped sessions do not count. The reset button on the left clears the timer and cycle progress while preserving your history.
- The timer runs silently between cues. Two rising tones signal a return to focus, two falling tones announce a short break, and a low, lingering tone marks a long break.
- Use the speaker button to toggle sounds. Turning sounds on previews the current phase. Turning them off stops playback. With sounds enabled, **Start** plays a chime, **Pause** plays a low wooden tap and **Resume** plays a higher tap. Each tap lasts about 0.4 seconds. You can preview the chimes in settings even while muted.
- Open settings with the sliders button at the top right. Decimal minutes are rounded to the nearest second. Saving keeps a running or paused countdown intact. Press Esc to cancel. Settings live in `$XDG_CONFIG_HOME/montime/settings`, which defaults to `~/.config/montime/settings`.

## Focus history

The window starts at 360 × 510 logical pixels and can be enlarged. Click **Focus sessions** below the timer to see counts and durations for today, the last seven days including today, and all time. The timer keeps running while you review your history.

When a focus session finishes, Montime records its completion time and duration in seconds. Totals exclude pauses, breaks and unfinished sessions. A session that crosses midnight counts toward the local date it ends. History persists across restarts. Unfinished countdowns do not resume.

Following the [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/), Montime stores history separately from settings in `$XDG_DATA_HOME/montime/focus.sqlite3`, defaulting to `~/.local/share/montime/focus.sqlite3`. Empty or relative XDG paths fall back to the defaults.

On the first launch after upgrading from v0.0.1, Montime imports settings and history independently from the old `pomodoro` directories. Existing `montime` files take precedence. The original files remain in place.

## Build and run

Montime runs on Linux with Wayland and a Vulkan 1.3 driver. The Chinese interface also needs a Chinese font. Building requires Rust 1.85+, Git, pkg-config, Meson 1.8+, Ninja, a compiler with C23 `#embed` support, libclang, slangc, spirv-val and the following development files.

- Wayland, wayland-protocols, libxkbcommon, Vulkan, libsystemd
- Fontconfig, FreeType, HarfBuzz, FriBidi
- ALSA, SQLite 3.38+, D-Bus

```sh
cargo build --locked --release
./target/release/montime
```

Cargo fetches Optics 0.0.124 from the lockfile and links it statically by default. No separate Optics checkout is needed. Your distribution provides SQLite and the other system libraries.

## Distribution packaging

The [data](data) directory contains the desktop assets. The application ID is `com.hihusky.montime`. The table assumes a `/usr` prefix.

| Source | Install location |
| --- | --- |
| `target/release/montime` | `/usr/bin/montime` |
| `data/com.hihusky.montime.desktop` | `/usr/share/applications/` |
| `data/com.hihusky.montime.metainfo.xml` | `/usr/share/metainfo/` |
| `data/icons/hicolor/` | `/usr/share/icons/hicolor/` preserving the size and `apps` subdirectories |
| `LICENSE`, `THIRD_PARTY_NOTICES` | `/usr/share/licenses/montime/` |

Icons are available as scalable SVG and as PNGs at 16, 24, 32, 48, 64, 128, 256 and 512 pixels. The default AppStream screenshot corresponds to [docs/preview.png](docs/preview.png). The desktop file, icons, AppStream, Wayland and D-Bus share the application ID. Distributions manage installation, upgrades and removal.

```sh
desktop-file-validate data/*.desktop
appstreamcli validate --strict --no-net data/*.metainfo.xml
```

## Tests

Run the timer, settings, history, waveform and UI interaction tests in both languages. The desktop test uses a private session bus to simulate a notification service and verify repeated launches.

```sh
for lang in en zh; do
    MONTIME_LANG=$lang cargo test --locked
    MONTIME_LANG=$lang dbus-run-session -- cargo test --locked desktop_session -- --ignored
done
```

Running `cargo test audio_output -- --ignored` plays sounds through the default ALSA device.

### Chinese fonts and test environments

Optics uses Fontconfig to discover host fonts. Run `fc-list :lang=zh-cn` to check for Chinese fonts and `cargo test chinese_glyphs_render_distinctly -- --ignored` to compare rendered glyphs.

History tests use temporary databases. Avoid pointing the entire process's `XDG_DATA_HOME` at an empty directory to isolate a database, as this also changes where Fontconfig looks for user fonts.

## Linked worktree

Keep SDK path overrides in the linked `montime-local` worktree.
Cargo reads `.cargo/config.toml` automatically. Use `--config .cargo/local.toml`
for an explicit override. Both files are ignored. Review `git diff --cached`
before committing and keep path-based lockfile changes out of `main`.
