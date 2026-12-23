//! Compiled timeline -> a Roblox place (.rbxl): the sets, the timeline as
//! data, and the scripts that perform it. The file opens in Rustudio and in
//! Roblox Studio alike.

use std::collections::BTreeMap;
use std::path::Path;

use rbx_dom_weak::{
    types::{Attributes, CFrame, ContentId, Enum, Matrix3, Ref, Variant, Vector3},
    ustr, InstanceBuilder, WeakDom,
};
use serde_json::{json, Value};

use crate::{
    clip,
    compile::{self, Compiled},
    library::{default_id, AnimationEntry, Library},
    model::*,
    roblox::LOCAL_IDS,
    sets::{self, mul3},
    track,
};

const SERVER: &str = include_str!("reel_server.luau");
const CLIENT: &str = include_str!("reel_client.luau");
const LIB: &str = include_str!("reel_lib.luau");

/// Studs between sets, so one never shows behind another.
pub const APART: f32 = 4000.0;

fn mul(m: Matrix3, v: Vector3) -> Vector3 {
    let p = sets::mul(m, [v.x, v.y, v.z]);
    Vector3::new(p[0], p[1], p[2])
}

/// Turns and moves every part under `root`.
fn shift(dom: &mut WeakDom, root: Ref, turn: Matrix3, by: Vector3, anchor: bool) {
    let ids: Vec<Ref> = dom.descendants_of(root).map(|i| i.referent()).collect();
    let (cframe, anchored) = (ustr("CFrame"), ustr("Anchored"));
    for id in ids {
        let Some(i) = dom.get_by_ref_mut(id) else { continue };
        // (an attachment's or a light's CFrame is relative to its part)
        let is_part = i.properties.get(&ustr("Size")).is_some_and(|s| matches!(s, Variant::Vector3(_)));
        if !is_part {
            continue;
        }
        if let Some(Variant::CFrame(c)) = i.properties.get(&cframe).cloned() {
            let p = mul(turn, c.position);
            let at = CFrame::new(Vector3::new(p.x + by.x, p.y + by.y, p.z + by.z), mul3(turn, c.orientation));
            i.properties.insert(cframe, Variant::CFrame(at));
        }
        if anchor {
            i.properties.insert(anchored, Variant::Bool(true));
        }
    }
}

/// The number a part goes by, as the film's script finds it.
pub(crate) fn keyed(key: &str) -> Attributes {
    Attributes::new().with("k", key)
}

/// Makes everything under `root` larger or smaller about the origin.
fn resize(dom: &mut WeakDom, root: Ref, k: [f32; 3]) {
    if k == [1.0; 3] {
        return;
    }
    let ids: Vec<Ref> = dom.descendants_of(root).map(|i| i.referent()).collect();
    for id in ids {
        let Some(i) = dom.get_by_ref(id) else { continue };
        let vec3 = |i: &rbx_dom_weak::Instance, p: &str| match i.properties.get(&ustr(p)) {
            Some(Variant::Vector3(v)) => Some([v.x, v.y, v.z]),
            _ => None,
        };
        let turn = |i: &rbx_dom_weak::Instance| match i.properties.get(&ustr("CFrame")) {
            Some(Variant::CFrame(c)) => Some(*c),
            _ => None,
        };
        let v3 = |v: [f32; 3]| Variant::Vector3(Vector3::new(v[0], v[1], v[2]));
        let times = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|n| a[n] * b[n]);
        let mut set: Vec<(&str, Variant)> = Vec::new();
        if let (Some(size), Some(c)) = (vec3(i, "Size"), turn(i)) {
            let more = sets::grown(c.orientation, k);
            set.push(("Size", v3(times(size, more).map(|v| v.max(0.001)))));
            let p = times([c.position.x, c.position.y, c.position.z], k);
            set.push(("CFrame", Variant::CFrame(CFrame::new(Vector3::new(p[0], p[1], p[2]), c.orientation))));
        } else if let Some(part) = dom.get_by_ref(i.parent()).filter(|p| vec3(p, "Size").is_some()) {
            // what sits in a part grows with it
            let more = turn(part).map_or(k, |c| sets::grown(c.orientation, k));
            if i.class == "SpecialMesh" && matches!(i.properties.get(&ustr("MeshType")), Some(Variant::Enum(e)) if e.to_u32() == 5) {
                set.push(("Scale", v3(times(vec3(i, "Scale").unwrap_or([1.0; 3]), more))));
            } else if let Some(c) = turn(i) {
                let p = times([c.position.x, c.position.y, c.position.z], more);
                set.push(("CFrame", Variant::CFrame(CFrame::new(Vector3::new(p[0], p[1], p[2]), c.orientation))));
            } else if let Some(Variant::Float32(r)) = i.properties.get(&ustr("Range")) {
                set.push(("Range", Variant::Float32(r * (k[0] * k[1] * k[2]).cbrt())));
            }
        }
        let i = dom.get_by_ref_mut(id).unwrap();
        for (p, v) in set {
            i.properties.insert(ustr(p), v);
        }
    }
}

