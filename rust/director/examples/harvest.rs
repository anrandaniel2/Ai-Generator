//! Builds `library/library.json`: finds real animations, clothing and music on
//! Roblox with signed-out public requests, reads every file it may read, and
//! writes down what it learnt. Nothing downloaded is stored, only metadata.
//!
//!   cargo run --release -p reel-director --example harvest -- OUT.json

use std::{collections::BTreeSet, thread::sleep, time::Duration};

use reel_director::{
    clip,
    library::{Access, AnimationEntry, Library, SoundEntry, Wearable, CATEGORIES},
    net::{Assets, Http, Web},
    roblox, sfx,
};
use serde_json::Value;

/// The clips of Roblox's own R6 and R15 Animate scripts and chat emotes.
const DEFAULTS: &[(u64, &str)] = &[
    (180435571, "Idle R6"), (180435792, "Idle look R6"), (180426354, "Walk R6"), (125750702, "Jump R6"), (180436148, "Fall R6"),
    (180436334, "Climb R6"), (178130996, "Sit R6"), (182393478, "Hold tool R6"), (129967390, "Sword slash R6"), (129967478, "Sword lunge R6"),
    (128777973, "Wave R6"), (128853357, "Point R6"), (129423131, "Laugh R6"), (129423030, "Cheer R6"),
    (182435998, "Dance 1 R6"), (182491037, "Dance 1b R6"), (182491065, "Dance 1c R6"), (182436842, "Dance 2 R6"), (182491248, "Dance 2b R6"),
    (182491277, "Dance 2c R6"), (182436935, "Dance 3 R6"), (182491368, "Dance 3b R6"), (182491423, "Dance 3c R6"),
    (507766388, "Idle"), (507766666, "Idle look"), (507766951, "Idle look around"), (507777826, "Walk"), (507767714, "Run"), (913376220, "Run"), (913402848, "Walk"),
    (507784897, "Swim"), (507785072, "Swim idle"), (507765000, "Jump"), (507767968, "Fall"), (507765644, "Climb"), (2506281703, "Sit"),
    (507768133, "Sit classic"), (507768375, "Hold tool"), (522635514, "Sword slash"), (522638767, "Sword lunge"),
    (507770239, "Wave"), (507770453, "Point"), (507770818, "Laugh"), (507770677, "Cheer"),
    (507771019, "Dance 1"), (507771955, "Dance 1b"), (507772104, "Dance 1c"), (507776043, "Dance 2"), (507776720, "Dance 2b"),
    (507776879, "Dance 2c"), (507777268, "Dance 3"), (507777451, "Dance 3b"), (507777623, "Dance 3c"),
];

/// Emotes by name; the catalogue lists more, these are the known clips.
const EMOTES: &[(u64, &str)] = &[
    (10713966026, "Applaud"), (10714338461, "Tilt"), (10714392876, "Sad"), (10714374484, "Shrug"), (10714359093, "Hello"), (10714395441, "Point2"),
    (10714356920, "Stadium"), (10713992055, "Bored"), (10714061912, "Curtsy"), (10714360343, "Sleep"), (10714360164, "Hero Landing"),
    (10714352626, "Happy"), (10714369325, "Shy"), (10714347256, "Godlike"), (10714089137, "Zombie"), (10714350889, "Haha"), (10714091938, "Fashionable"),
    (4940563117, "Cower"), (10714362852, "High Wave"), (10714383856, "Line Dance"), (10714066964, "Dizzy"), (10714378156, "Jumping Wave"),
    (10713990381, "Bodybuilder"), (10714016223, "Celebrate"), (10714389988, "Salute"),
];

const BUNDLES: &[u64] = &[667, 82, 80, 56, 68, 33, 39, 43, 48, 55, 63, 75, 79, 81, 83, 356];

const MUSIC: &[(&str, &str)] = &[
    ("music_sad", "sad piano"), ("music_lonely", "melancholy"), ("music_tense", "suspense"), ("music_happy", "happy ukulele"), ("music_hopeful", "inspiring"),
    ("music_epic", "epic orchestral"), ("music_calm", "calm ambient"), ("music_dance", "dance pop"), ("music_mystery", "mystery"), ("music_action", "action chase"), ("music_school", "playful"),
];

