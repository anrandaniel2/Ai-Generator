//! Keyframes for anything: an object, one of its parts, a model, a part of
//! the set, a character, the light. What a story writes becomes channels
//! that `reel_client.luau` evaluates for any moment.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};

use crate::{light, model::*, pose, sets::Set};

pub const EASES: &[&str] = pose::EASES;
pub const REPEATS: &[&str] = &["", "loop", "swing"];
pub const LIGHT: &str = "light";
const MOST_KEYS: usize = 60;

/// A track as the film's script plays it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Run {
    /// The model in `Sets` and the part in it; no part means all of it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub m: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub k: String,
    /// Or the character.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// Where the whole thing stands: place, yaw, tilt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub o: Option<[f32; 6]>,
    pub t0: f32,
    pub len: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rep: String,
    pub pv: [f32; 3],
    /// `[time, ease, value]` by what changes; `false` is however it was.
    pub ch: BTreeMap<String, Vec<Value>>,
}

/// An object somebody wears or holds in a scene.
#[derive(Clone, Debug, Serialize)]
pub struct Held {
    pub m: String,
    pub who: String,
    pub hold: String,
    pub o: [f32; 6],
    #[serde(skip_serializing_if = "is_zero")]
    pub sway: f32,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Where an object stands, for the script.
pub fn origin(at: [f32; 3], yaw: f32, tilt: [f32; 2]) -> [f32; 6] {
    [at[0], at[1], at[2], yaw, tilt[0], tilt[1]]
}

/// The name a scene's object has in the place.
pub fn object_name(scene: &str, id: &str) -> String {
    format!("prop:{scene}:{id}")
}

/// The name a scene's imported model has in the place.
pub fn prop_name(scene: &str, i: usize, p: &Prop) -> String {
    format!("prop:{scene}:{}#{i}", p.model)
}

/// What can be moved in a scene, for a message.
fn things(scene: &Scene) -> String {
    let mut out: Vec<String> = scene.objects.iter().map(|o| format!("object:{}", o.id)).collect();
    out.extend(scene.props.iter().map(|p| format!("model:{}", p.name())));
    out.extend(scene.cast.iter().map(|c| format!("character:{}", c.character)));
    out.push(LIGHT.into());
    out.join(", ")
}

/// A track for the script, or everything that is wrong with it.
pub fn compile(project: &Project, scene: &Scene, set: &Set, t: &Track) -> Result<Run, Vec<String>> {
    let id = &t.id;
    let mut run = Run { t0: t.start, rep: t.repeat.clone(), pv: t.pivot, ..Default::default() };
    let mut wrong = Vec::new();
    let (kind, name) = id.split_once(':').unwrap_or((id, ""));
    let unknown = || format!("there is no '{id}' to animate; this scene has {}, set:<part of the set>", things(scene));
    match kind {
        LIGHT if name.is_empty() => {}
        "object" => {
            let (of, part) = name.split_once('#').map_or((name, None), |(a, b)| (a, Some(b)));
            match scene.objects.iter().find(|o| o.id == of) {
                Some(o) => {
                    run.m = object_name(&scene.id, of);
                    match part {
                        None => run.o = Some(origin(o.at, o.yaw, o.tilt)),
                        Some(n) => match n.parse::<usize>().ok().filter(|n| *n < o.parts.len()) {
                            Some(n) => run.k = format!("Parts/{n}"),
                            None => wrong.push(format!("object '{of}' has no part {n}; they go from 0 to {}", o.parts.len().max(1) - 1)),
                        },
                    }
                }
                None => wrong.push(unknown()),
            }
        }
        "model" => match scene.props.iter().enumerate().find(|(_, p)| p.name() == name) {
            Some((i, p)) => {
                run.m = prop_name(&scene.id, i, p);
                run.o = Some(origin(p.at, p.yaw, p.tilt));
            }
            None => wrong.push(unknown()),
        },
        "set" => {
            if set.pieces.iter().any(|p| p.key() == name) {
                run.m = scene.environment.clone();
                run.k = name.into();
            } else {
                wrong.push(format!("'{name}' is not a part of {}; inspect_set lists them", set.id));
            }
        }
        "character" => {
            if scene.cast.iter().any(|c| c.character == name) {
                run.who = name.into();
            } else {
                wrong.push(unknown());
            }
        }
        _ => wrong.push(unknown()),
    }
    if !REPEATS.contains(&t.repeat.as_str()) {
        wrong.push(format!("'{id}' can't repeat as '{}'; there is loop and swing", t.repeat));
    }
    if t.keys.is_empty() || t.keys.len() > MOST_KEYS {
        wrong.push(format!("'{id}' needs 1 to {MOST_KEYS} keys"));
        return Err(wrong);
    }
    if !(0.0..=scene.duration).contains(&t.start) {
        wrong.push(format!("'{id}' starts at {}s, outside the {}s scene", t.start, scene.duration));
    }
    if t.pivot.iter().any(|v| !v.is_finite() || v.abs() > 600.0) {
        wrong.push(format!("the pivot of '{id}' is out of reach"));
    }

    let mut before = -1.0;
    for (i, k) in t.keys.iter().enumerate() {
        let bad = |what: &str| format!("'{id}', key {i}: {what}");
        if !k.time.is_finite() || k.time < 0.0 || k.time <= before {
            wrong.push(bad("times go up from 0, each later than the one before"));
        }
        before = k.time;
        if !k.ease.is_empty() && !EASES.contains(&k.ease.as_str()) {
            wrong.push(bad(&format!("no ease called '{}'; there is {}", k.ease, EASES.join(", "))));
        }
        let ease = if k.ease.is_empty() { EASES[0] } else { &k.ease };
        let mut add = |ch: &str, first: Value, v: Value| {
            let list = run.ch.entry(ch.into()).or_default();
            // It comes from how it was.
            if list.is_empty() && k.time > 0.0 {
                list.push(json!([0.0, "linear", first]));
            }
            list.push(json!([k.time, ease, v]));
        };
        let far = |v: &[f32; 3], most: f32| v.iter().any(|v| !v.is_finite() || v.abs() > most);
        if let Some(v) = &k.by {
            if far(v, 4000.0) {
                wrong.push(bad("'by' is in studs, 4000 at most"));
            }
            add("by", json!([0, 0, 0]), json!(v));
        }
        if let Some(v) = &k.turn {
            if far(v, 360_000.0) {
                wrong.push(bad("'turn' is in degrees"));
            }
            add("turn", json!([0, 0, 0]), json!(v));
        }
        if let Some(v) = &k.scale {
            if v.iter().any(|v| !v.is_finite() || !(0.0..=50.0).contains(v)) {
                wrong.push(bad("'scale' goes from 0 to 50 times"));
            }
            if !run.who.is_empty() && (v[0] != v[1] || v[1] != v[2]) {
                wrong.push(bad("a character grows as a whole: give one number for 'scale' (create_character shapes single limbs)"));
            }
            // (nothing at all has no size a part could take)
            add("scale", json!([1, 1, 1]), json!(v.map(|v| v.max(0.001))));
        }
        if let Some(v) = &k.color {
            add("color", json!(false), json!(v));
        }
        if let Some(v) = k.transparency {
            add("fade", json!(0), json!(v.clamp(0.0, 1.0)));
        }
        if let Some(v) = k.glow {
            add("glow", json!(1), json!(v.clamp(0.0, 50.0)));
        }
        for (name, v) in &k.light {
            if kind != LIGHT {
                wrong.push(bad("only the track 'light' has light settings"));
                break;
            }
            match light::plain(project, name, v) {
                Ok(v) => add(name, json!(false), v),
                Err(e) => wrong.push(bad(&e)),
            }
        }
    }
    if run.ch.is_empty() {
        wrong.push(format!("no key of '{id}' changes anything"));
    }
    if kind == LIGHT && run.ch.keys().any(|k| ["by", "turn", "scale", "color", "fade", "glow"].contains(&k.as_str())) {
        wrong.push("the light takes its changes in 'light', such as { \"time\": 4, \"light\": { \"clock\": 18 } }".into());
    }
    run.len = before.max(0.0);
    if wrong.is_empty() { Ok(run) } else { Err(wrong) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::tests::project, live::tests::cake, sets};

    fn track(v: Value) -> Track {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn keys_become_channels() {
        let mut p = project();
        p.scenes[0].objects.push(cake());
        let set = sets::build("classroom").unwrap();
        let go = |v: Value| compile(&p, &p.scenes[0], &set, &track(v));
        let r = go(json!({ "id": "object:cake", "repeat": "loop", "keys": [{ "time": 1, "by": [0, 3, 0], "ease": "bounce" }, { "time": 2, "scale": 2, "color": [1, 2, 3] }] })).unwrap();
        assert_eq!((r.m.as_str(), r.len, r.o.unwrap()[0]), ("prop:s1:cake", 2.0, -18.0));
        assert_eq!(r.ch["by"], [json!([0.0, "linear", [0, 0, 0]]), json!([1.0, "bounce", [0.0, 3.0, 0.0]])]);
        assert_eq!(r.ch["scale"][1][2], json!([2.0, 2.0, 2.0]));
        assert_eq!(r.ch["color"][0][2], json!(false));
        let r = go(json!({ "id": "light", "keys": [{ "time": 0, "light": { "clock": 6 } }, { "time": 5, "light": { "clock": 12 } }] })).unwrap();
        assert_eq!(r.ch["clock"][1], json!([5.0, "smooth", ["Lighting", "ClockTime", 12.0]]));
        assert_eq!(go(json!({ "id": "object:cake#1", "keys": [{ "time": 0, "glow": 3 }] })).unwrap().k, "Parts/1");
        assert!(go(json!({ "id": "set:Parts/0", "keys": [{ "time": 0, "transparency": 1 }] })).is_ok());
        for (bad, why) in [
            (json!({ "id": "object:pie", "keys": [{ "time": 0, "glow": 3 }] }), "object:cake"),
            (json!({ "id": "object:cake#7", "keys": [{ "time": 0, "glow": 3 }] }), "0 to 1"),
            (json!({ "id": "character:leo", "keys": [{ "time": 0, "scale": [1, 2, 1] }] }), "as a whole"),
            (json!({ "id": "light", "keys": [{ "time": 0, "by": [1, 2, 1] }] }), "in 'light'"),
            (json!({ "id": "object:cake", "keys": [{ "time": 1, "glow": 3 }, { "time": 1, "glow": 1 }] }), "go up"),
        ] {
            let e = go(bad).unwrap_err().join("; ");
            assert!(e.contains(why), "{e}");
        }
    }
}
