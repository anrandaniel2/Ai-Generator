//! The tools for looks, things, light and movement: dressing and shaping a
//! character from the whole catalogue, trying it on before it counts,
//! building and scaling objects, keyframing anything, and the sky.

use super::*;
use crate::{avatar, track};

fn number(about: &str, least: f32, most: f32) -> Value {
    json!({ "type": "number", "minimum": least, "maximum": most, "description": about })
}

/// A size as a whole or side by side.
pub(super) fn sides(about: &str) -> Value {
    json!({ "description": format!("{about}: one number, or [x, y, z] for each side"), "anyOf": [{ "type": "number", "minimum": 0 }, { "type": "array", "items": { "type": "number", "minimum": 0 }, "minItems": 3, "maxItems": 3 }] })
}

pub(super) fn tilt() -> Value {
    pair("Degrees it leans around x and z")
}

pub(super) fn hold() -> Value {
    json!({ "type": "string", "enum": avatar::HOLDS.iter().map(|h| h.0).collect::<Vec<_>>(), "description": avatar::HOLDS.iter().map(|h| format!("{}: {}", h.0, h.1)).collect::<Vec<_>>().join("; ") })
}

/// Kinds of ready-made things.
pub(super) fn ready_kinds() -> Vec<&'static str> {
    maps::SCENERY.iter().map(|s| s.0).chain(avatar::READY.iter().map(|r| r.0)).collect()
}

/// Where a thing stands and how large, or who has it.
pub(super) fn standing() -> Value {
    json!({
        "at": xyz("Where its origin stands, [x, y, z] in studs; y 0 is the floor. With 'on': from that place on the body, x to its left hand's side reversed (its right is +x), y up, -z ahead"),
        "yaw": { "type": "number", "description": "Degrees" }, "tilt": tilt(),
        "scale": number("Times its size", 0.01, 100.0), "stretch": sides("Times its size along its own sides, on top of scale"),
        "on": { "type": "string", "description": "A character who wears or holds it and takes it along; empty puts it down" }, "hold": hold()
    })
}

pub(super) fn with(mut a: Value, b: Value) -> Value {
    for (k, v) in b.as_object().unwrap() {
        a[k] = v.clone();
    }
    a
}

fn wear_props() -> Value {
    let slots: Vec<&str> = avatar::SLOTS.iter().map(|s| s.0).collect();
    json!({
        "wear": list(&["id"], json!({
            "id": { "type": "integer", "description": "A catalogue item, from search_catalog or list_wardrobe" },
            "slot": { "type": "string", "enum": slots, "description": "Found out by itself when left out" },
            "at": xyz("Studs moved from where it usually sits (not for layered clothing)"), "turn": xyz("Degrees"),
            "scale": sides("0.1 to 4 times its size (not for layered clothing)"), "puff": number("Layered clothing: how far it stands off", -1.0, 1.0)
        })),
        "bundles": { "type": "array", "items": { "type": "integer" }, "description": "Bundles from search_catalog: a whole body, a head, a pair of shoes" },
        "take_off": { "type": "array", "items": { "type": "string" }, "description": format!("Item ids, ids of own things, slots ({}), or all of: accessories, clothes, body", slots.join(", ")) },
        "make": list(&[], with(json!({
            "id": { "type": "string", "description": "Short id; the same id replaces it" },
            "ready": { "type": "string", "enum": avatar::READY.iter().map(|r| r.0).collect::<Vec<_>>(), "description": "A ready-made one, with 'color' and 'trim'; or give 'parts'" },
            "color": color(), "trim": color(), "sway": number("How much it swings and flies behind them, as cloth does", 0.0, 3.0),
            "parts": list(&["at", "size"], brick_props())
        }), standing())),
        "start_over": { "type": "boolean", "description": "Forget every earlier change to this character's look first" }
    })
}

