//! Pictures that aren't Roblox's: surfaces from Poly Haven (CC0) for the
//! project's parts, and Kenney's sprites (CC0) for its particles. The engine
//! only takes numbered assets, so each gets a number of its own, far above
//! Roblox's, and is put into the engine's cache under it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::{
    library::words,
    model::{Project, Texture},
    net::{encode, Http, Request},
};

const KENNEY: &str = "kenney:";
const SPRITES: &str = "https://raw.githubusercontent.com/Calinou/kenney-particle-pack/ab7086639ee73be31abd87feb21bf1402d4e8144/addons/kenney_particle_pack/";
const HAVEN: &str = "https://dl.polyhaven.org/";
const API: &str = "https://api.polyhaven.com/";
/// Poly Haven asks for a name and a purpose.
const AGENT: &str = "RobloxCreator/0.4 (https://github.com/anrandaniel2/Ai-Generator; textures for film sets)";

/// The number the engine knows a picture by.
pub fn number(id: &str, map: &str) -> u64 {
    let hash = id.bytes().chain([b'/']).chain(map.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    8_000_000_000_000_000 + hash % 1_000_000_000_000_000
}

/// A picture the project needs, and where it is kept in its folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Picture {
    pub number: u64,
    pub name: String,
    pub file: PathBuf,
    pub url: String,
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn sprite(uri: &str) -> Option<Picture> {
    let name = uri.strip_prefix(KENNEY).filter(|n| plain(n))?;
    Some(Picture { number: number(KENNEY, name), name: name.into(), file: Path::new("sprites").join(format!("{name}.png")), url: format!("{SPRITES}{name}.png") })
}

fn each_text(v: &Value, f: &mut impl FnMut(&str)) {
    match v {
        Value::String(s) => f(s),
        Value::Array(a) => a.iter().for_each(|v| each_text(v, f)),
        Value::Object(o) => o.values().for_each(|v| each_text(v, f)),
        _ => {}
    }
}

/// The sprites an effect is drawn with.
pub fn sprites(spec: &Value) -> BTreeSet<Picture> {
    let mut out = BTreeSet::new();
    each_text(spec, &mut |s| out.extend(sprite(s)));
    out
}

/// An effect with every sprite under its number, for the engine.
pub fn numbered(spec: &Value) -> Value {
    match spec {
        Value::String(s) => sprite(s).map_or_else(|| spec.clone(), |p| json!(format!("rbxassetid://{}", p.number))),
        Value::Array(a) => a.iter().map(numbered).collect(),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), numbered(v))).collect()),
        v => v.clone(),
    }
}

/// Everything a project is drawn with that Roblox doesn't have.
pub fn wanted(p: &Project) -> Vec<Picture> {
    let mut out: BTreeSet<Picture> = p.vfx.iter().flat_map(|v| sprites(&v.spec)).collect();
    for t in p.textures.iter().filter(|t| plain(&t.id)) {
        for (map, url) in t.maps.iter().filter(|m| plain(m.0) && m.1.starts_with(HAVEN)) {
            out.insert(Picture { number: number(&t.id, map), name: t.name.clone(), file: Path::new("textures").join(format!("{}_{map}.jpg", t.id)), url: url.clone() });
        }
    }
    out.into_iter().collect()
}

impl Picture {
    /// Its bytes, downloaded into `dir` unless they are there already.
    pub fn fetch(&self, http: &dyn Http, dir: &Path) -> Result<Vec<u8>, String> {
        let file = dir.join(&self.file);
        if let Ok(b) = std::fs::read(&file) {
            return Ok(b);
        }
        let mut last = String::new();
        for wait in [0u64, 2, 6] {
            std::thread::sleep(std::time::Duration::from_secs(if cfg!(test) { 0 } else { wait }));
            match http.send(Request { url: &self.url, headers: &[("User-Agent", AGENT)], seconds: 90, most: 24 << 20, ..Default::default() }) {
                Ok(r) if r.status == 200 && (r.body.starts_with(b"\x89PNG") || r.body.starts_with(b"\xff\xd8")) => {
                    let part = file.with_extension("part");
                    std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&part, &r.body)).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
                    return Ok(r.body);
                }
                Ok(r) if r.status == 200 => last = "it isn't a picture".into(),
                Ok(r) => last = format!("HTTP {}", r.status),
                Err(e) => last = e,
            }
        }
        Err(format!("the picture '{}' couldn't be downloaded: {last}", self.name))
    }
}

