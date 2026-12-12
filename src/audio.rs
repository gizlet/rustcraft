//! Sound: every effect and the music are synthesized in code at start, so
//! nothing is recorded or borrowed. A device without sound still plays.

use crate::content::Sfx;
use crate::math::{Rng, V3};
use crate::mobs::Kind;
use raylib_sys as ffi;
use std::collections::HashMap;
use std::f32::consts::TAU;
#[cfg(not(target_os = "emscripten"))]
use std::sync::mpsc::{channel, Receiver};

const RATE: u32 = 22050;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum S {
    Dig(u8),
    Break(u8),
    Place(u8),
    Step(u8),
    Hurt,
    Pop,
    Eat,
    Bow,
    Fire,
    Door,
    ToolBreak,
    Click,
    Craft,
    Chime,
    Mob(u8),
    MobHurt,
    Splash,
}

fn sfx_index(s: Sfx) -> u8 {
    s as u8
}

pub fn material(id: u8) -> u8 {
    sfx_index(crate::content::block(id).sfx)
}

/// One synthesized effect as samples.
fn synth(s: S, rng: &mut Rng) -> Vec<f32> {
    let n = |secs: f32| (secs * RATE as f32) as usize;
    let mut out;
    let noise_burst = |len: usize, lp: f32, decay: f32, rng: &mut Rng| -> Vec<f32> {
        let mut v = Vec::with_capacity(len);
        let mut y = 0.0;
        for i in 0..len {
            let t = i as f32 / len as f32;
            let x = rng.f() * 2.0 - 1.0;
            y += (x - y) * lp;
            v.push(y * (1.0 - t).powf(decay));
        }
        v
    };
    match s {
        S::Dig(m) | S::Break(m) | S::Step(m) | S::Place(m) => {
            let (lp, tone): (f32, f32) = match m {
                0 => (0.55, 900.0),  // stone
                1 => (0.12, 120.0),  // dirt
                2 => (0.22, 0.0),    // grass
                3 => (0.25, 190.0),  // wood
                4 => (0.35, 0.0),    // sand
                5 => (0.18, 0.0),    // snow
                6 => (0.8, 2400.0),  // glass
                7 => (0.08, 0.0),    // wool
                _ => (0.3, 0.0),     // plant
            };
            let (len, amp, decay) = match s {
                S::Break(_) => (n(0.22), 0.9, 2.0),
                S::Place(_) => (n(0.09), 0.8, 2.5),
                S::Step(_) => (n(0.05), 0.35, 2.0),
                _ => (n(0.07), 0.5, 2.5),
            };
            out = noise_burst(len, lp, decay, rng);
            if tone > 0.0 {
                for (i, v) in out.iter_mut().enumerate() {
                    let t = i as f32 / RATE as f32;
                    let env = (1.0 - i as f32 / len as f32).powf(3.0);
                    *v = *v * 0.6 + (t * tone * TAU).sin() * env * 0.5;
                }
            }
            for v in out.iter_mut() {
                *v *= amp;
            }
        }
        S::Hurt => {
            out = (0..n(0.18))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 320.0 - t * 900.0;
                    ((t * f * TAU).sin() * 0.7 + (t * f * 2.0 * TAU).sin() * 0.2) * (1.0 - t / 0.18).powf(1.5) * 0.6
                })
                .collect();
        }
        S::Pop => {
            out = (0..n(0.08))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (900.0 + t * 6000.0) * TAU).sin() * (1.0 - t / 0.08) * 0.35
                })
                .collect();
        }
        S::Eat => {
            out = noise_burst(n(0.35), 0.3, 0.5, rng);
            for (i, v) in out.iter_mut().enumerate() {
                let t = i as f32 / RATE as f32;
                *v *= ((t * 18.0 * TAU).sin() * 0.5 + 0.5).powf(3.0) * 0.8;
            }
        }
        S::Bow => {
            out = (0..n(0.3))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * 220.0 * TAU).sin() + (t * 440.0 * TAU).sin() * 0.4) * (-t * 14.0).exp() * 0.5
                })
                .collect();
        }
        S::Fire => {
            out = noise_burst(n(0.5), 0.06, 1.0, rng);
            for (i, v) in out.iter_mut().enumerate() {
                let t = i as f32 / n(0.5) as f32;
                *v *= (t * 3.0).min(1.0) * 1.2;
            }
        }
        S::Door => {
            out = (0..n(0.2))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * 140.0 * TAU).sin() * 0.6 + (t * 97.0 * TAU).sin() * 0.4) * (-t * 18.0).exp() * 0.8
                })
                .collect();
        }
        S::ToolBreak => {
            out = (0..n(0.4))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * 1250.0 * TAU).sin() * 0.5 + (t * 1873.0 * TAU).sin() * 0.3) * (-t * 9.0).exp() * 0.5
                })
                .collect();
        }
        S::Click => {
            out = (0..n(0.03)).map(|i| ((i as f32 / RATE as f32) * 1800.0 * TAU).sin() * (1.0 - i as f32 / n(0.03) as f32) * 0.25).collect();
        }
        S::Craft | S::Chime => {
            let notes: &[f32] = if s == S::Chime { &[784.0, 1175.0] } else { &[1047.0] };
            let len = n(0.7);
            out = vec![0.0; len];
            for (k, f) in notes.iter().enumerate() {
                let start = k * n(0.12);
                for i in start..len {
                    let t = (i - start) as f32 / RATE as f32;
                    out[i] += ((t * f * TAU).sin() + (t * f * 3.0 * TAU).sin() * 0.15) * (-t * 5.0).exp() * 0.3;
                }
            }
        }
        S::Mob(k) => {
            out = match k {
                0 => (0..n(0.22))
                    .map(|i| {
                        let t = i as f32 / RATE as f32;
                        let f = 1400.0 + (t * 40.0).sin() * 300.0 + t * 2000.0;
                        (t * f * TAU).sin() * (1.0 - t / 0.22) * 0.3
                    })
                    .collect(),
                1 => (0..n(0.7))
                    .map(|i| {
                        let t = i as f32 / RATE as f32;
                        let f = 92.0 + (t * 5.0 * TAU).sin() * 4.0;
                        let env = (t * 8.0).min(1.0) * (1.0 - t / 0.7);
                        ((t * f * TAU).sin() * 0.6 + (t * f * 2.0 * TAU).sin() * 0.3 + (t * f * 3.0 * TAU).sin() * 0.1) * env * 0.6
                    })
                    .collect(),
                2 => (0..n(0.25))
                    .map(|i| {
                        let t = i as f32 / RATE as f32;
                        (t * (620.0 - t * 800.0) * TAU).sin() * (1.0 - t / 0.25) * 0.3
                    })
                    .collect(),
                3 => {
                    let mut v = noise_burst(n(0.6), 0.05, 0.6, rng);
                    for (i, x) in v.iter_mut().enumerate() {
                        let t = i as f32 / RATE as f32;
                        *x = (*x * 2.0 + (t * 110.0 * TAU).sin() * 0.4) * ((t * 9.0 * TAU).sin() * 0.3 + 0.7) * 0.6;
                    }
                    v
                }
                4 => {
                    let mut v = Vec::new();
                    for _ in 0..4 {
                        v.extend(noise_burst(n(0.02), 0.9, 2.0, rng).iter().map(|x| x * 0.5));
                        v.extend(std::iter::repeat_n(0.0, n(0.04)));
                    }
                    v
                }
                6..=8 => {
                    // A rising mew, a short yap, and a wavering whinny.
                    let seconds = [0.48, 0.19, 0.76][k as usize - 6];
                    let mut phase = 0.0;
                    (0..n(seconds)).map(|i| {
                        let t = i as f32 / RATE as f32;
                        let u = t / seconds;
                        let pitch = match k {
                            6 => 455.0 + 230.0 * (u * 4.0).sin(),
                            7 => 405.0 - u * 235.0,
                            _ => 390.0 - 180.0 * u + 42.0 * (t * TAU * 12.0).sin(),
                        };
                        phase += pitch * TAU / RATE as f32;
                        let env = (u * 14.0).min(1.0) * (1.0 - u);
                        (phase.sin() + 0.35 * (phase * 2.0).sin() + 0.16 * (phase * 3.0).sin()) * env * 0.25
                    }).collect()
                }
                _ => {
                    let mut v = noise_burst(n(0.8), 0.1, 0.8, rng);
                    for (i, x) in v.iter_mut().enumerate() {
                        let t = i as f32 / RATE as f32;
                        *x = *x * ((t * 2.5 * TAU).sin() * 0.5 + 0.5) + (t * 660.0 * TAU).sin() * 0.05 * (1.0 - t / 0.8);
                    }
                    v
                }
            };
        }
        S::MobHurt => {
            out = (0..n(0.12))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (500.0 - t * 1500.0) * TAU).sin() * (1.0 - t / 0.12) * 0.4
                })
                .collect();
        }
        S::Splash => {
            out = noise_burst(n(0.4), 0.4, 1.5, rng);
        }
    }
    out
}

