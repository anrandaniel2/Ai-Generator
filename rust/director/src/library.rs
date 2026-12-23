//! The animation library: real Roblox animations by ID, searchable by name,
//! ID, creator, category, keyword and rig, with the user's favourites and
//! collections on top.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{clip::ClipInfo, model::Rig};

pub const CATEGORIES: &[(&str, &[&str])] = &[
    ("walking", &["walk", "walking", "stroll", "stride", "strut", "step", "enter", "enters", "approach"]),
    ("running", &["run", "running", "jog", "runs", "chase"]),
    ("sprinting", &["sprint", "sprinting", "dash", "flee"]),
    ("jumping", &["jump", "jumping", "leap", "hop", "jacks"]),
    ("falling", &["fall", "falling", "trip", "tumble", "drop"]),
    ("sitting", &["sit", "sitting", "seat", "seated", "sits"]),
    ("standing", &["stand", "standing", "pose", "tpose"]),
    ("idle", &["idle", "wait", "waiting", "breathe", "bored", "look"]),
    ("dancing", &["dance", "dancing", "samba", "cha", "floss", "shuffle", "twirl", "rock", "robot", "moonwalk", "disco"]),
    ("fighting", &["fight", "fighting", "attack", "brawl", "battle", "slash", "lunge", "sword"]),
    ("punching", &["punch", "punching", "jab", "uppercut"]),
    ("kicking", &["kick", "kicking", "roundhouse"]),
    ("swimming", &["swim", "swimming", "float", "dive"]),
    ("climbing", &["climb", "climbing", "ladder"]),
    ("crying", &["cry", "crying", "sad", "sob", "weep", "tears", "upset", "tantrum", "grief", "lonely", "dejected"]),
    ("laughing", &["laugh", "laughing", "haha", "giggle", "chuckle", "mock", "tease", "lol", "happy", "laughs"]),
    ("waving", &["wave", "waving", "hello", "hi", "greet", "goodbye", "bye", "salute", "beckon"]),
    ("pointing", &["point", "pointing", "point2", "accuse", "indicate"]),
    ("talking", &["talk", "talking", "speak", "explain", "agree", "disagree", "shrug", "nod", "argue", "conversation", "discuss"]),
    ("surprised", &["surprise", "surprised", "shock", "shocked", "gasp", "confused", "startled", "amazed"]),
    ("scared", &["scared", "cower", "fear", "afraid", "shy", "hide", "nervous", "tremble", "sneaky", "terrified"]),
    ("death", &["death", "die", "dying", "dead", "defeat", "collapse"]),
    ("combat", &["combat", "weapon", "sword", "shoot", "gun", "block", "slash", "lunge", "blast", "hero"]),
    ("cinematic", &["cinematic", "cutscene", "scene", "dramatic", "landing", "entrance", "sleep", "dizzy"]),
    ("emotes", &["emote", "applaud", "clap", "cheer", "celebrate", "curtsy", "bow", "tilt"]),
    ("custom", &[]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Its file was read, so it can be previewed and used.
    Available,
    /// Roblox refused the file without a sign-in. Kept as metadata; it loads
    /// for accounts and places that are allowed to use it.
    SignIn,
    #[default]
    Unchecked,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimationEntry {
    pub id: u64,
    pub name: String,
    pub creator: String,
    pub creator_id: u64,
    pub description: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    /// Which file it came from: `emote`, `animation pack`, `default script`,
    /// `creator store`, `file`, `made` (by the director).
    pub source: String,
    /// The catalog item wrapping it (an emote's own ID), 0 when none.
    pub item_id: u64,
    pub access: Access,
    /// Local clips: the file in the project folder.
    pub file: String,
    pub info: ClipInfo,
}

impl AnimationEntry {
    pub fn supports(&self, rig: Rig) -> bool {
        self.info.rigs.is_empty() || self.info.rigs.contains(&rig)
    }
    pub fn thumbnail_id(&self) -> u64 {
        if self.item_id != 0 { self.item_id } else { self.id }
    }
    /// The categories its name and keywords suggest.
    pub fn categorise(&mut self) {
        let mut words = words(&self.name);
        words.extend(words_of(&self.keywords));
        for (cat, keys) in CATEGORIES {
            if keys.iter().any(|k| words.contains(*k)) && !self.categories.iter().any(|c| c == cat) {
                self.categories.push(cat.to_string());
            }
        }
        if self.source == "emote" && !self.categories.iter().any(|c| c == "emotes") {
            self.categories.push("emotes".into());
        }
        if (self.source == "file" || self.source == "made") && !self.categories.iter().any(|c| c == "custom") {
            self.categories.push("custom".into());
        }
    }
}

fn words_of(list: &[String]) -> BTreeSet<String> {
    list.iter().flat_map(|k| words(k)).collect()
}

/// Lower-case words, splitting CamelCase and punctuation.
pub fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cur = String::new();
    let mut lower = false;
    for c in text.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && lower) {
            if !cur.is_empty() {
                out.insert(std::mem::take(&mut cur));
            }
        }
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        }
        lower = c.is_lowercase();
    }
    if !cur.is_empty() {
        out.insert(cur);
    }
    out
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub creator: String,
    pub category: String,
    pub rig: Option<Rig>,
    /// Only clips that can be played now.
    pub available: bool,
    pub looped: Option<bool>,
    pub max_duration: f32,
    pub favorites: bool,
    pub collection: String,
    pub limit: usize,
}

