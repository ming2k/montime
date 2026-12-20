use crate::timer::Phase;
use alsa::{
    pcm::{Access, Format, HwParams, PCM},
    Direction, ValueOr,
};

use std::sync::atomic::{AtomicUsize, Ordering};
// Any newer cue or mute request supersedes the current preview.
static GENERATION: AtomicUsize = AtomicUsize::new(0);
pub fn silence() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}
const RATE: u32 = 48000;
fn samples(phase: Phase) -> Vec<i16> {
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
fn play(phase: Phase, generation: usize) -> Result<(), alsa::Error> {
    let data = samples(phase);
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
pub fn ring(phase: Phase) {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        if let Err(e) = play(phase, generation) {
            eprintln!("铃声播放失败 {e}")
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues_are_distinct_and_fade_to_silence() {
        let [focus, short, long] = [Phase::Focus, Phase::Short, Phase::Long].map(samples);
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
            play(p, 0).unwrap();
        }
    }
}