fn text(name: &str, value: String) -> InstanceBuilder {
    InstanceBuilder::new("StringValue").with_name(name).with_property("Value", value)
}

/// `rbxassetid://` text of a clip, or the name of the local copy in the place.
fn clip_uri(id: u64) -> String {
    if id >= LOCAL_IDS { format!("local:{id}") } else { format!("rbxassetid://{id}") }
}

/// The skeleton every reel place shares.
fn skeleton(title: &str) -> (WeakDom, Ref, Ref) {
    let service = |c: &str| InstanceBuilder::new(c).with_name(c);
    let reel = InstanceBuilder::new("Folder").with_name("Reel");
    let reel_ref = reel.referent();
    let sets = InstanceBuilder::new("Folder").with_name("Sets");
    let sets_ref = sets.referent();
    let lighting = service("Lighting")
        .with_property("ClockTime", 14.0f32)
        .with_property("Brightness", 2.4f32)
        .with_property("GlobalShadows", true)
        .with_property("EnvironmentDiffuseScale", 0.6f32)
        .with_property("EnvironmentSpecularScale", 0.6f32)
        .with_property("Technology", Enum::from_u32(4))
        .with_child(InstanceBuilder::new("Sky").with_name("Sky"))
        .with_child(InstanceBuilder::new("Atmosphere").with_name("Atmosphere").with_property("Density", 0.28f32).with_property("Haze", 1.0f32))
        .with_child(InstanceBuilder::new("ColorCorrectionEffect").with_name("Grade"))
        .with_child(InstanceBuilder::new("BloomEffect").with_name("Bloom").with_property("Intensity", 0.35f32).with_property("Size", 24.0f32).with_property("Threshold", 1.6f32));
    let script = |class: &str, name: &str, source: &str| InstanceBuilder::new(class).with_name(name).with_property("Source", source.to_string());
    let root = InstanceBuilder::new("DataModel")
        .with_name(title)
        .with_child(
            service("Workspace")
                .with_property("StreamingEnabled", false)
                .with_child(InstanceBuilder::new("Camera").with_name("Camera"))
                // (the sky's clouds belong to it)
                .with_child(InstanceBuilder::new("Terrain").with_name("Terrain"))
                .with_child(sets)
                .with_child(InstanceBuilder::new("Folder").with_name("Actors")),
        )
        .with_child(service("Players").with_property("CharacterAutoLoads", false))
        .with_child(lighting)
        .with_child(service("ReplicatedFirst"))
        .with_child(service("ReplicatedStorage").with_child(reel.with_child(script("ModuleScript", "ReelLib", LIB))))
        .with_child(service("ServerScriptService").with_child(script("Script", "ReelServer", SERVER)))
        .with_child(service("ServerStorage"))
        .with_child(service("StarterGui"))
        .with_child(service("StarterPack"))
        .with_child(
            service("StarterPlayer")
                .with_child(service("StarterPlayerScripts").with_child(script("LocalScript", "ReelClient", CLIENT)))
                .with_child(service("StarterCharacterScripts")),
        )
        .with_child(service("SoundService"));
    (WeakDom::new(root), reel_ref, sets_ref)
}