/// Known free Roblox items; the catalogue search adds to them.
const WEAR: &[(&str, u64)] = &[
    ("shirt", 607785314), ("shirt", 398633584), ("shirt", 382538059), ("shirt", 398635081), ("shirt", 4047886060), ("shirt", 144076436), ("shirt", 144076358), ("shirt", 382537702), ("shirt", 855776103),
    ("pants", 398633812), ("pants", 398635338), ("pants", 144076760), ("pants", 382537569), ("pants", 855783877), ("pants", 144076512),
    ("hat", 607702162), ("hat", 376527500), ("hat", 376526673), ("hair", 1772336109), ("hair", 376524487), ("hair", 451221329), ("hair", 63690008), ("hair", 376548738), ("hair", 62724852), ("hair", 417457461), ("hair", 398672920),
    ("face", 144075659), ("face", 86487700), ("face", 7074749), ("face", 2222771916), ("face", 144080495), ("face", 398670843), ("face", 20418658), ("face", 7074764), ("face", 209995366), ("face", 616381207),
];

fn json(web: &Web, url: &str) -> Option<Value> {
    for wait in [5, 15, 40, 60] {
        match web.get(url) {
            Ok(r) if r.status == 200 => return r.json().ok(),
            Ok(r) if r.status == 429 => sleep(Duration::from_secs(wait)),
            Ok(r) => {
                println!("  {} {url}", r.status);
                return None;
            }
            Err(e) => println!("  {e}"),
        }
    }
    None
}

/// Reads an entry, again if Roblox was busy.
fn read(web: &Web, lib: &mut Library, e: AnimationEntry) -> usize {
    let mut got = roblox::inspect(web, e.clone());
    for wait in [1500, 5000] {
        if got.iter().any(|g| g.access == Access::Available) || e.source == "creator store" {
            break;
        }
        sleep(Duration::from_millis(wait));
        got = roblox::inspect(web, e.clone());
    }
    let n = got.iter().filter(|g| g.access == Access::Available).count();
    for mut g in got {
        if g.source == "animation pack" {
            // "Zombie Walk (walk WalkAnim)" says it twice
            g.name = g.name.replace("Anim)", ")");
        }
        g.categorise();
        if g.access != Access::Available {
            println!("  no file: {} {} {:?}", g.id, g.name, g.access);
        }
        lib.merge(g);
    }
    n
}

/// Whether everything an item points at can be read too.
fn whole(web: &Web, id: u64) -> bool {
    let Ok(b) = web.fetch(id) else { return false };
    let Ok(dom) = clip::read_dom(&b) else { return false };
    let mut links = BTreeSet::new();
    for i in dom.descendants() {
        for v in i.properties.values() {
            use rbx_dom_weak::types::Variant;
            let u = match v {
                Variant::ContentId(c) => c.as_str().to_string(),
                Variant::Content(c) => c.as_uri().unwrap_or("").to_string(),
                _ => continue,
            };
            links.extend(clip::asset_id(&u));
        }
    }
    links.into_iter().all(|l| web.fetch(l).is_ok())
}

