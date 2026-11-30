//! Generates small chiptune-style WAV assets used by the game.
//!
//! Run with: `cargo run --bin make_audio`
//! You can replace any generated WAV with your own file of the same name.

use std::fs;
use std::path::Path;

const RATE: u32 = 22_050;

fn write_wav(path: &str, samples: &[i16]) {
    let data_len = samples.len() as u32 * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);

    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }

    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).expect("cannot create audio folder");
    }
    fs::write(path, bytes).unwrap_or_else(|e| panic!("cannot write {path}: {e}"));
}

fn render<F: FnMut(f32) -> f32>(duration: f32, mut f: F) -> Vec<i16> {
    let n = (RATE as f32 * duration) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let v = f(t).clamp(-1.0, 1.0);
            (v * 32_767.0) as i16
        })
        .collect()
}

struct Noise {
    state: u64,
}

impl Noise {
    fn new(seed: u64) -> Self {
        Self { state: seed | 1 }
    }

    fn next(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        ((x & 0xffff) as f32 / 32_767.5) - 1.0
    }
}

fn square(phase: f32, duty: f32) -> f32 {
    if phase.fract() < duty { 1.0 } else { -1.0 }
}

fn sweep(t: f32, dur: f32, from: f32, to: f32) -> f32 {
    from + (to - from) * (t / dur)
}

fn shoot() -> Vec<i16> {
    let dur = 0.09;
    render(dur, |t| {
        let freq = sweep(t, dur, 1_050.0, 520.0);
        let env = (-t * 34.0).exp();
        square(t * freq, 0.35) * env * 0.32
    })
}

fn hit() -> Vec<i16> {
    let dur = 0.08;
    let mut noise = Noise::new(11);
    render(dur, |t| {
        let env = (-t * 42.0).exp();
        noise.next() * env * 0.26
    })
}

fn explosion() -> Vec<i16> {
    let dur = 0.48;
    let mut noise = Noise::new(29);
    render(dur, |t| {
        let env = (-t * 7.5).exp();
        let rumble = (t * 72.0).sin() * (-t * 9.0).exp();
        (noise.next() * 0.65 + rumble * 0.5) * env * 0.42
    })
}

fn player_hit() -> Vec<i16> {
    let dur = 0.55;
    let mut noise = Noise::new(47);
    render(dur, |t| {
        let freq = sweep(t, dur, 480.0, 70.0);
        let env = (-t * 5.0).exp();
        (square(t * freq, 0.5) * 0.5 + noise.next() * 0.5) * env * 0.4
    })
}

fn pickup() -> Vec<i16> {
    let dur = 0.24;
    render(dur, |t| {
        let step = (t / 0.08) as usize;
        let notes = [659.25, 880.0, 1_176.0];
        let freq = notes[step.min(2)];
        let local = t - step as f32 * 0.08;
        let env = (-local * 22.0).exp() * (local / 0.006).min(1.0);
        square(t * freq, 0.25) * env * 0.26
    })
}

fn loop_sfx() -> Vec<i16> {
    let dur = 0.3;
    let mut noise = Noise::new(83);
    render(dur, |t| {
        let p = t / dur;
        let env = (p * std::f32::consts::PI).sin().powf(1.4);
        let freq = sweep(t, dur, 300.0, 1_400.0);
        (noise.next() * 0.7 + square(t * freq, 0.5) * 0.3) * env * 0.24
    })
}

fn warning() -> Vec<i16> {
    let dur = 0.62;
    render(dur, |t| {
        let step = (t / 0.155) as usize % 4;
        let notes = [440.0, 660.0, 440.0, 880.0];
        let env = (-t * 1.2).exp();
        square(t * notes[step], 0.4) * env * 0.22
    })
}

fn clear() -> Vec<i16> {
    let dur = 0.72;
    render(dur, |t| {
        let step = (t / 0.12) as usize;
        let notes = [523.25, 659.25, 783.99, 1_046.5, 783.99, 659.25];
        let freq = notes[step.min(notes.len() - 1)];
        let local = t - step as f32 * 0.12;
        let env = (-local * 12.0).exp();
        square(t * freq, 0.3) * env * 0.24
    })
}

/// 16 beats at 120 BPM = 8 seconds, loops seamlessly enough for a chiptune bed.
fn bgm() -> Vec<i16> {
    let dur = 8.0;
    let bass_notes = [
        55.0, 55.0, 65.41, 65.41, 73.42, 73.42, 65.41, 55.0, 55.0, 55.0, 65.41, 65.41, 82.41,
        82.41, 73.42, 65.41,
    ];
    let lead_notes = [
        220.0, 277.18, 329.63, 277.18, 246.94, 293.66, 349.23, 293.66, 220.0, 277.18, 329.63,
        392.0, 349.23, 293.66, 246.94, 220.0,
    ];
    let mut noise = Noise::new(1942);

    render(dur, |t| {
        let beat = 0.5;
        let step = (t / beat) as usize % 16;
        let local = t - step as f32 * beat;

        let step_env = (local / 0.008).min(1.0) * (-local * 5.5).exp();
        let bass = square(t * bass_notes[step], 0.5) * step_env * 0.13;

        let lead_local = local % 0.25;
        let lead_env = (lead_local / 0.005).min(1.0) * (-lead_local * 12.0).exp();
        let lead = square(t * lead_notes[step], 0.25) * lead_env * 0.075;

        let hat_env = (-local * 28.0).exp();
        let hat = noise.next() * hat_env * 0.035;

        let fade = (t / 0.05).min(1.0) * ((dur - t) / 0.05).min(1.0);
        (bass + lead + hat) * fade
    })
}

fn main() {
    fs::create_dir_all("assets/sfx").expect("cannot create assets/sfx/");

    let files: &[(&str, Vec<i16>)] = &[
        ("assets/sfx/shoot.wav", shoot()),
        ("assets/sfx/hit.wav", hit()),
        ("assets/sfx/explosion.wav", explosion()),
        ("assets/sfx/player_hit.wav", player_hit()),
        ("assets/sfx/pickup.wav", pickup()),
        ("assets/sfx/loop.wav", loop_sfx()),
        ("assets/sfx/warning.wav", warning()),
        ("assets/sfx/clear.wav", clear()),
        ("assets/bgm.wav", bgm()),
    ];

    for (path, samples) in files {
        write_wav(path, samples);
        println!("Wrote {path} ({} samples)", samples.len());
    }
}