/// The project's textures as the scripts and places name them.
pub(crate) fn stuff(project: &Project) -> Vec<Value> {
    project
        .textures
        .iter()
        .filter(|t| !crate::textures::is_sky(t))
        .map(|t| {
            let map = |k: &str| t.maps.contains_key(k).then(|| format!("rbxassetid://{}", crate::textures::number(&t.id, k)));
            json!({ "id": t.id, "studs": t.studs, "color": map("color"), "normal": map("normal"), "rough": map("rough") })
        })
        .collect()
}

fn add_stuff(dom: &mut WeakDom, project: &Project) {
    let list = stuff(project);
    if list.is_empty() {
        return;
    }
    let mut s = InstanceBuilder::new("MaterialService").with_name("MaterialService");
    for t in list {
        let mut v = InstanceBuilder::new("MaterialVariant").with_name(t["id"].as_str().unwrap_or("")).with_property("BaseMaterial", Enum::from_u32(256)).with_property("StudsPerTile", t["studs"].as_f64().unwrap_or(8.0) as f32);
        for (k, p) in [("color", "ColorMap"), ("normal", "NormalMap"), ("rough", "RoughnessMap")] {
            if let Some(uri) = t[k].as_str() {
                v = v.with_property(p, ContentId::from(uri));
            }
        }
        s = s.with_child(v);
    }
    let root = dom.root_ref();
    dom.insert(root, s);
}

fn built_as(p: &Placement) -> String {
    match p.face {
        Some(f) => format!("{}~{f}", p.character),
        None => p.character.clone(),
    }
}

fn figure(id: &str, face: u64, c: &Character) -> Value {
    let mut v = json!({ "id": id, "name": c.name, "rig": c.rig, "avatar": c.avatar, "scale": c.scale, "face": face });
    if let Some(look) = crate::avatar::spec(c.rig, &c.look) {
        v["look"] = look;
    }
    v
}

/// Everybody who is built for the film. Someone with another face in some
/// scene is built once more, under a name of its own.
pub(crate) fn cast(project: &Project) -> Vec<Value> {
    let mut used: Vec<Value> = Vec::new();
    for p in project.scenes.iter().flat_map(|s| &s.cast) {
        let Some(c) = project.characters.iter().find(|c| c.id == p.character) else { continue };
        let id = built_as(p);
        if !used.iter().any(|u| u["id"] == id.as_str()) {
            used.push(figure(&id, p.face.unwrap_or(0), c));
        }
    }
    used
}

/// A compiled scene as the film's script reads it, with its set at `x`.
pub(crate) fn scene_json(project: &Project, s: &compile::Reel, x: f32) -> Value {
    let mut v = serde_json::to_value(s).unwrap();
    v["x"] = json!(x);
    for p in project.scene(&s.id).map(|s| &s.cast[..]).unwrap_or_default().iter().filter(|p| p.face.is_some()) {
        let rename = |at: &mut Value| {
            if *at == json!(p.character) {
                *at = built_as(p).into();
            }
        };
        v["actors"].as_array_mut().into_iter().flatten().for_each(|a| rename(&mut a["id"]));
        for list in ["tracks", "held"] {
            v.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten().filter_map(|t| t.get_mut("who")).for_each(|w| rename(w));
        }
        v["fx"].as_array_mut().into_iter().flatten().filter_map(|e| e.get_mut("vfx")?.get_mut("on")).for_each(|w| rename(w));
        for c in v["cams"].as_array_mut().into_iter().flatten() {
            for k in ["a", "b"] {
                if let Some(at) = c.get_mut(k).and_then(|a| a.get_mut("c")) {
                    rename(at);
                }
            }
        }
    }
    v
}