/// A slow piece of generated music: a pentatonic melody over soft chords.
struct Composition {
    rng: Rng,
    seed: u64,
    secs: f32,
    out: Vec<f32>,
    t: f32,
    deg: i32,
    bar: usize,
}

impl Composition {
    fn new(seed: u64, secs: f32) -> Self {
        Self { rng: Rng::new(seed), seed, secs, out: vec![0.0; (secs * RATE as f32) as usize], t: 1.0, deg: 5, bar: 0 }
    }

    /// Compose one beat so a browser can share the work across animation frames.
    fn beat(&mut self) -> bool {
        if self.t >= self.secs - 4.0 {
            return false;
        }
        let scales: [&[f32]; 3] = [&[0.0, 2.0, 4.0, 7.0, 9.0], &[0.0, 3.0, 5.0, 7.0, 10.0], &[0.0, 2.0, 5.0, 7.0, 9.0]];
        let scale = scales[(self.seed % 3) as usize];
        let root = [220.0, 196.0, 174.6][(self.seed % 3) as usize];
        let freq = |deg: i32| {
            let o = deg.div_euclid(5);
            let s = scale[deg.rem_euclid(5) as usize];
            root * 2f32.powf(o as f32 + s / 12.0)
        };
        let beat = 0.62;
        let progression = [0, 3, 4, 2];
        // A chord every four beats.
        if ((self.t / beat) as usize) % 4 == 0 {
            let c = progression[self.bar % 4];
            self.bar += 1;
            for k in [0, 2, 4] {
                note(&mut self.out, self.t, beat * 4.2, freq(c + k - 5) * 0.5, 0.05, 0.4);
            }
        }
        if self.rng.chance(0.72) {
            self.deg = (self.deg + self.rng.below(5) as i32 - 2).clamp(2, 11);
            let len = beat * if self.rng.chance(0.25) { 2.0 } else { 1.0 };
            note(&mut self.out, self.t, len * 1.6, freq(self.deg), 0.11, 2.2);
        }
        self.t += beat * if self.rng.chance(0.2) { 2.0 } else { 1.0 };
        true
    }
    fn finish(self) -> Vec<f32> {
        let mut out = self.out;
        let len = out.len();
        // A soft echo.
        let d = (0.37 * RATE as f32) as usize;
        for i in d..len {
            out[i] += out[i - d] * 0.32;
        }
        let peak = out.iter().fold(0f32, |m, v| m.max(v.abs())).max(0.01);
        for v in out.iter_mut() {
            *v *= 0.5 / peak;
        }
        let fade = (3.0 * RATE as f32) as usize;
        for i in 0..fade.min(len) {
            let k = i as f32 / fade as f32;
            out[i] *= k;
            out[len - 1 - i] *= k;
        }
        out
    }
}

