//! Sound effects, all synthesised at start-up (no sample files).
//!
//! Every sound gets a short fade-in and fade-out so playback never clicks, and
//! repeats of the same effect are rate-limited so busy fights do not pile
//! dozens of identical voices on top of each other (which clips and crackles).

use std::collections::HashMap;

use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Rivet,
    Nail,
    Scatter,
    Arc,
    Fizzle,
    EmpThrow,
    EmpBlast,
    SentryDeploy,
    SentryShot,
    Lance,
    Explosion,
    RobotHit,
    RobotDie,
    Clank,
    Bolt,
    Slam,
    Summon,
    BossRoar,
    PlayerHurt,
    PlayerDown,
    Revive,
    Pickup,
    Ammo,
    Heal,
    WaveStart,
    WaveClear,
    GameOver,
    Card,
    Confirm,
    Click,
    Dash,
    Empty,
    Ricochet,
}

pub const ALL: [Sfx; 33] = [
    Sfx::Rivet,
    Sfx::Nail,
    Sfx::Scatter,
    Sfx::Arc,
    Sfx::Fizzle,
    Sfx::EmpThrow,
    Sfx::EmpBlast,
    Sfx::SentryDeploy,
    Sfx::SentryShot,
    Sfx::Lance,
    Sfx::Explosion,
    Sfx::RobotHit,
    Sfx::RobotDie,
    Sfx::Clank,
    Sfx::Bolt,
    Sfx::Slam,
    Sfx::Summon,
    Sfx::BossRoar,
    Sfx::PlayerHurt,
    Sfx::PlayerDown,
    Sfx::Revive,
    Sfx::Pickup,
    Sfx::Ammo,
    Sfx::Heal,
    Sfx::WaveStart,
    Sfx::WaveClear,
    Sfx::GameOver,
    Sfx::Card,
    Sfx::Confirm,
    Sfx::Click,
    Sfx::Dash,
    Sfx::Empty,
    Sfx::Ricochet,
];

/// (volume, minimum seconds between two plays)
fn mix(s: Sfx) -> (f32, f64) {
    match s {
        Sfx::Rivet => (0.45, 0.03),
        Sfx::Nail => (0.3, 0.05),
        Sfx::Scatter => (0.55, 0.05),
        Sfx::Arc => (0.45, 0.05),
        Sfx::Fizzle => (0.25, 0.1),
        Sfx::SentryShot => (0.22, 0.08),
        Sfx::RobotHit => (0.3, 0.05),
        Sfx::RobotDie => (0.45, 0.06),
        Sfx::Clank => (0.45, 0.08),
        Sfx::Bolt => (0.3, 0.06),
        Sfx::Ricochet => (0.18, 0.09),
        Sfx::Pickup => (0.3, 0.05),
        Sfx::Explosion => (0.7, 0.08),
        Sfx::Click => (0.35, 0.02),
        Sfx::BossRoar | Sfx::WaveStart | Sfx::GameOver => (0.6, 0.5),
        _ => (0.5, 0.05),
    }
}

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    last: HashMap<Sfx, f64>,
    pub muted: bool,
    played_this_frame: u32,
}

impl Audio {
    pub fn silent() -> Audio {
        Audio { sounds: HashMap::new(), last: HashMap::new(), muted: false, played_this_frame: 0 }
    }

    pub async fn load() -> Audio {
        let mut a = Audio::silent();
        let wavs: Vec<(Sfx, Vec<u8>)> = ALL.iter().map(|&s| (s, synth::wav(s))).collect();
        // In the browser each decode takes at least a frame and might never finish, so poll them
        // all at once and give up after 2 s (120 frames) instead of hanging on a black screen.
        // macroquad polls the main future every frame, so returning Pending without a wake is fine.
        let mut pending: Vec<_> = wavs.iter().map(|(s, bytes)| (*s, Box::pin(load_sound_from_bytes(bytes)))).collect();
        let mut frames = 0u32;
        std::future::poll_fn(|cx| {
            let mut i = 0;
            while i < pending.len() {
                match pending[i].1.as_mut().poll(cx) {
                    std::task::Poll::Ready(res) => {
                        let (s, _) = pending.swap_remove(i);
                        if let Ok(snd) = res {
                            a.sounds.insert(s, snd);
                        }
                    }
                    std::task::Poll::Pending => i += 1,
                }
            }
            if pending.is_empty() || frames >= 120 {
                std::task::Poll::Ready(())
            } else {
                frames += 1;
                std::task::Poll::Pending
            }
        })
        .await;
        a
    }

