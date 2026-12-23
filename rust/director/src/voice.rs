//! Spoken lines, by NVIDIA's Magpie text to speech (the same key as NIM).
//! A recording is named after its voice, tone and words, so a line that is
//! moved or written again keeps the one it has.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::net::{Http, Request};

pub const URL: &str = "https://877104f7-e885-42b9-8de8-f6e4c6303969.invocation.api.nvcf.nvidia.com";
const MODEL: &str = "Magpie-Multilingual.";
const RATE: u32 = 44100;
/// The service speaks 20 s at most at a time.
const LONGEST: usize = 220;

pub const TONES: &[&str] = &["neutral", "calm", "happy", "sad", "angry", "fearful", "surprised"];

/// The voice actors: a voice is one of them in a language, `EN-US.Mia`.
const PEOPLE: &[(&str, &str, &str)] = &[
    ("Aria", "woman", "bright and clear"),
    ("Mia", "woman", "warm and young"),
    ("Sofia", "woman", "soft"),
    ("Isabela", "woman", "lively"),
    ("Louise", "woman", "elegant"),
    ("Siwei", "woman", "calm"),
    ("Jason", "man", "friendly"),
    ("Leo", "man", "deep"),
    ("Ray", "man", "steady"),
    ("Diego", "man", "warm"),
    ("Pascal", "man", "measured"),
    ("HouZhen", "man", "calm"),
    ("Long", "man", "calm"),
];

/// The text to speech service with the user's key.
pub struct Voices {
    pub url: String,
    pub key: String,
    http: Arc<dyn Http>,
    /// Full names as the service lists them.
    list: Mutex<Vec<String>>,
}

/// A line as it is to be spoken.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// `EN-US.Mia`
    pub voice: String,
    pub tone: String,
    /// 1 is the actor's own; 1.15 makes a child of them.
    pub pitch: f32,
    pub text: String,
}

impl Take {
    pub fn id(&self) -> String {
        let all = format!("{}|{}|{:.2}|{}", self.voice, self.tone, self.pitch, self.text.trim());
        let hash = |seed: u64| all.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        format!("{:016x}{:08x}", hash(0xcbf29ce484222325), hash(0x9e3779b97f4a7c15) as u32)
    }
    pub fn uri(&self) -> String {
        format!("{HERE}{}", self.id())
    }
}

const HERE: &str = "rbxtemp://rustudio/reel/say/";

fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join("voices").join(format!("{id}.wav"))
}

/// A recording's file, when `uri` is one.
pub fn recorded(dir: &Path, uri: &str) -> Option<Result<Vec<u8>, String>> {
    let id = uri.strip_prefix(HERE).filter(|i| i.chars().all(|c| c.is_ascii_hexdigit()))?;
    Some(std::fs::read(file(dir, id)).map_err(|_| "a recording is missing; record the voices again".to_string()))
}

/// `Magpie-Multilingual.EN-US.Mia.Sad` or `en-us.mia` as `EN-US.Mia`.
pub fn short(name: &str) -> Option<String> {
    let mut p = name.trim().strip_prefix(MODEL).unwrap_or(name.trim()).split('.');
    let (lang, who) = (p.next()?.to_uppercase(), p.next()?);
    let who = PEOPLE.iter().find(|q| q.0.eq_ignore_ascii_case(who))?.0;
    (lang.len() == 5 && lang.as_bytes()[2] == b'-').then(|| format!("{lang}.{who}"))
}

impl Voices {
    pub fn new(http: Arc<dyn Http>, key: &str) -> Voices {
        Voices { url: URL.into(), key: key.into(), http, list: Mutex::default() }
    }

    fn send(&self, path: &str, kind: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
        let (url, auth) = (format!("{}{path}", self.url), format!("Bearer {}", self.key));
        let mut last = String::new();
        for wait in [0u64, 2, 6, 15] {
            std::thread::sleep(std::time::Duration::from_secs(if cfg!(test) { 0 } else { wait }));
            let headers = [("Authorization", auth.as_str()), ("Content-Type", kind)];
            match self.http.send(Request { url: &url, headers: if body.is_some() { &headers } else { &headers[..1] }, body, seconds: 90, most: 32 << 20 }) {
                Ok(r) if r.status == 200 => return Ok(r.body),
                Ok(r) if [401, 403].contains(&r.status) => return Err("NVIDIA refused the API key for text to speech. Check the key in Settings.".into()),
                Ok(r) => {
                    let why = r.json().ok().and_then(|v| v["detail"].as_str().map(str::to_string)).unwrap_or_default();
                    last = format!("NVIDIA's text to speech answered HTTP {} {}", r.status, why.chars().take(200).collect::<String>());
                    if r.status == 400 || r.status == 404 || r.status == 422 {
                        break;
                    }
                }
                Err(e) => last = format!("NVIDIA's text to speech can't be reached ({e})"),
            }
        }
        Err(last)
    }