/// A Roblox audio asset under a name the director can ask for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundEntry {
    pub key: String,
    pub id: u64,
    pub name: String,
    pub creator: String,
    /// `music`, `ambience` or `effect`.
    pub kind: String,
    /// Made by this app rather than by a Roblox asset (see `sfx`).
    pub synth: bool,
}

/// A catalog item characters can be dressed in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wearable {
    /// `shirt`, `pants`, `hair`, `hat`, `face`.
    pub kind: String,
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub entries: Vec<AnimationEntry>,
    pub sounds: Vec<SoundEntry>,
    pub wardrobe: Vec<Wearable>,
    pub favorites: BTreeSet<u64>,
    pub collections: BTreeMap<String, Vec<u64>>,
}

impl Library {
    pub fn from_json(bytes: &[u8]) -> Result<Library, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("animation library: {e}"))
    }

    pub fn get(&self, id: u64) -> Option<&AnimationEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Adds or updates an entry; what was learnt from the file is never lost
    /// to a later metadata-only result.
    pub fn merge(&mut self, mut e: AnimationEntry) {
        if e.categories.is_empty() {
            e.categorise();
        }
        // Made again under the same name, it takes the place of the old one.
        if e.source == "made" {
            self.entries.retain(|o| o.source != "made" || o.id == e.id || o.name != e.name || o.info.rigs != e.info.rigs);
        }
        match self.entries.iter_mut().find(|o| o.id == e.id) {
            Some(old) => {
                if e.access != Access::Available && old.access == Access::Available {
                    return;
                }
                if e.creator.is_empty() {
                    e.creator = std::mem::take(&mut old.creator);
                    e.creator_id = old.creator_id;
                }
                *old = e;
            }
            None => self.entries.push(e),
        }
    }

    fn score(&self, e: &AnimationEntry, q: &Query, wanted: &BTreeSet<String>) -> Option<f32> {
        if q.rig.is_some_and(|r| !e.supports(r))
            || (q.available && e.access != Access::Available)
            || (q.favorites && !self.favorites.contains(&e.id))
            || (!q.collection.is_empty() && !self.collections.get(&q.collection).is_some_and(|c| c.contains(&e.id)))
            || (!q.category.is_empty() && !e.categories.iter().any(|c| c.eq_ignore_ascii_case(&q.category)))
            || (!q.creator.is_empty()
                && !e.creator.to_lowercase().contains(&q.creator.to_lowercase())
                && e.creator_id.to_string() != q.creator)
            || q.looped.is_some_and(|l| l != e.info.looped)
            || (q.max_duration > 0.0 && e.info.duration > q.max_duration)
        {
            return None;
        }
        let mut s = match e.access {
            Access::Available => 1.0,
            _ => 0.0,
        };
        if self.favorites.contains(&e.id) {
            s += 0.5;
        }
        if wanted.is_empty() {
            return Some(s);
        }
        let (name, keys) = (words(&e.name), words_of(&e.keywords));
        let mut hit = false;
        for w in wanted {
            if *w == e.id.to_string() || *w == e.item_id.to_string() {
                s += 100.0;
                hit = true;
            }
            if name.contains(w) {
                s += 6.0;
                hit = true;
            } else if w.len() > 2 && name.iter().any(|n| n.starts_with(w.as_str()) || (n.len() > 3 && w.starts_with(n.as_str()))) {
                s += 4.0;
                hit = true;
            }
            if keys.contains(w) {
                s += 3.0;
                hit = true;
            }
            // "crying" finds Sad, "laughs" finds Haha
            for (cat, syn) in CATEGORIES {
                if (w == cat || syn.contains(&w.as_str())) && e.categories.iter().any(|c| c == cat) {
                    s += 2.5;
                    hit = true;
                }
            }
        }
        hit.then_some(s)
    }

    pub fn search(&self, q: &Query) -> Vec<&AnimationEntry> {
        const NOISE: &[&str] = &["a", "an", "the", "animation", "anim", "r6", "r15", "and", "to", "of", "with", "in", "at", "while", "slowly", "character"];
        let mut q = q.clone();
        let all = words(&q.text);
        if q.rig.is_none() {
            q.rig = match (all.contains("r6"), all.contains("r15")) {
                (true, false) => Some(Rig::R6),
                (false, true) => Some(Rig::R15),
                _ => None,
            };
        }
        let wanted: BTreeSet<String> = all.into_iter().filter(|w| !NOISE.contains(&w.as_str())).collect();
        let mut found: Vec<(f32, &AnimationEntry)> =
            self.entries.iter().filter_map(|e| Some((self.score(e, &q, &wanted)?, e))).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        let limit = if q.limit == 0 { 50 } else { q.limit };
        found.into_iter().take(limit).map(|f| f.1).collect()
    }

    /// The clip a character falls back to for `idle`, `walk`, `run` or `sit`.
    pub fn default_for(&self, what: &str, rig: Rig) -> Option<&AnimationEntry> {
        let id = match (what, rig) {
            ("idle", Rig::R15) => 507766388,
            ("walk", Rig::R15) => 507777826,
            ("run", Rig::R15) => 507767714,
            ("sit", Rig::R15) => 2506281703,
            ("idle", Rig::R6) => 180435571,
            ("walk", Rig::R6) => 180426354,
            ("run", Rig::R6) => 180426354,
            ("sit", Rig::R6) => 178130996,
            _ => return None,
        };
        self.get(id)
    }
}

