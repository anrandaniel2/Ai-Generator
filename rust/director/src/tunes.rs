//! A catalogue of thousands of public domain (CC0) pieces of music, ambient
//! recordings and sound effects. Only the catalogue is in the app
//! (`library/sounds.tsv`, made by `tools/harvest-sounds.py`); a file is
//! downloaded when a film uses it, at the commit it was listed at, and is
//! then kept in the project's folder.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;

use crate::{
    library::words,
    net::{encode, Http, Request},
};

const LIST: &str = include_str!("../../../library/sounds.tsv");

#[derive(Debug, Serialize)]
pub struct Tune {
    pub key: &'static str,
    /// `music`, `ambience` or `effect`.
    pub kind: &'static str,
    pub seconds: f32,
    /// What brings it to the loudness of the others, in dB.
    pub gain: f32,
    pub bytes: u64,
    pub title: &'static str,
    pub author: &'static str,
    /// Mood, tempo and what it is about.
    pub words: &'static str,
    #[serde(skip)]
    source: usize,
    #[serde(skip)]
    path: &'static str,
}

struct Shelf {
    /// Repository, commit and licence.
    sources: Vec<(&'static str, &'static str, &'static str)>,
    tunes: Vec<Tune>,
    by_key: HashMap<&'static str, usize>,
    found: Vec<BTreeSet<String>>,
}

fn read(list: &'static str) -> Shelf {
    let (mut sources, mut tunes) = (Vec::new(), Vec::<Tune>::new());
    for line in list.lines() {
        let f: Vec<&'static str> = line.split('\t').collect();
        match f[..] {
            ["@", _, repo, commit, licence] => sources.push((repo, commit, licence)),
            [key, kind, seconds, gain, bytes, source, path, title, author, words] => tunes.push(Tune {
                key,
                // (effects that came along with somebody's music)
                kind: if kind == "music" && seconds.parse().is_ok_and(|s: f32| s < 3.0) && !["jingle", "sting", "fanfare", "intro"].iter().any(|w| title.to_lowercase().contains(w)) { "effect" } else { kind },
                seconds: seconds.parse().unwrap_or(0.0),
                gain: gain.parse().unwrap_or(0.0),
                bytes: bytes.parse().unwrap_or(0),
                source: source.parse().unwrap_or(0),
                path,
                title,
                author,
                words,
            }),
            _ => {}
        }
    }
    let by_key = tunes.iter().enumerate().map(|(i, t)| (t.key, i)).collect();
    let found = tunes.iter().map(|t| words(&format!("{} {}", t.title, t.words))).collect();
    Shelf { sources, tunes, by_key, found }
}

fn shelf() -> &'static Shelf {
    static ONCE: OnceLock<Shelf> = OnceLock::new();
    ONCE.get_or_init(|| read(LIST))
}

pub fn count() -> usize {
    shelf().tunes.len()
}

pub fn get(key: &str) -> Option<&'static Tune> {
    let s = shelf();
    s.by_key.get(key).map(|i| &s.tunes[*i])
}

/// What a director means by a word, in the words the catalogue uses.
const ALSO: &[(&str, &[&str])] = &[
    ("sad", &["melancholy", "sorrow", "lonely", "minor", "tragic", "grief"]),
    ("lonely", &["sad", "melancholy", "alone", "solitude"]),
    ("happy", &["cheerful", "joy", "upbeat", "fun", "sunny"]),
    ("funny", &["comedy", "silly", "quirky", "cartoon", "goofy"]),
    ("scary", &["horror", "creepy", "spooky", "dark", "eerie", "haunted"]),
    ("tense", &["suspense", "intense", "danger", "chase", "thriller"]),
    ("chase", &["action", "tense", "fast", "run", "energetic"]),
    ("epic", &["heroic", "battle", "orchestral", "dramatic", "trailer", "cinematic"]),
    ("fight", &["battle", "boss", "action", "combat"]),
    ("romantic", &["love", "tender", "romance"]),
    ("love", &["romantic", "romance", "tender"]),
    ("calm", &["peaceful", "gentle", "relaxing", "soft", "ambient"]),
    ("peaceful", &["calm", "gentle", "relaxing"]),
    ("mysterious", &["mystery", "strange", "magic"]),
    ("magic", &["spell", "magical", "fantasy", "sparkle"]),
    ("party", &["dance", "disco", "upbeat", "funk"]),
    ("triumphant", &["victory", "win", "fanfare", "heroic"]),
    ("victory", &["win", "fanfare", "triumph", "success"]),
    ("door", &["creak", "knock"]),
    ("footsteps", &["footstep", "steps", "walk", "walking"]),
    ("steps", &["footstep", "footsteps"]),
    ("punch", &["hit", "impact", "slap"]),
    ("hit", &["punch", "impact", "thud"]),
    ("explosion", &["boom", "blast", "explode"]),
    ("crowd", &["cheer", "people", "audience", "applause"]),
    ("applause", &["clap", "clapping", "cheer"]),
    ("laugh", &["laughter", "giggle", "laughing"]),
    ("laughing", &["laugh", "laughter", "giggle"]),
    ("scream", &["shout", "yell", "shriek"]),
    ("car", &["engine", "vehicle", "motor"]),
    ("rain", &["storm", "thunder", "drizzle"]),
    ("whoosh", &["swoosh", "swish", "swipe"]),
    ("magical", &["magic", "spell"]),
    ("water", &["splash", "river", "stream", "drip"]),
    ("phone", &["ring", "ringtone", "telephone"]),
    ("birds", &["bird", "chirp"]),
    ("dog", &["bark"]),
    ("cat", &["meow"]),
    ("piano", &["keys"]),
];
const NOISE: &[&str] = &["a", "an", "the", "and", "or", "of", "for", "with", "in", "on", "to", "some", "sound", "sounds", "effect", "effects", "sfx", "music", "song", "track", "loop", "soundtrack", "that", "is", "like", "very"];