    /// Every full name the service has.
    fn names(&self) -> Result<Vec<String>, String> {
        let mut l = self.list.lock().unwrap_or_else(|e| e.into_inner());
        if l.is_empty() {
            let v: Value = serde_json::from_slice(&self.send("/v1/audio/list_voices", "", None)?).map_err(|_| "NVIDIA's list of voices can't be read")?;
            for lang in v.as_object().into_iter().flat_map(|o| o.values()) {
                l.extend(lang["voices"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).filter(|n| n.starts_with(MODEL)).map(String::from));
            }
            l.sort();
            l.dedup();
        }
        if l.is_empty() { Err("NVIDIA lists no voices right now".into()) } else { Ok(l.clone()) }
    }

    /// The voices of a language (`en`, `fr-FR`), with the tones each has.
    pub fn list(&self, language: &str) -> Result<Value, String> {
        let names = self.names()?;
        let mut out: Vec<Value> = Vec::new();
        let mut languages: Vec<String> = Vec::new();
        let want = language.trim().to_uppercase();
        for n in &names {
            let Some(voice) = short(n) else { continue };
            let (lang, who) = voice.split_once('.').unwrap();
            if !languages.iter().any(|l| l == lang) {
                languages.push(lang.into());
            }
            if !lang.starts_with(want.get(..2).unwrap_or(&want)) {
                continue;
            }
            let tone = n.split('.').nth(3).map(tone_of);
            let at = out.iter().position(|o| o["voice"] == voice.as_str()).unwrap_or_else(|| {
                let p = PEOPLE.iter().find(|p| p.0 == who).unwrap();
                out.push(json!({ "voice": voice, "who": p.1, "about": p.2, "tones": [] }));
                out.len() - 1
            });
            if let (Some(t), Some(list)) = (tone, out[at]["tones"].as_array_mut()) {
                list.push(t.into());
            }
        }
        // Actors with tones can act; the others only read.
        out.sort_by_key(|o| std::cmp::Reverse(o["tones"].as_array().map_or(0, Vec::len)));
        Ok(json!({ "voices": out, "languages": languages }))
    }

    /// Whether there is such a voice; when the list can't be had, it may be.
    pub fn check(&self, voice: &str) -> Result<(), String> {
        let base = format!("{MODEL}{voice}");
        match self.names() {
            Ok(n) if !n.iter().any(|n| n.starts_with(&base)) => Err(format!("no voice called '{voice}'; list_voices has them")),
            _ => Ok(()),
        }
    }

    /// The nearest the service has to a voice in a tone.
    fn full(&self, t: &Take) -> Result<String, String> {
        let base = format!("{MODEL}{}", t.voice);
        let names = self.names()?;
        let has = |tone: &str| names.iter().find(|n| n.strip_prefix(&base).and_then(|r| r.strip_prefix('.')).is_some_and(|r| tone_of(r) == tone)).cloned();
        let near: &[&str] = match t.tone.as_str() {
            "sad" => &["sad", "calm"],
            "fearful" => &["fearful", "sad"],
            "surprised" => &["surprised", "happy"],
            "happy" => &["happy", "surprised"],
            "angry" => &["angry"],
            "calm" => &["calm"],
            _ => &["neutral"],
        };
        near.iter()
            .find_map(|n| has(n))
            .or_else(|| names.contains(&base).then(|| base.clone()))
            .or_else(|| names.iter().find(|n| n.starts_with(&base)).cloned())
            .ok_or_else(|| format!("no voice called '{}'; list_voices has them", t.voice))
    }

    /// Speaks a line into the project's folder, once; how long it takes.
    pub fn record(&self, dir: &Path, t: &Take) -> Result<f32, String> {
        let path = file(dir, &t.id());
        if let Some(s) = std::fs::read(&path).ok().and_then(|b| Some(pcm(&b)?.len() as f32 / 2.0 / rate(&b)? as f32)) {
            return Ok(s);
        }
        let voice = self.full(t)?;
        let mut sound: Vec<u8> = Vec::new();
        for part in parts(&t.text) {
            let (kind, body) = form(&[("text", part.as_str()), ("language", &language(&t.voice)), ("voice", voice.as_str()), ("encoding", "LINEAR_PCM"), ("sample_rate_hz", &RATE.to_string())]);
            let wav = self.send("/v1/audio/synthesize", &kind, Some(&body))?;
            let got = pcm(&wav).filter(|p| p.len() > 200).ok_or("NVIDIA's text to speech sent no sound")?;
            if rate(&wav) != Some(RATE) {
                return Err("NVIDIA's text to speech sent another kind of sound than asked for".into());
            }
            if !sound.is_empty() {
                sound.extend(std::iter::repeat_n(0u8, RATE as usize / 5 * 2));
            }
            sound.extend(got);
        }
        if sound.is_empty() {
            return Err("there is nothing to say".into());
        }
        level(&mut sound);
        // Played a little faster, a grown-up sounds like a child.
        let rate = (RATE as f32 * t.pitch.clamp(0.75, 1.3)) as u32;
        let seconds = sound.len() as f32 / 2.0 / rate as f32;
        std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, wav(&sound, rate))).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(seconds)
    }
}