fn body_props() -> Value {
    let limbs: Vec<&str> = avatar::LIMBS.iter().map(|l| l.0).collect();
    let each = |v: Value| -> Value { json!({ "type": "object", "properties": limbs.iter().map(|l| (l.to_string(), v.clone())).collect::<serde_json::Map<_, _>>(), "additionalProperties": false }) };
    let mut colors = each(json!({ "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "minItems": 3, "maxItems": 3 }));
    colors["description"] = "RGB by limb: skin, or gloves, boots".into();
    let mut materials = each(json!({ "type": "string" }));
    materials["description"] = "By limb, over its own surface: Neon, Glass, Metal, Ice, Wood… or texture:<id>".into();
    let mut shape = each(json!({ "anyOf": [{ "type": "number" }, { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }] }));
    shape["description"] = "Times a limb's size, one number or [wide, tall, deep], 0.05 to 10: huge fists, long legs, a big head, a barrel chest. Joints and what is worn there follow".into();
    json!({
        "rig": { "type": "string", "enum": ["R15", "R6"] },
        "scale": number("The whole body; 1 is an adult, 0.85 a child, 3 a giant", 0.2, 5.0),
        "build": object(&[], json!({
            "height": number("Roblox's own scales", 0.1, 5.0), "width": number("", 0.1, 5.0), "depth": number("", 0.1, 5.0), "head": number("", 0.1, 5.0),
            "body_type": number("0 blocky to 1 like a real person", 0.0, 1.0), "proportion": number("0 to 1: slimmer and longer, with body_type", 0.0, 1.0)
        })),
        "shape": shape, "colors": colors, "materials": materials,
        "transparency": number("0 solid, 0.6 a ghost, 1 only what is worn unseen too", 0.0, 1.0),
        "glow": { "anyOf": [color(), { "type": "null" }], "description": "RGB they shine in; null for none" },
        "moves": object(&[], json!({ "idle": { "type": "integer" }, "walk": { "type": "integer" }, "run": { "type": "integer" }, "sit": { "type": "integer" } })),
        "face": { "type": "integer", "description": "A classic face" }
    })
}

pub(super) fn dress_schema() -> Value {
    object(&["character"], with(json!({ "character": { "type": "string" } }), wear_props()))
}

pub(super) fn shape_schema() -> Value {
    let mut p = with(json!({ "character": { "type": "string" } }), body_props());
    p["moves"]["description"] = "Animation ids they stand, walk, run and sit with from now on".into();
    object(&["character"], p)
}

pub(super) fn try_on_schema() -> Value {
    let mut look = object(&[], with(wear_props(), body_props()));
    look["description"] = "Changes to try on without keeping them, as dress_character and shape_character take them".into();
    object(&["character"], json!({
        "character": { "type": "string" }, "try": look,
        "animation_id": { "type": "integer", "description": "Doing this instead of standing" },
        "distance": { "type": "number", "minimum": 1, "maximum": 200, "description": "Studs away; their whole body without it" }
    }))
}

pub(super) fn catalog_schema() -> Value {
    let kinds: Vec<&str> = avatar::SLOTS.iter().filter(|s| s.3 .0 > 0 && !s.0.ends_with("_shoe")).map(|s| s.0).chain(avatar::BUNDLES.iter().map(|b| b.0)).collect();
    let about = avatar::SLOTS.iter().filter(|s| s.3 .0 > 0 && !s.0.ends_with("_shoe")).map(|s| (s.0, s.4)).chain(avatar::BUNDLES.iter().map(|b| (b.0, b.2))).map(|(k, a)| format!("{k}: {a}")).collect::<Vec<_>>().join("; ");
    object(&["query", "kind"], json!({
        "query": { "type": "string" }, "kind": { "type": "string", "enum": kinds, "description": about },
        "max_price": { "type": "integer", "minimum": 0, "description": "In Robux; nothing is ever bought" }, "limit": { "type": "integer", "minimum": 1, "maximum": 30 }
    }))
}

pub(super) fn animate_schema() -> Value {
    let mut settings = light_settings(false);
    settings["description"] = "For the id 'light': any of set_light's settings".into();
    in_scene(&["id"], json!({
        "id": { "type": "string", "description": "object:<id>, object:<id>#<n> for its part n, model:<id>, set:<part> (as inspect_set names it, such as set:Parts/12), character:<id> or light" },
        "keys": list(&["time"], json!({
            "time": seconds("Seconds from 'start'"),
            "ease": { "type": "string", "enum": track::EASES, "description": "How it gets here from the key before; smooth if left out" },
            "by": xyz("Studs [x, y, z] away from where it stands"), "turn": xyz("Degrees around its own x, y and z from how it stands; 720 is twice around"),
            "scale": sides("Times its size, 0 to 50; 0 is gone"), "color": color(), "transparency": number("0 as it is, 1 gone", 0.0, 1.0),
            "glow": number("Times how bright its lamps are", 0.0, 50.0), "light": settings
        })),
        "start": seconds("When its keys begin, in the scene"), "repeat": { "type": "string", "enum": ["loop", "swing"], "description": "loop starts again, swing goes back and forth" },
        "pivot": xyz("What it turns and grows around, from its origin and in its own directions: a door's hinge, a pendulum's top"),
        "remove": { "type": "boolean", "description": "Take its movement away" }
    }))
}

fn light_settings(clear: bool) -> Value {
    let props: serde_json::Map<String, Value> = light::SETTINGS
        .iter()
        .map(|(name, _, _, kind, about)| {
            let mut v = match kind {
                light::Kind::Number(a, b) => json!({ "type": "number", "minimum": a, "maximum": b }),
                light::Kind::Color => json!({ "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "minItems": 3, "maxItems": 3 }),
                light::Kind::Switch => json!({ "type": "boolean" }),
                light::Kind::Sky => json!({ "type": "string" }),
            };
            if clear {
                v = json!({ "anyOf": [v, { "type": "null" }] });
            }
            v["description"] = json!(about);
            (name.to_string(), v)
        })
        .collect();
    json!({ "type": "object", "properties": props, "additionalProperties": false })
}

pub(super) fn light_schema() -> Value {
    let mut s = light_settings(true);
    s["description"] = "Only what is to change; null puts one back to what the hour and mood give".into();
    in_scene(&[], json!({ "clock": number("Hour of the day", 0.0, 24.0), "mood": { "type": "string", "enum": compile::MOODS }, "settings": s, "reset": { "type": "boolean", "description": "Forget all earlier settings first" } }))
}

pub(super) fn scene_light() -> Value {
    let mut s = light_settings(false);
    s["description"] = "Light and sky beyond hour and mood, as in set_light; kept from before when left out".into();
    s
}

pub(super) fn object_preview_schema() -> Value {
    object(&[], json!({
        "scene": { "type": "string" }, "object": { "type": "string", "description": "An object of that scene" },
        "model": { "type": "string", "description": "Or a model brought in with import_model" },
        "asset_id": { "type": "integer", "description": "Or a model from search_assets, before it is imported" },
        "ready": { "type": "string", "enum": ready_kinds(), "description": "Or a ready-made thing" }
    }))
}

/// What a request to wear or change something came to.
type Changed = (Character, Vec<String>);

impl Studio {
    fn person(&self, id: &str) -> Result<Character, String> {
        self.project.character(id).cloned().ok_or_else(|| format!("no character '{id}'; there is: {}", self.project.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ")))
    }

    /// A character with some changes, and what there is to say about them.
    fn changed(&self, mut c: Character, a: &Value) -> Result<Changed, String> {
        let mut notes = Vec::new();
        if a["start_over"] == true {
            c.look = Look::default();
        }
        let items = |v: &Value| v.as_array().cloned().unwrap_or_default();
        if !a["rig"].is_null() {
            c.rig = parse(&a["rig"])?;
        }
        if let Some(s) = a["scale"].as_f64() {
            c.scale = s.clamp(0.2, 5.0) as f32;
        }
        for t in items(&a["take_off"]) {
            let t = t.as_str().map_or_else(|| t.to_string(), String::from);
            let slots = avatar::GROUPS.iter().find(|g| g.0 == t).map(|g| g.1.to_vec()).or_else(|| avatar::slot(&t).map(|s| vec![s.0]));
            let had = c.look.items.len() + c.look.made.len();
            match &slots {
                Some(s) => {
                    c.look.items.retain(|w| !s.contains(&w.slot.as_str()));
                    if t == "accessories" {
                        c.look.made.clear();
                    }
                    if !c.look.without.contains(&t) {
                        c.look.without.push(t);
                    }
                }
                None => {
                    c.look.items.retain(|w| w.id.to_string() != t);
                    c.look.made.retain(|o| o.id != t);
                    if had == c.look.items.len() + c.look.made.len() {
                        return Err(format!("{} wears no '{t}'; they have {}", c.id, wearing(&c)));
                    }
                }
            }
        }
        let mut fresh: Vec<Worn> = Vec::new();
        for b in items(&a["bundles"]) {
            let id = b.as_u64().ok_or("a bundle is given by its number")?;
            let (name, parts) = roblox::bundle(&*self.http, id)?;
            let n = fresh.len();
            fresh.extend(parts.into_iter().filter_map(|(id, name, kind)| Some(worn(id, avatar::slot_of(kind)?, &name))));
            if fresh.len() == n {
                return Err(format!("the bundle '{name}' has nothing to wear in it"));
            }
        }
        for w in items(&a["wear"]) {
            let id = w["id"].as_u64().ok_or("an item to wear needs its 'id' as a number")?;
            let known = self.library.wardrobe.iter().find(|x| json!(x)["id"] == json!(id)).map(|x| json!(x));
            let mut slot = w["slot"].as_str().map(String::from).or_else(|| known.as_ref()?["kind"].as_str().map(String::from));
            let mut name = known.as_ref().and_then(|k| k["name"].as_str()).unwrap_or("").to_string();
            if known.is_none() {
                match roblox::item(&*self.http, id) {
                    Ok((n, kind)) => {
                        name = n;
                        match avatar::slot_of(kind) {
                            Some(s) => slot = Some(s.into()),
                            None if kind == 19 => return Err(format!("'{name}' is gear: bring it in with import_model and give it to them with edit_place ('on' and 'hold')")),
                            None => return Err(format!("'{name}' ({id}) is nothing to wear")),
                        }
                    }
                    Err(e) if slot.is_none() => return Err(format!("item {id}: {e}")),
                    Err(_) => {}
                }
            }
            let mut fields = w.clone();
            fields["slot"] = json!(slot.ok_or("say which slot it goes in")?);
            fields["name"] = json!(name);
            fresh.push(parse(&fields)?);
        }
        // What Roblox won't hand over is missing on them: better said now.
        let refused: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = fresh.iter().map(|w| (w, self.assets.clone())).map(|(w, a)| s.spawn(move || a.fetch(w.id).err().map(|e| if w.name.is_empty() { format!("{} ({e})", w.id) } else { format!("{} ({})", w.name, w.id) }))).collect();
            jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
        });
        if !refused.is_empty() {
            notes.push(format!("Roblox doesn't hand these over, so they won't be seen until it does: {}. Paid items and most of what players made need the user to be signed in", refused.join(", ")));
        }
        for w in fresh {
            c.look.items.retain(|o| o.id != w.id && !(o.slot == w.slot && (avatar::single(&w.slot) || w.slot == "hair")));
            if w.slot == "hair" && !c.look.without.iter().any(|x| x == "hair") {
                c.look.without.push("hair".into());
            }
            c.look.items.push(w);
        }
        for m in items(&a["make"]) {
            let mut o: Object = match m["ready"].as_str() {
                Some(k) => {
                    let mut o = avatar::ready(k, parse(&m["color"])?, parse(&m["trim"])?).ok_or_else(|| format!("no ready-made '{k}'"))?;
                    if let Some(id) = m["id"].as_str() {
                        o.id = id.into();
                    }
                    o.name = k.replace('_', " ");
                    let mut v = json!(o);
                    for (k, x) in m.as_object().unwrap().iter().filter(|(k, _)| !["ready", "color", "trim", "id"].contains(&k.as_str())) {
                        v[k] = x.clone();
                    }
                    parse(&v)?
                }
                None => parse(&m)?,
            };
            o.on.clear();
            o.solid = false;
            match c.look.made.iter_mut().find(|x| x.id == o.id) {
                Some(x) => *x = o,
                None => c.look.made.push(o),
            }
        }
        // Limb by limb: what isn't named stays.
        let mut look = json!(c.look);
        for k in ["shape", "colors", "materials", "build", "moves"] {
            for (n, v) in a[k].as_object().into_iter().flatten() {
                look[k][n] = v.clone();
            }
        }
        if let Some(t) = a["transparency"].as_f64() {
            look["transparency"] = json!(t);
        }
        if let Some(g) = a.get("glow") {
            look["glow"] = g.clone();
        }
        c.look = parse(&look)?;
        if let Some(f) = a["face"].as_u64() {
            c.look.items.retain(|w| w.slot != "face");
            c.look.items.push(worn(f, "face", ""));
        }
        for id in c.look.moves.values() {
            if self.library.get(*id).or(self.project.animation(*id)).is_none() {
                return Err(format!("no animation {id} is known; search_animations finds them"));
            }
        }
        let wrong = avatar::problems(&self.project, c.rig, &c.look);
        if wrong.is_empty() { Ok((c, notes)) } else { Err(wrong.join("\n")) }
    }

    pub(super) fn dress(&mut self, args: &Value) -> Result<Outcome, String> {
        let (c, notes) = self.changed(self.person(string(args, "character")?)?, args)?;
        let has = wearing(&c);
        let id = c.id.clone();
        self.attempt(|p| {
            if let Some(o) = p.characters.iter_mut().find(|o| o.id == id) {
                *o = c;
            }
            Ok(())
        })?;
        self.adopt_animations();
        let mut v = json!({ "ok": true, "character": id, "wearing": has });
        if !notes.is_empty() {
            v["notes"] = notes.into();
        }
        Ok(v.into())
    }

    pub(super) fn search_catalog(&self, args: &Value) -> Result<Outcome, String> {
        let kind = string(args, "kind")?;
        let place = avatar::slot(kind).map(|s| s.3).or_else(|| avatar::BUNDLES.iter().find(|b| b.0 == kind).map(|b| b.1)).filter(|p| p.0 > 0).ok_or_else(|| format!("'{kind}' can't be searched for"))?;
        let most = args["max_price"].as_u64().unwrap_or(u64::MAX);
        let limit = args["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize;
        let mut found = roblox::search_catalog(&*self.http, string(args, "query")?, kind, place)?;
        found.retain(|f| f["price"].as_u64().unwrap_or(0) <= most);
        found.truncate(limit);
        Ok(if found.is_empty() { json!({ "results": [], "hint": "Try fewer or plainer words, or another kind" }) } else { json!({ "results": found }) }.into())
    }

    /// Somebody from all around, as they are or with changes tried on.
    pub(super) fn try_character(&mut self, args: &Value) -> Result<Outcome, String> {
        let c = self.person(string(args, "character")?)?;
        let (c, notes) = if args["try"].is_object() { self.changed(c, &args["try"])? } else { (c, vec![]) };
        let tall = 5.2 * c.scale * c.look.build.get("height").copied().unwrap_or(1.0) * c.look.shape.get("legs").map_or(1.0, |v| 0.55 + 0.45 * v[1]);
        let far = args["distance"].as_f64().map_or((tall * 1.95).max(3.0), |d| d as f32);
        let mut p = self.project.clone();
        let id = c.id.clone();
        if let Some(o) = p.characters.iter_mut().find(|o| o.id == id) {
            *o = c.clone();
        }
        let shot = |i: usize, angle: f32, height: f32, distance: f32, subject: &str| Shot { start: i as f32, duration: 1.0, subject: subject.into(), angle, height, distance, fov: 45.0, ..Default::default() };
        let mut cameras: Vec<Shot> = [0.0, 45.0, 90.0, 180.0, 225.0].iter().enumerate().map(|(i, a)| shot(i, *a, 0.0, far, "eye")).collect();
        cameras.push(shot(5, 14.0, 0.0, 3.4 * c.scale.max(0.5) * c.look.build.get("head").copied().unwrap_or(1.0).max(1.0), &id));
        let mark = |id: &str, y: f32| -> Result<Object, String> { parse(&json!({ "id": id, "at": [0.0, y, 0.0], "yaw": 180.0, "solid": false, "parts": [{ "at": [0, 0, 0], "size": [0.05, 0.05, 0.05], "transparency": 1.0 }] })) };
        let animations = match args["animation_id"].as_u64() {
            Some(a) => {
                let e = self.library.get(a).or(self.project.animation(a)).ok_or("no such animation; search for one first")?;
                vec![Clip { character: id.clone(), animation_id: a, start: 0.0, duration: 6.0, speed: 1.0, looped: Some(true), layer: Layer::Full, fade_in: 0.0, fade_out: 0.0, weight: 1.0 }].into_iter().filter(|_| e.supports(c.rig)).collect()
            }
            None => vec![],
        };
        let s = Scene {
            id: "~try".into(),
            environment: "studio".into(),
            duration: 6.0,
            cast: vec![Placement { character: id, at: Spot::Point([0.0, 0.0]), facing: Some(Facing::Yaw(180.0)), face: None }],
            animations,
            objects: vec![mark("eye", tall * 0.52)?],
            cameras,
            transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 },
            ..Default::default()
        };
        adopt_animations(&mut p, &self.library);
        let times: Vec<f32> = (0..6).map(|i| i as f32 + 0.5).collect();
        let png = self.try_scene(p, s, &times, [360, 440])?;
        let mut v = json!({ "wearing": wearing(&c), "views": ["front", "front, from a side", "side", "back", "back, from a side", "face"], "order": "left to right, then down" });
        if args["try"].is_object() {
            v["kept"] = json!(false);
        }
        if !notes.is_empty() {
            v["notes"] = notes.into();
        }
        Ok(Outcome { value: v, png: Some(png) })
    }

    /// A thing from four sides, next to somebody for its size.
    pub(super) fn try_object(&mut self, args: &Value) -> Result<Outcome, String> {
        let mut p = self.project.clone();
        let mut s = Scene { id: "~try".into(), environment: "studio".into(), duration: 4.0, transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 }, ..Default::default() };
        let mut imported = None;
        let (c, size) = if let Some(id) = args["object"].as_str() {
            let scene = self.project.scene(string(args, "scene")?).ok_or("no such scene")?;
            let o = scene.objects.iter().find(|o| o.id == id).ok_or_else(|| format!("no object '{id}' in that scene"))?;
            let o = Object { id: "thing".into(), at: [0.0; 3], on: String::new(), hold: String::new(), solid: false, ..o.clone() };
            let b = sets::bounds(&sets::object(&o));
            s.objects.push(o);
            b
        } else if let Some(kind) = args["ready"].as_str() {
            let o = Object { id: "thing".into(), ..ready(kind, None, None)? };
            let b = sets::bounds(&sets::object(&o));
            s.objects.push(o);
            b
        } else {
            let id = match (args["model"].as_str(), args["asset_id"].as_u64()) {
                (Some(m), _) => m.to_string(),
                (None, Some(asset)) => {
                    let bytes = self.assets.fetch(asset)?;
                    let before = self.project.models.clone();
                    let m = self.import("try_model", "tried", asset, &bytes)?.clone();
                    self.project.models = before;
                    imported = Some(self.dir.join(&m.file));
                    p.models.retain(|o| o.id != m.id);
                    p.models.push(m);
                    "try_model".into()
                }
                _ => return Err("which one? give 'object' with its 'scene', 'model', 'asset_id' or 'ready'".into()),
            };
            let m = p.models.iter().find(|m| m.id == id).ok_or_else(|| format!("no model '{id}' in the project"))?;
            let b = view::file_box(&self.dir.join(&m.file)).ok_or("there is nothing to see in that model")?;
            s.props.push(Prop { model: id, ..Default::default() });
            b
        };
        // Its middle in the middle, its foot on the floor.
        let low = c[1] - size[1] / 2.0;
        let lift = |at: &mut [f32; 3]| *at = [-c[0], -low, -c[2]];
        s.objects.iter_mut().for_each(|o| lift(&mut o.at));
        s.props.iter_mut().for_each(|o| lift(&mut o.at));
        let most = size.iter().copied().fold(1.0, f32::max);
        if let Some(w) = p.characters.first() {
            s.cast.push(Placement { character: w.id.clone(), at: Spot::Point([-(size[0] / 2.0 + 2.2), 0.0]), facing: Some(Facing::Yaw(180.0)), face: None });
        }
        s.objects.push(parse(&json!({ "id": "eye", "at": [0.0, size[1] / 2.0, 0.0], "yaw": 180.0, "solid": false, "parts": [{ "at": [0, 0, 0], "size": [0.05, 0.05, 0.05], "transparency": 1.0 }] }))?);
        let far = most * 1.35 + 5.0;
        s.cameras = [(25.0, 0.18), (115.0, 0.12), (200.0, 0.18), (330.0, 0.9)].iter().enumerate().map(|(i, (angle, up))| Shot { start: i as f32, duration: 1.0, subject: "eye".into(), angle: *angle, height: far * up, distance: far, fov: 50.0, ..Default::default() }).collect();
        let png = self.try_scene(p, s, &[0.5, 1.5, 2.5, 3.5], [440, 360]);
        if let Some(f) = imported {
            let _ = std::fs::remove_file(f);
        }
        Ok(Outcome { value: json!({ "size": size.map(tenth), "views": ["front", "side", "back", "from above"], "order": "left to right, then down" }), png: Some(png?) })
    }

    pub(super) fn animate(&mut self, args: &Value) -> Result<Outcome, String> {
        let scene = self.scene_mut(args)?.id.clone();
        let id = string(args, "id")?.to_string();
        let mut fields = args.clone();
        let f = fields.as_object_mut().unwrap();
        f.remove("scene");
        let remove = f.remove("remove") == Some(json!(true));
        let new: Option<Track> = if remove { None } else { Some(parse(&fields)?) };
        self.attempt(|p| {
            let list = &mut p.scene_mut(&scene).unwrap().tracks;
            match (list.iter().position(|t| t.id == id), new) {
                (Some(i), Some(t)) => list[i] = t,
                (None, Some(t)) => list.push(t),
                (Some(i), None) => {
                    list.remove(i);
                }
                (None, None) => return Err(format!("'{id}' isn't animated in that scene")),
            }
            Ok(())
        })?;
        Ok(json!({ "ok": true, "animated": self.project.scene(&scene).unwrap().tracks.iter().map(|t| &t.id).collect::<Vec<_>>() }).into())
    }

    pub(super) fn set_light(&mut self, args: &Value) -> Result<Outcome, String> {
        let scene = self.scene_mut(args)?.id.clone();
        self.attempt(|p| {
            let s = p.scene_mut(&scene).unwrap();
            if args["reset"] == true {
                s.light.clear();
            }
            if let Some(c) = args["clock"].as_f64() {
                s.clock = Some(c.clamp(0.0, 24.0) as f32);
                s.light.remove("clock");
            }
            if let Some(m) = args["mood"].as_str() {
                s.mood = m.into();
            }
            for (k, v) in args["settings"].as_object().into_iter().flatten() {
                if v.is_null() {
                    s.light.remove(k);
                } else {
                    s.light.insert(k.clone(), parse(v)?);
                }
            }
            Ok(())
        })?;
        let s = self.project.scene(&scene).unwrap();
        Ok(json!({ "ok": true, "clock": s.clock, "mood": s.mood, "settings": s.light }).into())
    }

    pub(super) fn bring_sky(&mut self, args: &Value) -> Result<Outcome, String> {
        let (t, sun) = textures::import_sky(&*self.http, &mut self.project, &self.dir, string(args, "sky")?)?;
        let mut v = json!({ "ok": true, "sky": t.id, "name": t.name });
        if let Some(up) = sun {
            // The hours at which Roblox's own sun stands as high.
            let h = 6.0 * ((up.max(0.0).to_radians().sin() / 48f32.to_radians().sin()).min(1.0).asin().to_degrees() / 90.0);
            v["its_sun"] = json!({ "degrees_high": up, "hours_that_fit": [tenth(6.0 + h), tenth(18.0 - h)] });
        }
        if args["scene"].is_string() {
            v["light"] = self.set_light(&json!({ "scene": args["scene"], "settings": { "sky": t.id } }))?.value["settings"].clone();
        } else {
            v["use"] = json!("set_light with settings { \"sky\": <its id> }");
        }
        Ok(v.into())
    }

    pub(super) fn build_object(&mut self, args: &Value) -> Result<Outcome, String> {
        let mut fields = args.clone();
        let f = fields.as_object_mut().unwrap();
        f.remove("scene");
        let kind = f.remove("ready");
        let main: Option<[u8; 3]> = parse(&f.remove("color").unwrap_or_default())?;
        if let Some(kind) = kind.as_ref().and_then(|k| k.as_str()) {
            let o = json!(ready(kind, main, None)?);
            for (k, v) in o.as_object().unwrap() {
                // (somebody who has it has it where it belongs)
                if k != "id" && (k != "hold" && k != "sway" || f.get("on").is_some_and(|o| o != "")) {
                    f.entry(k.clone()).or_insert(v.clone());
                }
            }
            f.insert("solid".into(), args["solid"].as_bool().unwrap_or(maps::SCENERY.iter().any(|s| s.0 == kind)).into());
        }
        let o: Object = parse(&fields)?;
        if o.on.is_empty() && args["at"].is_null() {
            return Err("where? give 'at', or 'on' and 'hold' for somebody to have it".into());
        }
        let (scene, id, n) = (self.scene_mut(args)?.id.clone(), o.id.clone(), o.parts.len());
        self.attempt(|p| {
            let list = &mut p.scene_mut(&scene).unwrap().objects;
            match list.iter_mut().find(|x| x.id == o.id) {
                Some(x) => *x = o,
                None => list.push(o),
            }
            Ok(())
        })?;
        let o = self.project.scene(&scene).unwrap().objects.iter().find(|o| o.id == id).unwrap();
        let (c, s) = sets::bounds(&sets::object(o));
        Ok(json!({ "ok": true, "object": id, "parts": n, "centre": c.map(tenth), "size": s.map(tenth) }).into())
    }

    /// Changes an object or an imported model that stands in a scene.
    pub(super) fn edit_object(&mut self, args: &Value) -> Result<Outcome, String> {
        let (scene, id) = (self.scene_mut(args)?.id.clone(), string(args, "id")?.to_string());
        let s = self.project.scene(&scene).unwrap();
        let known = || s.objects.iter().map(|o| o.id.as_str()).chain(s.props.iter().map(Prop::name)).collect::<Vec<_>>().join(", ");
        let model = s.props.iter().position(|p| p.name() == id);
        if model.is_none() && !s.objects.iter().any(|o| o.id == id) {
            return Err(format!("no object or model '{id}' in that scene; there is: {}", known()));
        }
        let model = model.filter(|_| !s.objects.iter().any(|o| o.id == id));
        let look = view::Edit { color: parse(&args["color"])?, material: parse(&args["material"])?, name: parse(&args["name"])?, on: parse(&args["on"])?, hold: parse(&args["hold"])?, delete: args["remove"] == true, ..Default::default() };
        if model.is_some() && (look.color.is_some() || look.material.is_some() || !args["parts"].is_null() || !args["change_parts"].is_null()) {
            return Err("an imported model keeps its own parts and colours; build_object makes things that can be changed".into());
        }
        let mut p = self.project.clone();
        let of = match model {
            Some(i) => format!("model:{}#{i}", s.props[i].model),
            None => format!("object:{id}"),
        };
        // Who has it comes first: 'at' then counts from there.
        view::change(&mut p, &self.library, &scene, &of, 0.0, &look)?;
        if !look.delete {
            let s = p.scene_mut(&scene).unwrap();
            let mut v = match model {
                Some(i) => json!(s.props[i]),
                None => json!(s.objects.iter().find(|o| o.id == id).unwrap()),
            };
            for k in ["at", "yaw", "tilt", "scale", "stretch", "sway", "solid", "anchored"] {
                let foreign = if model.is_some() { ["sway", "solid"].contains(&k) } else { k == "anchored" };
                if !args[k].is_null() && !foreign {
                    v[k] = args[k].clone();
                }
            }
            let parts = |v: &mut Value| -> Result<(), String> {
                let list = v["parts"].as_array_mut().unwrap();
                let mut gone = Vec::new();
                for c in args["change_parts"].as_array().into_iter().flatten() {
                    let i = c["index"].as_u64().ok_or("which part? give its index")? as usize;
                    let n = list.len();
                    let b = list.get_mut(i).ok_or_else(|| format!("'{id}' has {n} parts"))?;
                    for (k, x) in c.as_object().unwrap() {
                        match k.as_str() {
                            "index" => {}
                            "remove" => gone.push(i),
                            _ => b[k] = x.clone(),
                        }
                    }
                }
                gone.sort();
                gone.dedup();
                for i in gone.into_iter().rev() {
                    list.remove(i);
                }
                list.extend(args["parts"].as_array().cloned().unwrap_or_default());
                Ok(())
            };
            match model {
                Some(i) => s.props[i] = parse(&v)?,
                None => {
                    parts(&mut v)?;
                    let o = parse(&v)?;
                    *s.objects.iter_mut().find(|o| o.id == id).unwrap() = o;
                }
            }
        }
        self.attempt(|q| {
            *q = p;
            Ok(())
        })?;
        Ok(json!({ "ok": true }).into())
    }
}

fn worn(id: u64, slot: &str, name: &str) -> Worn {
    Worn { id, slot: slot.into(), name: name.into(), at: [0.0; 3], turn: [0.0; 3], scale: [1.0; 3], puff: None }
}

/// Ready-made scenery, or something to wear or hold, as an object.
fn ready(kind: &str, main: Option<[u8; 3]>, trim: Option<[u8; 3]>) -> Result<Object, String> {
    if let Some(o) = avatar::ready(kind, main, trim) {
        return Ok(o);
    }
    let mut parts = maps::bricks(kind).ok_or_else(|| format!("nothing ready-made is called '{kind}'"))?;
    let largest = parts.iter().max_by(|a, b| (a.size[0] * a.size[1] * a.size[2]).total_cmp(&(b.size[0] * b.size[1] * b.size[2]))).map(|b| b.color);
    if let (Some(was), Some(c)) = (largest, main) {
        parts.iter_mut().filter(|b| b.color == was).for_each(|b| b.color = c);
    }
    Ok(Object { id: kind.into(), name: kind.replace('_', " "), parts, ..Default::default() })
}

/// In a few words, what somebody has on besides their avatar.
fn wearing(c: &Character) -> Value {
    let items = c.look.items.iter().map(|w| json!(format!("{} {} ({})", w.slot, w.name, w.id)));
    items.chain(c.look.made.iter().map(|o| json!(format!("own: {} on {}", o.id, o.hold)))).collect()
}

#[cfg(test)]
mod tests {
    use super::{super::tests::studio, *};
    use crate::compile::tests::project;

    #[test]
    fn a_character_is_dressed_and_shaped() {
        let mut s = studio(project());
        let r = s.call("dress_character", &json!({ "character": "leo", "wear": [{ "id": 7, "slot": "back", "scale": 2 }, { "id": 8, "slot": "hair" }], "make": [{ "ready": "cape", "color": [10, 20, 200], "scale": 1.2 }] })).unwrap().value;
        // (offline: they can't be loaded, which is said)
        assert!(r["notes"][0].as_str().unwrap().contains("7 (offline), 8"), "{r}");
        let look = &s.project.character("leo").unwrap().look;
        assert_eq!((look.items[0].scale, look.made[0].scale, look.made[0].parts[0].color), ([2.0; 3], 1.2, [10, 20, 200]));
        assert_eq!(look.without, ["hair"]);
        s.call("shape_character", &json!({ "character": "leo", "shape": { "arms": 2 }, "colors": { "head": [1, 2, 3] }, "glow": [255, 0, 0], "scale": 2.5 })).unwrap();
        s.call("shape_character", &json!({ "character": "leo", "shape": { "head": [1, 2, 1] }, "glow": null })).unwrap();
        let c = s.project.character("leo").unwrap();
        assert_eq!((c.scale, c.look.shape.len(), c.look.glow, c.look.items.len()), (2.5, 2, None, 2));
        s.call("dress_character", &json!({ "character": "leo", "take_off": ["7", "cape"] })).unwrap();
        assert!(s.call("dress_character", &json!({ "character": "leo", "take_off": ["monocle"] })).is_err());
        let look = &s.project.character("leo").unwrap().look;
        assert_eq!((look.items.len(), look.made.len()), (1, 0));
        assert!(s.call("shape_character", &json!({ "character": "leo", "shape": { "nose": 2 } })).err().unwrap().contains("no limb"));
        assert!(s.call("shape_character", &json!({ "character": "leo", "moves": { "walk": 999999 } })).is_err());
        s.call("dress_character", &json!({ "character": "leo", "start_over": true })).unwrap();
        assert_eq!(s.project.character("leo").unwrap().look, Look::default());
    }

    #[test]
    fn things_are_built_held_scaled_and_moved() {
        let mut s = studio(project());
        s.call("build_object", &json!({ "scene": "s1", "id": "oak", "ready": "tree", "at": [-10, 0, 5], "scale": 0.5, "color": [200, 90, 20] })).unwrap();
        s.call("build_object", &json!({ "scene": "s1", "id": "blade", "ready": "sword", "on": "leo" })).unwrap();
        assert!(s.call("build_object", &json!({ "scene": "s1", "id": "lost", "ready": "sword" })).is_err());
        let o = s.project.scenes[0].objects.clone();
        assert_eq!((o[0].scale, o[0].solid, o[1].hold.as_str(), o[1].solid), (0.5, true, "right_hand", false));
        s.call("edit_object", &json!({ "scene": "s1", "id": "oak", "stretch": [1, 3, 1], "tilt": [10, 0], "change_parts": [{ "index": 0, "color": [1, 2, 3] }], "parts": [{ "at": [0, 9, 0], "size": [1, 1, 1] }] })).unwrap();
        let oak = &s.project.scenes[0].objects[0];
        assert_eq!((oak.stretch, oak.parts[0].color, oak.parts.len()), ([1.0, 3.0, 1.0], [1, 2, 3], o[0].parts.len() + 1));
        s.call("edit_object", &json!({ "scene": "s1", "id": "blade", "on": "", "at": [-8, 0, 4] })).unwrap();
        let blade = &s.project.scenes[0].objects[1];
        assert_eq!((blade.on.as_str(), blade.hold.as_str(), blade.at), ("", "", [-8.0, 0.0, 4.0]));
        s.call("animate", &json!({ "scene": "s1", "id": "object:oak", "keys": [{ "time": 2, "turn": [0, 360, 0] }], "repeat": "loop" })).unwrap();
        s.call("animate", &json!({ "scene": "s1", "id": "object:oak", "keys": [{ "time": 1, "scale": 2 }] })).unwrap();
        assert_eq!((s.project.scenes[0].tracks.len(), s.project.scenes[0].tracks[0].keys[0].scale), (1, Some([2.0; 3])));
        assert!(s.call("animate", &json!({ "scene": "s1", "id": "object:elm", "keys": [{ "time": 1, "scale": 2 }] })).err().unwrap().contains("object:oak"));
        s.call("animate", &json!({ "scene": "s1", "id": "object:oak", "remove": true })).unwrap();
        assert!(s.project.scenes[0].tracks.is_empty());
    }

    #[test]
    fn light_is_set_and_put_back() {
        let mut s = studio(project());
        s.call("set_light", &json!({ "scene": "s1", "clock": 20, "settings": { "fog": 0.6, "fog_color": [90, 0, 120], "stars": 5000 } })).unwrap();
        s.call("set_light", &json!({ "scene": "s1", "settings": { "fog": null } })).unwrap();
        assert_eq!((s.project.scenes[0].light.len(), s.project.scenes[0].clock), (2, Some(20.0)));
        assert!(s.call("set_light", &json!({ "scene": "s1", "settings": { "sky": "mars" } })).err().unwrap().contains("search_skies"));
        // a scene written again keeps its light and what moves
        let mut v = json!(s.project.scenes[0]);
        for k in ["light", "tracks", "objects", "props"] {
            v.as_object_mut().unwrap().remove(k);
        }
        s.call("write_scene", &v).unwrap();
        assert_eq!(s.project.scenes[0].light.len(), 2);
    }
}
