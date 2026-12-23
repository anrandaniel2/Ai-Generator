//! What NIM (or any MCP client) may do to a film. Each tool belongs to a
//! permission group, takes checked arguments, and answers mistakes with what
//! would have been right.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    clip,
    compile,
    library::{Access, AnimationEntry, Library, Query, CATEGORIES},
    model::*,
    net::{Assets, Http},
    roblox, sets, validate, view,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Look at the project, sets and library.
    Read,
    /// Change the project.
    Edit,
    /// Search and download from Roblox.
    Network,
    /// Render frames in the engine.
    Preview,
    /// Run Luau in the running film.
    Luau,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Allow,
    Ask,
    Deny,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Permissions(pub BTreeMap<Group, Permission>);

impl Default for Permissions {
    fn default() -> Self {
        use Group::*;
        Permissions(BTreeMap::from([
            (Read, Permission::Allow),
            (Edit, Permission::Allow),
            (Network, Permission::Allow),
            (Preview, Permission::Allow),
            (Luau, Permission::Ask),
        ]))
    }
}

impl Permissions {
    pub fn of(&self, g: Group) -> Permission {
        self.0.get(&g).copied().unwrap_or(Permission::Deny)
    }
}

/// The running film in Rustudio's engine.
pub trait Engine: Send + Sync {
    /// Makes the running film show this project; returns once it does.
    fn show(&self, project: &Project, lib: &Library, dir: &Path) -> Result<(), String>;
    /// Runs a chunk on the client and returns its result as JSON.
    fn luau(&self, code: &str) -> Result<Value, String>;
    /// The film's picture at a time, as a PNG, and what a chunk run right
    /// then returns.
    fn capture(&self, time: f32, size: [u32; 2], probe: &str) -> Result<(Vec<u8>, Value), String>;
}

/// The film that everybody works on: runs a function on it.
pub type Shared = Arc<dyn Fn(&mut dyn FnMut(&mut Project)) + Send + Sync>;
/// Asks the user about a tool; the first argument is who wants it.
pub type Approve = Arc<dyn Fn(u32, &str, &Value) -> bool + Send + Sync>;

pub struct Studio {
    pub project: Project,
    pub library: Library,
    /// The project folder: imported files live here.
    pub dir: PathBuf,
    pub permissions: Permissions,
    pub http: Arc<dyn Http>,
    pub assets: Arc<dyn Assets>,
    pub engine: Option<Arc<dyn Engine>>,
    /// Asks the user about a tool under `Permission::Ask`.
    pub approve: Option<Approve>,
    /// Set when others change the film too: `project` is then a working copy
    /// that is brought together with theirs around every tool.
    pub shared: Option<Shared>,
    /// The project as last brought together.
    base: Project,
    /// Whose studio this is: 0 is the director, helpers count up.
    pub agent: u32,
    pub finished: bool,
}

pub struct Tool {
    pub name: &'static str,
    pub group: Group,
    pub about: &'static str,
    schema: fn() -> Value,
}

pub struct Outcome {
    pub value: Value,
    pub png: Option<Vec<u8>>,
}

impl From<Value> for Outcome {
    fn from(value: Value) -> Self {
        Outcome { value, png: None }
    }
}

fn object(required: &[&str], props: Value) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

fn spot() -> Value {
    json!({ "description": "A mark's name, or [x, z] in studs", "anyOf": [{ "type": "string" }, { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }] })
}
fn facing() -> Value {
    json!({ "description": "Who or which mark to face, or a yaw in degrees (0 is -Z, 90 is -X, 180 is +Z)", "anyOf": [{ "type": "string" }, { "type": "number" }] })
}
fn seconds(about: &str) -> Value {
    json!({ "type": "number", "minimum": 0, "description": about })
}