#[cfg(not(target_os = "emscripten"))]
fn compose(seed: u64, secs: f32) -> Vec<f32> {
    let mut piece = Composition::new(seed, secs);
    while piece.beat() {}
    piece.finish()
}

fn note(out: &mut [f32], start: f32, len: f32, f: f32, amp: f32, bright: f32) {
    let s = (start * RATE as f32) as usize;
    let n = (len * RATE as f32) as usize;
    for i in 0..n {
        if s + i >= out.len() {
            break;
        }
        let t = i as f32 / RATE as f32;
        let env = (t * 30.0).min(1.0) * (-t * bright / len).exp();
        let tri = |p: f32| 4.0 * (p - (p + 0.5).floor()).abs() - 1.0;
        out[s + i] += (tri(t * f) * 0.7 + (t * f * 2.0 * TAU).sin() * 0.15) * env * amp;
    }
}

fn load(samples: &[f32]) -> ffi::Sound {
    let mut data: Vec<i16> = samples.iter().map(|v| (v.clamp(-1.0, 1.0) * 30000.0) as i16).collect();
    let wave = ffi::Wave { frameCount: data.len() as u32, sampleRate: RATE, sampleSize: 16, channels: 1, data: data.as_mut_ptr() as *mut _ };
    unsafe { ffi::LoadSoundFromWave(wave) }
}

pub struct Audio {
    on: bool,
    sounds: HashMap<S, Vec<ffi::Sound>>,
    music: Vec<ffi::Sound>,
    #[cfg(not(target_os = "emscripten"))]
    music_rx: Option<Receiver<Vec<f32>>>,
    #[cfg(target_os = "emscripten")]
    composing: Option<Composition>,
    playing: Option<usize>,
    pub music_volume: f32,
    pub sound_volume: f32,
    rng: Rng,
    /// Seconds until the next piece may start.
    pub quiet: f32,
}