/// Downloads some pictures, a few at a time: each with how that went.
pub fn fetch_all(http: &dyn Http, dir: &Path, list: &[Picture]) -> Vec<Result<Vec<u8>, String>> {
    let mut out = Vec::new();
    for some in list.chunks(4) {
        out.extend(std::thread::scope(|s| {
            let jobs: Vec<_> = some.iter().map(|p| s.spawn(move || p.fetch(http, dir))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("a download failed".into()))).collect::<Vec<_>>()
        }));
    }
    out
}

fn ask(http: &dyn Http, path: &str) -> Result<Value, String> {
    let r = http.send(Request { url: &format!("{API}{path}"), headers: &[("User-Agent", AGENT)], seconds: 60, ..Default::default() })?;
    if r.status != 200 {
        return Err(format!("Poly Haven answers with HTTP {}", r.status));
    }
    r.json()
}

/// The whole catalogue, asked for once.
fn catalogue(http: &dyn Http) -> Result<Arc<Value>, String> {
    static HAD: Mutex<Option<Arc<Value>>> = Mutex::new(None);
    let mut had = HAD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = had.as_ref().filter(|_| !cfg!(test)) {
        return Ok(v.clone());
    }
    let v = Arc::new(ask(http, "assets?type=textures")?);
    *had = Some(v.clone());
    Ok(v)
}