    /// Call once per rendered frame before playing that frame's sounds.
    pub fn begin_frame(&mut self) {
        self.played_this_frame = 0;
    }

    pub fn play(&mut self, s: Sfx, now: f64) {
        if self.muted || self.played_this_frame >= 8 {
            return;
        }
        let (vol, gap) = mix(s);
        if self.last.get(&s).is_some_and(|t| now - t < gap) {
            return;
        }
        if let Some(snd) = self.sounds.get(&s) {
            self.last.insert(s, now);
            self.played_this_frame += 1;
            play_sound(snd, PlaySoundParams { looped: false, volume: vol });
        }
    }
}

pub mod synth {
    use super::Sfx;
    use std::f32::consts::TAU;

    pub const RATE: u32 = 44_100;

    struct Noise(u32);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
        }
    }

    /// One-pole low-pass.
    struct Lp(f32);

    impl Lp {
        fn run(&mut self, x: f32, a: f32) -> f32 {
            self.0 += a.clamp(0.0, 1.0) * (x - self.0);
            self.0
        }
    }

    /// Phase accumulator so frequency sweeps stay continuous.
    #[derive(Default)]
    struct Osc(f32);

    impl Osc {
        fn tick(&mut self, hz: f32) -> f32 {
            self.0 = (self.0 + hz / RATE as f32).fract();
            self.0
        }
        fn sine(&mut self, hz: f32) -> f32 {
            (self.tick(hz) * TAU).sin()
        }
        fn square(&mut self, hz: f32) -> f32 {
            if self.tick(hz) < 0.5 { 1.0 } else { -1.0 }
        }
        fn saw(&mut self, hz: f32) -> f32 {
            self.tick(hz) * 2.0 - 1.0
        }
        fn tri(&mut self, hz: f32) -> f32 {
            let p = self.tick(hz);
            4.0 * (p - 0.5).abs() - 1.0
        }
    }

    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + (b - a) * t
    }

    /// Exponential decay envelope from 1 toward 0 over `len` seconds.
    fn decay(t: f32, len: f32) -> f32 {
        (-5.0 * t / len).exp()
    }

    fn render(dur: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
        let n = (dur * RATE as f32) as usize;
        (0..n).map(|i| f(i as f32 / RATE as f32, i as f32 / n as f32)).collect()
    }

    /// Sequence of tones (Hz, seconds) with a soft envelope on each note.
    fn notes(seq: &[(f32, f32)], wave: fn(&mut Osc, f32) -> f32) -> Vec<f32> {
        let mut out = Vec::new();
        let mut osc = Osc::default();
        for &(hz, len) in seq {
            let n = (len * RATE as f32) as usize;
            for i in 0..n {
                let t = i as f32 / RATE as f32;
                let env = (t / 0.008).min(1.0) * decay(t, len * 1.4);
                out.push(wave(&mut osc, hz) * env);
            }
        }
        out
    }

    pub fn samples(s: Sfx) -> Vec<f32> {
        let mut nz = Noise(0x2545_f491 ^ (s as u32).wrapping_mul(2_654_435_761));
        let mut lp = Lp(0.0);
        let mut lp2 = Lp(0.0);
        let mut o1 = Osc::default();
        let mut o2 = Osc::default();
        let mut o3 = Osc::default();
        match s {
            Sfx::Rivet => render(0.09, |t, u| {
                let click = nz.next() * decay(t, 0.015);
                let body = o1.square(lerp(820.0, 260.0, u)) * 0.5 * decay(t, 0.06);
                lp.run(click + body, 0.5)
            }),
            Sfx::Nail => render(0.05, |t, u| {
                let tick = nz.next() * decay(t, 0.012) * 0.8;
                tick + o1.square(lerp(1500.0, 900.0, u)) * 0.25 * decay(t, 0.03)
            }),
            Sfx::Scatter => render(0.28, |t, u| {
                let n = lp.run(nz.next(), lerp(0.6, 0.05, u)) * decay(t, 0.18) * 1.6;
                n + o1.sine(lerp(140.0, 60.0, u)) * decay(t, 0.12)
            }),
            Sfx::Arc => render(0.22, |t, _| {
                let jitter = 110.0 + nz.next().abs() * 260.0;
                let buzz = o1.saw(jitter) * 0.6;
                let crackle = if nz.next() > 0.7 { nz.next() } else { 0.0 };
                (buzz + crackle) * decay(t, 0.2)
            }),
            Sfx::Fizzle => render(0.09, |t, _| if nz.next() > 0.6 { nz.next() * decay(t, 0.08) } else { 0.0 }),
            Sfx::EmpThrow => render(0.14, |t, u| o1.sine(lerp(300.0, 760.0, u)) * 0.6 * decay(t, 0.14)),
            Sfx::EmpBlast => render(0.65, |t, u| {
                let sweep = o1.sine(lerp(900.0, 70.0, u.sqrt())) * decay(t, 0.6);
                let ring = o2.sine(2200.0 + 300.0 * (t * 40.0).sin()) * 0.25 * decay(t, 0.3);
                sweep + ring + lp.run(nz.next(), 0.1) * 0.4 * decay(t, 0.2)
            }),
            Sfx::SentryDeploy => render(0.32, |t, u| {
                let clunk = |c: f32| if t >= c { decay(t - c, 0.04) } else { 0.0 };
                let thud = lp.run(nz.next(), 0.2) * (clunk(0.0) + clunk(0.09)) * 1.4;
                let beep = if u > 0.6 { o1.square(1320.0) * 0.25 * decay(t - 0.2, 0.12) } else { 0.0 };
                thud + beep
            }),
            Sfx::SentryShot => render(0.04, |t, _| lp.run(nz.next(), 0.6) * decay(t, 0.012) + o1.square(1800.0) * 0.15 * decay(t, 0.02)),
            Sfx::Lance => render(0.38, |t, u| {
                let rise = o1.saw(lerp(180.0, 1900.0, u.powf(0.5))) * 0.5;
                let hum = o2.sine(lerp(90.0, 60.0, u)) * 0.6;
                lp.run(rise + hum + nz.next() * 0.2, 0.35) * decay(t, 0.36) * 1.3
            }),
            Sfx::Explosion => render(0.9, |t, u| {
                let rumble = lp.run(nz.next(), lerp(0.25, 0.02, u)) * 2.2;
                let thump = o1.sine(lerp(70.0, 35.0, u)) * decay(t, 0.25);
                (rumble + thump) * decay(t, 0.8)
            }),
            Sfx::RobotHit => render(0.08, |t, _| {
                let m = o1.sine(523.0) + 0.7 * o2.sine(1240.0) + 0.5 * o3.sine(1987.0);
                (m * 0.4 + nz.next() * 0.3 * decay(t, 0.01)) * decay(t, 0.07)
            }),
            Sfx::RobotDie => render(0.42, |t, u| {
                let crunch = lp.run(nz.next(), 0.3) * decay(t, 0.2) * 1.2;
                let whine = o1.square(lerp(640.0, 70.0, u)) * 0.3 * decay(t, 0.4);
                crunch + whine
            }),
            Sfx::Clank => render(0.14, |t, _| {
                let m = o1.sine(180.0) + 0.8 * o2.sine(433.0) + 0.5 * o3.sine(791.0);
                (m * 0.45 + lp.run(nz.next(), 0.3) * decay(t, 0.02)) * decay(t, 0.12)
            }),
            Sfx::Bolt => render(0.15, |t, u| lp.run(o1.square(lerp(1300.0, 380.0, u)), 0.3) * 0.7 * decay(t, 0.14)),
            Sfx::Slam => render(0.55, |t, u| {
                let thump = o1.sine(lerp(60.0, 30.0, u)) * decay(t, 0.3) * 1.3;
                thump + lp.run(nz.next(), 0.08) * decay(t, 0.4) * 1.5
            }),
            Sfx::Summon => notes(&[(392.0, 0.07), (523.0, 0.07), (784.0, 0.12)], Osc::tri),
            Sfx::BossRoar => render(1.3, |t, u| {
                let vib = 55.0 + 6.0 * (t * 9.0).sin();
                let raw = o1.saw(vib) + 0.6 * o2.saw(vib * 1.5 + 1.3) + 0.3 * nz.next();
                let shaped = (raw * 2.0).tanh();
                lp.run(shaped, 0.15) * (u / 0.1).min(1.0) * decay(t, 1.2)
            }),
            Sfx::PlayerHurt => render(0.16, |t, u| (o1.sine(lerp(240.0, 130.0, u)) * 0.8 + lp.run(nz.next(), 0.2) * 0.4) * decay(t, 0.14)),
            Sfx::PlayerDown => notes(&[(660.0, 0.16), (440.0, 0.16), (660.0, 0.16), (440.0, 0.24)], Osc::square)
                .into_iter()
                .map(|x| lp.run(x, 0.25) * 0.6)
                .collect(),
            Sfx::Revive => notes(&[(523.0, 0.08), (659.0, 0.08), (784.0, 0.08), (1046.0, 0.2)], Osc::sine),
            Sfx::Pickup => render(0.06, |t, u| o1.sine(lerp(1200.0, 1800.0, u)) * decay(t, 0.06)),
            Sfx::Ammo => notes(&[(880.0, 0.06), (1175.0, 0.1)], Osc::square).into_iter().map(|x| lp.run(x, 0.3) * 0.6).collect(),
            Sfx::Heal => notes(&[(587.0, 0.08), (740.0, 0.08), (880.0, 0.16)], Osc::sine),
            Sfx::WaveStart => render(1.0, |t, u| {
                let env = (t / 0.15).min(1.0) * (1.0 - u).powf(0.7);
                let horn = o1.square(220.0) * 0.5 + o2.square(330.0) * 0.35 + o3.saw(110.0) * 0.3;
                lp.run(horn, 0.12) * env
            }),
            Sfx::WaveClear => notes(&[(523.0, 0.1), (659.0, 0.1), (784.0, 0.1), (1046.0, 0.35)], Osc::tri),
            Sfx::GameOver => notes(&[(392.0, 0.25), (349.0, 0.25), (311.0, 0.25), (262.0, 0.7)], Osc::tri),
            Sfx::Card => render(0.25, |t, u| (o1.sine(lerp(900.0, 1400.0, u)) * 0.5 + o2.sine(lerp(1350.0, 2100.0, u)) * 0.3) * decay(t, 0.25)),
            Sfx::Confirm => notes(&[(784.0, 0.05), (1175.0, 0.1)], Osc::sine),
            Sfx::Click => render(0.03, |t, _| o1.square(1000.0) * 0.4 * decay(t, 0.02)),
            Sfx::Dash => render(0.16, |_, u| {
                let band = lp.run(nz.next(), lerp(0.05, 0.4, u)) - lp2.run(nz.next(), 0.02);
                band * 1.6 * (u * std::f32::consts::PI).sin()
            }),
            Sfx::Empty => render(0.06, |t, _| lp.run(nz.next(), 0.15) * decay(t, 0.02) * 1.5),
            Sfx::Ricochet => render(0.12, |t, u| o1.sine(lerp(2600.0, 1500.0, u)) * 0.5 * decay(t, 0.1)),
        }
    }

    /// Fades both ends and normalises the peak so nothing clicks or clips.
    pub fn finish(mut v: Vec<f32>) -> Vec<f32> {
        let fade_in = (RATE as usize / 500).min(v.len() / 2); // 2 ms
        let fade_out = (RATE as usize / 125).min(v.len() / 2); // 8 ms
        let n = v.len();
        for i in 0..fade_in {
            v[i] *= i as f32 / fade_in as f32;
        }
        for i in 0..fade_out {
            v[n - 1 - i] *= i as f32 / fade_out as f32;
        }
        let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if peak > 0.0 {
            let g = 0.85 / peak;
            for x in &mut v {
                *x *= g;
            }
        }
        // A little silence at the end gives the mixer a clean tail.
        v.extend(std::iter::repeat_n(0.0, RATE as usize / 100));
        v
    }

    pub fn wav(s: Sfx) -> Vec<u8> {
        let data = finish(samples(s));
        let bytes = (data.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + bytes as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + bytes).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&RATE.to_le_bytes());
        out.extend_from_slice(&(RATE * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&bytes.to_le_bytes());
        for x in data {
            out.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::audio::ALL;

        #[test]
        fn every_sound_is_clean() {
            for s in ALL {
                let v = finish(samples(s));
                assert!(v.len() > 1000, "{s:?} too short");
                assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 0.86), "{s:?} clips or has NaN");
                assert!(v[0].abs() < 1e-3 && v[v.len() - 1].abs() < 1e-3, "{s:?} starts or ends with a click");
                assert_eq!(wav(s).len(), 44 + v.len() * 2);
            }
        }
    }
}
