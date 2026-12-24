//! A film that is changed while it plays. The place in the engine starts
//! empty (`place::workshop`); `Show` remembers what it has been told and
//! sends only what is different: a part that moved, a character with a new
//! shirt, a scene that was rewritten. `reel_server.luau` and
//! `reel_client.luau` carry it out.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use serde_json::{json, Value};

use crate::{
    compile::{self, Compiled},
    library::Library,
    model::*,
    place::{self, APART},
    sets::{self, Piece},
    track,
};

/// What the film in the engine shows.
#[derive(Default)]
pub struct Show {
    /// Files built into the place; other ones need a new place.
    base: Option<String>,
    origins: BTreeMap<String, f32>,
    parts: HashMap<(String, String), Value>,
    props: BTreeMap<String, Value>,
    cast: BTreeMap<String, Value>,
    scenes: Vec<Value>,
    clips: String,
    title: String,
    stuff: Vec<Value>,
    n: u64,
}

/// Messages for the two scripts, each a JSON text.
pub struct Update {
    /// `shared.ReelBuild` on the server; empty when nothing was built.
    pub build: String,
    /// `shared.ReelApply` on the client.
    pub apply: String,
    /// The film's `ReelVersion` once it shows this.
    pub n: u64,
}

/// The project as it can be shown now: half-written scenes are left out by
/// the compiler, and before the first scene the cast lines up.
pub fn compiled(project: &Project, lib: &Library) -> (Option<Project>, Compiled) {
    if project.scenes.is_empty() && !project.characters.is_empty() {
        let p = compile::lineup(project);
        let c = compile::compile(&p, lib);
        return (Some(p), c);
    }
    (None, compile::compile(project, lib))
}

/// Short enough to send by the thousand.
fn r(v: f32) -> f64 {
    (v as f64 * 1e4).round() / 1e4
}

pub(crate) fn spec(p: &Piece, x: f32) -> Value {
    let t = p.turn;
    let mut v = json!({
        "n": p.name, "c": [r(p.c[0] + x), r(p.c[1]), r(p.c[2])], "s": p.s.map(r), "col": p.color,
        "mat": sets::material_name(p.material), "sh": p.shape(), "t": p.transparency, "sd": p.shadow && p.transparency == 0.0
    });
    if t != sets::yawed(0.0) {
        v["r"] = json!([t.x.x, t.x.y, t.x.z, t.y.x, t.y.y, t.y.z, t.z.x, t.z.y, t.z.z].map(r));
    }
    if p.squeezed() {
        v["f"] = json!(true);
    }
    if !p.texture.is_empty() {
        v["v"] = json!(p.texture);
    }
    if let Some((range, bright, color)) = p.light {
        v["l"] = json!([range, bright, color]);
    }
    if let Some(s) = &p.sign {
        v["w"] = json!([s.text, s.ink, s.back]);
    }
    v
}

impl Show {
    /// The film was closed, or something else opened in its place.
    pub fn forget(&mut self) {
        *self = Show { n: self.n, ..Default::default() };
    }

    /// The files a place must hold for this project.
    fn needs(project: &Project) -> String {
        let clips: BTreeSet<_> = project.animations.iter().filter(|e| !e.file.is_empty()).map(|e| (e.id, &e.file)).collect();
        json!([project.models, clips]).to_string()
    }

    /// The place to open first, when the one that plays won't do.
    pub fn place(&mut self, project: &Project, dir: &Path) -> Result<Option<Vec<u8>>, String> {
        let needs = Self::needs(project);
        if self.base.as_ref() == Some(&needs) {
            return Ok(None);
        }
        self.forget();
        let bytes = place::workshop(project, dir)?;
        self.base = Some(needs);
        Ok(Some(bytes))
    }

    pub fn origin(&self, set: &str) -> f32 {
        self.origins.get(set).copied().unwrap_or(0.0)
    }