/// The place a film is made in: the scripts, the user's own files, and
/// nobody and nothing yet. `live` sends the rest to it while it plays.
pub(crate) fn workshop(project: &Project, dir: &Path) -> Result<Vec<u8>, String> {
    let (mut dom, reel, _) = skeleton(&project.title);
    let storage = dom.root().children().iter().copied().find(|r| dom.get_by_ref(*r).is_some_and(|i| i.class == "ServerStorage")).unwrap();
    let stock = dom.insert(storage, InstanceBuilder::new("Folder").with_name("Stock"));
    for m in &project.models {
        let at = dom.insert(stock, InstanceBuilder::new("Model").with_name(m.id.clone()));
        import(&mut dom, at, &dir.join(&m.file), m.environment)?;
    }
    for e in project.animations.iter().filter(|e| !e.file.is_empty()) {
        // (one that went missing is reported when a scene plays it)
        let _ = add_local_clip(&mut dom, reel, dir, e);
    }
    dom.insert(reel, text("Cast", "[]".into()));
    dom.insert(reel, text("Clips", "{}".into()));
    dom.insert(reel, InstanceBuilder::new("Folder").with_name("Scenes"));
    dom.insert(reel, text("Title", project.title.clone()));
    encode(&dom)
}

/// Puts a local clip's own KeyframeSequence into the place, untouched.
fn add_local_clip(dom: &mut WeakDom, reel: Ref, dir: &Path, e: &AnimationEntry) -> Result<(), String> {
    let bytes = std::fs::read(dir.join(&e.file)).map_err(|x| format!("{}: {x}", e.file))?;
    let src = clip::read_dom(&bytes)?;
    let node = clip::find(&src)
        .into_iter()
        .enumerate()
        .find_map(|(n, f)| match f {
            clip::Found::Clip { node, name, .. } if name == e.name || crate::roblox::from_file(&e.file, &bytes).ok()?.get(n)?.id == e.id => Some(node),
            _ => None,
        })
        .ok_or_else(|| format!("{} no longer has '{}'", e.file, e.name))?;
    let copy = src.clone_into_external(node, dom);
    dom.transfer_within(copy, reel);
    dom.get_by_ref_mut(copy).unwrap().name = format!("clip_{}", e.id);
    Ok(())
}

/// What the scripts need to know about each clip.
pub(crate) fn clip_table<'a>(ids: impl Iterator<Item = u64>, find: impl Fn(u64) -> Option<&'a AnimationEntry>) -> String {
    let mut m = BTreeMap::new();
    for id in ids {
        let len = find(id).map_or(0.0, |e| e.info.duration);
        m.insert(id.to_string(), json!({ "uri": clip_uri(id), "len": len }));
    }
    serde_json::to_string(&m).unwrap()
}

pub struct Built {
    pub bytes: Vec<u8>,
    pub compiled: Compiled,
}