fn move_props() -> Value {
    json!({
        "character": { "type": "string" }, "start": seconds("Seconds into the scene"),
        "duration": seconds("0 walks at the pace of the chosen animation"),
        "to": spot(), "facing": facing()
    })
}
fn clip_props() -> Value {
    json!({
        "character": { "type": "string" }, "animation_id": { "type": "integer", "description": "An id from search_animations" },
        "start": seconds("Seconds into the scene"), "duration": seconds("0 plays it once through"),
        "speed": { "type": "number", "minimum": 0.1, "maximum": 4 }, "loop": { "type": "boolean" },
        "layer": { "type": "string", "enum": ["full", "upper"], "description": "upper leaves the legs to a walk or a seat" }
    })
}
fn shot_props() -> Value {
    json!({
        "start": seconds("Seconds into the scene"), "duration": seconds("Length"),
        "kind": { "type": "string", "enum": ["static", "push_in", "pull_out", "pan", "orbit", "follow", "crane_up", "crane_down", "track", "over_shoulder"] },
        "subject": { "type": "string", "description": "A character id or a mark" },
        "subject2": { "type": "string", "description": "Second person: a two-shot, the end of a pan, or whose shoulder to look over" },
        "size": { "type": "string", "enum": ["extreme_close", "close", "medium", "full", "wide", "establishing"] },
        "angle": { "type": "number", "description": "Degrees around the subject from straight in front; 180 is behind" },
        "height": { "type": "number", "description": "Studs above eye level" },
        "fov": { "type": "number", "minimum": 15, "maximum": 100 }, "handheld": { "type": "boolean" }
    })
}
fn line_props() -> Value {
    json!({ "character": { "type": "string", "description": "Empty for narration" }, "start": seconds("Seconds into the scene"), "duration": seconds("On screen"), "text": { "type": "string" } })
}
fn cue_props() -> Value {
    json!({ "sound": { "type": "string", "description": "A name from list_sounds" }, "start": seconds("Seconds into the scene"), "duration": seconds("0 plays to its end"), "volume": { "type": "number", "minimum": 0, "maximum": 2 }, "looped": { "type": "boolean" } })
}
fn effect_props() -> Value {
    json!({ "kind": { "type": "string", "enum": compile::EFFECTS }, "start": seconds("Seconds into the scene"), "duration": seconds("Length"), "at": spot(), "strength": { "type": "number", "minimum": 0, "maximum": 3 } })
}
fn xyz(about: &str) -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": about })
}
fn color() -> Value {
    json!({ "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "minItems": 3, "maxItems": 3, "description": "RGB" })
}
fn material() -> Value {
    json!({ "type": "string", "enum": sets::MATERIALS.iter().map(|m| m.0).collect::<Vec<_>>() })
}
fn brick_props() -> Value {
    json!({
        "name": { "type": "string" },
        "shape": { "type": "string", "enum": ["block", "ball", "cylinder", "wedge"], "description": "A cylinder stands upright, a wedge slopes up towards +Z" },
        "at": xyz("Centre [x, y, z] from the object's origin; y 0 is the floor"),
        "size": xyz("[width, height, depth] in studs; a person is 5 tall"),
        "turn": xyz("Degrees around x, y and z"),
        "color": color(), "material": material(),
        "transparency": { "type": "number", "minimum": 0, "maximum": 1 },
        "light": { "type": "number", "minimum": 0, "maximum": 60, "description": "How far it shines, in studs" },
        "text": { "type": "string", "description": "Writing on its front (-Z) face" }
    })
}
fn list(required: &[&str], props: Value) -> Value {
    json!({ "type": "array", "items": object(required, props) })
}

/// A scene id next to an event's own fields.
fn in_scene(required: &[&str], mut props: Value) -> Value {
    props["scene"] = json!({ "type": "string", "description": "The scene's id" });
    let mut req = vec!["scene"];
    req.extend(required);
    object(&req, props)
}

pub const TOOLS: &[Tool] = &[
    Tool { name: "list_environments", group: Group::Read, about: "The sets, with the named marks people can stand and sit at.", schema: || object(&[], json!({})) },
    Tool { name: "list_sounds", group: Group::Read, about: "Music, ambience and sound effects that can be used by name.", schema: || object(&[], json!({})) },
    Tool { name: "list_wardrobe", group: Group::Read, about: "Clothes, hair, hats and faces (real catalog items) for create_character.", schema: || object(&[], json!({})) },
    Tool { name: "inspect_scene", group: Group::Read, about: "The project so far: characters, and one scene or an outline of all.", schema: || object(&[], json!({ "scene": { "type": "string" } })) },
    Tool {
        name: "search_animations",
        group: Group::Read,
        about: "Search the library of real Roblox animations by meaning, name, id, creator, category or rig. Returns ids to use, with length and loop.",
        schema: || {
            let cats: Vec<&str> = CATEGORIES.iter().map(|c| c.0).collect();
            object(&["query"], json!({
                "query": { "type": "string", "description": "What the character does or feels, e.g. 'laughing', 'sad walk', 'waving'" },
                "rig": { "type": "string", "enum": ["R15", "R6"] },
                "category": { "type": "string", "enum": cats }, "creator": { "type": "string" },
                "max_duration": { "type": "number" }, "include_sign_in": { "type": "boolean", "description": "Also list animations Roblox won't let this app read" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 30 }
            }))
        },
    },
    Tool { name: "find_animations_online", group: Group::Network, about: "Search Roblox itself when the library has nothing fitting; adds what it finds to the library.", schema: || object(&["query"], json!({ "query": { "type": "string", "description": "Keyword or animation id" } })) },
    Tool { name: "search_assets", group: Group::Network, about: "Search free Roblox models to dress a set with. Some need a sign-in to import.", schema: || object(&["query"], json!({ "query": { "type": "string" } })) },
    Tool { name: "import_model", group: Group::Network, about: "Bring a Roblox model into the project by asset id; place it with edit_place.", schema: || object(&["asset_id", "id"], json!({ "asset_id": { "type": "integer" }, "id": { "type": "string", "description": "A short name to refer to it by" } })) },
    Tool { name: "set_title", group: Group::Edit, about: "Name the film.", schema: || object(&["title"], json!({ "title": { "type": "string" } })) },
    Tool {
        name: "set_format",
        group: Group::Edit,
        about: "Choose the picture's shape, resolution and frame rate to suit the story.",
        schema: || object(&["aspect"], json!({
            "aspect": { "type": "string", "enum": ["16:9", "9:16", "1:1", "4:5", "4:3", "21:9"] },
            "resolution": { "type": "integer", "enum": [720, 1080, 1440, 2160], "description": "The shorter side in pixels" },
            "fps": { "type": "integer", "enum": [24, 30, 60] }
        })),
    },
    Tool {
        name: "create_character",
        group: Group::Edit,
        about: "Add or replace a character: either a real user's avatar (user_id), or an outfit from list_wardrobe ids.",
        schema: || object(&["id", "name"], json!({
            "id": { "type": "string", "description": "Short lower-case id" }, "name": { "type": "string" },
            "rig": { "type": "string", "enum": ["R15", "R6"], "description": "R15 has far more animations" },
            "user_id": { "type": "integer" }, "shirt": { "type": "integer" }, "pants": { "type": "integer" }, "face": { "type": "integer" },
            "hair": { "type": "integer" }, "hat": { "type": "integer" },
            "skin": { "type": "array", "items": { "type": "integer" }, "minItems": 3, "maxItems": 3, "description": "RGB" },
            "scale": { "type": "number", "minimum": 0.6, "maximum": 1.3, "description": "1 is a teenager or adult, 0.85 a child" }
        })),
    },
    Tool {
        name: "write_scene",
        group: Group::Edit,
        about: "Write a whole scene at once (replacing it if the id exists). Answers with problems to fix.",
        schema: || object(&["id", "environment", "duration", "cast", "cameras"], json!({
            "id": { "type": "string" }, "title": { "type": "string" },
            "environment": { "type": "string", "description": "From list_environments, or an imported place" },
            "duration": { "type": "number", "minimum": 1, "maximum": 180 },
            "clock": { "type": "number", "minimum": 0, "maximum": 24, "description": "Hour of the day" },
            "mood": { "type": "string", "enum": compile::MOODS },
            "cast": list(&["character", "at"], json!({ "character": { "type": "string" }, "at": spot(), "facing": facing(), "face": { "type": "integer", "description": "A face from list_wardrobe for this scene, when the feeling isn't their usual one" } })),
            "moves": list(&["character", "start"], move_props()),
            "animations": list(&["character", "animation_id", "start"], clip_props()),
            "cameras": list(&["start", "duration", "kind", "subject"], shot_props()),
            "dialogue": list(&["start", "duration", "text"], line_props()),
            "sounds": list(&["sound", "start"], cue_props()),
            "effects": list(&["kind", "start", "duration"], effect_props()),
            "transition": object(&[], json!({ "enter": { "type": "string", "enum": compile::TRANSITIONS }, "exit": { "type": "string", "enum": compile::TRANSITIONS }, "seconds": { "type": "number" } }))
        })),
    },
    Tool { name: "place_character", group: Group::Edit, about: "Put a character in a scene, or change where they start.", schema: || in_scene(&["character", "at"], json!({ "character": { "type": "string" }, "at": spot(), "facing": facing(), "face": { "type": "integer", "description": "A face from list_wardrobe for this scene, when the feeling isn't their usual one" } })) },
    Tool { name: "move_character", group: Group::Edit, about: "Walk or run to a spot (routes go around furniture), or turn in place when 'to' is left out.", schema: || in_scene(&["character", "start"], move_props()) },
    Tool { name: "apply_animation", group: Group::Edit, about: "Play an animation on a character.", schema: || in_scene(&["character", "animation_id", "start"], clip_props()) },
    Tool { name: "add_camera", group: Group::Edit, about: "Add a camera shot; it lasts until the next one.", schema: || in_scene(&["start", "duration", "kind", "subject"], shot_props()) },
    Tool { name: "add_line", group: Group::Edit, about: "Add a line of dialogue or narration.", schema: || in_scene(&["start", "duration", "text"], line_props()) },
    Tool { name: "add_sound", group: Group::Edit, about: "Add a sound.", schema: || in_scene(&["sound", "start"], cue_props()) },
    Tool { name: "add_effect", group: Group::Edit, about: "Add weather, particles, light or camera shake.", schema: || in_scene(&["kind", "start", "duration"], effect_props()) },
    Tool {
        name: "remove_event",
        group: Group::Edit,
        about: "Remove one entry of a scene by its list and index (as inspect_scene shows them), or a whole scene with list 'scene'.",
        schema: || in_scene(&["list"], json!({ "list": { "type": "string", "enum": ["cast", "moves", "animations", "cameras", "dialogue", "sounds", "effects", "props", "objects", "scene"] }, "index": { "type": "integer", "minimum": 0 } })),
    },
    Tool { name: "edit_place", group: Group::Edit, about: "Put an imported model on a scene's set.", schema: || in_scene(&["model", "at"], json!({ "model": { "type": "string" }, "at": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "[x, y, z] in studs" }, "yaw": { "type": "number" } })) },
    Tool {
        name: "build_object",
        group: Group::Edit,
        about: "Build something the set doesn't have out of parts (a cake, a car, a throne), or replace one with the same id.",
        schema: || in_scene(&["id", "at", "parts"], json!({
            "id": { "type": "string", "description": "Short id: letters, digits and _" }, "name": { "type": "string" },
            "at": xyz("Where its origin stands, [x, y, z] in studs; y 0 is the floor"),
            "yaw": { "type": "number" }, "scale": { "type": "number" },
            "solid": { "type": "boolean", "description": "People walk around it (the default)" },
            "parts": list(&["at", "size"], brick_props())
        })),
    },
    Tool {
        name: "edit_object",
        group: Group::Edit,
        about: "Move, turn, resize, rename or remove an object built in a scene, without building it again.",
        schema: || in_scene(&["id"], json!({
            "id": { "type": "string" }, "at": xyz("Its new place"), "yaw": { "type": "number" }, "scale": { "type": "number" },
            "color": color(), "material": material(), "name": { "type": "string" }, "remove": { "type": "boolean" }
        })),
    },
    Tool { name: "inspect_set", group: Group::Read, about: "The parts a built-in set is made of, by key, with place, size and colour.", schema: || object(&["environment"], json!({ "environment": { "type": "string" } })) },
    Tool {
        name: "edit_set_part",
        group: Group::Edit,
        about: "Change one part of a built-in set, in every scene that plays there. Keys come from inspect_set.",
        schema: || object(&["environment", "part"], json!({
            "environment": { "type": "string" }, "part": { "type": "string", "description": "Such as Parts/12" },
            "at": xyz("Its new centre"), "yaw": { "type": "number", "description": "Degrees turned from how the set has it" }, "scale": { "type": "number", "minimum": 0.05, "maximum": 20 },
            "color": color(), "material": material(), "text": { "type": "string", "description": "For parts with writing" },
            "hidden": { "type": "boolean" }, "reset": { "type": "boolean", "description": "Back to how the set has it" }
        })),
    },
    Tool { name: "check", group: Group::Read, about: "Everything that would stop the film from playing, and what could be better.", schema: || object(&[], json!({})) },
    Tool { name: "capture_preview", group: Group::Preview, about: "Render the film at a moment and report who is in frame.", schema: || in_scene(&["time"], json!({ "time": seconds("Seconds into the scene") })) },
    Tool { name: "run_luau", group: Group::Luau, about: "Run Luau in the playing film (client side) and get its return value.", schema: || object(&["code"], json!({ "code": { "type": "string" } })) },
    Tool { name: "finish", group: Group::Edit, about: "Hand the film over. Refused while check finds problems.", schema: || object(&[], json!({})) },
];

impl Tool {
    pub fn schema(&self) -> Value {
        (self.schema)()
    }
}

/// The tools a set of permissions leaves, for a model to be told about.
pub fn offered(p: &Permissions) -> impl Iterator<Item = &'static Tool> + '_ {
    TOOLS.iter().filter(|t| p.of(t.group) != Permission::Deny)
}

fn parse<T: DeserializeOwned>(v: &Value) -> Result<T, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("arguments: {e}"))
}

fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str().ok_or_else(|| format!("arguments: '{k}' is missing"))
}

/// Refuses fields a tool doesn't have, and missing ones, so a slip is
/// reported instead of silently dropped.
fn check_args(tool: &Tool, args: &Value) -> Result<(), String> {
    let s = tool.schema();
    let Some(a) = args.as_object() else { return Err("arguments must be an object".into()) };
    let props = s["properties"].as_object().unwrap();
    if let Some(k) = a.keys().find(|k| !props.contains_key(*k)) {
        return Err(format!("'{k}' is not an argument of {}; it takes {}", tool.name, props.keys().cloned().collect::<Vec<_>>().join(", ")));
    }
    for r in s["required"].as_array().unwrap() {
        if !a.contains_key(r.as_str().unwrap()) {
            return Err(format!("{} needs '{}'", tool.name, r.as_str().unwrap()));
        }
    }
    Ok(())
}

/// Luau that reaches outside the film is refused whatever the permission.
pub fn check_luau(code: &str) -> Result<(), String> {
    if code.len() > 8000 {
        return Err("the script is too long (8000 characters at most)".into());
    }
    for word in ["HttpService", "TeleportService", "MarketplaceService", "DataStoreService", "MessagingService", "InsertService", "loadstring", "getfenv", "setfenv", "RequestAsync", "GetAsync", "PostAsync", "Kick"] {
        if code.contains(word) {
            return Err(format!("scripts may not use {word}: they can change the film, not reach outside it"));
        }
    }
    Ok(())
}