fn main() {
    let out = std::env::args().nth(1).expect("where to write?");
    let web = Web::default();
    let mut lib = Library { sounds: sfx::entries(), ..Default::default() };

    println!("## defaults");
    for (id, name) in DEFAULTS {
        read(&web, &mut lib, AnimationEntry { id: *id, name: name.to_string(), creator: "Roblox".into(), creator_id: 1, source: "default script".into(), ..Default::default() });
    }
    println!("## packs");
    for b in BUNDLES {
        let Some(d) = json(&web, &format!("https://catalog.roblox.com/v1/bundles/{b}/details")) else { continue };
        println!("{b} {}", d["name"]);
        for i in d["items"].as_array().into_iter().flatten().filter(|i| i["type"] == "Asset") {
            let (Some(id), Some(name)) = (i["id"].as_u64(), i["name"].as_str()) else { continue };
            // (Rthro's bundle also has body parts)
            if !["Idle", "Walk", "Run", "Jump", "Fall", "Climb", "Swim"].iter().any(|k| name.contains(k)) {
                continue;
            }
            read(&web, &mut lib, AnimationEntry { item_id: id, name: name.into(), creator: "Roblox".into(), creator_id: 1, keywords: vec![d["name"].as_str().unwrap_or("").to_lowercase()], source: "animation pack".into(), ..Default::default() });
        }
        sleep(Duration::from_millis(500));
    }
    println!("## emotes");
    for (id, name) in EMOTES {
        read(&web, &mut lib, AnimationEntry { id: *id, name: name.to_string(), creator: "Roblox".into(), creator_id: 1, source: "emote".into(), ..Default::default() });
    }
    let mut cursor = String::new();
    for _ in 0..12 {
        match roblox::search_emotes(&web, "", &cursor) {
            Ok((list, next)) => {
                for e in list {
                    let n = read(&web, &mut lib, e.clone());
                    println!("{} {} {n}", e.item_id, e.name);
                    sleep(Duration::from_millis(250));
                }
                cursor = next;
            }
            Err(e) => {
                println!("  {e}");
                sleep(Duration::from_secs(20));
            }
        }
        if cursor.is_empty() {
            break;
        }
    }
    println!("## creator store");
    for (cat, words) in CATEGORIES.iter().filter(|c| !c.1.is_empty()) {
        for kw in std::iter::once(*cat).chain(words.iter().copied().filter(|w| w != cat).take(1)).chain([format!("r6 {cat}").as_str()]) {
            match roblox::search_store(&web, kw, 12) {
                Ok(list) => {
                    let (all, mut ok) = (list.len(), 0);
                    for mut e in list {
                        e.categories.push(cat.to_string());
                        ok += read_quiet(&web, &mut lib, e);
                    }
                    println!("{kw}: {all} found, {ok} readable");
                }
                Err(e) => println!("{kw}: {e}"),
            }
            sleep(Duration::from_millis(400));
        }
    }
    println!("## wardrobe");
    let mut seen = BTreeSet::new();
    let mut wear: Vec<(String, u64, String)> = WEAR.iter().map(|w| (w.0.to_string(), w.1, String::new())).collect();
    for kw in ["shirt", "jacket", "hoodie", "pants", "jeans", "hair", "cap", "beanie", "glasses", "smile", "face"] {
        let Some(d) = json(&web, &format!("https://catalog.roblox.com/v1/search/items/details?Category=1&Keyword={kw}&Limit=30&CreatorTargetId=1&CreatorType=1&MaxPrice=0")) else { continue };
        for i in d["data"].as_array().into_iter().flatten().filter(|i| i["itemType"] == "Asset") {
            let kind = match i["assetType"].as_u64() { Some(11) => "shirt", Some(12) => "pants", Some(41) => "hair", Some(8 | 42) => "hat", Some(18) => "face", _ => continue };
            wear.push((kind.into(), i["id"].as_u64().unwrap_or(0), i["name"].as_str().unwrap_or("").into()));
        }
        sleep(Duration::from_secs(2));
    }
    for (kind, id, name) in wear {
        if !seen.insert(id) {
            continue;
        }
        let ok = whole(&web, id);
        let name = if name.is_empty() { roblox::details(&web, id).map(|d| d.name).unwrap_or_default() } else { name };
        println!("{kind} {id} {name} {ok}");
        if ok && !name.is_empty() {
            lib.wardrobe.push(Wearable { kind, id, name });
        }
    }
    println!("## music");
    for (key, kw) in MUSIC {
        let Some(d) = json(&web, &format!("https://apis.roblox.com/toolbox-service/v1/marketplace/3?limit=30&includeOnlyVerifiedCreators=false&keyword={}", kw.replace(' ', "%20"))) else { continue };
        let mut n = 0;
        for id in d["data"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_u64()) {
            let Ok(b) = web.fetch(id) else { continue };
            let Ok(info) = roblox::details(&web, id) else { continue };
            n += 1;
            println!("{key} {id} {} by {} {} bytes", info.name, info.creator, b.len());
            lib.sounds.push(SoundEntry { key: if n == 1 { key.to_string() } else { format!("{key}_{n}") }, id, name: info.name, creator: info.creator, kind: "music".into(), synth: false });
            if n == 3 {
                break;
            }
        }
        println!("{key}: {n}");
    }
    let ready = lib.entries.iter().filter(|e| e.access == Access::Available).count();
    println!("## {} animations, {ready} readable; {} sounds; {} clothes", lib.entries.len(), lib.sounds.len(), lib.wardrobe.len());
    for (cat, _) in CATEGORIES {
        let of = |a: bool| lib.entries.iter().filter(|e| e.categories.iter().any(|c| c == cat) && (!a || e.access == Access::Available)).count();
        println!("{cat}: {} of {}", of(true), of(false));
    }
    std::fs::write(out, serde_json::to_vec(&lib).unwrap()).unwrap();
}

fn read_quiet(web: &Web, lib: &mut Library, e: AnimationEntry) -> usize {
    let mut n = 0;
    for mut g in roblox::inspect(web, e) {
        g.categorise();
        n += (g.access == Access::Available) as usize;
        lib.merge(g);
    }
    n
}