fn encode(dom: &WeakDom) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    rbx_binary::to_writer(&mut out, dom, dom.root().children()).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Builds the film. `dir` is the project folder, for imported files.
pub fn build(project: &Project, lib: &Library, dir: &Path) -> Result<Built, String> {
    let compiled = compile::compile(project, lib);
    let (mut dom, reel, sets_ref) = skeleton(&project.title);
    add_stuff(&mut dom, project);
    let mut origins = BTreeMap::new();
    for s in &compiled.scenes {
        if origins.contains_key(&s.set) {
            continue;
        }
        let x = origins.len() as f32 * APART;
        origins.insert(s.set.clone(), x);
        let at = dom.insert(sets_ref, InstanceBuilder::new("Model").with_name(s.set.clone()));
        if let Some(set) = sets::of(project, &s.set) {
            for b in set.model() {
                dom.insert(at, b);
            }
        } else if let Some(m) = project.models.iter().find(|m| m.id == s.set) {
            import(&mut dom, at, &dir.join(&m.file), true)?;
        }
        shift(&mut dom, at, CFrame::identity().orientation, Vector3::new(x, 0.0, 0.0), true);
    }
    for (s, reel_scene) in compiled.scenes.iter().filter_map(|r| Some((project.scene(&r.id)?, r))) {
        for (i, p) in s.props.iter().enumerate() {
            let Some(m) = project.models.iter().find(|m| m.id == p.model) else { continue };
            let holder = dom.insert(sets_ref, InstanceBuilder::new("Model").with_name(track::prop_name(&reel_scene.id, i, p)));
            import(&mut dom, holder, &dir.join(&m.file), false)?;
            resize(&mut dom, holder, p.size());
            shift(&mut dom, holder, sets::stance(p.yaw, p.tilt), Vector3::new(p.at[0] + origins[&reel_scene.set], p.at[1], p.at[2]), p.anchored || !p.on.is_empty());
        }
        for o in &s.objects {
            let holder = dom.insert(sets_ref, InstanceBuilder::new("Model").with_name(track::object_name(&reel_scene.id, &o.id)));
            let folder = dom.insert(holder, InstanceBuilder::new("Folder").with_name("Parts"));
            for p in sets::object(o) {
                let key = p.key();
                dom.insert(folder, p.instance().with_property("Attributes", keyed(&key)));
            }
            shift(&mut dom, holder, CFrame::identity().orientation, Vector3::new(origins[&reel_scene.set], 0.0, 0.0), true);
        }
    }

    dom.insert(reel, text("Cast", serde_json::to_string(&cast(project)).unwrap()));
    let find = |id: u64| project.animation(id).or_else(|| lib.get(id));
    dom.insert(reel, text("Clips", clip_table(compiled.clips.iter().copied(), find)));
    for id in &compiled.clips {
        if let Some(e) = find(*id).filter(|e| !e.file.is_empty()) {
            add_local_clip(&mut dom, reel, dir, e)?;
        }
    }
    let scenes = dom.insert(reel, InstanceBuilder::new("Folder").with_name("Scenes"));
    for (i, s) in compiled.scenes.iter().enumerate() {
        let v = scene_json(project, s, origins[&s.set]);
        dom.insert(scenes, text(&format!("{:03}", i + 1), v.to_string()));
    }
    dom.insert(reel, text("Title", project.title.clone()));
    Ok(Built { bytes: encode(&dom)?, compiled })
}

/// Copies a model file's contents, or a place file's Workspace, under `at`.
/// Scripts are left out: a prop is scenery, and other people's code has no
/// business running in the film.
fn import(dom: &mut WeakDom, at: Ref, file: &Path, place: bool) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let src = clip::read_dom(&bytes)?;
    let workspace = src.root().children().iter().copied().find(|r| src.get_by_ref(*r).is_some_and(|i| i.class == "Workspace"));
    let from: Vec<Ref> = match workspace {
        Some(w) if place => src.get_by_ref(w).unwrap().children().to_vec(),
        _ => src.root().children().to_vec(),
    };
    for r in from {
        let class = src.get_by_ref(r).unwrap().class;
        if class == "Camera" || class == "Terrain" {
            continue;
        }
        let copy = src.clone_into_external(r, dom);
        dom.transfer_within(copy, at);
    }
    let scripts: Vec<Ref> = dom
        .descendants_of(at)
        .filter(|i| ["Script", "LocalScript", "ModuleScript"].iter().any(|c| i.class == *c))
        .map(|i| i.referent())
        .collect();
    for s in scripts {
        if dom.get_by_ref(s).is_some() {
            dom.destroy(s);
        }
    }
    Ok(())
}