    /// What to send so the film shows `project`; None when it already does.
    pub fn update(&mut self, project: &Project, lib: &Library, c: &Compiled) -> Option<Update> {
        let mut parts: HashMap<(String, String), Value> = HashMap::new();
        let mut props: BTreeMap<String, Value> = BTreeMap::new();
        for r in &c.scenes {
            if !self.origins.contains_key(&r.set) {
                self.origins.insert(r.set.clone(), self.origins.len() as f32 * APART);
            }
        }
        for set in c.scenes.iter().map(|r| &r.set).collect::<BTreeSet<_>>() {
            let x = self.origins[set];
            match sets::of(project, set) {
                Some(s) => parts.extend(s.pieces.iter().map(|p| ((set.clone(), p.key()), spec(p, x)))),
                None => {
                    props.insert(set.clone(), json!({ "model": set, "at": [x, 0.0, 0.0], "yaw": 0.0 }));
                }
            }
        }
        for (s, r) in c.scenes.iter().filter_map(|r| Some((project.scene(&r.id)?, r))) {
            let x = self.origins[&r.set];
            for o in &s.objects {
                let model = track::object_name(&r.id, &o.id);
                parts.extend(sets::object(o).iter().map(|p| ((model.clone(), p.key()), spec(p, x))));
            }
            for (i, p) in s.props.iter().enumerate() {
                let mut v = json!({ "model": p.model, "at": [p.at[0] + x, p.at[1], p.at[2]], "yaw": p.yaw });
                if p.tilt != [0.0; 2] {
                    v["tilt"] = json!(p.tilt);
                }
                if p.size() != [1.0; 3] {
                    v["size"] = json!(p.size());
                }
                props.insert(track::prop_name(&r.id, i, p), v);
            }
        }
        let cast: BTreeMap<String, Value> = place::cast(project).into_iter().map(|v| (v["id"].as_str().unwrap_or("").to_string(), v)).collect();

        let mut build = json!({});
        let mut put = |k: &str, v: Vec<Value>| {
            if !v.is_empty() {
                build[k] = v.into();
            }
        };
        let models = |m: &HashMap<(String, String), Value>| m.keys().map(|k| k.0.clone()).collect::<BTreeSet<_>>();
        let left = models(&parts);
        put("clear", models(&self.parts).into_iter().filter(|m| !left.contains(m)).chain(self.props.keys().filter(|k| !props.contains_key(*k)).cloned()).map(Value::from).collect());
        put("gone", self.parts.keys().filter(|k| left.contains(&k.0) && !parts.contains_key(*k)).map(|k| json!([k.0, k.1])).collect());
        let mut fresh: Vec<_> = parts.iter().filter(|(k, v)| self.parts.get(*k) != Some(*v)).collect();
        fresh.sort_by(|a, b| a.0.cmp(b.0));
        put("parts", fresh.into_iter().map(|(k, v)| json!([k.0, k.1, v])).collect());
        put("props", props.iter().filter(|(k, v)| self.props.get(*k) != Some(*v)).map(|(k, v)| json!([k, v])).collect());
        put("drop", self.cast.keys().filter(|k| !cast.contains_key(*k)).map(|k| json!(k)).collect());
        put("cast", cast.iter().filter(|(k, v)| self.cast.get(*k) != Some(*v)).map(|(_, v)| v.clone()).collect());
        let built = build.as_object().is_some_and(|b| !b.is_empty());

        let find = |id: u64| project.animation(id).or_else(|| lib.get(id));
        let clips = place::clip_table(c.clips.iter().copied(), find);
        let scenes: Vec<Value> = c.scenes.iter().map(|r| place::scene_json(project, r, self.origins[&r.set])).collect();
        let stuff = place::stuff(project);
        if !built && clips == self.clips && scenes == self.scenes && project.title == self.title && stuff == self.stuff && self.n > 0 {
            return None;
        }
        self.n += 1;
        if built {
            build["n"] = json!(self.n);
        }
        let rebuilt = build["cast"].as_array().into_iter().flatten().map(|c| &c["id"]).collect::<Vec<_>>();
        // A scene that only moved along the timeline keeps its sounds.
        let bare = |v: &Value| {
            let mut v = v.clone();
            v.as_object_mut().map(|o| o.remove("t0"));
            v
        };
        let list: Vec<Value> = scenes
            .iter()
            .map(|s| match self.scenes.iter().find(|o| o["id"] == s["id"]) {
                Some(o) if bare(o) == bare(s) => json!({ "same": s["id"], "t0": s["t0"] }),
                _ => s.clone(),
            })
            .collect();
        let news = if stuff == self.stuff { json!([]) } else { json!(stuff) };
        let apply = json!({ "n": self.n, "rebuilt": rebuilt, "stuff": news, "title": project.title, "clips": serde_json::from_str::<Value>(&clips).unwrap(), "scenes": list }).to_string();
        (self.parts, self.props, self.cast, self.scenes, self.clips, self.title, self.stuff) = (parts, props, cast, scenes, clips, project.title.clone(), stuff);
        Some(Update { build: if built { build.to_string() } else { String::new() }, apply, n: self.n })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{compile::tests::project, library::tests::library};

    pub fn cake() -> Object {
        serde_json::from_value(json!({
            "id": "cake", "name": "Birthday cake", "at": [-18.0, 0.0, 15.0],
            "parts": [
                { "shape": "cylinder", "at": [0, 0.5, 0], "size": [3, 1, 3], "color": [240, 200, 210], "material": "SmoothPlastic" },
                { "shape": "ball", "at": [0, 1.4, 0], "size": [0.4, 0.4, 0.4], "color": [255, 200, 80], "material": "Neon", "light": 8 }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn only_changes_are_sent() {
        let (lib, mut p) = (library(), project());
        let mut show = Show::default();
        let mut send = |p: &Project| {
            let (own, c) = compiled(p, &lib);
            let u = show.update(own.as_ref().unwrap_or(p), &lib, &c)?;
            let read = |t: &str| serde_json::from_str::<Value>(if t.is_empty() { "null" } else { t }).unwrap();
            Some((read(&u.build), read(&u.apply)))
        };
        let (build, apply) = send(&p).unwrap();
        assert!(build["parts"].as_array().unwrap().len() > 100, "the whole classroom");
        assert_eq!(build["cast"].as_array().unwrap().len(), 3);
        assert!(apply["scenes"][0]["actors"].is_array());
        assert!(send(&p).is_none(), "nothing changed");

        p.scenes[0].objects.push(cake());
        let (build, _) = send(&p).unwrap();
        assert_eq!(build["parts"].as_array().unwrap().len(), 2);
        assert_eq!(build["parts"][0][0], "prop:s1:cake");
        assert!(build.get("cast").is_none());

        p.scenes[0].objects[0].at[0] = -16.0;
        p.scenes[0].objects[0].parts.pop();
        let (build, apply) = send(&p).unwrap();
        assert_eq!((build["parts"].as_array().unwrap().len(), build["gone"].as_array().unwrap().len()), (1, 1));
        assert_eq!(apply["scenes"][0]["same"], "s1", "nobody's way changed");

        // taken away, and one part of the set painted
        p.scenes[0].objects.clear();
        p.set_edits.entry("classroom".into()).or_default().insert("Parts/0".into(), PartEdit { color: Some([9, 9, 9]), ..Default::default() });
        let (build, _) = send(&p).unwrap();
        assert_eq!(build["clear"], json!(["prop:s1:cake"]));
        assert_eq!(build["parts"][0][2]["col"], json!([9, 9, 9]));

        // before there are scenes, the cast lines up
        p.scenes.clear();
        let (_, apply) = send(&p).unwrap();
        assert_eq!(apply["scenes"][0]["id"], compile::LINEUP);
        assert_eq!(apply["scenes"][0]["actors"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_new_place_is_only_opened_for_new_files() {
        let mut show = Show::default();
        let mut p = project();
        let dir = std::env::temp_dir();
        assert!(show.place(&p, &dir).unwrap().is_some());
        p.scenes[0].objects.push(cake());
        assert!(show.place(&p, &dir).unwrap().is_none());
        show.forget();
        assert!(show.place(&p, &dir).unwrap().is_some());
    }
}
