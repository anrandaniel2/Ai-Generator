//! The film's soundtrack, mixed from its cues without playing it.

use std::collections::HashMap;
use std::io::Cursor;

use reel_director::compile::Compiled;
use rodio::Source;

pub const RATE: u32 = 48000;

/// Decoded sound: interleaved stereo at `RATE`.
fn decode(bytes: Vec<u8>) -> Result<Vec<f32>, String> {
    let d = rodio::Decoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get() as f64);
    let raw: Vec<f32> = d.collect();
    let frames = raw.len() / ch;
    let at = |i: usize, c: usize| if i < frames { raw[i * ch + c.min(ch - 1)] } else { 0.0 };
    let n = (frames as f64 * RATE as f64 / rate) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let x = i as f64 * rate / RATE as f64;
        let (k, f) = (x as usize, x.fract() as f32);
        for c in 0..2 {
            out.push(at(k, c) * (1.0 - f) + at(k + 1, c) * f);
        }
    }
    Ok(out)
}

/// Interleaved stereo for the whole film, and what couldn't be loaded.
pub fn mix(film: &Compiled, fetch: impl Fn(&str) -> Result<Vec<u8>, String>) -> (Vec<f32>, Vec<String>) {
    let length = film.scenes.iter().map(|s| s.t0 + s.dur).fold(0.0, f32::max);
    let mut out = vec![0f32; (length * RATE as f32) as usize * 2];
    let mut sounds: HashMap<&str, Option<Vec<f32>>> = HashMap::new();
    let mut lost = Vec::new();
    for s in &film.scenes {
        for c in &s.sfx {
            let sound = sounds.entry(c.id.as_str()).or_insert_with(|| match fetch(&c.id).and_then(decode) {
                Ok(v) if !v.is_empty() => Some(v),
                r => {
                    lost.push(format!("{}: {}", c.id, r.err().unwrap_or_else(|| "empty".into())));
                    None
                }
            });
            let Some(sound) = sound else { continue };
            let from = ((s.t0 + c.t0) * RATE as f32) as usize;
            let n = ((c.t1 - c.t0).max(0.0) * RATE as f32) as usize;
            for i in 0..n {
                let j = i * 2;
                if !c.looped && j >= sound.len() {
                    break;
                }
                // The same way out as in `reel_client.luau`.
                let fade = ((n - i) as f32 / (0.6 * RATE as f32)).min(1.0);
                for ch in 0..2 {
                    if let Some(o) = out.get_mut((from + i) * 2 + ch) {
                        *o += sound[(j + ch) % sound.len()] * c.vol * fade;
                    }
                }
            }
        }
    }
    for o in &mut out {
        *o = o.tanh();
    }
    (out, lost)
}

pub fn wav(samples: &[f32]) -> Vec<u8> {
    let len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + len as usize);
    out.extend(b"RIFF");
    out.extend((36 + len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(len.to_le_bytes());
    out.extend(pcm(samples));
    out
}

/// 16-bit little-endian samples.
pub fn pcm(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect()
}

/// Bytes of a sound, from this app, the engine's content or Roblox.
pub fn fetch(uri: &str) -> Result<Vec<u8>, String> {
    crate::register_sounds();
    rustudio_core::assets::content_blocking(uri).map(|b| b.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reel_director::{compile::{Reel, Sfx}, sfx};

    #[test]
    fn cues_land_where_they_belong() {
        let cue = |id: &str, t0, t1, looped| Sfx { id: id.into(), t0, t1, vol: 0.5, looped };
        let scene = |t0, sfx| Reel {
            id: "a".into(), title: "".into(), set: "".into(), outdoors: false, clock: 12.0, mood: "".into(), t0, dur: 3.0,
            actors: vec![], cams: vec![], says: vec![], sfx, fx: vec![], enter: "cut".into(), exit: "cut".into(), cut: 0.0,
        };
        let film = Compiled { scenes: vec![scene(0.0, vec![]), scene(3.0, vec![cue("a", 1.0, 2.5, true), cue("nope", 0.0, 1.0, false)])], ..Default::default() };
        let (out, lost) = mix(&film, |u| if u == "a" { Ok(sfx::wav("heartbeat").unwrap()) } else { Err("403".into()) });
        assert_eq!(lost, ["nope: 403"]);
        let loud = |a: f32, b: f32| out[(a * 96000.0) as usize..(b * 96000.0) as usize].iter().fold(0f32, |m, v| m.max(v.abs()));
        assert_eq!(out.len(), 6 * 96000);
        assert_eq!(loud(0.0, 3.99), 0.0);
        assert!(loud(4.0, 4.3) > 0.1);
        assert_eq!(loud(5.51, 6.0), 0.0);
    }
}