pub fn brief(e: &AnimationEntry) -> Value {
    json!({
        "id": e.id, "name": e.name, "creator": e.creator, "categories": e.categories,
        "rigs": e.info.rigs, "seconds": (e.info.duration * 100.0).round() / 100.0, "loop": e.info.looped,
        "usable": e.access == Access::Available
    })
}

/// Copies the metadata of every animation used into the project.
pub fn adopt_animations(project: &mut Project, library: &Library) {
    let ids: Vec<u64> = project.scenes.iter().flat_map(|s| s.animations.iter().map(|a| a.animation_id)).collect();
    for id in ids {
        if project.animation(id).is_none() {
            project.animations.extend(library.get(id).cloned());
        }
    }
}

impl Studio {
    pub fn new(project: Project, library: Library, dir: PathBuf, http: Arc<dyn Http>, assets: Arc<dyn Assets>) -> Self {
        Studio { base: project.clone(), project, library, dir, permissions: Default::default(), http, assets, engine: None, approve: None, shared: None, agent: 0, finished: false }
    }

    /// Another pair of hands on the same shared film.
    pub fn fork(&self, agent: u32) -> Studio {
        Studio {
            project: self.project.clone(),
            library: self.library.clone(),
            dir: self.dir.clone(),
            permissions: self.permissions.clone(),
            http: self.http.clone(),
            assets: self.assets.clone(),
            engine: self.engine.clone(),
            approve: self.approve.clone(),
            shared: self.shared.clone(),
            base: self.base.clone(),
            agent,
            finished: false,
        }
    }

    /// Brings this copy together with what everybody else did.
    pub fn sync(&mut self) {
        let Some(shared) = self.shared.clone() else { return };
        let (base, mine) = (&mut self.base, &mut self.project);
        shared(&mut |theirs| {
            if theirs != base {
                *theirs = view::merged(base, mine, theirs);
            } else if mine != base {
                *theirs = mine.clone();
            } else {
                return;
            }
            *mine = theirs.clone();
            *base = theirs.clone();
        });
    }