/// A place with an effect going off over and over next to a person's height,
/// to see it before it is brought into a film.
pub fn preview_vfx(v: &Vfx) -> Result<Vec<u8>, String> {
    let (mut dom, reel, sets_ref) = skeleton("Preview");
    let at = dom.insert(sets_ref, InstanceBuilder::new("Model").with_name("studio"));
    for b in sets::build("studio").unwrap().model() {
        dom.insert(at, b);
    }
    let (away, up) = crate::vfx::extent(v);
    let e = Effect { kind: "vfx".into(), start: 0.0, duration: 600.0, at: None, strength: 1.0, vfx: v.id.clone(), on: String::new(), height: 0.0, yaw: 0.0, scale: 1.0, every: if v.burst { v.seconds + 0.5 } else { 0.0 }, color: None };
    let scene = json!({
        "id": "preview", "title": "", "set": "studio", "outdoors": true, "clock": 17.6, "mood": "neutral", "x": 0.0, "t0": 0.0, "dur": 600.0, "actors": [],
        "cams": [{ "t0": 0.0, "t1": 600.0, "kind": "static", "a": { "p": [0.0, up, 0.0], "yaw": 180.0 }, "dist": away, "angle": 24.0, "height": away * 0.12, "fov": 45.0, "hand": false }],
        "says": [], "sfx": [], "fx": [{ "kind": "vfx", "t0": 0.0, "t1": 600.0, "p": [0.0, 0.0], "k": 1.0, "vfx": compile::Burst::of(v, &e) }], "enter": "cut", "exit": "cut", "cut": 0.0
    });
    dom.insert(reel, text("Cast", "[]".into()));
    dom.insert(reel, text("Clips", "{}".into()));
    let scenes = dom.insert(reel, InstanceBuilder::new("Folder").with_name("Scenes"));
    dom.insert(scenes, text("001", scene.to_string()));
    dom.insert(reel, text("Title", String::new()));
    encode(&dom)
}