/// Default clips by ID, for when the library file has no entry.
pub fn default_id(what: &str, rig: Rig) -> u64 {
    match (what, rig) {
        ("walk", Rig::R15) => 507777826,
        ("run", Rig::R15) => 507767714,
        ("sit", Rig::R15) => 2506281703,
        (_, Rig::R15) => 507766388,
        ("walk" | "run", Rig::R6) => 180426354,
        ("sit", Rig::R6) => 178130996,
        (_, Rig::R6) => 180435571,
    }
}

/// The ground speed a walk or run cycle was made for, in studs a second at
/// playback speed 1. Roblox's Animate script plays its R15 walk at half and
/// its run at full of 16 studs/s x 1/1.25, and its R6 walk at 14.5.
pub fn stride_speed(e: &AnimationEntry) -> Option<f32> {
    let is = |c: &str| e.categories.iter().any(|x| x == c);
    if e.info.root_motion[2].hypot(e.info.root_motion[0]) > 3.0 || e.source == "emote" {
        return None;
    }
    if is("running") || is("sprinting") {
        Some(if e.info.rigs == [Rig::R6] { 14.5 } else { 12.8 })
    } else if is("walking") {
        Some(if e.info.rigs == [Rig::R6] { 14.5 } else { 6.4 })
    } else {
        None
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn entry(id: u64, name: &str, source: &str, rigs: &[Rig]) -> AnimationEntry {
        AnimationEntry {
            id,
            name: name.into(),
            creator: "Roblox".into(),
            creator_id: 1,
            source: source.into(),
            access: Access::Available,
            info: ClipInfo { rigs: rigs.to_vec(), duration: 2.0, ..Default::default() },
            ..Default::default()
        }
    }

    pub fn library() -> Library {
        let mut l = Library::default();
        for e in [
            entry(507777826, "Walk", "default script", &[Rig::R15]),
            entry(507767714, "Run", "default script", &[Rig::R15]),
            entry(180426354, "Walk R6", "default script", &[Rig::R6]),
            entry(507766388, "Idle", "default script", &[Rig::R15]),
            entry(180435571, "Idle R6", "default script", &[Rig::R6]),
            entry(2506281703, "Sit", "default script", &[Rig::R15]),
            entry(178130996, "Sit R6", "default script", &[Rig::R6]),
            entry(10714350889, "Haha", "emote", &[Rig::R15]),
            entry(10714392876, "Sad", "emote", &[Rig::R15]),
            entry(129423131, "Laugh R6", "default script", &[Rig::R6]),
        ] {
            l.merge(e);
        }
        l.merge(AnimationEntry { id: 99, name: "Epic Laugh".into(), creator: "someone".into(), access: Access::SignIn, source: "creator store".into(), ..Default::default() });
        l
    }

    #[test]
    fn finds_by_meaning_id_and_rig() {
        let l = library();
        let first = |t: &str, rig| l.search(&Query { text: t.into(), rig, available: true, ..Default::default() })[0].id;
        assert_eq!(first("laughing", Some(Rig::R15)), 10714350889);
        assert_eq!(first("laughs", Some(Rig::R6)), 129423131);
        assert_eq!(first("crying", None), 10714392876);
        assert_eq!(first("r6 walk", None), 180426354);
        assert_eq!(first("10714392876", None), 10714392876);
        assert!(l.search(&Query { text: "zzz".into(), ..Default::default() }).is_empty());
    }

    #[test]
    fn metadata_never_replaces_a_read_file() {
        let mut l = library();
        l.merge(AnimationEntry { id: 10714392876, name: "x".into(), access: Access::SignIn, ..Default::default() });
        assert_eq!(l.get(10714392876).unwrap().name, "Sad");
        l.favorites.insert(99);
        l.collections.insert("bullies".into(), vec![10714350889]);
        let q = Query { favorites: true, ..Default::default() };
        assert_eq!(l.search(&q).iter().map(|e| e.id).collect::<Vec<_>>(), [99]);
        let q = Query { collection: "bullies".into(), ..Default::default() };
        assert_eq!(l.search(&q)[0].name, "Haha");
    }
}
