//! The film's soundtrack, mixed from its cues without playing it.

use std::collections::BTreeMap;
use std::io::Cursor;

use reel_director::compile::{Compiled, Reel, Sfx, DUCK};
use rodio::Source;

pub const RATE: u32 = 48000;

/// Decoded sound: interleaved stereo at `RATE`, no more than `seconds` of it
/// (a whole song takes a lot of memory).
fn decode(bytes: Vec<u8>, seconds: f32) -> Result<Vec<f32>, String> {
    let d = rodio::Decoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get() as f64);
    let raw: Vec<f32> = d.take((seconds as f64 * rate) as usize * ch + ch * 2).collect();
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
    let mut lost = Vec::new();
    // One sound after another, so only one is in memory.
    let mut uses: BTreeMap<&str, Vec<(&Reel, &Sfx)>> = BTreeMap::new();
    for s in &film.scenes {
        s.sfx.iter().for_each(|c| uses.entry(c.id.as_str()).or_default().push((s, c)));
    }
    for (id, uses) in uses {
        let need = uses.iter().map(|(_, c)| c.t1 - c.t0).fold(0.0, f32::max);
        let sound = match fetch(id).and_then(|b| decode(b, need)) {
            Ok(v) if !v.is_empty() => v,
            r => {
                lost.push(format!("{id}: {}", r.err().unwrap_or_else(|| "empty".into())));
                continue;
            }
        };
        for (s, c) in uses {
            let voices: Vec<&Sfx> = if !c.voice && c.t1 - c.t0 > 5.0 { s.sfx.iter().filter(|v| v.voice).collect() } else { vec![] };
            let mut low = 1.0;
            let from = ((s.t0 + c.t0) * RATE as f32) as usize;
            let n = ((c.t1 - c.t0).max(0.0) * RATE as f32) as usize;
            for i in 0..n {
                let j = i * 2;
                if !c.looped && j >= sound.len() {
                    break;
                }
                // The same way out as in `reel_client.luau`.
                let fade = ((n - i) as f32 / (0.6 * RATE as f32)).min(1.0);
                if i % 64 == 0 && !voices.is_empty() {
                    let t = c.t0 + i as f32 / RATE as f32;
                    low = 1.0 - DUCK * voices.iter().map(|v| v.talk(t)).fold(0.0, f32::max);
                }
                for ch in 0..2 {
                    if let Some(o) = out.get_mut((from + i) * 2 + ch) {
                        *o += sound[(j + ch) % sound.len()] * c.vol * fade * low;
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
/// `dir` is the project's folder.
pub fn fetch(dir: &std::path::Path, uri: &str) -> Result<Vec<u8>, String> {
    if let Some(wav) = uri.strip_prefix("rbxasset://reel/").and_then(reel_director::sfx::wav) {
        return Ok(wav);
    }
    if let Some(r) = reel_director::tunes::supply(&reel_director::net::Web::default(), dir, uri) {
        return r;
    }
    rustudio_core::assets::content_blocking(uri).map(|b| b.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reel_director::sfx;

    #[test]
    fn cues_land_where_they_belong() {
        let cue = |id: &str, t0, t1, looped| Sfx { id: id.into(), t0, t1, vol: 0.5, looped, voice: false };
        let scene = |t0, sfx| Reel {
            light: Default::default(),
            tracks: vec![],
            held: vec![],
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
        // a long sound steps back while somebody speaks
        let talk = Sfx { voice: true, ..cue("v", 10.0, 13.0, false) };
        let film = Compiled { scenes: vec![Reel { dur: 20.0, ..scene(0.0, vec![cue("a", 0.0, 20.0, true), talk]) }], ..Default::default() };
        let (out, _) = mix(&film, |u| if u == "a" { Ok(sfx::wav("rain").unwrap()) } else { Ok(sfx::wav("chime").unwrap().iter().enumerate().map(|(i, b)| if i < 44 { *b } else { 0 }).collect()) });
        let sum = |a: usize, b: usize| out[a * 96000..b * 96000].iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(sum(11, 12) < 0.6 * sum(6, 7), "{} {}", sum(11, 12), sum(6, 7));
    }
}
