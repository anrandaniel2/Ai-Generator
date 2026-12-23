//! Particle effects: the catalogue, reading them out of Roblox models, and
//! the pictures they are made of.
//!
//! An effect is kept as data (`Vfx::spec`), not as a file: `reel_client.luau`
//! builds it from there, so one can be tried in the running film before it is
//! imported, and nothing but particles, beams and lights ever comes along.

use rbx_dom_weak::{
    types::{CFrame, Matrix3, Ref, Variant, Vector3},
    ustr, WeakDom,
};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::{
    clip,
    library::words,
    model::Vfx,
    net::{Assets, Http},
    roblox,
    sets::{mul, mul3},
};

/// The catalogue, made by `tools/make-vfx.py`.
const LIST: &str = include_str!("../../../library/vfx.json");
/// What the catalogue is sorted by.
pub const KINDS: &[&str] = &["fire", "smoke", "impact", "electric", "magic", "aura", "ice", "water", "nature", "party", "emotion"];

#[derive(Debug, Deserialize)]
struct Source {
    by: String,
    url: String,
    licence: String,
}

#[derive(Debug, Deserialize)]
pub struct Ready {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub tags: String,
    from: usize,
    lift: f32,
    pub burst: bool,
    pub seconds: f32,
    pub spec: Value,
}

#[derive(Deserialize)]
struct Shelf {
    sources: Vec<Source>,
    effects: Vec<Ready>,
}

fn shelf() -> &'static Shelf {
    static S: OnceLock<Shelf> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(LIST).expect("library/vfx.json"))
}

impl Ready {
    /// Whom it is from.
    pub fn by(&self) -> String {
        let s = &shelf().sources[self.from];
        format!("{} ({})", s.by, s.licence)
    }
    pub fn url(&self) -> &str {
        &shelf().sources[self.from].url
    }
    /// It as a project keeps it.
    pub fn taken(&self, id: &str) -> Vfx {
        Vfx { id: id.into(), name: self.name.clone(), by: self.by(), burst: self.burst, seconds: self.seconds, lift: self.lift, spec: self.spec.clone() }
    }
    pub fn brief(&self) -> Value {
        json!({ "vfx": self.key, "name": self.name, "kind": self.kind, "about": self.tags, "once": self.burst, "seconds": tenth(self.seconds) })
    }
}

fn tenth(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

pub fn get(key: &str) -> Option<&'static Ready> {
    shelf().effects.iter().find(|e| e.key == key)
}

/// Every effect's key, in the order of the pictures the app has of them.
pub fn keys() -> Vec<&'static str> {
    shelf().effects.iter().map(|e| e.key.as_str()).collect()
}

