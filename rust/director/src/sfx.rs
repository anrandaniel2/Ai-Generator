//! Sound effects made here. Most sound effects on Roblox can't be read
//! without a sign-in, so the everyday ones are synthesised, and handed to the
//! engine under `rbxtemp://` ids.

use std::f32::consts::TAU;

use crate::library::SoundEntry;

const RATE: usize = 22050;

/// Key, what it is, kind.
pub const SOUNDS: &[(&str, &str, &str)] = &[
    ("school_bell", "School bell ringing", "effect"),
    ("crowd_laugh", "A group laughing", "effect"),
    ("applause", "An audience clapping", "effect"),
    ("door", "A door closing", "effect"),
    ("whoosh", "Air rushing past", "effect"),
    ("heartbeat", "Two heartbeats", "effect"),
    ("thunder", "A roll of thunder", "effect"),
    ("sting", "Low dramatic hit", "effect"),
    ("chime", "A bright, hopeful chime", "effect"),
    ("rain", "Steady rain", "ambience"),
    ("wind", "Wind", "ambience"),
    ("birds", "Birds on a clear day", "ambience"),
    ("crickets", "Crickets at night", "ambience"),
    ("chatter", "Quiet murmur of a room", "ambience"),
];

pub fn uri(key: &str) -> String {
    format!("rbxtemp://rustudio/reel/{key}")
}

pub fn entries() -> Vec<SoundEntry> {
    SOUNDS
        .iter()
        .map(|(key, name, kind)| SoundEntry { key: key.to_string(), name: name.to_string(), creator: "BlockReel".into(), kind: kind.to_string(), synth: true, ..Default::default() })
        .collect()
}