/// Singular, for comparing.
fn stem(w: &str) -> &str {
    if w.len() > 3 { w.strip_suffix('s').filter(|s| !s.ends_with('s')).unwrap_or(w) } else { w }
}

/// The best for `text`. `kind` may be empty; `longest` and `shortest` 0.
pub fn search(text: &str, kind: &str, shortest: f32, longest: f32, limit: usize) -> Vec<&'static Tune> {
    let s = shelf();
    let asked: Vec<String> = words(text).into_iter().filter(|w| !NOISE.contains(&w.as_str())).collect();
    let near: Vec<(&str, Vec<&str>)> = asked.iter().map(|w| (stem(w), ALSO.iter().filter(|a| stem(a.0) == stem(w)).flat_map(|a| a.1.iter().copied()).collect())).collect();
    let mut found: Vec<(f32, &Tune)> = s
        .tunes
        .iter()
        .zip(&s.found)
        .filter(|(t, _)| (kind.is_empty() || t.kind == kind) && t.seconds >= shortest && (longest <= 0.0 || t.seconds <= longest))
        .filter_map(|(t, has)| {
            let title = words(t.title);
            let mut score = 0.0;
            for (w, also) in &near {
                let is = |set: &BTreeSet<String>, w: &str| set.iter().any(|h| stem(h) == w);
                score += if is(&title, w) {
                    3.0
                } else if is(has, w) {
                    2.0
                } else if also.iter().any(|a| is(has, a)) {
                    1.0
                } else if w.len() > 3 && title.iter().any(|h| h.starts_with(w) || h.len() > 3 && w.starts_with(h.as_str())) {
                    0.8
                } else {
                    0.0
                };
            }
            // Nothing asked for: a mixed handful, whole pieces with a name first.
            if near.is_empty() {
                let mix = t.key.bytes().fold(7u32, |h, b| h.wrapping_mul(16777619) ^ b as u32) % 1000;
                score = mix as f32 / 1000.0 + if (2..=4).contains(&title.len()) && !t.title.contains(|c: char| c.is_ascii_digit()) && (t.kind == "effect" || t.seconds >= 30.0) { 1.0 } else { 0.0 };
            }
            // Short titles that match say more than long ones.
            (score > 0.0 || near.is_empty()).then(|| (score - title.len() as f32 * 0.02, t))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Not ten takes of the same thing.
    let mut packs: HashMap<&str, usize> = HashMap::new();
    let folder = |t: &Tune| t.path.rsplit_once('/').map_or("", |p| p.0);
    let mut out: Vec<&Tune> = Vec::new();
    for (_, t) in &found {
        let n = packs.entry(folder(t)).or_default();
        *n += 1;
        if *n <= 3 || folder(t).split('/').count() < 2 {
            out.push(t);
        }
        if out.len() == limit {
            break;
        }
    }
    out
}

const HERE: &str = "rbxasset://reel/lib/";

/// What the engine knows it by.
pub fn uri(key: &str) -> String {
    format!("{HERE}{key}")
}

impl Tune {
    pub fn volume(&self) -> f32 {
        10f32.powf(self.gain / 20.0)
    }

    /// Its file in a project's folder.
    pub fn file(&self, dir: &Path) -> PathBuf {
        dir.join("sounds").join(format!("{}.{}", self.key, self.path.rsplit('.').next().unwrap_or("ogg").to_lowercase()))
    }

    /// Its bytes, downloaded unless they are here already.
    pub fn fetch(&self, http: &dyn Http, dir: &Path) -> Result<Vec<u8>, String> {
        let file = self.file(dir);
        if let Ok(b) = std::fs::read(&file) {
            return Ok(b);
        }
        let (repo, commit, _) = shelf().sources.get(self.source).ok_or("the sound catalogue is damaged")?;
        let path = self.path.split('/').map(encode).collect::<Vec<_>>().join("/");
        let url = format!("https://raw.githubusercontent.com/{repo}/{commit}/{path}");
        let mut last = String::new();
        for wait in [0u64, 2, 6] {
            std::thread::sleep(std::time::Duration::from_secs(if cfg!(test) { 0 } else { wait }));
            match http.send(Request { url: &url, seconds: 120, most: self.bytes + 1024, ..Default::default() }) {
                Ok(r) if r.status == 200 && r.body.len() as u64 == self.bytes => {
                    let part = file.with_extension("part");
                    std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&part, &r.body)).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
                    return Ok(r.body);
                }
                Ok(r) if r.status == 200 => last = "it arrived incomplete".into(),
                Ok(r) => last = format!("HTTP {}", r.status),
                Err(e) => last = e,
            }
        }
        Err(format!("the sound '{}' couldn't be downloaded: {last}", self.key))
    }
}