fn authors(v: &Value) -> String {
    v["authors"].as_object().map(|a| a.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

/// Surfaces that fit some words, the best first.
pub fn search(http: &dyn Http, text: &str, limit: usize) -> Result<Vec<Value>, String> {
    let all = catalogue(http)?;
    let stem = |w: &str| if w.len() > 3 { w.trim_end_matches('s').to_string() } else { w.to_string() };
    let asked: Vec<String> = words(text).iter().map(|w| stem(w)).filter(|w| !["texture", "material", "seamless", "the", "a", "of", "and", "with"].contains(&w.as_str())).collect();
    let set = |v: &Value| -> BTreeSet<String> { v.as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(words).map(|w| stem(&w)).collect() };
    let mut found: Vec<(f64, &String, &Value)> = all
        .as_object()
        .ok_or("Poly Haven's list can't be read")?
        .iter()
        .filter_map(|(id, v)| {
            let name: BTreeSet<String> = words(v["name"].as_str().unwrap_or(id)).iter().map(|w| stem(w)).collect();
            let (kinds, tags) = (set(&v["categories"]), set(&v["tags"]));
            let score: f64 = asked.iter().map(|w| if name.contains(w) { 3.0 } else if kinds.contains(w) { 2.0 } else if tags.contains(w) { 1.5 } else { 0.0 }).sum();
            (score > 0.0 || asked.is_empty()).then(|| (score + (v["download_count"].as_f64().unwrap_or(0.0) + 1.0).ln() * 0.05, id, v))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(found
        .into_iter()
        .take(limit)
        .map(|(_, id, v)| {
            let tags: Vec<&str> = v["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).take(8).collect();
            json!({ "texture": id, "name": v["name"], "by": authors(v), "about": v["description"].as_str().filter(|d| !d.is_empty()).map(|d| d.chars().take(160).collect::<String>()).unwrap_or_else(|| tags.join(", ")), "studs": studs(v), "picture": v["thumbnail_url"] })
        })
        .collect())
}

/// How many studs a tile covers, from its real size.
fn studs(v: &Value) -> f32 {
    let mm = v["dimensions"][0].as_f64().filter(|d| *d > 0.0).unwrap_or(2000.0);
    ((mm / 280.0).clamp(2.0, 60.0) * 10.0).round() as f32 / 10.0
}

/// The addresses of the pictures a surface is made of, at 1024 pixels.
fn maps_of(files: &Value) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let jpg = |v: &Value| v["1k"]["jpg"]["url"].as_str().filter(|u| u.starts_with(HAVEN)).map(String::from);
    for (key, names) in [("color", &["Diffuse", "diffuse", "Color", "col1", "col_1", "coll1"][..]), ("normal", &["nor_gl"]), ("rough", &["Rough", "rough"])] {
        if let Some(u) = names.iter().find_map(|n| jpg(&files[*n])) {
            out.insert(key.to_string(), u);
        }
    }
    // (names differ now and then: what its glTF is made of tells them too)
    if let Some(list) = files["gltf"]["1k"]["gltf"]["include"].as_object() {
        for (name, f) in list {
            let Some(u) = f["url"].as_str().filter(|u| u.starts_with(HAVEN) && u.ends_with(".jpg")) else { continue };
            let key = if name.contains("diff") || name.contains("col") || name.contains("albedo") {
                "color"
            } else if name.contains("nor_gl") {
                "normal"
            } else if name.contains("rough") {
                "rough"
            } else {
                continue;
            };
            out.entry(key.into()).or_insert_with(|| u.into());
        }
    }
    out
}

/// Brings a surface into a project and its folder. `studs` is how large a
/// tile is to be; none for its real size.
pub fn import(http: &dyn Http, project: &mut Project, dir: &Path, id: &str, across: Option<f32>) -> Result<Texture, String> {
    if !plain(id) {
        return Err(format!("'{id}' is not a texture; search_textures finds them"));
    }
    let all = catalogue(http)?;
    let v = all.get(id).ok_or_else(|| format!("Poly Haven has no texture '{id}'; search_textures finds them"))?;
    let maps = maps_of(&ask(http, &format!("files/{}", encode(id)))?);
    if !maps.contains_key("color") {
        return Err(format!("'{id}' has no colours this app can use; take another"));
    }
    let t = Texture { id: id.into(), name: v["name"].as_str().unwrap_or(id).into(), by: format!("{} (Poly Haven, CC0)", authors(v)), studs: across.unwrap_or_else(|| studs(v)).clamp(0.5, 200.0), maps };
    let only = Project { textures: vec![t.clone()], ..Default::default() };
    for r in fetch_all(http, dir, &wanted(&only)) {
        r?;
    }
    project.textures.retain(|o| o.id != t.id);
    project.textures.push(t.clone());
    Ok(t)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::net::Response;

    /// Poly Haven as far as it is needed here.
    pub struct Haven;
    impl Http for Haven {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("offline".into())
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
            Err("offline".into())
        }
        fn send(&self, r: Request) -> Result<Response, String> {
            assert!(r.headers.iter().any(|h| h.0 == "User-Agent" && h.1.contains("RobloxCreator")));
            let body = if r.url.ends_with("assets?type=textures") {
                json!({
                    "red_brick": { "name": "Red Brick", "categories": ["brick", "wall"], "tags": ["old", "rustic"], "dimensions": [2800, 2800], "authors": { "Rob": "All" }, "download_count": 9 },
                    "forest_floor": { "name": "Forest Floor", "categories": ["terrain"], "tags": ["leaves", "moss"], "dimensions": [2000, 2000], "authors": { "Rob": "All" } }
                })
                .to_string()
                .into_bytes()
            } else if r.url.ends_with("files/red_brick") {
                let at = |n: &str| json!({ "1k": { "jpg": { "url": format!("https://dl.polyhaven.org/file/{n}.jpg") } } });
                json!({ "Diffuse": at("d"), "gltf": { "1k": { "gltf": { "include": { "textures/red_brick_nor_gl_1k.jpg": { "url": "https://dl.polyhaven.org/file/n.jpg" }, "textures/red_brick_arm_1k.jpg": { "url": "https://dl.polyhaven.org/file/a.jpg" } } } } } }).to_string().into_bytes()
            } else if r.url.ends_with(".jpg") || r.url.ends_with(".png") {
                b"\xff\xd8picture".to_vec()
            } else {
                return Ok(Response { status: 404, ..Default::default() });
            };
            Ok(Response { status: 200, body, headers: vec![] })
        }
    }

    #[test]
    fn surfaces_are_found_and_brought_in() {
        let found = search(&Haven, "old bricks", 5).unwrap();
        assert_eq!((found.len(), &found[0]["texture"], &found[0]["studs"]), (1, &json!("red_brick"), &json!(10.0)));
        let dir = std::env::temp_dir().join(format!("reel-textures-{}", std::process::id()));
        let mut p = Project::default();
        let t = import(&Haven, &mut p, &dir, "red_brick", None).unwrap();
        assert_eq!(t.maps.keys().collect::<Vec<_>>(), ["color", "normal"]);
        assert!(dir.join("textures/red_brick_color.jpg").exists());
        let w = wanted(&p);
        assert!(w.len() == 2 && w[0].number != w[1].number && w.iter().all(|w| w.number < 1 << 53));
        assert!(import(&Haven, &mut p, &dir, "nope", None).is_err());
        // an address from somewhere else isn't followed
        p.textures[0].maps.insert("rough".into(), "https://example.com/x.jpg".into());
        assert_eq!(wanted(&p).len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sprites_get_numbers() {
        let spec = json!([{ "make": [{ "p": { "Texture": "kenney:smoke_04" } }, { "p": { "Texture": "rbxassetid://5" } }] }]);
        let n = numbered(&spec);
        let id = sprites(&spec).first().unwrap().number;
        assert_eq!(n[0]["make"][0]["p"]["Texture"], format!("rbxassetid://{id}"));
        assert_eq!(n[0]["make"][1]["p"]["Texture"], "rbxassetid://5");
        assert!(sprite("kenney:../../x").is_none());
    }
}