    /// Runs a tool, permission first.
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Outcome, String> {
        let tool = TOOLS
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| format!("no tool called '{name}'; there is: {}", TOOLS.iter().map(|t| t.name).collect::<Vec<_>>().join(", ")))?;
        check_args(tool, args)?;
        if self.agent != 0 && ["finish", "set_title", "set_format"].contains(&name) {
            return Err(format!("{name} is for the director, not for a helper"));
        }
        if tool.group == Group::Luau {
            check_luau(string(args, "code")?)?;
        }
        match self.permissions.of(tool.group) {
            Permission::Allow => {}
            Permission::Deny => return Err(format!("the user has turned {name} off")),
            Permission::Ask => {
                if !self.approve.as_ref().is_some_and(|ask| ask(self.agent, name, args)) {
                    return Err(format!("the user didn't allow {name}"));
                }
            }
        }
        self.sync();
        let r = self.run(name, args);
        self.sync();
        r
    }

    fn scene_mut(&mut self, args: &Value) -> Result<&mut Scene, String> {
        let id = string(args, "scene")?.to_string();
        let known = self.project.scenes.iter().map(|s| s.id.clone()).collect::<Vec<_>>().join(", ");
        self.project.scene_mut(&id).ok_or_else(|| format!("no scene '{id}'; there is: {known}"))
    }

    /// Adds an event, and takes it out again if it breaks the scene.
    fn add<T: DeserializeOwned>(&mut self, args: &Value, list: fn(&mut Scene) -> &mut Vec<T>) -> Result<Outcome, String> {
        let mut fields = args.clone();
        fields.as_object_mut().unwrap().remove("scene");
        let item: T = parse(&fields)?;
        let id = string(args, "scene")?.to_string();
        let before = self.problems_of(&id);
        list(self.scene_mut(args)?).push(item);
        self.adopt_animations();
        let new: Vec<String> = self.problems_of(&id).into_iter().filter(|p| !before.contains(p)).collect();
        if new.is_empty() {
            Ok(json!({ "ok": true, "index": list(self.scene_mut(args)?).len() - 1 }).into())
        } else {
            list(self.scene_mut(args)?).pop();
            Err(new.join("\n"))
        }
    }

    fn problems_of(&self, scene: &str) -> Vec<String> {
        let mut out = compile::Compiled::default();
        if let Some(s) = self.project.scene(scene) {
            compile::scene(&self.project, &self.library, s, 0.0, &mut out);
        }
        out.problems
    }

    /// Copies the metadata of every animation used into the project.
    pub fn adopt_animations(&mut self) {
        adopt_animations(&mut self.project, &self.library);
    }

    /// Makes a change, and takes it back if it breaks a scene.
    fn attempt(&mut self, change: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
        let before = self.project.clone();
        let old = compile::compile(&before, &self.library).problems;
        let r = change(&mut self.project).and_then(|_| {
            let new: Vec<String> = compile::compile(&self.project, &self.library).problems.into_iter().filter(|p| !old.contains(p)).collect();
            if new.is_empty() { Ok(()) } else { Err(new.join("\n")) }
        });
        if r.is_err() {
            self.project = before;
        }
        r
    }

    /// The film in the engine, as it is now.
    fn opened(&mut self) -> Result<Arc<dyn Engine>, String> {
        let engine = self.engine.clone().ok_or("no engine is running here, so nothing can be shown")?;
        engine.show(&self.project, &self.library, &self.dir)?;
        Ok(engine)
    }

    fn run(&mut self, name: &str, args: &Value) -> Result<Outcome, String> {
        Ok(match name {
            "list_environments" => {
                let list: Vec<Value> = sets::IDS
                    .iter()
                    .filter_map(|id| sets::build(id))
                    .map(|s| {
                        let marks: serde_json::Map<String, Value> = s
                            .marks
                            .iter()
                            .map(|m| (m.name.clone(), json!(format!("[{}, {}] {}{}", m.at[0], m.at[1], if m.seat.is_some() { "seat: " } else { "" }, m.note))))
                            .collect();
                        json!({ "id": s.id, "about": s.about, "outdoors": s.outdoors, "usual_hour": s.clock, "marks": marks })
                    })
                    .chain(self.project.models.iter().filter(|m| m.environment).map(|m| json!({ "id": m.id, "about": format!("imported place '{}': use coordinates", m.name) })))
                    .collect();
                json!(list).into()
            }
            "list_sounds" => json!(self.library.sounds.iter().map(|s| json!({ "sound": s.key, "kind": s.kind, "title": s.name })).collect::<Vec<_>>()).into(),
            "list_wardrobe" => json!(self.library.wardrobe).into(),
            "inspect_scene" => match args["scene"].as_str() {
                Some(id) => json!(self.project.scene(id).ok_or_else(|| format!("no scene '{id}'"))?).into(),
                None => json!({
                    "title": self.project.title,
                    "format": self.project.frame,
                    "characters": self.project.characters,
                    "models": self.project.models,
                    "scenes": self.project.scenes.iter().map(|s| json!({ "id": s.id, "title": s.title, "environment": s.environment, "duration": s.duration, "cast": s.cast.iter().map(|c| &c.character).collect::<Vec<_>>() })).collect::<Vec<_>>()
                })
                .into(),
            },
            "search_animations" => {
                let q = Query {
                    text: string(args, "query")?.into(),
                    creator: args["creator"].as_str().unwrap_or("").into(),
                    category: args["category"].as_str().unwrap_or("").into(),
                    rig: if args["rig"].is_null() { None } else { Some(parse(&args["rig"])?) },
                    available: !args["include_sign_in"].as_bool().unwrap_or(false),
                    max_duration: args["max_duration"].as_f64().unwrap_or(0.0) as f32,
                    limit: args["limit"].as_u64().unwrap_or(10) as usize,
                    ..Default::default()
                };
                let found = self.library.search(&q);
                if found.is_empty() {
                    json!({ "results": [], "hint": "Try another word or a category, or find_animations_online" }).into()
                } else {
                    json!({ "results": found.into_iter().map(brief).collect::<Vec<_>>() }).into()
                }
            }
            "find_animations_online" => {
                let ids = roblox::discover(&*self.http, &*self.assets, &mut self.library, string(args, "query")?, 10)?;
                json!({ "results": ids.iter().filter_map(|i| self.library.get(*i)).map(brief).collect::<Vec<_>>() }).into()
            }
            "search_assets" => json!({ "models": roblox::search_models(&*self.http, string(args, "query")?, 12)? }).into(),
            "import_model" => {
                let asset = args["asset_id"].as_u64().ok_or("asset_id must be a whole number")?;
                let id = string(args, "id")?.to_string();
                let bytes = self.assets.fetch(asset)?;
                let name = roblox::details(&*self.http, asset).map(|d| d.name).unwrap_or_else(|_| id.clone());
                self.import(&id, &name, asset, &bytes)?;
                json!({ "ok": true, "model": id, "name": name }).into()
            }
            "set_title" => {
                self.project.title = string(args, "title")?.into();
                json!({ "ok": true }).into()
            }
            "set_format" => {
                let mut f = self.project.frame.clone();
                f.aspect = string(args, "aspect")?.into();
                if f.ratio().is_none() {
                    return Err(format!("'{}' is not a picture shape; use one like 16:9", f.aspect));
                }
                if let Some(r) = args["resolution"].as_u64() {
                    f.resolution = r.clamp(360, 2160) as u32;
                }
                if let Some(r) = args["fps"].as_u64() {
                    f.fps = r.clamp(12, 60) as u32;
                }
                let size = f.size();
                self.project.frame = f;
                json!({ "ok": true, "pixels": size, "fps": self.project.frame.fps }).into()
            }
            "create_character" => {
                let id = string(args, "id")?.to_string();
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err("a character id is letters, digits and _".into());
                }
                if sets::IDS.iter().filter_map(|s| sets::build(s)).any(|s| s.mark(&id).is_some()) {
                    return Err(format!("'{id}' is also the name of a mark; pick another id"));
                }
                let one = |k: &str| args[k].as_u64().unwrap_or(0);
                let some = |k: &str| args[k].as_u64().filter(|v| *v != 0).into_iter().collect::<Vec<_>>();
                let avatar = match args["user_id"].as_u64() {
                    Some(user_id) => Avatar::User { user_id },
                    None => Avatar::Outfit { shirt: one("shirt"), pants: one("pants"), face: one("face"), hair: some("hair"), hats: some("hat"), skin: if args["skin"].is_null() { [234, 184, 146] } else { parse(&args["skin"])? } },
                };
                let c = Character {
                    id: id.clone(),
                    name: string(args, "name")?.into(),
                    rig: if args["rig"].is_null() { Rig::R15 } else { parse(&args["rig"])? },
                    avatar,
                    scale: args["scale"].as_f64().unwrap_or(1.0).clamp(0.6, 1.3) as f32,
                };
                match self.project.characters.iter_mut().find(|o| o.id == id) {
                    Some(o) => *o = c,
                    None => self.project.characters.push(c),
                }
                json!({ "ok": true, "character": id }).into()
            }
            "write_scene" => {
                let mut s: Scene = parse(args)?;
                let id = s.id.clone();
                if id.is_empty() {
                    return Err("a scene needs an id".into());
                }
                match self.project.scenes.iter_mut().find(|o| o.id == id) {
                    Some(o) => {
                        // What stands in it was built with other tools.
                        (s.objects, s.props) = (std::mem::take(&mut o.objects), std::mem::take(&mut o.props));
                        *o = s
                    }
                    None => self.project.scenes.push(s),
                }
                self.adopt_animations();
                let mut c = compile::Compiled::default();
                compile::scene(&self.project, &self.library, self.project.scene(&id).unwrap(), 0.0, &mut c);
                json!({ "ok": c.problems.is_empty(), "scene": id, "problems": c.problems, "notes": c.notes }).into()
            }
            "place_character" => {
                let who = string(args, "character")?.to_string();
                let old = { let s = self.scene_mut(args)?; let i = s.cast.iter().position(|p| p.character == who); i.map(|i| (i, s.cast.remove(i))) };
                match self.add(args, |s| &mut s.cast) {
                    Err(e) => {
                        if let Some((i, p)) = old {
                            self.scene_mut(args)?.cast.insert(i, p);
                        }
                        return Err(e);
                    }
                    ok => ok?,
                }
            }
            "move_character" => self.add(args, |s| &mut s.moves)?,
            "apply_animation" => self.add(args, |s| &mut s.animations)?,
            "add_camera" => self.add(args, |s| &mut s.cameras)?,
            "add_line" => self.add(args, |s| &mut s.dialogue)?,
            "add_sound" => self.add(args, |s| &mut s.sounds)?,
            "add_effect" => self.add(args, |s| &mut s.effects)?,
            "edit_place" => self.add(args, |s| &mut s.props)?,
            "build_object" => {
                let mut fields = args.clone();
                fields.as_object_mut().unwrap().remove("scene");
                let o: Object = parse(&fields)?;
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
                let short = |v: [f32; 3]| v.map(|v| (v * 10.0).round() / 10.0);
                json!({ "ok": true, "object": id, "parts": n, "centre": short(c), "size": short(s) }).into()
            }
            "edit_object" => {
                let (scene, id) = (self.scene_mut(args)?.id.clone(), string(args, "id")?.to_string());
                let at: Option<[f32; 3]> = parse(&args["at"])?;
                let (yaw, scale) = (args["yaw"].as_f64(), args["scale"].as_f64());
                let look = view::Edit { color: parse(&args["color"])?, material: parse(&args["material"])?, name: parse(&args["name"])?, delete: args["remove"] == true, ..Default::default() };
                let lib = &self.library;
                let known = self.project.scene(&scene).unwrap().objects.iter().map(|o| o.id.clone()).collect::<Vec<_>>().join(", ");
                let mut p = self.project.clone();
                let o = p.scene_mut(&scene).unwrap().objects.iter_mut().find(|o| o.id == id).ok_or_else(|| format!("no object '{id}' in that scene; there is: {known}"))?;
                o.at = at.unwrap_or(o.at);
                o.yaw = yaw.map_or(o.yaw, |v| v as f32);
                o.scale = scale.map_or(o.scale, |v| v as f32);
                view::change(&mut p, lib, &scene, &format!("object:{id}"), 0.0, &look)?;
                self.attempt(|q| {
                    *q = p;
                    Ok(())
                })?;
                json!({ "ok": true }).into()
            }
            "inspect_set" => {
                let id = string(args, "environment")?;
                let s = sets::of(&self.project, id).ok_or_else(|| format!("no built-in set '{id}'; there is: {}", sets::IDS.join(", ")))?;
                let short = |v: [f32; 3]| v.map(|v| (v * 10.0).round() / 10.0);
                json!({
                    "walkable": s.bounds,
                    "columns": ["key", "name", "centre", "size", "color", "material", "text"],
                    "parts": s.pieces.iter().map(|p| {
                        let mut row = vec![json!(p.key()), json!(p.name), json!(short(p.c)), json!(short(p.s)), json!(p.color), json!(sets::material_name(p.material))];
                        row.extend(p.sign.as_ref().map(|s| json!(s.text)));
                        json!(row)
                    }).collect::<Vec<_>>()
                })
                .into()
            }
            "edit_set_part" => {
                let (id, key) = (string(args, "environment")?.to_string(), string(args, "part")?.to_string());
                let set = sets::build(&id).ok_or_else(|| format!("no built-in set '{id}'; there is: {}", sets::IDS.join(", ")))?;
                if !set.pieces.iter().any(|p| p.key() == key) {
                    return Err(format!("the {id} has no part '{key}'; inspect_set lists them"));
                }
                if let Some(m) = args["material"].as_str().filter(|m| sets::material(m).is_none()) {
                    return Err(format!("no material called '{m}'"));
                }
                let mut fields = args.clone();
                let f = fields.as_object_mut().unwrap();
                f.retain(|k, _| !["environment", "part", "reset"].contains(&k.as_str()));
                let change = json!(f);
                let reset = args["reset"] == true;
                self.attempt(|p| {
                    let edits = p.set_edits.entry(id.clone()).or_default();
                    if reset {
                        edits.remove(&key);
                    } else {
                        let mut e = json!(edits.get(&key).cloned().unwrap_or_default());
                        for (k, v) in change.as_object().unwrap() {
                            e[k] = v.clone();
                        }
                        edits.insert(key.clone(), parse(&e)?);
                    }
                    if edits.is_empty() {
                        p.set_edits.remove(&id);
                    }
                    Ok(())
                })?;
                json!({ "ok": true }).into()
            }
            "remove_event" => {
                let which = string(args, "list")?.to_string();
                if which == "scene" {
                    let id = self.scene_mut(args)?.id.clone();
                    self.project.scenes.retain(|s| s.id != id);
                    return Ok(json!({ "ok": true }).into());
                }
                let i = args["index"].as_u64().ok_or("which one? give its index")? as usize;
                let s = self.scene_mut(args)?;
                fn cut<T>(v: &mut Vec<T>, i: usize) -> Result<(), String> {
                    if i >= v.len() {
                        return Err(format!("that list has {} entries", v.len()));
                    }
                    v.remove(i);
                    Ok(())
                }
                match which.as_str() {
                    "cast" => cut(&mut s.cast, i)?,
                    "moves" => cut(&mut s.moves, i)?,
                    "animations" => cut(&mut s.animations, i)?,
                    "cameras" => cut(&mut s.cameras, i)?,
                    "dialogue" => cut(&mut s.dialogue, i)?,
                    "sounds" => cut(&mut s.sounds, i)?,
                    "effects" => cut(&mut s.effects, i)?,
                    "props" => cut(&mut s.props, i)?,
                    "objects" => cut(&mut s.objects, i)?,
                    other => return Err(format!("no list called '{other}'")),
                }
                json!({ "ok": true }).into()
            }
            "check" => json!(validate::check(&self.project, &self.library)).into(),
            "capture_preview" => {
                let id = string(args, "scene")?;
                let t = args["time"].as_f64().ok_or("time must be a number")? as f32;
                let s = self.project.scene(id).ok_or_else(|| format!("no scene '{id}'"))?;
                if t > s.duration {
                    return Err(format!("scene '{id}' is {}s long", s.duration));
                }
                let bad = self.problems_of(id);
                if !bad.is_empty() {
                    return Err(format!("fix these first:\n{}", bad.join("\n")));
                }
                let from: f32 = self.project.scenes.iter().take_while(|s| s.id != id).map(|s| s.duration).sum();
                let t = from + t;
                let size = self.project.frame.at(540);
                let engine = self.opened()?;
                let (png, seen) = engine.capture(t, size, IN_FRAME)?;
                Outcome { value: json!({ "film_time": t, "in_frame": seen }), png: Some(png) }
            }
            "run_luau" => json!({ "result": self.opened()?.luau(string(args, "code")?)? }).into(),
            "finish" => {
                let r = validate::check(&self.project, &self.library);
                if !r.problems.is_empty() {
                    return Err(format!("not yet:\n{}", r.problems.join("\n")));
                }
                self.finished = true;
                json!({ "ok": true, "notes": r.notes }).into()
            }
            _ => unreachable!(),
        })
    }

    /// Saves a model or place file into the project and lists it.
    pub fn import(&mut self, id: &str, name: &str, asset_id: u64, bytes: &[u8]) -> Result<&ImportedModel, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("a model id is letters, digits, _ and -".into());
        }
        let bytes = clip::gunzip(bytes);
        let dom = clip::read_dom(&bytes)?;
        let environment = dom.root().children().iter().any(|r| dom.get_by_ref(*r).is_some_and(|i| i.class == "Workspace"));
        let ext = if bytes.starts_with(b"<roblox!") { "rbxm" } else { "rbxmx" };
        let file = format!("models/{id}.{ext}");
        let path = self.dir.join(&file);
        std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, &bytes)).map_err(|e| format!("{}: {e}", path.display()))?;
        self.project.models.retain(|m| m.id != id);
        self.project.models.push(ImportedModel { id: id.into(), name: name.into(), file, asset_id, environment });
        Ok(self.project.models.last().unwrap())
    }
}