/// The catalogue's effects for some words, best first; all of a kind for none.
pub fn search(text: &str, kind: &str, limit: usize) -> Vec<&'static Ready> {
    let stem = |w: &str| if w.len() > 3 { w.trim_end_matches("ing").trim_end_matches('s').trim_end_matches('e').to_string() } else { w.to_string() };
    let set = |t: &str| words(t).iter().map(|w| stem(w)).collect::<BTreeSet<_>>();
    let mut asked = set(text);
    for w in ["effect", "vfx", "particl", "the", "a", "of", "with", "and"] {
        asked.remove(w);
    }
    let mut found: Vec<(f32, &Ready)> = shelf()
        .effects
        .iter()
        .filter(|e| kind.is_empty() || e.kind == kind)
        .filter_map(|e| {
            let (name, tags) = (set(&e.name), set(&e.tags));
            let score: f32 = asked.iter().map(|w| if name.contains(w) { 3.0 } else if tags.contains(w) { 2.0 } else if stem(&e.kind) == *w { 1.0 } else if w.len() > 3 && name.iter().chain(&tags).any(|t| t.starts_with(w.as_str())) { 1.0 } else { 0.0 }).sum();
            (score > 0.0 || asked.is_empty()).then_some((score, e))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().take(limit).map(|f| f.1).collect()
}

/// How far to stand from an effect to see all of it, and the height to look
/// at.
pub fn extent(v: &Vfx) -> (f32, f32) {
    let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
    let (mut r, mut top, mut low) = (2.0f32, 0.0f32, f32::MAX);
    for h in v.spec.as_array().into_iter().flatten() {
        let at = [0, 1, 2].map(|i| num(&h["at"][i]));
        low = low.min(at[1]);
        let wide = (0..3).map(|i| num(&h["size"][i])).fold(0.0, f32::max) / 2.0;
        for m in h["make"].as_array().into_iter().flatten() {
            let p = &m["p"];
            let size = p["Size"]["ns"].as_array().into_iter().flatten().map(|k| num(&k[1])).fold(0.0, f32::max) / 2.0;
            let (life, drag) = (num(&p["Lifetime"]["nr"][1]), num(&p["Drag"]));
            let (speed, pull) = (num(&p["Speed"]["nr"][1]).abs(), num(&p["Acceleration"]["v3"][1]).min(0.0));
            // (what falls doesn't get further, what is slowed neither)
            let mut long = life;
            if pull < -1.0 {
                long = long.min(speed / -pull);
            }
            if drag > 0.2 {
                long = long.min(1.4 / drag);
            }
            let away = size + wide + speed * long * 0.6;
            r = r.max(at[0].hypot(at[2]) + away.min(40.0));
            top = top.max(at[1] + away.min(40.0) * 0.8);
        }
    }
    let r = r.min(30.0);
    let low = if low == f32::MAX { 0.0 } else { (low - 3.0).max(0.0) };
    ((r * 2.3 + 3.0).clamp(9.0, 60.0), (v.lift + low + ((top - low) * 0.35).min(9.0)).max(1.5))
}

/// Reads the effect `n` of a Roblox model as a project keeps it.
pub fn from_asset(http: &dyn Http, assets: &dyn Assets, asset: u64, n: usize, id: &str) -> Result<Vfx, String> {
    let all = read(&assets.fetch(asset)?)?;
    let many = all.len();
    let (name, spec) = all.into_iter().nth(n).ok_or_else(|| if many == 0 { format!("asset {asset} has no particles, beams or lights in it") } else { format!("asset {asset} has {many} effects, counted from 0") })?;
    let who = roblox::details(http, asset).ok();
    let (burst, seconds) = length(&spec);
    let name = if name.trim().is_empty() || ["Part", "Model", "Attachment"].contains(&name.trim()) { who.as_ref().map_or_else(|| id.to_string(), |d| d.name.clone()) } else { name };
    Ok(Vfx { id: id.into(), name, by: who.map_or_else(|| format!("Roblox asset {asset}"), |d| format!("{} (Roblox Creator Store {asset})", d.creator)), burst, seconds, lift: 3.0, spec })
}

/// Effects in the free models of the Creator Store. Only those this account
/// may read are listed; how many it may not is told.
pub fn find(http: &dyn Http, assets: &Arc<dyn Assets>, text: &str) -> Result<(Vec<Value>, usize), String> {
    let mut found: Vec<Value> = Vec::new();
    for q in [format!("{text} vfx"), format!("{text} particle")] {
        for m in roblox::search_models(http, &q, 10)? {
            if !found.iter().any(|f| f["id"] == m["id"]) {
                found.push(m);
            }
        }
    }
    let read: Vec<Result<Vec<Value>, String>> = std::thread::scope(|s| {
        let jobs: Vec<_> = found
            .iter()
            .map(|m| {
                let assets = assets.clone();
                s.spawn(move || {
                    let id = m["id"].as_u64().unwrap_or(0);
                    let all = read(&assets.fetch(id)?)?;
                    Ok(all
                        .iter()
                        .enumerate()
                        .take(8)
                        .map(|(i, (name, spec))| {
                            let (burst, seconds) = length(spec);
                            json!({ "asset_id": id, "effect": i, "name": if all.len() == 1 { m["name"].clone() } else { json!(format!("{}: {name}", m["name"].as_str().unwrap_or(""))) }, "creator": m["creator"], "once": burst, "seconds": tenth(seconds) })
                        })
                        .collect())
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("unreadable".into()))).collect()
    });
    let refused = read.iter().filter(|r| r.is_err()).count();
    Ok((read.into_iter().flatten().flatten().collect(), refused))
}

/// What is taken over of each class; anything else in a model stays behind.
const KEPT: &[(&str, &[&str])] = &[
    (
        "ParticleEmitter",
        &[
            "Acceleration", "Brightness", "Color", "Drag", "EmissionDirection", "FlipbookFramerate", "FlipbookLayout", "FlipbookMode", "FlipbookStartRandom", "Lifetime", "LightEmission",
            "LightInfluence", "LockedToPart", "Orientation", "Rate", "RotSpeed", "Rotation", "Shape", "ShapeInOut", "ShapePartial", "ShapeStyle", "Size", "Speed", "SpreadAngle", "Squash", "Texture",
            "Transparency", "VelocityInheritance", "ZOffset",
        ],
    ),
    ("Beam", &["Brightness", "Color", "CurveSize0", "CurveSize1", "FaceCamera", "LightEmission", "LightInfluence", "Segments", "Texture", "TextureLength", "TextureMode", "TextureSpeed", "Transparency", "Width0", "Width1", "ZOffset"]),
    ("PointLight", &["Brightness", "Color", "Range"]),
    ("SpotLight", &["Angle", "Brightness", "Color", "Face", "Range"]),
    ("SurfaceLight", &["Angle", "Brightness", "Color", "Face", "Range"]),
    ("Fire", &["Color", "Heat", "SecondaryColor", "Size"]),
    ("Smoke", &["Color", "Opacity", "RiseVelocity", "Size"]),
    ("Sparkles", &["SparkleColor"]),
];

/// More than any effect needs, and what a phone can still draw.
const MOST: usize = 40;

fn r3(v: f32) -> f64 {
    (v as f64 * 1e3).round() / 1e3
}

/// A property as the client reads it back.
fn plain(v: &Variant) -> Option<Value> {
    Some(match v {
        Variant::Bool(b) => json!(b),
        Variant::Float32(v) if v.is_finite() => json!(r3(*v)),
        Variant::Float64(v) if v.is_finite() => json!(r3(*v as f32)),
        Variant::Int32(v) => json!(v),
        Variant::Int64(v) => json!(v),
        Variant::Enum(e) => json!({ "e": e.to_u32() }),
        Variant::Vector2(v) => json!({ "v2": [r3(v.x), r3(v.y)] }),
        Variant::Vector3(v) => json!({ "v3": [r3(v.x), r3(v.y), r3(v.z)] }),
        Variant::Color3(c) => json!({ "rgb": [r3(c.r), r3(c.g), r3(c.b)] }),
        Variant::Color3uint8(c) => json!({ "rgb": ([c.r, c.g, c.b].map(|v| r3(v as f32 / 255.0))) }),
        Variant::NumberRange(r) => json!({ "nr": [r3(r.min), r3(r.max)] }),
        Variant::NumberSequence(s) => json!({ "ns": s.keypoints.iter().map(|k| [r3(k.time), r3(k.value), r3(k.envelope)]).collect::<Vec<_>>() }),
        Variant::ColorSequence(s) => json!({ "cs": s.keypoints.iter().map(|k| [r3(k.time), r3(k.color.r), r3(k.color.g), r3(k.color.b)]).collect::<Vec<_>>() }),
        Variant::ContentId(c) => json!(c.as_str()),
        Variant::Content(c) => json!(c.as_uri()?),
        Variant::String(s) => json!(s),
        _ => return None,
    })
}

fn stands_at(dom: &WeakDom, r: Ref) -> CFrame {
    match dom.get_by_ref(r).and_then(|i| i.properties.get(&ustr("CFrame"))) {
        Some(Variant::CFrame(c)) => *c,
        _ => CFrame::identity(),
    }
}

fn joined(a: CFrame, b: CFrame) -> CFrame {
    let p = mul(a.orientation, [b.position.x, b.position.y, b.position.z]);
    CFrame::new(Vector3::new(a.position.x + p[0], a.position.y + p[1], a.position.z + p[2]), mul3(a.orientation, b.orientation))
}

fn is_part(dom: &WeakDom, r: Ref) -> bool {
    dom.get_by_ref(r).is_some_and(|i| matches!(i.properties.get(&ustr("Size")), Some(Variant::Vector3(_))))
}

/// Where something that gives off particles stands, and how large it is.
fn stand(dom: &WeakDom, r: Ref) -> (CFrame, [f32; 3]) {
    let mut at = CFrame::identity();
    let mut size = [0.0; 3];
    let mut next = Some(r);
    while let Some(n) = next.and_then(|n| dom.get_by_ref(n)) {
        if is_part(dom, n.referent()) {
            if n.referent() == r {
                if let Some(Variant::Vector3(s)) = n.properties.get(&ustr("Size")) {
                    size = [s.x, s.y, s.z].map(|v| v.min(60.0));
                }
            }
            return (joined(stands_at(dom, n.referent()), at), size);
        }
        if n.class == "Attachment" || n.class == "Bone" {
            at = joined(stands_at(dom, n.referent()), at);
        }
        next = Some(n.parent());
    }
    (at, size)
}

fn attribute(dom: &WeakDom, r: Ref, names: &[&str]) -> Option<f32> {
    let Some(Variant::Attributes(a)) = dom.get_by_ref(r)?.properties.get(&ustr("Attributes")) else { return None };
    names.iter().find_map(|n| match a.get(*n)? {
        Variant::Float64(v) => Some(*v as f32),
        Variant::Float32(v) => Some(*v),
        Variant::Int32(v) => Some(*v as f32),
        _ => None,
    })
}

fn gives(dom: &WeakDom, r: Ref) -> bool {
    dom.get_by_ref(r).is_some_and(|i| KEPT.iter().any(|k| i.class == k.0))
}

/// How many things under a node are worth keeping.
pub fn count(dom: &WeakDom, root: Ref) -> usize {
    dom.descendants_of(root).filter(|i| gives(dom, i.referent())).count()
}

/// The effect below `root`, around its own middle. None when there is
/// nothing to see.
pub fn spec(dom: &WeakDom, root: Ref) -> Option<Value> {
    let mut holders: Vec<(Ref, CFrame, [f32; 3], Vec<Value>)> = Vec::new();
    for i in dom.descendants_of(root) {
        let r = i.referent();
        let Some((class, props)) = KEPT.iter().find(|k| i.class == k.0) else { continue };
        if holders.iter().map(|h| h.3.len()).sum::<usize>() >= MOST {
            break;
        }
        let mut p = Map::new();
        for name in *props {
            // (newer files say `TextureContent`)
            let v = i.properties.get(&ustr(name)).or_else(|| i.properties.get(&ustr(&format!("{name}Content"))));
            if let Some(v) = v.and_then(plain) {
                p.insert(name.to_string(), v);
            }
        }
        if *class == "ParticleEmitter" && p.get("Texture").is_none_or(|t| t.as_str().is_none_or(str::is_empty)) {
            p.remove("Texture");
        }
        let mut node = json!({ "c": class, "p": p });
        let on = !matches!(i.properties.get(&ustr("Enabled")), Some(Variant::Bool(false)));
        let given = attribute(dom, r, &["EmitCount", "emitCount", "Count", "Amount"]);
        if *class == "ParticleEmitter" && (!on || given.is_some()) {
            let rate = i.properties.get(&ustr("Rate")).and_then(plain).and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
            node["emit"] = json!(given.unwrap_or((rate * 0.25).clamp(1.0, 30.0)).round().clamp(0.0, 200.0));
            if let Some(d) = attribute(dom, r, &["EmitDelay", "emitDelay", "Delay"]).filter(|d| *d > 0.0) {
                node["delay"] = json!(r3(d.min(10.0)));
            }
        } else if !on && *class != "ParticleEmitter" {
            continue;
        }
        let place = if *class == "Beam" {
            let end = |k: &str| match i.properties.get(&ustr(k)) {
                Some(Variant::Ref(a)) if a.is_some() => Some(stand(dom, *a).0),
                _ => None,
            };
            let (Some(a), Some(b)) = (end("Attachment0"), end("Attachment1")) else { continue };
            // (kept from the first end; the holder stands there)
            let turn = a.orientation;
            let d = [b.position.x - a.position.x, b.position.y - a.position.y, b.position.z - a.position.z];
            let back = |m: Matrix3, v: [f32; 3]| [m.x.x * v[0] + m.y.x * v[1] + m.z.x * v[2], m.x.y * v[0] + m.y.y * v[1] + m.z.y * v[2], m.x.z * v[0] + m.y.z * v[1] + m.z.z * v[2]];
            node["to"] = json!(back(turn, d).map(r3));
            (r, a, [0.0; 3])
        } else {
            let (at, size) = stand(dom, i.parent());
            (i.parent(), at, size)
        };
        match holders.iter_mut().find(|h| h.0 == place.0) {
            Some(h) => h.3.push(node),
            None => holders.push((place.0, place.1, place.2, vec![node])),
        }
    }
    if holders.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for h in &holders {
        for (k, v) in [h.1.position.x, h.1.position.y, h.1.position.z].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
    }
    let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
    Some(
        holders
            .into_iter()
            .map(|(_, c, size, make)| {
                let t = c.orientation;
                let mut h = json!({ "at": [r3(c.position.x - mid[0]), r3(c.position.y - mid[1]), r3(c.position.z - mid[2])], "make": make });
                if size != [0.0; 3] {
                    h["size"] = json!(size.map(r3));
                }
                if t != CFrame::identity().orientation {
                    h["turn"] = json!([t.x.x, t.x.y, t.x.z, t.y.x, t.y.y, t.y.z, t.z.x, t.z.y, t.z.z].map(r3));
                }
                h
            })
            .collect(),
    )
}

/// Whether it is over after one burst, and after how many seconds the last
/// of it is gone.
pub fn length(spec: &Value) -> (bool, f32) {
    let (mut burst, mut end) = (true, 0.0f32);
    for n in spec.as_array().into_iter().flatten().flat_map(|h| h["make"].as_array().into_iter().flatten()) {
        if n["c"] != "ParticleEmitter" {
            continue;
        }
        burst &= n.get("emit").is_some();
        let life = n["p"]["Lifetime"]["nr"][1].as_f64().unwrap_or(5.0) as f32;
        end = end.max(life + n["delay"].as_f64().unwrap_or(0.0) as f32);
    }
    let any = end > 0.0;
    (burst && any, if any { end.clamp(0.2, 20.0) } else { 4.0 })
}

/// The effects in a model file, with their names: everything as one, or each
/// child for itself where a file is a whole collection.
pub fn read(bytes: &[u8]) -> Result<Vec<(String, Value)>, String> {
    let dom = clip::read_dom(bytes)?;
    let mut at = dom.root_ref();
    loop {
        let with: Vec<Ref> = dom.get_by_ref(at).unwrap().children().iter().copied().filter(|c| gives(&dom, *c) || count(&dom, *c) > 0).collect();
        match &with[..] {
            [] => return Ok(vec![]),
            [one] if !gives(&dom, *one) && !is_part(&dom, *one) => at = *one,
            _ if count(&dom, at) <= 14 => {
                let name = dom.get_by_ref(if with.len() == 1 { with[0] } else { at }).unwrap().name.clone();
                return Ok(spec(&dom, at).map(|s| (name, s)).into_iter().collect());
            }
            many => return Ok(many.iter().filter_map(|r| Some((dom.get_by_ref(*r)?.name.clone(), spec(&dom, *r)?))).take(150).collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;

    #[test]
    fn the_catalogue_is_sound() {
        let s = shelf();
        assert!(s.effects.len() > 60, "{}", s.effects.len());
        let keys: BTreeSet<&str> = s.effects.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys.len(), s.effects.len());
        for e in &s.effects {
            assert!(KINDS.contains(&e.kind.as_str()), "{}: {}", e.key, e.kind);
            assert!(e.from < s.sources.len() && e.seconds > 0.0 && !e.by().is_empty() && e.url().starts_with("https://"), "{}", e.key);
            assert_eq!(length(&e.spec).0, e.burst, "{}", e.key);
            let (away, up) = extent(&e.taken("x"));
            assert!((9.0..=60.0).contains(&away) && up > 0.0, "{}", e.key);
            // every picture is one that can be had
            let mut textures = Vec::new();
            for m in e.spec.as_array().unwrap().iter().flat_map(|h| h["make"].as_array().unwrap()) {
                textures.extend(m["p"]["Texture"].as_str());
            }
            assert!(textures.iter().all(|t| t.starts_with("rbxassetid://") || t.starts_with("kenney:")), "{}", e.key);
        }
    }

    #[test]
    fn what_a_story_needs_is_found() {
        for (what, key) in [("campfire", "campfire-flames"), ("explosions", "explosion"), ("healing", "healing-glow"), ("portal", "portal"), ("lightning strike", "lightning-strike"), ("hearts", "love-hearts"), ("fog in a graveyard", "ground-fog")] {
            assert_eq!(search(what, "", 5).first().map(|e| e.key.as_str()), Some(key), "{what}");
        }
        assert!(search("", "fire", 50).iter().all(|e| e.kind == "fire"));
    }

    #[test]
    fn models_are_read_without_their_scripts() {
        use rbx_dom_weak::{types::{Attributes, NumberRange}, InstanceBuilder};
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let root = dom.root_ref();
        let mut told = Attributes::new();
        told.insert("EmitCount".into(), Variant::Float64(12.0));
        dom.insert(
            root,
            InstanceBuilder::new("Part").with_name("Boom").with_property("Size", Vector3::new(1.0, 1.0, 1.0)).with_child(InstanceBuilder::new("Script")).with_child(
                InstanceBuilder::new("Attachment")
                    .with_property("CFrame", CFrame::new(Vector3::new(0.0, 2.0, 0.0), CFrame::identity().orientation))
                    .with_child(InstanceBuilder::new("ParticleEmitter").with_property("Enabled", false).with_property("Lifetime", NumberRange::new(0.5, 0.8)).with_property("Attributes", told)),
            ),
        );
        let mut bytes = Vec::new();
        rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
        let all = read(&bytes).unwrap();
        assert_eq!((all.len(), all[0].0.as_str()), (1, "Boom"));
        let spec = &all[0].1;
        assert_eq!(spec[0]["make"][0]["emit"], 12.0);
        assert_eq!(length(spec), (true, 0.8));
        assert!(!spec.to_string().contains("Script"));
    }

    #[test]
    fn an_effect_is_played_in_a_scene() {
        let mut p: Project = crate::compile::tests::project();
        p.vfx.push(get("explosion").unwrap().taken("boom"));
        p.scenes[0].effects = serde_json::from_value(json!([{ "kind": "vfx", "vfx": "boom", "start": 2, "at": [3, 4], "every": 3, "duration": 7 }, { "kind": "vfx", "vfx": "boom", "start": 1, "on": "leo", "height": 2 }])).unwrap();
        let c = crate::compile::compile(&p, &crate::library::tests::library());
        assert_eq!(c.problems, Vec::<String>::new());
        let fx = &c.scenes[0].fx;
        assert_eq!((fx[0].t1, fx[0].p, fx[0].vfx.as_ref().unwrap().every), (9.0, [3.0, 4.0], 3.0));
        let b = fx[1].vfx.as_ref().unwrap();
        assert!(b.on == "leo" && b.once && fx[1].t1 > 2.0, "a burst is as long as it is seen");
        assert!(!b.spec.to_string().contains("kenney:"), "the engine gets numbers");
        p.scenes[0].effects[0].vfx = "nope".into();
        p.scenes[0].effects[1].on = "nobody".into();
        let bad = crate::compile::compile(&p, &crate::library::tests::library()).problems.join("\n");
        assert!(bad.contains("import_vfx") && bad.contains("nobody"), "{bad}");
    }
}