/// `EN-US.Mia` speaks `en-US`.
fn language(voice: &str) -> String {
    let l = voice.split('.').next().unwrap_or("EN-US");
    match l.split_once('-') {
        Some((a, b)) => format!("{}-{b}", a.to_lowercase()),
        None => "en-US".into(),
    }
}

fn tone_of(suffix: &str) -> &'static str {
    match suffix.to_lowercase().as_str() {
        "happy" => "happy",
        "sad" => "sad",
        "angry" => "angry",
        "calm" => "calm",
        "fearful" => "fearful",
        "pleasantsurprised" | "pleasant_surprise" => "surprised",
        _ => "neutral",
    }
}

/// Cuts a long text where a speaker would breathe.
fn parts(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut now = String::new();
    // (stage directions and emoji aren't said)
    let mut quiet = 0;
    let said: String = text
        .chars()
        .filter(|c| {
            match c {
                '[' | '*' if quiet == 0 => quiet = if *c == '*' { 2 } else { 1 },
                ']' if quiet == 1 => {
                    quiet = 0;
                    return false;
                }
                '*' if quiet == 2 => {
                    quiet = 0;
                    return false;
                }
                _ => {}
            }
            quiet == 0 && (c.is_alphanumeric() || c.is_whitespace() || (*c as u32) < 0x3100 && !(0x2190..0x2c00).contains(&(*c as u32)) || (0xff00..0xfff0).contains(&(*c as u32)))
        })
        .collect();
    let said = if quiet == 0 { said } else { text.replace(['[', ']', '*'], " ") };
    for word in said.split_whitespace() {
        let full = now.chars().count() + word.chars().count() + 1;
        let stop = now.ends_with(['.', '!', '?', '…', '。', '！', '？']);
        if !now.is_empty() && (full > LONGEST || stop && full > LONGEST / 2) {
            out.push(std::mem::take(&mut now));
        }
        if !now.is_empty() {
            now.push(' ');
        }
        now.push_str(word);
    }
    if now.chars().any(|c| c.is_alphanumeric()) {
        out.push(now);
    }
    out
}

fn form(fields: &[(&str, &str)]) -> (String, Vec<u8>) {
    const EDGE: &str = "reel-7d1c0f5b2a94";
    let mut body = String::new();
    for (k, v) in fields {
        body += &format!("--{EDGE}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n");
    }
    body += &format!("--{EDGE}--\r\n");
    (format!("multipart/form-data; boundary={EDGE}"), body.into_bytes())
}

/// A chunk of a WAV file.
fn chunk<'a>(b: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let mut at = 12;
    while b.starts_with(b"RIFF") && at + 8 <= b.len() {
        let n = u32::from_le_bytes(b[at + 4..at + 8].try_into().ok()?) as usize;
        let body = &b[at + 8..];
        if &b[at..at + 4] == name {
            // (a stream may not know its length)
            return Some(&body[..n.min(body.len())]);
        }
        at += 8 + n + n % 2;
    }
    None
}
fn pcm(b: &[u8]) -> Option<&[u8]> {
    let f = chunk(b, b"fmt ")?;
    let d = chunk(b, b"data")?;
    (f.get(..4)? == [1, 0, 1, 0] && f.get(14..16)? == [16, 0]).then(|| &d[..d.len() / 2 * 2])
}
fn rate(b: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(chunk(b, b"fmt ")?.get(4..8)?.try_into().ok()?))
}

fn wav(pcm: &[u8], rate: u32) -> Vec<u8> {
    let n = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend(b"RIFF");
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    out.extend(pcm);
    out
}

/// Every voice as loud as the others, and no silence around the words.
fn level(b: &mut Vec<u8>) {
    let v: Vec<f32> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    if peak < 0.005 {
        return;
    }
    let loud = |x: &f32| x.abs() > peak * 0.02;
    let from = v.iter().position(loud).unwrap_or(0).saturating_sub(RATE as usize / 25);
    let to = (v.iter().rposition(loud).unwrap_or(v.len()) + RATE as usize / 8).min(v.len());
    let voiced: Vec<f32> = v[from..to].iter().copied().filter(|x| x.abs() > peak * 0.05).collect();
    let rms = (voiced.iter().map(|x| x * x).sum::<f32>() / voiced.len().max(1) as f32).sqrt();
    let k = (0.16 / rms.max(1e-4)).min(0.97 / peak);
    *b = v[from..to].iter().flat_map(|x| ((x * k).clamp(-1.0, 1.0) * 32767.0).round().to_le_i16()).collect();
}