/// Which characters the camera sees, and where on the screen.
const IN_FRAME: &str = r#"
local cam, out = workspace.CurrentCamera, {}
for _, m in workspace.Actors:GetChildren() do
	local h = m:FindFirstChild("Head")
	if h then
		local p, on = cam:WorldToViewportPoint(h.Position)
		if on then
			local v = cam.ViewportSize
			table.insert(out, { character = m.Name, x = math.round(p.X / v.X * 100) / 100, y = math.round(p.Y / v.Y * 100) / 100, distance = math.round(p.Z) })
		end
	end
end
return out
"#;

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{compile::tests::project, library::tests::library, net::Response};

    pub struct Offline;
    impl Http for Offline {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("offline".into())
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
            Err("offline".into())
        }
    }
    impl Assets for Offline {
        fn fetch(&self, _: u64) -> Result<Arc<Vec<u8>>, String> {
            Err("offline".into())
        }
    }

    pub fn studio(p: Project) -> Studio {
        Studio::new(p, library(), std::env::temp_dir(), Arc::new(Offline), Arc::new(Offline))
    }

    #[test]
    fn every_schema_is_well_formed() {
        for t in TOOLS {
            let s = t.schema();
            let props = s["properties"].as_object().unwrap();
            for r in s["required"].as_array().unwrap() {
                assert!(props.contains_key(r.as_str().unwrap()), "{}: {r}", t.name);
            }
        }
    }

    #[test]
    fn a_bad_event_is_refused_and_not_kept() {
        let mut s = studio(project());
        let n = s.project.scenes[0].animations.len();
        let e = s.call("apply_animation", &json!({ "scene": "s1", "character": "sam", "animation_id": 10714350889u64, "start": 8 })).err().unwrap();
        assert!(e.contains("R6"), "{e}");
        assert_eq!(s.project.scenes[0].animations.len(), n);
        s.call("apply_animation", &json!({ "scene": "s1", "character": "leo", "animation_id": 10714392876u64, "start": 9 })).unwrap();
        assert!(s.project.animation(10714392876).is_some(), "its metadata goes into the project");
        assert!(s.call("move_character", &json!({ "scene": "s1", "character": "leo", "start": 9, "speed": 3 })).err().unwrap().contains("not an argument"));
        assert!(s.call("dance", &json!({})).is_err());
    }

    #[test]
    fn permissions_hold() {
        let mut s = studio(project());
        let code = json!({ "code": "return 1" });
        assert!(s.call("run_luau", &code).err().unwrap().contains("didn't allow"));
        s.approve = Some(Arc::new(|_, _, _| true));
        assert!(s.call("run_luau", &code).err().unwrap().contains("no engine"));
        assert!(s.call("run_luau", &json!({ "code": "game.HttpService:GetAsync('x')" })).err().unwrap().contains("HttpService"));
        s.permissions.0.insert(Group::Edit, Permission::Deny);
        assert!(s.call("set_title", &json!({ "title": "x" })).err().unwrap().contains("turned"));
        assert!(!offered(&s.permissions).any(|t| t.name == "write_scene"));
        s.permissions.0.remove(&Group::Read);
        assert!(s.call("check", &json!({})).is_err(), "a group that isn't listed is off");
    }

    #[test]
    fn things_are_built_and_changed() {
        let mut s = studio(project());
        let cake = json!({ "scene": "s1", "id": "cake", "at": [18, 0, 14], "parts": [{ "at": [0, 1, 0], "size": [3, 2, 3], "shape": "cylinder", "color": [240, 200, 210] }] });
        let r = s.call("build_object", &cake).unwrap().value;
        assert_eq!(r["size"], json!([3.0, 2.0, 3.0]));
        let mut bad = cake.clone();
        bad["parts"][0]["material"] = json!("Cheese");
        assert!(s.call("build_object", &bad).err().unwrap().contains("Cheese"));
        assert_eq!(s.project.scenes[0].objects[0].parts[0].material, "SmoothPlastic", "the bad one isn't kept");
        s.call("edit_object", &json!({ "scene": "s1", "id": "cake", "scale": 2, "color": [1, 2, 3] })).unwrap();
        let o = &s.project.scenes[0].objects[0];
        assert_eq!((o.scale, o.parts[0].color, o.at), (2.0, [1, 2, 3], [18.0, 0.0, 14.0]));
        // a scene written again keeps what stands in it
        let mut again = serde_json::to_value(&s.project.scenes[0]).unwrap();
        for k in ["props", "objects"] {
            again.as_object_mut().unwrap().remove(k);
        }
        s.call("write_scene", &again).unwrap();
        assert_eq!(s.project.scenes[0].objects.len(), 1);
        s.call("edit_object", &json!({ "scene": "s1", "id": "cake", "remove": true })).unwrap();
        assert!(s.project.scenes[0].objects.is_empty());

        let parts = s.call("inspect_set", &json!({ "environment": "classroom" })).unwrap().value;
        let key = parts["parts"][3][0].as_str().unwrap().to_string();
        s.call("edit_set_part", &json!({ "environment": "classroom", "part": key, "color": [9, 8, 7] })).unwrap();
        s.call("edit_set_part", &json!({ "environment": "classroom", "part": key, "scale": 0.5 })).unwrap();
        let e = &s.project.set_edits["classroom"][&key];
        assert_eq!((e.color, e.scale), (Some([9, 8, 7]), Some(0.5)));
        s.call("edit_set_part", &json!({ "environment": "classroom", "part": key, "reset": true })).unwrap();
        assert!(s.project.set_edits.is_empty());
        assert!(s.call("edit_set_part", &json!({ "environment": "classroom", "part": "Parts/9999" })).is_err());

        s.call("set_format", &json!({ "aspect": "9:16", "fps": 60 })).unwrap();
        assert_eq!((s.project.frame.size(), s.project.frame.fps), ([1080, 1920], 60));
        assert!(s.call("set_format", &json!({ "aspect": "round" })).is_err());
    }

    #[test]
    fn two_studios_work_on_one_film() {
        let film = Arc::new(std::sync::Mutex::new(project()));
        let shared = film.clone();
        let mut a = studio(project());
        a.shared = Some(Arc::new(move |f| f(&mut shared.lock().unwrap())));
        let mut b = a.fork(1);
        a.call("set_title", &json!({ "title": "Ours" })).unwrap();
        b.call("create_character", &json!({ "id": "zoe", "name": "Zoe" })).unwrap();
        // someone else moves a thing meanwhile
        film.lock().unwrap().scenes[0].duration = 20.0;
        a.call("add_line", &json!({ "scene": "s1", "start": 6, "duration": 2, "text": "Hi" })).unwrap();
        b.sync();
        let f = film.lock().unwrap();
        assert_eq!((f.title.as_str(), f.characters.len(), f.scenes[0].duration, f.scenes[0].dialogue.len()), ("Ours", 4, 20.0, 2));
        assert_eq!((&a.project.title, &b.project), (&f.title, &*f));
    }

    #[test]
    fn finish_waits_for_a_playable_film() {
        let mut s = studio(project());
        s.project.scenes[0].cast[0].at = Spot::Mark("nowhere".into());
        assert!(s.call("finish", &json!({})).is_err());
        s.call("place_character", &json!({ "scene": "s1", "character": "leo", "at": "door" })).unwrap();
        assert!(s.call("finish", &json!({})).is_ok() && s.finished);
    }
}