impl Audio {
    pub fn new(enabled: bool) -> Audio {
        let on = enabled
            && unsafe {
                ffi::InitAudioDevice();
                ffi::IsAudioDeviceReady()
            };
        let mut a = Audio {
            on,
            sounds: HashMap::new(),
            music: Vec::new(),
            #[cfg(not(target_os = "emscripten"))]
            music_rx: None,
            #[cfg(target_os = "emscripten")]
            composing: None,
            playing: None,
            music_volume: 0.6,
            sound_volume: 0.8,
            rng: Rng::new(99),
            quiet: 4.0,
        };
        if !on {
            return a;
        }
        let mut rng = Rng::new(7);
        let mut all = vec![S::Hurt, S::Pop, S::Eat, S::Bow, S::Fire, S::Door, S::ToolBreak, S::Click, S::Craft, S::Chime, S::MobHurt, S::Splash];
        for m in 0..9 {
            all.extend([S::Dig(m), S::Break(m), S::Place(m), S::Step(m)]);
        }
        for k in 0..crate::mobs::KINDS.len() as u8 {
            all.push(S::Mob(k));
        }
        for s in all {
            let variants = if matches!(s, S::Step(_) | S::Dig(_)) { 3 } else { 1 };
            let list = (0..variants).map(|_| load(&synth(s, &mut rng))).collect();
            a.sounds.insert(s, list);
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let (tx, rx) = channel();
            std::thread::Builder::new()
                .name("rustcraft-music".into())
                .spawn(move || {
                    for seed in 0..3u64 {
                        if tx.send(compose(seed + 11, 75.0)).is_err() {
                            return;
                        }
                    }
                })
                .ok();
            a.music_rx = Some(rx);
        }
        a
    }

    /// Plays an effect; `at` and `ear` make it quieter with distance.
    pub fn play(&mut self, s: S, at: Option<(V3, V3)>) {
        if !self.on {
            return;
        }
        let vol = match at {
            Some((p, ear)) => (1.0 - (p - ear).len() / 20.0).max(0.0),
            None => 1.0,
        };
        if vol <= 0.02 {
            return;
        }
        let Some(list) = self.sounds.get(&s) else { return };
        let snd = list[self.rng.below(list.len() as u32) as usize];
        unsafe {
            ffi::SetSoundVolume(snd, vol * self.sound_volume);
            ffi::SetSoundPitch(snd, 0.92 + self.rng.f() * 0.16);
            ffi::PlaySound(snd);
        }
    }

    pub fn mob(&mut self, k: Kind, at: V3, ear: V3) {
        self.play(S::Mob(k as u8), Some((at, ear)));
    }

    #[cfg(target_os = "emscripten")]
    pub fn foreground(&self, active: bool) {
        if let Some(i) = self.playing {
            unsafe {
                if active {
                    ffi::ResumeSound(self.music[i])
                } else {
                    ffi::PauseSound(self.music[i])
                }
            }
        }
    }

    /// Picks up finished music and starts a piece after a quiet spell.
    pub fn update(&mut self, dt: f32, want_music: bool) {
        if !self.on {
            return;
        }
        #[cfg(target_os = "emscripten")]
        if self.music.len() < 3 && self.music_volume > 0.0 {
            let piece = self.composing.get_or_insert_with(|| Composition::new(11 + self.music.len() as u64, 75.0));
            if !piece.beat() {
                self.music.push(load(&self.composing.take().unwrap().finish()));
            }
        }
        #[cfg(not(target_os = "emscripten"))]
        if let Some(rx) = &self.music_rx {
            while let Ok(samples) = rx.try_recv() {
                self.music.push(load(&samples));
            }
        }
        if let Some(i) = self.playing {
            let snd = self.music[i];
            unsafe { ffi::SetSoundVolume(snd, self.music_volume * 0.7) };
            if !unsafe { ffi::IsSoundPlaying(snd) } {
                self.playing = None;
                self.quiet = 90.0 + self.rng.f() * 150.0;
            } else if !want_music || self.music_volume <= 0.0 {
                unsafe { ffi::StopSound(snd) };
                self.playing = None;
            }
            return;
        }
        self.quiet -= dt;
        if want_music && self.quiet <= 0.0 && !self.music.is_empty() && self.music_volume > 0.0 {
            let i = self.rng.below(self.music.len() as u32) as usize;
            unsafe {
                ffi::SetSoundVolume(self.music[i], self.music_volume * 0.7);
                ffi::PlaySound(self.music[i]);
            }
            self.playing = Some(i);
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if !self.on {
            return;
        }
        unsafe {
            for list in self.sounds.values() {
                for s in list {
                    ffi::UnloadSound(*s);
                }
            }
            for s in &self.music {
                ffi::UnloadSound(*s);
            }
            ffi::CloseAudioDevice();
        }
    }
}