/// The sound or recording behind an address the engine asks for.
pub fn supply(http: &dyn Http, dir: &Path, uri: &str) -> Option<Result<Vec<u8>, String>> {
    if let Some(key) = uri.strip_prefix(HERE) {
        return Some(get(key).ok_or_else(|| format!("no sound called '{key}'")).and_then(|t| t.fetch(http, dir)));
    }
    crate::voice::recorded(dir, uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Response;
    use serde_json::Value;

    #[test]
    fn the_catalogue_is_sound() {
        assert!(count() > 3000, "{}", count());
        let s = shelf();
        assert_eq!(s.by_key.len(), count(), "keys are unique");
        for t in &s.tunes {
            assert!(["music", "ambience", "effect"].contains(&t.kind), "{}", t.key);
            assert!(t.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && t.seconds > 0.0 && t.bytes > 0 && t.source < s.sources.len(), "{}", t.key);
        }
        assert!(s.sources.iter().all(|s| s.1.len() == 40 && s.2 == "CC0-1.0"));
        // our own sounds keep their names
        assert!(crate::sfx::SOUNDS.iter().all(|o| get(o.0).is_none()));
    }

    #[test]
    fn moods_and_things_are_found() {
        for (what, kind) in [("sad piano", "music"), ("epic battle", "music"), ("happy upbeat", "music"), ("creepy horror", "music"), ("door creak", "effect"), ("footsteps", "effect"), ("explosion", "effect"), ("punch", "effect"), ("rain", ""), ("laughing", "effect")] {
            let found = search(what, kind, 0.0, 0.0, 10);
            assert!(found.len() >= 3, "{what}: {found:?}");
            assert!(kind.is_empty() || found.iter().all(|t| t.kind == kind));
        }
        assert!(search("music", "music", 60.0, 120.0, 5).iter().all(|t| (60.0..=120.0).contains(&t.seconds)));
        assert!(search("zxqj", "", 0.0, 0.0, 5).is_empty());
    }

    #[test]
    fn a_file_is_fetched_once() {
        struct Host(std::sync::Mutex<Vec<String>>, usize);
        impl Http for Host {
            fn get(&self, _: &str) -> Result<Response, String> {
                unreachable!()
            }
            fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
                unreachable!()
            }
            fn send(&self, r: Request) -> Result<Response, String> {
                let mut seen = self.0.lock().unwrap();
                seen.push(r.url.into());
                Ok(Response { status: 200, body: vec![7; if seen.len() == 1 { 3 } else { self.1 }], ..Default::default() })
            }
        }
        let t = &shelf().tunes[0];
        let dir = std::env::temp_dir().join(format!("reel-tunes-{}", std::process::id()));
        let host = Host(Default::default(), t.bytes as usize);
        assert_eq!(t.fetch(&host, &dir).unwrap().len() as u64, t.bytes, "a broken download is tried again");
        supply(&host, &dir, &uri(t.key)).unwrap().unwrap();
        let seen = host.0.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].starts_with("https://raw.githubusercontent.com/") && !seen[0].contains(' '));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