/// A place with one figure performing one animation, for the browser. R6 and
/// R15 stand side by side when the clip supports both.
pub fn preview(e: &AnimationEntry, rig: Rig, speed: f32, looped: bool, avatar: Option<Avatar>, look: Look, dir: &Path) -> Result<Vec<u8>, String> {
    let (mut dom, reel, sets_ref) = skeleton("Preview");
    let at = dom.insert(sets_ref, InstanceBuilder::new("Model").with_name("studio"));
    for b in sets::build("studio").unwrap().model() {
        dom.insert(at, b);
    }
    let who = Character {
        id: "model".into(),
        name: "Model".into(),
        rig,
        avatar: avatar.unwrap_or(Avatar::Outfit { shirt: 607785314, pants: 398633812, face: 0, hair: vec![], hats: vec![607702162], skin: [234, 184, 146] }),
        scale: 1.0,
        voice: String::new(),
        pitch: 1.0,
        look,
    };
    dom.insert(reel, text("Cast", json!([figure(&who.id, 0, &who)]).to_string()));
    let idle = default_id("idle", rig);
    dom.insert(reel, text("Clips", clip_table([idle, e.id].into_iter(), |id| (id == e.id).then_some(e))));
    if !e.file.is_empty() {
        add_local_clip(&mut dom, reel, dir, e)?;
    }
    // Long enough that a preview never runs out; a walk cycle plays in place.
    let dur = 600.0;
    let len = if e.info.duration > 0.0 { e.info.duration / speed.max(0.01) } else { dur };
    let t1 = if looped { dur } else { len.min(dur) };
    let play = |id: u64, t1: f32, w: f32, pri: &str, looped: bool, len: f32| {
        json!({ "id": id, "t0": 0.0, "t1": t1, "speed": if id == e.id { speed } else { 1.0 }, "loop": looped, "len": len, "fi": 0.0, "fo": 0.0, "w": w, "pri": pri, "upper": false })
    };
    let scene = json!({
        "id": "preview", "title": "", "set": "studio", "outdoors": true, "clock": 13.0, "mood": "neutral", "x": 0.0, "t0": 0.0, "dur": dur,
        "actors": [{ "id": "model", "motion": { "at": [0.0, 0.0], "segs": [], "yaws": [[0.0, 180.0]], "seats": [] },
            "clips": [play(idle, dur, 1.0, "Idle", true, 0.0), play(e.id, t1, 1.0, "Action", looped, e.info.duration)] }],
        "cams": [{ "t0": 0.0, "t1": dur, "kind": "static", "a": { "c": "model" }, "dist": 11.0, "angle": 24.0, "height": 0.6, "fov": 45.0, "hand": false }],
        "says": [], "sfx": [], "fx": [], "enter": "cut", "exit": "cut", "cut": 0.0
    });
    let scenes = dom.insert(reel, InstanceBuilder::new("Folder").with_name("Scenes"));
    dom.insert(scenes, text("001", scene.to_string()));
    dom.insert(reel, text("Title", String::new()));
    encode(&dom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::tests::project, library::tests::library, roblox, sets::yawed as yaw};

    #[test]
    fn a_film_is_a_readable_place() {
        let dir = std::env::temp_dir().join(format!("reel-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = project();
        let who = p.scenes[0].cast[0].character.clone();
        p.scenes[0].cast[0].face = Some(77);
        // a clip and a prop from the user's own file
        std::fs::write(dir.join("mine.rbxm"), clip::tests::bytes(&clip::tests::sample(Rig::R15))).unwrap();
        let mine = roblox::from_file("mine.rbxm", &std::fs::read(dir.join("mine.rbxm")).unwrap()).unwrap().remove(0);
        let own = mine.id;
        p.scenes[0].animations[1].animation_id = own;
        p.animations.push(mine);
        p.models.push(ImportedModel { id: "thing".into(), name: "Thing".into(), file: "mine.rbxm".into(), asset_id: 0, environment: false });
        p.scenes[0].props.push(Prop { model: "thing".into(), at: [1.0, 0.0, 1.0], yaw: 90.0, scale: 2.0, ..Default::default() });
        p.scenes[0].objects.push(Object { on: who.clone(), hold: "right_hand".into(), at: [0.0; 3], ..crate::live::tests::cake() });
        p.scenes[0].tracks.push(serde_json::from_value(json!({ "id": format!("character:{who}"), "keys": [{ "time": 2, "by": [0, 9, 0] }] })).unwrap());
        let b = build(&p, &library(), &dir).unwrap();
        assert!(b.compiled.problems.is_empty(), "{:?}", b.compiled.problems);
        let dom = clip::read_dom(&b.bytes).unwrap();
        let find = |n: &str| dom.descendants().find(|i| i.name == n).unwrap_or_else(|| panic!("no {n}"));
        assert_eq!(find("ReelClient").class, "LocalScript");
        let kept = find(&format!("clip_{own}"));
        assert_eq!(kept.class, "KeyframeSequence");
        assert_eq!(kept.children().len(), 3, "keyframes kept");
        let Some(Variant::String(s)) = find("001").properties.get(&ustr("Value")) else { panic!() };
        let v: Value = serde_json::from_str(s).unwrap();
        assert_eq!(v["actors"].as_array().unwrap().len(), 3);
        assert_eq!((&v["tracks"][0]["who"], &v["held"][0]["who"]), (&json!(format!("{who}~77")), &json!(format!("{who}~77"))));
        assert_eq!(find("prop:s1:thing#0").class, "Model");
        // the other face is another figure, in the scene and on the camera
        let Some(Variant::String(cast)) = find("Cast").properties.get(&ustr("Value")) else { panic!() };
        assert!(cast.contains(&format!("\"{who}~77\"")) && s.contains(&format!("\"id\":\"{who}~77\"")) && !s.contains(&format!("\"c\":\"{who}\"")), "{s}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn turning_a_prop() {
        let v = mul(yaw(90.0), Vector3::new(0.0, 0.0, -1.0));
        assert!((v.x + 1.0).abs() < 1e-5 && v.z.abs() < 1e-5);
        let m = mul3(yaw(30.0), yaw(60.0));
        assert!((m.x.z - 1.0).abs() < 1e-5);
    }

    #[test]
    fn previews_build_for_both_rigs() {
        let l = library();
        for (id, rig) in [(10714350889, Rig::R15), (129423131, Rig::R6)] {
            let b = preview(l.get(id).unwrap(), rig, 1.5, true, None, Look::default(), Path::new(".")).unwrap();
            assert!(clip::read_dom(&b).is_ok());
        }
    }
}