/// A small fixed generator, so a sound is the same every time.
struct Noise(u32);
impl Noise {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn next(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// Two-pole band-pass.
struct Band {
    a: f32,
    b: f32,
    g: f32,
    y1: f32,
    y2: f32,
}
impl Band {
    fn new(hz: f32, width: f32) -> Self {
        let r = (-std::f32::consts::PI * width / RATE as f32).exp();
        Band { a: 2.0 * r * (TAU * hz / RATE as f32).cos(), b: -r * r, g: 1.0 - r, y1: 0.0, y2: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.g * x + self.a * self.y1 + self.b * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn blank(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize]
}

/// Adds `f(time)` from `at` for `len` seconds.
fn put(out: &mut [f32], at: f32, len: f32, mut f: impl FnMut(f32) -> f32) {
    let start = (at * RATE as f32) as usize;
    for i in 0..(len * RATE as f32) as usize {
        if let Some(o) = out.get_mut(start + i) {
            *o += f(i as f32 / RATE as f32);
        }
    }
}

/// One "ha": a buzzing voice through two vowel resonances, with breath.
fn ha(out: &mut [f32], n: &mut Noise, at: f32, len: f32, pitch: f32, gain: f32) {
    let (mut f1, mut f2, mut f3) = (Band::new(780.0, 130.0), Band::new(1250.0, 160.0), Band::new(2600.0, 260.0));
    let mut phase = 0.0;
    put(out, at, len, |t| {
        let u = t / len;
        phase = (phase + pitch * (1.0 - 0.18 * u) / RATE as f32) % 1.0;
        let env = (u * 9.0).min(1.0) * (1.0 - u).powf(1.4);
        let src = (1.0 - 2.0 * phase) * 0.8 + n.next() * 0.35 * (1.0 - u);
        (f1.run(src) + 0.7 * f2.run(src) + 0.3 * f3.run(src)) * env * gain * 7.0
    });
}

/// Makes the end run into the beginning, for sounds that repeat.
fn seamless(mut v: Vec<f32>, overlap: f32) -> Vec<f32> {
    let n = (overlap * RATE as f32) as usize;
    let tail = v.split_off(v.len() - n);
    for (i, t) in tail.into_iter().enumerate() {
        let u = i as f32 / n as f32;
        v[i] = v[i] * u.sqrt() + t * (1.0 - u).sqrt();
    }
    v
}

fn samples(key: &str) -> Option<Vec<f32>> {
    let mut n = Noise(0x9E37_79B9 ^ key.bytes().fold(0, |h: u32, b| h.wrapping_mul(31) + b as u32));
    Some(match key {
        "school_bell" => {
            let mut o = blank(3.4);
            // An electric bell: a hammer striking a gong 18 times a second.
            for i in 0..46 {
                let at = i as f32 / 18.0;
                for (hz, g) in [(1480.0, 0.5), (2230.0, 0.34), (3710.0, 0.2), (4890.0, 0.1)] {
                    put(&mut o, at, 0.8, |t| (TAU * hz * t).sin() * (-t * 9.0).exp() * g * 0.5);
                }
                put(&mut o, at, 0.006, |_| n.next() * 0.3);
            }
            o
        }
        "crowd_laugh" => {
            let mut o = blank(4.2);
            for v in 0..7 {
                let pitch = 170.0 + 45.0 * v as f32 + 30.0 * n.next();
                let mut t = 0.12 * v as f32 + 0.1 * n.unit();
                let beat = 0.17 + 0.05 * n.unit();
                let mut left = 7 + (n.unit() * 8.0) as i32;
                while t < 3.9 && left > 0 {
                    let swell = 1.0 - 0.06 * (14 - left).max(0) as f32;
                    let p = pitch * (0.94 + 0.12 * n.unit()) * swell.max(0.7);
                    ha(&mut o, &mut n, t, beat * 0.85, p, 0.34);
                    t += beat * (0.95 + 0.12 * n.unit());
                    left -= 1;
                    if left == 5 && n.unit() > 0.4 {
                        t += 0.32;
                    }
                }
            }
            o
        }
        "applause" => {
            let mut o = blank(5.0);
            for _ in 0..900 {
                let at = n.unit() * 4.9;
                let swell = (at / 0.7).min(1.0) * ((5.0 - at) / 1.8).min(1.0);
                let mut b = Band::new(900.0 + 1300.0 * n.unit(), 900.0);
                let g = (0.25 + 0.5 * n.unit()) * swell;
                put(&mut o, at, 0.03, |t| b.run(n.next()) * (-t * 160.0).exp() * g * 2.4);
            }
            o
        }
        "door" => {
            let mut o = blank(0.9);
            let mut creak = Band::new(520.0, 90.0);
            put(&mut o, 0.0, 0.4, |t| {
                let stick = if (t * (38.0 + 50.0 * t)).fract() < 0.12 { 1.0 } else { 0.0 };
                creak.run(stick) * 1.6 * (t / 0.4)
            });
            let mut thud = Band::new(110.0, 60.0);
            put(&mut o, 0.42, 0.45, |t| thud.run(n.next()) * (-t * 13.0).exp() * 9.0 + (TAU * 70.0 * t).sin() * (-t * 16.0).exp() * 0.8);
            o
        }
        "whoosh" => {
            let mut o = blank(0.9);
            let mut b = Band::new(600.0, 700.0);
            put(&mut o, 0.0, 0.9, |t| {
                let u = t / 0.9;
                let hz = 350.0 + 1500.0 * (u * std::f32::consts::PI).sin();
                let r = (-std::f32::consts::PI * 700.0 / RATE as f32).exp();
                b.a = 2.0 * r * (TAU * hz / RATE as f32).cos();
                b.run(n.next()) * (u * std::f32::consts::PI).sin().powi(2) * 2.2
            });
            o
        }
        "heartbeat" => {
            let mut o = blank(2.0);
            for at in [0.0, 1.0] {
                for (d, g) in [(0.0, 1.0), (0.28, 0.7)] {
                    put(&mut o, at + d, 0.3, |t| (TAU * (62.0 - 50.0 * t) * t).sin() * (-t * 15.0).exp() * g);
                }
            }
            o
        }
        "thunder" => {
            let mut o = blank(5.0);
            let (mut a, mut b) = (Band::new(55.0, 60.0), Band::new(140.0, 160.0));
            let mut slow = 0.0;
            put(&mut o, 0.0, 5.0, |t| {
                slow += (n.next() - slow) * 0.0009;
                let x = n.next();
                let env = (t * 5.0).min(1.0) * (-t * 0.75).exp();
                (a.run(x) * 9.0 + b.run(x) * 4.0 * (-t * 1.6).exp()) * env * (0.7 + 14.0 * slow.abs())
            });
            o
        }
        "sting" => {
            let mut o = blank(3.2);
            for (hz, g) in [(48.0, 0.8), (72.0, 0.5), (96.7, 0.35), (145.0, 0.2), (153.0, 0.18)] {
                put(&mut o, 0.0, 3.2, |t| (TAU * hz * t).sin() * (t * 60.0).min(1.0) * (-t * 1.3).exp() * g);
            }
            put(&mut o, 0.0, 0.12, |t| n.next() * (-t * 45.0).exp() * 0.4);
            o
        }
        "chime" => {
            let mut o = blank(3.0);
            for (i, hz) in [523.25, 659.26, 783.99, 1046.5].into_iter().enumerate() {
                put(&mut o, i as f32 * 0.13, 2.4, |t| ((TAU * hz * t).sin() + 0.3 * (TAU * hz * 2.76 * t).sin() * (-t * 4.0).exp()) * (t * 200.0).min(1.0) * (-t * 2.1).exp() * 0.3);
            }
            o
        }
        "rain" => {
            let mut o = blank(6.5);
            let (mut a, mut b) = (Band::new(2400.0, 2600.0), Band::new(5200.0, 3600.0));
            put(&mut o, 0.0, 6.5, |_| {
                let x = n.next();
                (a.run(x) + b.run(x) * 0.8) * 0.4
            });
            for _ in 0..420 {
                let (at, hz) = (n.unit() * 6.4, 1200.0 + 2600.0 * n.unit());
                let g = n.unit().powi(3) * 0.2;
                put(&mut o, at, 0.02, |t| (TAU * hz * t).sin() * (-t * 260.0).exp() * g);
            }
            seamless(o, 0.5)
        }
        "wind" => {
            let mut o = blank(9.0);
            let mut b = Band::new(400.0, 240.0);
            put(&mut o, 0.0, 9.0, |t| {
                let sway = (TAU * t / 8.0).sin() * 0.6 + (TAU * t / 2.667).sin() * 0.3;
                let r = (-std::f32::consts::PI * 240.0 / RATE as f32).exp();
                b.a = 2.0 * r * (TAU * (420.0 + 170.0 * sway) / RATE as f32).cos();
                b.run(n.next()) * (1.6 + 0.8 * sway)
            });
            seamless(o, 1.0)
        }
        "birds" => {
            let mut o = blank(8.4);
            for _ in 0..13 {
                let (at, base) = (0.4 + n.unit() * 6.9, 2600.0 + 1900.0 * n.unit());
                let (notes, up) = (2 + (n.unit() * 4.0) as i32, n.next() * 9000.0);
                let g = 0.08 + 0.16 * n.unit();
                for i in 0..notes {
                    put(&mut o, at + i as f32 * 0.13, 0.09, |t| (TAU * (base + up * t) * t).sin() * (t / 0.09 * std::f32::consts::PI).sin().powi(2) * g);
                }
            }
            seamless(o, 0.4)
        }
        "crickets" => {
            let mut o = blank(6.0);
            for (hz, every, g, off) in [(4300.0, 0.75, 0.13, 0.0), (4750.0, 1.0, 0.09, 0.3), (3900.0, 1.2, 0.06, 0.55)] {
                let mut at: f32 = off;
                while at < 5.8 {
                    for p in 0..3 {
                        put(&mut o, at + p as f32 * 0.05, 0.035, |t| (TAU * hz * t).sin() * (t / 0.035 * std::f32::consts::PI).sin() * g);
                    }
                    at += every;
                }
            }
            o
        }
        "chatter" => {
            let mut o = blank(8.5);
            for v in 0..9 {
                let pitch = 105.0 + 22.0 * v as f32;
                let mut t = n.unit() * 0.6;
                while t < 8.1 {
                    let len = 0.1 + 0.16 * n.unit();
                    let vowel = [(300.0, 2200.0), (500.0, 1700.0), (700.0, 1150.0), (450.0, 900.0)][(n.unit() * 3.99) as usize];
                    let (mut a, mut b) = (Band::new(vowel.0, 110.0), Band::new(vowel.1, 170.0));
                    let (mut ph, p, g) = (0.0f32, pitch * (0.85 + 0.35 * n.unit()), 0.7 + 0.5 * n.unit());
                    put(&mut o, t, len, |s| {
                        ph = (ph + p / RATE as f32) % 1.0;
                        let x = 1.0 - 2.0 * ph;
                        (a.run(x) + 0.4 * b.run(x)) * (s / len * std::f32::consts::PI).sin() * g
                    });
                    t += len + if n.unit() > 0.8 { 0.5 } else { 0.03 };
                }
            }
            seamless(o, 0.4)
        }
        _ => return None,
    })
}

/// 16-bit mono WAV, evened out in loudness.
pub fn wav(key: &str) -> Option<Vec<u8>> {
    let s = samples(key)?;
    let peak = s.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    let len = (s.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + s.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(len.to_le_bytes());
    for v in s {
        out.extend(((v / peak * 0.85 * 32767.0) as i16).to_le_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_heard() {
        for (key, ..) in SOUNDS {
            let w = wav(key).unwrap();
            let s: Vec<f32> = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            let rms = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            assert!(rms > 0.01 && s.iter().all(|v| v.is_finite()), "{key}: {rms}");
        }
    }
}
