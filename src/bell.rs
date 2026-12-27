use crate::i18n::LANG;
use crate::timer::{Cue, Phase};
use alsa::{
    Direction, ValueOr,
    pcm::{Access, Format, HwParams, PCM},
};

use optics_app::{FeedbackEvent, FeedbackKind};
use std::sync::atomic::{AtomicUsize, Ordering};

// Custom tags are local to this application. Ignore ordinary widget feedback.
const SILENCE: u32 = 0;
const SOUNDS: [Cue; 5] = [
    Cue::Stage(Phase::Focus),
    Cue::Stage(Phase::Short),
    Cue::Stage(Phase::Long),
    Cue::Pause,
    Cue::Resume,
];

pub fn feedback(cue: Cue) -> FeedbackEvent {
    let index = SOUNDS
        .iter()
        .position(|&sound| sound == cue)
        .expect("registered sound");
    FeedbackEvent::custom(index as u32 + 1, 0.)
}

pub fn silence_feedback() -> FeedbackEvent {
    FeedbackEvent::custom(SILENCE, 0.)
}

pub fn on_feedback(event: FeedbackEvent) {
    if event.kind != FeedbackKind::Custom {
        return;
    }
    match event.tag {
        SILENCE => silence(),
        tag => {
            if let Some(&cue) = SOUNDS.get(tag as usize - 1) {
                ring(cue);
            }
        }
    }
}

// Any newer cue or mute request supersedes the current preview.
static GENERATION: AtomicUsize = AtomicUsize::new(0);
fn silence() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}
const RATE: u32 = 48000;
fn wood_tone(hz: f32) -> Vec<i16> {
    // A short, hollow strike. The inharmonic overtones fade before the body.
    (0..RATE * 2 / 5)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let a = t * hz * std::f32::consts::TAU;
            let attack = 1. - (-t / 0.003).exp();
            let body = a.sin() * (-t / 0.078).exp();
            let strike = 0.32 * (2.71 * a).sin() * (-t / 0.031).exp()
                + 0.14 * (4.23 * a).sin() * (-t / 0.014).exp();
            let fade = ((0.4 - t) / 0.015).min(1.);
            (5400. * 0.46 * attack * (body + strike) * fade) as i16
        })
        .collect()
}
fn samples(cue: Cue) -> Vec<i16> {
    match cue {
        Cue::Pause => wood_tone(329.63),
        Cue::Resume => wood_tone(493.88),
        Cue::Stage(phase) => phase_samples(phase),
    }
}
fn phase_samples(phase: Phase) -> Vec<i16> {
    // (onset, fundamental, decay). A soft attack avoids a click at onset.
    let notes: &[(f32, f32, f32)] = match phase {
        Phase::Focus => &[(0., 440., 0.28), (0.32, 659.25, 0.42)],
        Phase::Short => &[(0., 523.25, 0.35), (0.4, 392., 0.55)],
        Phase::Long => &[(0., 261.63, 0.85), (0.65, 196., 1.05)],
    };
    let length = if phase == Phase::Long { 5. } else { 2.8 };
    (0..(length * RATE as f32) as usize)
        .map(|i| {
            let time = i as f32 / RATE as f32;
            let mut wave = 0.;
            for &(start, hz, decay) in notes {
                let t = time - start;
                if t < 0. {
                    continue;
                }
                let a = t * hz * std::f32::consts::TAU;
                let env = (1. - (-t * 105.).exp()) * (-t / decay).exp();
                wave += env * (a.sin() + 0.22 * (a * 2.01).sin() + 0.09 * env * (a * 3.97).sin());
            }
            (wave * 5400. * ((length - time) * 10.).min(1.)) as i16
        })
        .collect()
}
fn play(cue: Cue, generation: usize) -> Result<(), alsa::Error> {
    let data = samples(cue);
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    let pcm = PCM::new("default", Direction::Playback, false)?;
    {
        let hw = HwParams::any(&pcm)?;
        hw.set_channels(1)?;
        hw.set_rate(RATE, ValueOr::Nearest)?;
        hw.set_format(Format::s16())?;
        hw.set_access(Access::RWInterleaved)?;
        hw.set_buffer_time_near(100_000, ValueOr::Nearest)?;
        pcm.hw_params(&hw)?;
    }
    let io = pcm.io_i16()?;
    let mut offset = 0;
    while offset < data.len() {
        if GENERATION.load(Ordering::Relaxed) != generation {
            return pcm.drop();
        }
        let n = io.writei(&data[offset..(offset + 2048).min(data.len())])?;
        if n == 0 {
            break;
        }
        offset += n;
    }
    pcm.drain()
}
pub fn ring(cue: Cue) {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        if let Err(e) = play(cue, generation) {
            eprintln!("{}: {e}", LANG.audio())
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_cues_are_quiet_and_have_distinct_pitches() {
        let peak = |data: &[i16]| data.iter().map(|v| v.abs()).max().unwrap() as f32;
        let reference = peak(&phase_samples(Phase::Focus));
        for (cue, hz) in [(Cue::Pause, 330.), (Cue::Resume, 494.)] {
            let data = samples(cue);
            assert_eq!(data.len(), 19200);
            assert_eq!((data[0], data[data.len() - 1]), (0, 0));
            let ratio = peak(&data) / reference;
            assert!((0.30..=0.40).contains(&ratio), "{ratio}");
            let crossings = data.windows(2).filter(|x| x[0] <= 0 && x[1] > 0).count();
            assert!((crossings as f32 / 0.4 - hz).abs() < 6.);
        }
    }
    #[test]
    #[ignore = "requires an ALSA output device"]
    fn interaction_audio_output() {
        play(Cue::Pause, 0).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(250));
        play(Cue::Resume, 0).unwrap();
    }
    #[test]
    fn cues_are_distinct_and_fade_to_silence() {
        let [focus, short, long] = [Phase::Focus, Phase::Short, Phase::Long].map(phase_samples);
        assert_ne!(focus, short);
        assert!(long.len() > short.len());
        for data in [focus, short, long] {
            assert_eq!(data[0], 0);
            assert_eq!(data.last(), Some(&0));
            assert!((3000..12000).contains(&data.iter().map(|v| v.abs()).max().unwrap()));
        }
    }
    #[test]
    #[ignore = "requires an ALSA output device"]
    fn audio_output() {
        for p in [Phase::Focus, Phase::Short, Phase::Long] {
            play(Cue::Stage(p), 0).unwrap();
        }
    }
}