trait Pcm {
    fn to_le_i16(self) -> [u8; 2];
}
impl Pcm for f32 {
    fn to_le_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::net::Response;

    /// NVIDIA's service: a second of tone for every request.
    #[derive(Default)]
    pub struct Mouth(pub Mutex<Vec<String>>);
    impl Http for Mouth {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("offline".into())
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
            Err("offline".into())
        }
        fn send(&self, r: Request) -> Result<Response, String> {
            assert_eq!(r.headers[0], ("Authorization", "Bearer k"));
            let body = if r.url.ends_with("/list_voices") {
                let v: Vec<String> = ["EN-US.Mia", "EN-US.Mia.Sad", "EN-US.Mia.Calm", "EN-US.Leo", "EN-US.Leo.Angry", "FR-FR.Pascal", "EN-US.Somebody"].iter().map(|v| format!("{MODEL}{v}")).collect();
                json!({ "en-US,fr-FR": { "voices": v } }).to_string().into_bytes()
            } else {
                self.0.lock().unwrap().push(String::from_utf8(r.body.unwrap().to_vec()).unwrap());
                let tone: Vec<u8> = (0..RATE).flat_map(|i| (((i as f32 * 0.05).sin() * 3000.0) as i16).to_le_bytes()).collect();
                wav(&tone, RATE)
            };
            Ok(Response { status: 200, body, ..Default::default() })
        }
    }

    #[test]
    fn a_line_is_spoken_once() {
        let m = Arc::new(Mouth::default());
        let v = Voices::new(m.clone(), "k");
        let dir = std::env::temp_dir().join(format!("reel-voice-{}", std::process::id()));
        let take = |tone: &str, pitch| Take { voice: "EN-US.Mia".into(), tone: tone.into(), pitch, text: "Is this seat taken?".into() };
        let s = v.record(&dir, &take("sad", 1.0)).unwrap();
        assert!((s - 1.0).abs() < 0.05, "{s}");
        assert!((v.record(&dir, &take("sad", 1.0)).unwrap() - s).abs() < 1e-3);
        assert!(v.record(&dir, &take("fearful", 1.25)).unwrap() < s * 0.85, "a child speaks higher and faster");
        let said = m.0.lock().unwrap();
        assert_eq!(said.len(), 2);
        assert!(said[0].contains("EN-US.Mia.Sad") && said[0].contains("en-US") && said[0].contains("Is this seat taken?"));
        assert!(said[1].contains("EN-US.Mia.Sad"), "the nearest tone it has");
        let b = recorded(&dir, &take("sad", 1.0).uri()).unwrap().unwrap();
        assert!(pcm(&b).unwrap().chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).max().unwrap() > 6000, "brought up to level");
        assert!(recorded(&dir, "rbxtemp://rustudio/reel/say/../../x").is_none());
        assert!(v.record(&dir, &Take { voice: "EN-US.Aria".into(), ..take("", 1.0) }).unwrap_err().contains("EN-US.Aria"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn voices_are_listed() {
        let v = Voices::new(Arc::new(Mouth::default()), "k");
        let l = v.list("en").unwrap();
        assert_eq!(l["voices"][0], json!({ "voice": "EN-US.Mia", "who": "woman", "about": "warm and young", "tones": ["calm", "sad"] }));
        assert_eq!((l["voices"].as_array().unwrap().len(), l["languages"].as_array().unwrap().len()), (2, 2));
        assert_eq!(short("Magpie-Multilingual.EN-US.Leo.Angry").as_deref(), Some("EN-US.Leo"));
        assert_eq!(short("fr-fr.pascal").as_deref(), Some("FR-FR.Pascal"));
        assert!(short("Nobody").is_none() && short("EN-US.Nobody").is_none());
    }

    #[test]
    fn long_texts_are_cut_and_directions_left_out() {
        let long = "This is a sentence of some length, said slowly. ".repeat(12);
        let p = parts(&long);
        assert!(p.len() > 2 && p.iter().all(|p| p.chars().count() <= LONGEST && p.ends_with('.')), "{p:?}");
        assert_eq!(parts("[sighs] Hello *waves* there 👋"), ["Hello there"]);
        assert!(parts("...").is_empty());
        assert_eq!(parts("你好，世界"), ["你好，世界"]);
    }
}
