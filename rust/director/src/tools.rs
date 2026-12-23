//! What NIM (or any MCP client) may do to a film. Each tool belongs to a
//! permission group, takes checked arguments, and answers mistakes with what
//! would have been right.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    clip,
    compile,
    library::{words, Access, AnimationEntry, Library, Query, CATEGORIES},
    model::*,
    net::{Assets, Http},
    phone::{self, Phone, Risk},
    pose::{self, Moves},
    light, maps, roblox, sets, textures, tunes, validate, vfx, view,
    voice::{self, Voices},
    web::{Browser, Search},
};

mod craft;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Look at the project, sets and library.
    Read,
    /// Change the project.
    Edit,
    /// Search and download from Roblox, and have lines spoken.
    Network,
    /// Render frames in the engine.
    Preview,
    /// Run Luau in the running film.
    Luau,
    /// Search and read the web.
    Web,
    /// Run shell commands on the phone through Shizuku.
    Phone,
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
            (Web, Permission::Allow),
            (Phone, Permission::Ask),
        ]))
    }
}

impl Permissions {
    pub fn of(&self, g: Group) -> Permission {
        self.0.get(&g).copied().unwrap_or(Permission::Deny)
    }
    /// Settings from before a group existed get its usual permission.
    pub fn complete(&mut self) {
        for (g, p) in Permissions::default().0 {
            self.0.entry(g).or_insert(p);
        }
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
    /// Several moments on one picture, in reading order.
    fn sheet(&self, times: &[f32], size: [u32; 2], probe: &str) -> Result<(Vec<u8>, Vec<Value>), String>;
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
    /// Text to speech, when there is a key for it.
    pub voices: Option<Arc<Voices>>,
    pub browser: Arc<Browser>,
    /// The phone's shell, when Shizuku lets this app use it.
    pub phone: Option<Arc<dyn Phone>>,
    /// The user has let this run act on the phone.
    trusted: Arc<AtomicBool>,
    /// Where animations made here are kept.
    pub clips: PathBuf,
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
        "kind": { "type": "string", "enum": ["static", "push_in", "pull_out", "pan", "orbit", "follow", "crane_up", "crane_down", "track", "over_shoulder", "path"], "description": "path goes through the stops of 'path'" },
        "subject": { "type": "string", "description": "A character, a mark, an object or a model; the camera follows what moves" },
        "subject2": { "type": "string", "description": "Second person: a two-shot, the end of a pan, or whose shoulder to look over" },
        "size": { "type": "string", "enum": ["extreme_close", "close", "medium", "full", "wide", "establishing"] },
        "angle": { "type": "number", "description": "Degrees around the subject from straight in front; 180 is behind" },
        "height": { "type": "number", "description": "Studs above eye level" },
        "distance": { "type": "number", "minimum": 0, "maximum": 400, "description": "Studs from the subject instead of size, for something large" },
        "fov": { "type": "number", "minimum": 5, "maximum": 110, "description": "The lens: 20 is a telephoto, 50 usual, 90 wide" }, "handheld": { "type": "boolean" },
        "zoom": { "type": "number", "minimum": 5, "maximum": 110, "description": "The fov it has zoomed to by its end" },
        "roll": { "type": "number", "minimum": -180, "maximum": 180, "description": "Degrees the picture leans" },
        "path": list(&["time", "at"], json!({
            "time": seconds("Seconds into the shot"), "at": xyz("Where the camera is, in studs"), "look": xyz("The point it looks at; the subject without it"),
            "fov": { "type": "number", "minimum": 5, "maximum": 110 }, "roll": { "type": "number" }
        }))
    })
}
fn line_props() -> Value {
    json!({ "character": { "type": "string", "description": "Empty for narration" }, "start": seconds("Seconds into the scene"), "duration": seconds("On screen; a spoken line stays as long as it is heard"), "text": { "type": "string" }, "tone": { "type": "string", "enum": voice::TONES, "description": "How it is spoken" } })
}
fn cue_props() -> Value {
    json!({ "sound": { "type": "string", "description": "A sound from search_sounds, or asset:<id> from find_sounds_online" }, "start": seconds("Seconds into the scene"), "duration": seconds("0 plays to its end"), "volume": { "type": "number", "minimum": 0, "maximum": 2 }, "looped": { "type": "boolean" } })
}
fn effect_props() -> Value {
    json!({
        "kind": { "type": "string", "enum": compile::EFFECTS, "description": "vfx plays an effect of the project" }, "start": seconds("Seconds into the scene"),
        "duration": seconds("Length; a vfx that is over after one go needs none"), "at": spot(), "strength": { "type": "number", "minimum": 0, "maximum": 3, "description": "How much of it there is" },
        "vfx": { "type": "string", "description": "For vfx: the id it was imported under" },
        "on": { "type": "string", "description": "For vfx: a character it goes along with, instead of 'at'" },
        "height": { "type": "number", "description": "For vfx: studs above the floor, or above the feet of 'on'; a chest is at 3, a head at 4.5" },
        "yaw": { "type": "number", "description": "For vfx: degrees" }, "scale": { "type": "number", "minimum": 0.05, "maximum": 20, "description": "For vfx: times its size" },
        "every": seconds("For vfx: go off again after so many seconds; 0 for once"), "color": color()
    })
}
fn xyz(about: &str) -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": about })
}
fn color() -> Value {
    json!({ "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 255 }, "minItems": 3, "maxItems": 3, "description": "RGB" })
}
fn material() -> Value {
    json!({ "type": "string", "description": format!("One of {}, or texture:<id> for a texture brought in with import_texture (its colour is white to show it as it is)", sets::MATERIALS.iter().map(|m| m.0).collect::<Vec<_>>().join(", ")) })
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
fn surface(about: &str) -> Value {
    let mut v = object(&["color", "material"], json!({ "color": color(), "material": material() }));
    v["description"] = json!(about);
    v
}
fn pair(about: &str) -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": about })
}
fn scenery() -> Value {
    list(&["kind"], json!({
        "kind": { "type": "string", "enum": maps::SCENERY.iter().map(|s| s.0).collect::<Vec<_>>(), "description": maps::SCENERY.iter().map(|s| format!("{}: {}", s.0, s.1)).collect::<Vec<_>>().join("; ") },
        "at": pair("[x, z]"), "yaw": { "type": "number", "description": "Degrees; 0 looks to -Z, 90 to -X, 180 to +Z" }, "scale": { "type": "number", "minimum": 0.1, "maximum": 20 },
        "count": { "type": "integer", "minimum": 1, "maximum": 150 }, "step": pair("With count: how far on each next one stands"),
        "area": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "With count: strewn over [x0, z0, x1, z1], marks left free" }, "color": color()
    }))
}
fn map_marks() -> Value {
    list(&["name", "at"], json!({ "name": { "type": "string", "description": "Such as door or by_the_well" }, "at": pair("[x, z]"), "yaw": { "type": "number", "description": "Where somebody there looks" }, "seat": { "type": "number", "description": "Height of the seat, for a place to sit" }, "note": { "type": "string" } }))
}
fn map_props() -> Value {
    let wall = json!({ "type": "string", "enum": ["north", "south", "east", "west"], "description": "north is -Z, east +X" });
    json!({
        "id": { "type": "string", "description": "Letters, digits and _" }, "name": { "type": "string" }, "about": { "type": "string" },
        "size": pair("The floor people have, [along x, along z] in studs, around [0, 0]; 10 to 600"),
        "clock": { "type": "number", "minimum": 0, "maximum": 24, "description": "Its usual hour" }, "ground": surface("The floor"),
        "room": object(&[], json!({
            "height": { "type": "number", "minimum": 6, "maximum": 80 }, "walls": surface("All four"), "ceiling": surface("Plaster without it"), "light": { "type": "number", "minimum": 0, "maximum": 4, "description": "Of its ceiling lamps; 0 for none" },
            "openings": list(&["wall", "kind"], json!({ "wall": wall, "kind": { "type": "string", "enum": ["door", "window", "gap"] }, "at": { "type": "number", "description": "Along the wall from its middle" }, "width": { "type": "number" } }))
        })),
        "scenery": scenery(), "parts": list(&["at", "size"], brick_props()), "marks": map_marks()
    })
}
fn which_vfx() -> Value {
    json!({
        "vfx": { "type": "string", "description": "A name from search_vfx, or an id in the project" },
        "asset_id": { "type": "integer", "description": "Or a model from find_vfx_online" }, "effect": { "type": "integer", "minimum": 0, "description": "Which of that model's effects" }
    })
}
fn voice_name() -> Value {
    json!({ "type": "string", "description": "A voice from list_voices, such as EN-US.Mia" })
}
fn pitch() -> Value {
    json!({ "type": "number", "minimum": 0.75, "maximum": 1.3, "description": "1 as the actor speaks; 1.15 to 1.25 for a child, 0.85 for a giant" })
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
    Tool {
        name: "search_sounds",
        group: Group::Read,
        about: "Search thousands of free pieces of music, ambient recordings and sound effects by mood, instrument, genre or what makes the sound. Returns names for add_sound and write_scene.",
        schema: || object(&["query"], json!({
            "query": { "type": "string", "description": "Such as 'sad piano', 'tense chase', 'door creak', 'crowd cheering'" },
            "kind": { "type": "string", "enum": ["music", "ambience", "effect"] },
            "min_seconds": { "type": "number" }, "max_seconds": { "type": "number" }, "limit": { "type": "integer", "minimum": 1, "maximum": 40 }
        })),
    },
    Tool { name: "find_sounds_online", group: Group::Network, about: "Search Roblox's Creator Store for audio when search_sounds has nothing fitting. Only returns what this account can play.", schema: || object(&["query"], json!({ "query": { "type": "string" } })) },
    Tool { name: "list_voices", group: Group::Network, about: "The voice actors who can speak the dialogue, and the tones each can act.", schema: || object(&[], json!({ "language": { "type": "string", "description": "Such as en, es, fr, de, it, pt, ja, ko, zh, hi, vi or ar; en if left out" } })) },
    Tool {
        name: "cast_voice",
        group: Group::Network,
        about: "Give a character (or 'narrator') a voice. Their lines are spoken from then on.",
        schema: || object(&["character", "voice"], json!({ "character": { "type": "string", "description": "A character's id, or narrator" }, "voice": voice_name(), "pitch": pitch() })),
    },
    Tool { name: "record_voices", group: Group::Network, about: "Record lines that have no recording yet, in one scene or the whole film. write_scene and add_line do it by themselves; this is for trying again.", schema: || object(&[], json!({ "scene": { "type": "string" } })) },
    Tool {
        name: "create_animation",
        group: Group::Edit,
        about: "Make an animation of your own from keyframes when the library has none that fits. Made again with the same name, it replaces the old one wherever it plays. Returns an animation_id.",
        schema: || {
            let triple = json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 });
            let pose: serde_json::Map<String, Value> = pose::joints(Rig::R15).into_iter().map(|j| (j.to_string(), triple.clone())).collect();
            object(&["name", "keyframes"], json!({
                "name": { "type": "string", "description": "What the character does, such as 'Juggles three balls'" },
                "about": { "type": "string", "description": "A few words to find it by later" },
                "rig": { "type": "string", "enum": ["R15", "R6"], "description": "R15 if left out; R6 has only body, head, arms and legs" },
                "duration": seconds("Length; the last keyframe's time if left out"), "loop": { "type": "boolean", "description": "It then comes back to the first pose at its end" },
                "keyframes": list(&["time"], json!({
                    "time": seconds("Seconds into the animation"),
                    "pose": { "type": "object", "properties": pose, "additionalProperties": false, "description": "Degrees from standing upright with the arms hanging. body, waist, head: [lean forward, lean right, turn right]. Arms, legs, elbows, hands, feet: [lift forward, lift out to its side, turn inward]. Knees: [bend, 0, 0]. A joint left out is passed through; one never named keeps doing what it did." },
                    "move": xyz("The whole body from where it stands: studs [right, up, forward]"),
                    "ease": { "type": "string", "enum": pose::EASES, "description": "How it goes on to the next keyframe; smooth if left out" }
                }))
            }))
        },
    },
    Tool { name: "preview_animation", group: Group::Preview, about: "See an animation played by a character: six moments of it on one picture.", schema: || object(&["animation_id"], json!({ "animation_id": { "type": "integer" }, "character": { "type": "string" } })) },
    Tool {
        name: "web_search",
        group: Group::Web,
        about: "Search the web, for facts the story needs or how something looks. Answers with titles, addresses and summaries.",
        schema: || object(&["query"], json!({
            "query": { "type": "string" }, "count": { "type": "integer", "minimum": 1, "maximum": 20 },
            "freshness": { "type": "string", "enum": ["day", "week", "month", "year"] },
            "read": { "type": "integer", "minimum": 0, "maximum": 4, "description": "How many of the first results to open and quote right away" }
        })),
    },
    Tool {
        name: "web_fetch",
        group: Group::Web,
        about: "Read a web page as text.",
        schema: || object(&["url"], json!({
            "url": { "type": "string" }, "offset": { "type": "integer", "minimum": 0, "description": "Go on from here: next_offset of the last answer" },
            "characters": { "type": "integer", "minimum": 500, "maximum": 20000 }, "find": { "type": "string", "description": "Start where the page says this" }
        })),
    },
    Tool {
        name: "shell",
        group: Group::Phone,
        about: "Run a command in the phone's own shell (through Shizuku, with adb's rights). For what the person asks to be done on their phone; the film never needs it.",
        schema: || object(&["command"], json!({ "command": { "type": "string" }, "timeout_seconds": { "type": "integer", "minimum": 1, "maximum": 600 } })),
    },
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
    Tool { name: "import_model", group: Group::Network, about: "Bring a Roblox model into the project by asset id; edit_place puts it in a scene, at any size, or into somebody's hand.", schema: || object(&["asset_id", "id"], json!({ "asset_id": { "type": "integer" }, "id": { "type": "string", "description": "A short name to refer to it by" } })) },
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
        about: "Add or replace a character: either a real user's avatar (user_id), or an outfit from list_wardrobe ids. dress_character and shape_character then change anything about them; what they changed stays.",
        schema: || object(&["id", "name"], json!({
            "id": { "type": "string", "description": "Short lower-case id" }, "name": { "type": "string" },
            "rig": { "type": "string", "enum": ["R15", "R6"], "description": "R15 has far more animations" },
            "user_id": { "type": "integer" }, "shirt": { "type": "integer" }, "pants": { "type": "integer" }, "face": { "type": "integer" },
            "hair": { "type": "integer" }, "hat": { "type": "integer" },
            "skin": { "type": "array", "items": { "type": "integer" }, "minItems": 3, "maxItems": 3, "description": "RGB" },
            "scale": { "type": "number", "minimum": 0.2, "maximum": 5, "description": "1 is a teenager or adult, 0.85 a child, 3 a giant" },
            "voice": voice_name(), "pitch": pitch()
        })),
    },
    Tool {
        name: "search_catalog",
        group: Group::Network,
        about: "Search Roblox's whole avatar catalogue, free and paid: capes, wings, hats, hair, faces, shirts, 3D jackets and dresses, shoes, heads, whole bodies. Returns ids for dress_character. Nothing is bought.",
        schema: craft::catalog_schema,
    },
    Tool {
        name: "dress_character",
        group: Group::Edit,
        about: "Put catalogue items, bundles and things of your own making (capes, armour, wings, crowns, swords) on a character, or take things off, in every scene. What isn't mentioned stays.",
        schema: craft::dress_schema,
    },
    Tool {
        name: "shape_character",
        group: Group::Edit,
        about: "Change a character's body: size, proportions, the shape of any limb, colours and materials by limb, transparency, glow, and how they stand, walk, run and sit. What isn't mentioned stays.",
        schema: craft::shape_schema,
    },
    Tool {
        name: "preview_character",
        group: Group::Preview,
        about: "See a character from all sides and their face, on one picture; with 'try', wearing or being something you haven't decided on yet.",
        schema: craft::try_on_schema,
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
            "effects": list(&["kind", "start"], effect_props()),
            "light": craft::scene_light(),
            "transition": object(&[], json!({ "enter": { "type": "string", "enum": compile::TRANSITIONS }, "exit": { "type": "string", "enum": compile::TRANSITIONS }, "seconds": { "type": "number" } }))
        })),
    },
    Tool { name: "place_character", group: Group::Edit, about: "Put a character in a scene, or change where they start.", schema: || in_scene(&["character", "at"], json!({ "character": { "type": "string" }, "at": spot(), "facing": facing(), "face": { "type": "integer", "description": "A face from list_wardrobe for this scene, when the feeling isn't their usual one" } })) },
    Tool { name: "move_character", group: Group::Edit, about: "Walk or run to a spot (routes go around furniture), or turn in place when 'to' is left out.", schema: || in_scene(&["character", "start"], move_props()) },
    Tool { name: "apply_animation", group: Group::Edit, about: "Play an animation on a character.", schema: || in_scene(&["character", "animation_id", "start"], clip_props()) },
    Tool { name: "add_camera", group: Group::Edit, about: "Add a camera shot; it lasts until the next one.", schema: || in_scene(&["start", "duration", "kind", "subject"], shot_props()) },
    Tool { name: "add_line", group: Group::Edit, about: "Add a line of dialogue or narration.", schema: || in_scene(&["start", "duration", "text"], line_props()) },
    Tool { name: "add_sound", group: Group::Edit, about: "Add a sound.", schema: || in_scene(&["sound", "start"], cue_props()) },
    Tool { name: "add_effect", group: Group::Edit, about: "Add weather, particles, light, camera shake or an imported vfx.", schema: || in_scene(&["kind", "start"], effect_props()) },
    Tool {
        name: "remove_event",
        group: Group::Edit,
        about: "Remove one entry of a scene by its list and index (as inspect_scene shows them), or a whole scene with list 'scene'.",
        schema: || in_scene(&["list"], json!({ "list": { "type": "string", "enum": ["cast", "moves", "animations", "cameras", "dialogue", "sounds", "effects", "props", "objects", "tracks", "scene"] }, "index": { "type": "integer", "minimum": 0 } })),
    },
    Tool { name: "edit_place", group: Group::Edit, about: "Put an imported model into a scene, at any size, or give it to a character. edit_object changes it later.", schema: || in_scene(&["model"], craft::with(json!({ "model": { "type": "string" }, "id": { "type": "string", "description": "Its own name in the scene, for several of one model" }, "anchored": { "type": "boolean", "description": "false lets it fall" } }), craft::standing())) },
    Tool {
        name: "build_object",
        group: Group::Edit,
        about: "Add an object to a scene: something ready-made, or built out of your own parts (a cake, a car, a throne). It can stand anywhere at any size, or be held or worn by a character. Replaces one with the same id.",
        schema: || in_scene(&["id"], craft::with(json!({
            "id": { "type": "string", "description": "Short id: letters, digits and _" }, "name": { "type": "string" },
            "ready": { "type": "string", "enum": craft::ready_kinds(), "description": "A ready-made one instead of 'parts'" }, "color": color(),
            "solid": { "type": "boolean", "description": "People walk around it (the default)" },
            "sway": { "type": "number", "minimum": 0, "maximum": 3, "description": "Worn: how much it swings, as cloth does" },
            "parts": list(&["at", "size"], brick_props())
        }), craft::standing())),
    },
    Tool {
        name: "edit_object",
        group: Group::Edit,
        about: "Move, turn, scale, stretch, recolour, rename or remove an object or model in a scene, give it to somebody, or change single parts of it.",
        schema: || in_scene(&["id"], craft::with(json!({
            "id": { "type": "string" }, "color": color(), "material": material(), "name": { "type": "string" }, "remove": { "type": "boolean" },
            "solid": { "type": "boolean" }, "anchored": { "type": "boolean" }, "sway": { "type": "number" },
            "parts": list(&["at", "size"], brick_props()),
            "change_parts": list(&["index"], craft::with(brick_props(), json!({ "index": { "type": "integer", "minimum": 0 }, "remove": { "type": "boolean" } })))
        }), craft::standing())),
    },
    Tool {
        name: "preview_object",
        group: Group::Preview,
        about: "See an object or model from four sides next to a character: one in a scene, one in the project, a ready-made one, or one from search_assets before it is imported.",
        schema: craft::object_preview_schema,
    },
    Tool {
        name: "animate",
        group: Group::Edit,
        about: "Move, turn, grow, shrink, recolour, fade or light up anything over time with keyframes: an object, one part of it, a model, a part of the set, a character as a whole, or the light and sky. Replaces the track the same id had. For what a body does, use create_animation.",
        schema: craft::animate_schema,
    },
    Tool {
        name: "set_light",
        group: Group::Edit,
        about: "Control a scene's light and sky: sun, shadows, fog, clouds, stars, colours, bloom, sun rays, depth of field, contrast. What isn't mentioned stays; animate with the id 'light' changes it over time.",
        schema: craft::light_schema,
    },
    Tool { name: "search_skies", group: Group::Network, about: "Search hundreds of photographed skies from Poly Haven (free, CC0): sunsets, storm clouds, starry nights, clear days.", schema: || object(&["query"], json!({ "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 30 } })) },
    Tool {
        name: "import_sky",
        group: Group::Network,
        about: "Download a sky into the project, and hang it over a scene.",
        schema: || object(&["sky"], json!({ "sky": { "type": "string", "description": "From search_skies" }, "scene": { "type": "string" } })),
    },
    Tool { name: "inspect_set", group: Group::Read, about: "The parts a set or map is made of, by key, with place, size and colour.", schema: || object(&["environment"], json!({ "environment": { "type": "string" } })) },
    Tool {
        name: "edit_set_part",
        group: Group::Edit,
        about: "Change one part of a set or map, in every scene that plays there. Keys come from inspect_set.",
        schema: || object(&["environment", "part"], json!({
            "environment": { "type": "string" }, "part": { "type": "string", "description": "Such as Parts/12" },
            "at": xyz("Its new centre"), "size": xyz("Its new size"), "transparency": { "type": "number", "minimum": 0, "maximum": 1 },
            "yaw": { "type": "number", "description": "Degrees turned from how the set has it" }, "scale": { "type": "number", "minimum": 0.05, "maximum": 20 },
            "color": color(), "material": material(), "text": { "type": "string", "description": "For parts with writing" },
            "hidden": { "type": "boolean" }, "reset": { "type": "boolean", "description": "Back to how the set has it" }
        })),
    },
    Tool {
        name: "create_map",
        group: Group::Edit,
        about: "Make a set of your own, outdoors or a room, that scenes then play on by its id: ground, walls, ready-made scenery, your own parts and named marks. Replaces the map with the same id.",
        schema: || object(&["id", "size", "marks"], map_props()),
    },
    Tool {
        name: "extend_map",
        group: Group::Edit,
        about: "Add scenery, parts and marks to a map, change its other fields, or take entries out.",
        schema: || {
            let mut p = map_props();
            p["remove"] = list(&["list", "index"], json!({ "list": { "type": "string", "enum": ["scenery", "parts", "marks"] }, "index": { "type": "integer", "minimum": 0, "description": "As inspect_map counts, before anything is added" } }));
            object(&["id"], p)
        },
    },
    Tool { name: "inspect_map", group: Group::Read, about: "A map as it was made, with the index of every entry, its marks (seats that came with the scenery too) and how many parts it has.", schema: || object(&["id"], json!({ "id": { "type": "string" } })) },
    Tool { name: "preview_map", group: Group::Preview, about: "See a map or built-in set without a scene: from above, and from its marks.", schema: || object(&["id"], json!({ "id": { "type": "string" }, "clock": { "type": "number", "minimum": 0, "maximum": 24 } })) },
    Tool {
        name: "search_textures",
        group: Group::Network,
        about: "Search hundreds of photographed surfaces from Poly Haven (free, CC0) for walls, floors and things: brick, planks, moss, cobblestone, rust, fabric, marble.",
        schema: || object(&["query"], json!({ "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 30 } })),
    },
    Tool {
        name: "import_texture",
        group: Group::Network,
        about: "Download a texture into the project. Parts, walls and grounds then wear it as the material texture:<id>.",
        schema: || object(&["texture"], json!({ "texture": { "type": "string", "description": "From search_textures" }, "studs": { "type": "number", "minimum": 0.5, "maximum": 200, "description": "How large one tile is; its real size without it" } })),
    },
    Tool {
        name: "search_vfx",
        group: Group::Read,
        about: "Search the library of particle effects: fire, smoke, explosions, magic, auras, hits, weather, emotions.",
        schema: || object(&["query"], json!({ "query": { "type": "string" }, "kind": { "type": "string", "enum": vfx::KINDS }, "limit": { "type": "integer", "minimum": 1, "maximum": 40 } })),
    },
    Tool { name: "find_vfx_online", group: Group::Network, about: "Search the Roblox Creator Store for effects when search_vfx has nothing fitting. Many need the user to be signed in.", schema: || object(&["query"], json!({ "query": { "type": "string" } })) },
    Tool {
        name: "preview_vfx",
        group: Group::Preview,
        about: "See an effect before it is imported: several moments of it on one picture, next to a character for its size.",
        schema: || {
            let mut p = which_vfx();
            p["on_character"] = json!({ "type": "boolean", "description": "On the character instead of beside them" });
            p["scale"] = json!({ "type": "number", "minimum": 0.05, "maximum": 20 });
            p["color"] = color();
            object(&[], p)
        },
    },
    Tool {
        name: "import_vfx",
        group: Group::Network,
        about: "Download an effect into the project; add_effect then plays it with kind vfx.",
        schema: || {
            let mut p = which_vfx();
            p["id"] = json!({ "type": "string", "description": "A short id to use it by; its own name without it" });
            object(&[], p)
        },
    },
    Tool { name: "check", group: Group::Read, about: "Everything that would stop the film from playing, and what could be better.", schema: || object(&[], json!({})) },
    Tool {
        name: "capture_preview",
        group: Group::Preview,
        about: "See how a scene looks. Without a time you get its storyboard, one frame for each shot on one picture; with 'times', those moments. Also reports who is in frame and where.",
        schema: || in_scene(&[], json!({ "time": seconds("One moment, larger: seconds into the scene"), "times": { "type": "array", "items": { "type": "number", "minimum": 0 }, "maxItems": 9, "description": "Several moments" } })),
    },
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
    let ids: Vec<u64> = project.scenes.iter().flat_map(|s| s.animations.iter().map(|a| a.animation_id)).chain(project.characters.iter().flat_map(|c| c.look.moves.values().copied())).collect();
    for id in ids {
        if project.animation(id).is_none() {
            project.animations.extend(library.get(id).cloned());
        }
    }
}

impl Studio {
    pub fn new(project: Project, library: Library, dir: PathBuf, http: Arc<dyn Http>, assets: Arc<dyn Assets>) -> Self {
        Studio {
            base: project.clone(),
            project,
            library,
            clips: dir.join("clips"),
            dir,
            permissions: Default::default(),
            browser: Arc::new(Browser::new(http.clone(), Search::default())),
            http,
            assets,
            engine: None,
            approve: None,
            voices: None,
            phone: None,
            trusted: Default::default(),
            shared: None,
            agent: 0,
            finished: false,
        }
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
            voices: self.voices.clone(),
            browser: self.browser.clone(),
            phone: self.phone.clone(),
            trusted: self.trusted.clone(),
            clips: self.clips.clone(),
            shared: self.shared.clone(),
            base: self.base.clone(),
            agent,
            finished: false,
        }
    }

    /// The tools that are allowed and that can work here.
    pub fn offered(&self) -> impl Iterator<Item = &'static Tool> + '_ {
        offered(&self.permissions).filter(|t| match t.name {
            "capture_preview" | "preview_animation" | "preview_map" | "preview_vfx" | "preview_character" | "preview_object" | "run_luau" => self.engine.is_some(),
            "list_voices" | "cast_voice" | "record_voices" => self.voices.is_some(),
            "shell" => self.phone.is_some(),
            _ => true,
        })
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
        let mut permission = self.permissions.of(tool.group);
        if tool.group == Group::Phone && permission != Permission::Deny {
            // Looking is free, what can't be undone always asks, and one yes
            // covers the rest of the run.
            permission = match phone::risk(string(args, "command")?) {
                Risk::Read => Permission::Allow,
                Risk::Destructive => Permission::Ask,
                Risk::Control if self.trusted.load(Ordering::SeqCst) => Permission::Allow,
                Risk::Control => permission,
            };
        }
        match permission {
            Permission::Allow => {}
            Permission::Deny => return Err(format!("the user has turned {name} off")),
            Permission::Ask => {
                if !self.approve.as_ref().is_some_and(|ask| ask(self.agent, name, args)) {
                    return Err(format!("the user didn't allow {name}"));
                }
                if tool.group == Group::Phone {
                    self.trusted.store(true, Ordering::SeqCst);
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
                let list: Vec<Value> = sets::all(&self.project)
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
            "search_sounds" => {
                let (q, kind) = (string(args, "query")?, args["kind"].as_str().unwrap_or(""));
                let num = |k: &str| args[k].as_f64().unwrap_or(0.0) as f32;
                let asked = words(q);
                let mut found: Vec<Value> = self
                    .library
                    .sounds
                    .iter()
                    .filter(|s| (kind.is_empty() || s.kind == kind) && words(&format!("{} {}", s.key, s.name)).iter().any(|w| w.len() > 2 && asked.contains(w)))
                    .map(|s| json!({ "sound": s.key, "kind": s.kind, "title": s.name }))
                    .collect();
                let limit = args["limit"].as_u64().unwrap_or(12).clamp(1, 40) as usize;
                found.extend(tunes::search(q, kind, num("min_seconds"), num("max_seconds"), limit).into_iter().map(|t| json!({ "sound": t.key, "kind": t.kind, "title": t.title, "seconds": tenth(t.seconds), "about": t.words })));
                if found.is_empty() {
                    json!({ "results": [], "hint": "Try a mood, an instrument or the thing that makes the sound; or find_sounds_online" }).into()
                } else {
                    json!({ "results": found }).into()
                }
            }
            "find_sounds_online" => {
                let found = roblox::search_audio(&*self.http, string(args, "query")?, 8)?;
                // Many can't be read without the right account: only those that can are of use.
                let usable: Vec<Value> = std::thread::scope(|s| {
                    let jobs: Vec<_> = found
                        .iter()
                        .map(|f| {
                            let assets = self.assets.clone();
                            let id = f["sound"].as_str().and_then(|s| s.strip_prefix("asset:")).and_then(|i| i.parse().ok()).unwrap_or(0);
                            s.spawn(move || assets.fetch(id).is_ok())
                        })
                        .collect();
                    found.iter().zip(jobs).filter_map(|(f, j)| j.join().unwrap_or(false).then(|| f.clone())).collect()
                });
                json!({ "results": usable, "refused": found.len() - usable.len() }).into()
            }
            "list_voices" => self.speaker()?.list(args["language"].as_str().unwrap_or("en"))?.into(),
            "cast_voice" => {
                let who = string(args, "character")?.to_string();
                let voice = self.voice(string(args, "voice")?)?;
                let pitch = args["pitch"].as_f64().map(|p| p.clamp(0.75, 1.3) as f32);
                if who == "narrator" {
                    self.project.narrator = voice;
                } else {
                    let known = self.project.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ");
                    let c = self.project.characters.iter_mut().find(|c| c.id == who).ok_or_else(|| format!("no character '{who}'; there is: {known}, and narrator"))?;
                    c.voice = voice;
                    c.pitch = pitch.unwrap_or(c.pitch);
                }
                let mut v = json!({ "ok": true });
                self.speak(None, &mut v);
                v.into()
            }
            "record_voices" => {
                self.speaker()?;
                let id = args["scene"].as_str().map(String::from);
                if let Some(id) = &id {
                    self.project.scene(id).ok_or_else(|| format!("no scene '{id}'"))?;
                }
                let mut v = json!({ "ok": true });
                self.speak(id.as_deref(), &mut v);
                v.into()
            }
            "web_search" => self
                .browser
                .search(string(args, "query")?, args["count"].as_u64().unwrap_or(8) as usize, args["freshness"].as_str().unwrap_or(""), args["read"].as_u64().unwrap_or(0) as usize)?
                .into(),
            "web_fetch" => self.browser.fetch(string(args, "url")?, args["offset"].as_u64().unwrap_or(0) as usize, args["characters"].as_u64().unwrap_or(12_000) as usize, args["find"].as_str().unwrap_or(""))?.into(),
            "shell" => {
                let phone = self.phone.clone().ok_or("Shizuku isn't connected; the user can connect it in Settings")?;
                phone.shell(string(args, "command")?, args["timeout_seconds"].as_u64().unwrap_or(60).clamp(1, 600))?.into()
            }
            "create_animation" => self.make_animation(args)?,
            "preview_animation" => self.try_animation(args)?,
            "list_wardrobe" => json!(self.library.wardrobe).into(),
            "inspect_scene" => match args["scene"].as_str() {
                Some(id) => json!(self.project.scene(id).ok_or_else(|| format!("no scene '{id}'"))?).into(),
                None => json!({
                    "title": self.project.title,
                    "format": self.project.frame,
                    "characters": self.project.characters,
                    "models": self.project.models,
                    "maps": self.project.maps.iter().map(|m| json!({ "id": m.id, "name": m.name, "size": m.size })).collect::<Vec<_>>(),
                    "skies": light::skies(&self.project).map(|t| json!({ "sky": t.id, "name": t.name })).collect::<Vec<_>>(),
                    "textures": self.project.textures.iter().filter(|t| !textures::is_sky(t)).map(|t| json!({ "material": format!("texture:{}", t.id), "name": t.name, "studs": t.studs })).collect::<Vec<_>>(),
                    "vfx": self.project.vfx.iter().map(|v| json!({ "id": v.id, "name": v.name, "once": v.burst, "seconds": tenth(v.seconds) })).collect::<Vec<_>>(),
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
                if sets::all(&self.project).any(|s| s.mark(&id).is_some()) {
                    return Err(format!("'{id}' is also the name of a mark; pick another id"));
                }
                let one = |k: &str| args[k].as_u64().unwrap_or(0);
                let some = |k: &str| args[k].as_u64().filter(|v| *v != 0).into_iter().collect::<Vec<_>>();
                let avatar = match args["user_id"].as_u64() {
                    Some(user_id) => Avatar::User { user_id },
                    None => Avatar::Outfit { shirt: one("shirt"), pants: one("pants"), face: one("face"), hair: some("hair"), hats: some("hat"), skin: if args["skin"].is_null() { [234, 184, 146] } else { parse(&args["skin"])? } },
                };
                let old = self.project.character(&id).map(|c| (c.voice.clone(), c.pitch)).unwrap_or((String::new(), 1.0));
                let look = self.project.character(&id).map(|c| c.look.clone()).unwrap_or_default();
                let c = Character {
                    voice: match args["voice"].as_str() {
                        Some(v) => self.voice(v)?,
                        None => old.0,
                    },
                    pitch: args["pitch"].as_f64().map_or(old.1, |p| p.clamp(0.75, 1.3) as f32),
                    id: id.clone(),
                    name: string(args, "name")?.into(),
                    rig: if args["rig"].is_null() { Rig::R15 } else { parse(&args["rig"])? },
                    avatar,
                    scale: args["scale"].as_f64().unwrap_or(1.0).clamp(0.2, 5.0) as f32,
                    look,
                };
                match self.project.characters.iter_mut().find(|o| o.id == id) {
                    Some(o) => *o = c,
                    None => self.project.characters.push(c),
                }
                json!({ "ok": true, "character": id }).into()
            }
            "search_catalog" => self.search_catalog(args)?,
            "dress_character" | "shape_character" => self.dress(args)?,
            "preview_character" => self.try_character(args)?,
            "preview_object" => self.try_object(args)?,
            "animate" => self.animate(args)?,
            "set_light" => self.set_light(args)?,
            "search_skies" => {
                let mut found = textures::search_skies(&*self.http, string(args, "query")?, args["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize)?;
                found.iter_mut().for_each(|f| drop(f.as_object_mut().unwrap().remove("picture")));
                if found.is_empty() { json!({ "results": [], "hint": "Try sunset, overcast, night, clouds or clear" }).into() } else { json!({ "results": found }).into() }
            }
            "import_sky" => self.bring_sky(args)?,
            "write_scene" => {
                let mut s: Scene = parse(args)?;
                let id = s.id.clone();
                if id.is_empty() {
                    return Err("a scene needs an id".into());
                }
                match self.project.scenes.iter_mut().find(|o| o.id == id) {
                    Some(o) => {
                        // What stands in it was built with other tools.
                        (s.objects, s.props, s.tracks) = (std::mem::take(&mut o.objects), std::mem::take(&mut o.props), std::mem::take(&mut o.tracks));
                        if args["light"].is_null() {
                            s.light = std::mem::take(&mut o.light);
                        }
                        *o = s
                    }
                    None => self.project.scenes.push(s),
                }
                self.adopt_animations();
                let mut v = json!({ "ok": true, "scene": id });
                self.speak(Some(&id), &mut v);
                let lost = self.fetch_sounds(&id);
                let mut c = compile::Compiled::default();
                compile::scene(&self.project, &self.library, self.project.scene(&id).unwrap(), 0.0, &mut c);
                c.notes.extend(lost);
                v["ok"] = c.problems.is_empty().into();
                v["problems"] = c.problems.into();
                v["notes"] = c.notes.into();
                v.into()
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
            "add_line" => {
                let mut o = self.add(args, |s| &mut s.dialogue)?;
                let id = string(args, "scene")?.to_string();
                self.speak(Some(&id), &mut o.value);
                let mut c = compile::Compiled::default();
                compile::scene(&self.project, &self.library, self.project.scene(&id).unwrap(), 0.0, &mut c);
                c.notes.retain(|n| n.contains("spoken"));
                if !c.notes.is_empty() {
                    o.value["notes"] = c.notes.into();
                }
                o
            }
            "add_sound" => {
                let mut o = self.add(args, |s| &mut s.sounds)?;
                let lost = self.fetch_sounds(string(args, "scene")?);
                if !lost.is_empty() {
                    o.value["notes"] = lost.into();
                }
                o
            }
            "add_effect" => self.add(args, |s| &mut s.effects)?,
            "create_map" | "extend_map" => self.make_map(args, name == "extend_map")?,
            "inspect_map" => {
                let m = self.map(string(args, "id")?)?;
                let s = maps::set(m);
                let count = |v: Value| -> Vec<Value> { v.as_array().into_iter().flatten().enumerate().map(|(i, e)| { let mut e = e.clone(); e["index"] = json!(i); e }).collect() };
                let mut v = json!(m);
                for k in ["scenery", "parts", "marks"] {
                    v[k] = json!(count(v[k].clone()));
                }
                v["seats"] = s.marks[m.marks.len().min(s.marks.len())..].iter().filter(|k| k.seat.is_some()).map(|k| json!({ "name": k.name, "at": k.at })).collect();
                v["parts_in_all"] = json!(s.pieces.len());
                v.into()
            }
            "preview_map" => self.try_map(args)?,
            "search_textures" => {
                let mut found = textures::search(&*self.http, string(args, "query")?, args["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize)?;
                for f in &mut found {
                    f.as_object_mut().unwrap().remove("picture");
                }
                if found.is_empty() { json!({ "results": [], "hint": "Try the material itself: brick, planks, gravel, plaster, metal" }).into() } else { json!({ "results": found }).into() }
            }
            "import_texture" => {
                let t = textures::import(&*self.http, &mut self.project, &self.dir, string(args, "texture")?, args["studs"].as_f64().map(|s| s as f32))?;
                json!({ "ok": true, "material": format!("texture:{}", t.id), "name": t.name, "studs": t.studs }).into()
            }
            "search_vfx" => {
                let found = vfx::search(string(args, "query")?, args["kind"].as_str().unwrap_or(""), args["limit"].as_u64().unwrap_or(12).clamp(1, 40) as usize);
                if found.is_empty() { json!({ "results": [], "hint": format!("Try another word, a kind ({}), or find_vfx_online", vfx::KINDS.join(", ")) }).into() } else { json!({ "results": found.into_iter().map(|e| e.brief()).collect::<Vec<_>>() }).into() }
            }
            "find_vfx_online" => {
                let (found, refused) = vfx::find(&*self.http, &self.assets, string(args, "query")?)?;
                json!({ "results": found, "refused": refused }).into()
            }
            "preview_vfx" => self.try_vfx(args)?,
            "import_vfx" => {
                let v = self.effect(args, args["id"].as_str())?;
                let lost: Vec<String> = textures::fetch_all(&*self.http, &self.dir, &textures::sprites(&v.spec).into_iter().collect::<Vec<_>>()).into_iter().filter_map(Result::err).collect();
                let mut out = json!({ "ok": true, "vfx": v.id, "name": v.name, "once": v.burst, "seconds": tenth(v.seconds) });
                if !lost.is_empty() {
                    out["notes"] = lost.into();
                }
                self.project.vfx.retain(|o| o.id != v.id);
                self.project.vfx.push(v);
                out.into()
            }
            "edit_place" => self.add(args, |s| &mut s.props)?,
            "build_object" => self.build_object(args)?,
            "edit_object" => self.edit_object(args)?,
            "inspect_set" => {
                let id = string(args, "environment")?;
                let s = sets::of(&self.project, id).ok_or_else(|| format!("no set '{id}'; there is: {}", compile::places(&self.project)))?;
                let short = |v: [f32; 3]| v.map(|v| (v * 10.0).round() / 10.0);
                json!({
                    "walkable": s.bounds,
                    "columns": ["key", "name", "centre", "size", "color", "material", "text"],
                    "parts": s.pieces.iter().map(|p| {
                        let mut row = vec![json!(p.key()), json!(p.name), json!(short(p.c)), json!(short(p.s)), json!(p.color), json!(sets::worn(p))];
                        row.extend(p.sign.as_ref().map(|s| json!(s.text)));
                        json!(row)
                    }).collect::<Vec<_>>()
                })
                .into()
            }
            "edit_set_part" => {
                let (id, key) = (string(args, "environment")?.to_string(), string(args, "part")?.to_string());
                let set = sets::base(&self.project, &id).ok_or_else(|| format!("no set '{id}'; there is: {}", compile::places(&self.project)))?;
                if !set.pieces.iter().any(|p| p.key() == key) {
                    return Err(format!("the {id} has no part '{key}'; inspect_set lists them"));
                }
                if let Some(why) = args["material"].as_str().and_then(|m| sets::no_material(&self.project, m)) {
                    return Err(why);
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
                    "tracks" => cut(&mut s.tracks, i)?,
                    other => return Err(format!("no list called '{other}'")),
                }
                json!({ "ok": true }).into()
            }
            "check" => json!(validate::check(&self.project, &self.library)).into(),
            "capture_preview" => {
                let id = string(args, "scene")?;
                let s = self.project.scene(id).ok_or_else(|| format!("no scene '{id}'"))?;
                let mut times: Vec<f32> = if args["times"].is_null() { args["time"].as_f64().map(|t| t as f32).into_iter().collect() } else { parse(&args["times"])? };
                if let Some(t) = times.iter().find(|t| !(0.0..=s.duration).contains(*t)) {
                    return Err(format!("{t}s is not in scene '{id}', which is {}s long", s.duration));
                }
                let bad = self.problems_of(id);
                if !bad.is_empty() {
                    return Err(format!("fix these first:\n{}", bad.join("\n")));
                }
                if times.is_empty() {
                    // The storyboard: the middle of every shot.
                    let mut c = compile::Compiled::default();
                    compile::scene(&self.project, &self.library, s, 0.0, &mut c);
                    times = c.scenes.iter().flat_map(|r| &r.cams).map(|c| (c.t0 + c.t1) / 2.0).collect();
                    if times.is_empty() {
                        times.push(s.duration / 2.0);
                    }
                }
                let times = spread(times, 9);
                let from: f32 = self.project.scenes.iter().take_while(|s| s.id != id).map(|s| s.duration).sum();
                let size = self.project.frame.at(if times.len() == 1 { 540 } else { 360 });
                let engine = self.opened()?;
                let (png, seen) = engine.sheet(&times.iter().map(|t| from + t).collect::<Vec<_>>(), size, IN_FRAME)?;
                Outcome { value: json!({ "frames": times.iter().zip(seen).map(|(t, s)| json!({ "time": tenth(*t), "in_frame": s })).collect::<Vec<_>>(), "order": "left to right, then down" }), png: Some(png) }
            }
            "run_luau" => json!({ "result": self.opened()?.luau(string(args, "code")?)? }).into(),
            "finish" => {
                self.speak(None, &mut json!({}));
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

    fn speaker(&self) -> Result<Arc<Voices>, String> {
        self.voices.clone().ok_or_else(|| "there is no NVIDIA API key for text to speech; the user can add one in Settings".into())
    }

    /// A voice's name as projects keep it; an empty one takes it away.
    fn voice(&self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Ok(String::new());
        }
        let short = voice::short(name).ok_or_else(|| format!("'{name}' is not a voice; list_voices has them, such as EN-US.Mia"))?;
        self.voices.as_ref().map_or(Ok(()), |v| v.check(&short))?;
        Ok(short)
    }

    /// Records what has a voice and no recording yet, and says how long each
    /// line of the scene takes.
    pub fn speak(&mut self, scene: Option<&str>, out: &mut Value) {
        let Some(voices) = self.voices.clone().filter(|_| self.permissions.of(Group::Network) == Permission::Allow) else { return };
        let of = |p: &Project| -> Vec<voice::Take> { p.scenes.iter().filter(|s| scene.is_none_or(|i| i == s.id)).flat_map(|s| &s.dialogue).filter(|l| p.recording(l).is_none()).filter_map(|l| p.take(l)).collect() };
        let mut todo = of(&self.project);
        todo.dedup();
        let mut lost: Vec<String> = Vec::new();
        let mut made: BTreeMap<String, f32> = BTreeMap::new();
        for some in todo.chunks(3) {
            let got: Vec<Result<f32, String>> = std::thread::scope(|s| {
                let jobs: Vec<_> = some.iter().map(|t| (&voices, &self.dir, t)).map(|(v, d, t)| s.spawn(move || v.record(d, t))).collect();
                jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err("the recording failed".into()))).collect()
            });
            for (t, r) in some.iter().zip(got) {
                match r {
                    Ok(s) => {
                        made.insert(t.id(), s);
                    }
                    Err(e) => lost.push(e),
                }
            }
            if lost.len() >= 3 {
                break;
            }
        }
        let ids: Vec<Vec<Option<String>>> = self.project.scenes.iter().map(|s| s.dialogue.iter().map(|l| self.project.take(l).map(|t| t.id())).collect()).collect();
        for (s, ids) in self.project.scenes.iter_mut().zip(ids) {
            for (l, id) in s.dialogue.iter_mut().zip(ids) {
                if let Some((id, seconds)) = id.and_then(|i| made.get(&i).map(|s| (i, *s))) {
                    l.spoken = Some(Spoken { id, seconds });
                    // (the words stay up as long as they are heard)
                    l.duration = l.duration.max(tenth(seconds + 0.25) as f32);
                }
            }
        }
        let p = &self.project;
        let said: Vec<Value> = p
            .scenes
            .iter()
            .filter(|s| scene.is_some_and(|i| i == s.id) || scene.is_none() && s.dialogue.iter().any(|l| l.spoken.as_ref().is_some_and(|k| made.contains_key(&k.id))))
            .flat_map(|s| s.dialogue.iter().enumerate().filter_map(move |(i, l)| p.recording(l).map(|r| json!({ "scene": s.id, "line": i, "start": l.start, "spoken_until": tenth(l.start + r.1) }))))
            .collect();
        if !said.is_empty() {
            out["spoken"] = said.into();
        }
        lost.dedup();
        if !lost.is_empty() {
            out["not_recorded"] = lost.into();
        }
    }

    /// Downloads the catalogue's sounds a scene uses; what couldn't be had.
    fn fetch_sounds(&self, scene: &str) -> Vec<String> {
        let mut keys: Vec<&str> = self.project.scene(scene).into_iter().flat_map(|s| &s.sounds).map(|s| s.sound.as_str()).collect();
        keys.sort();
        keys.dedup();
        let (http, dir) = (&*self.http, &*self.dir);
        std::thread::scope(|s| {
            let jobs: Vec<_> = keys.into_iter().filter_map(tunes::get).map(|t| s.spawn(move || t.fetch(http, dir).err())).collect();
            jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
        })
    }

    /// A clip out of the director's own keyframes.
    fn make_animation(&mut self, args: &Value) -> Result<Outcome, String> {
        let m: Moves = parse(args)?;
        let bytes = m.file()?;
        let slug: String = words(&m.name).into_iter().collect::<Vec<_>>().join("-").chars().filter(char::is_ascii).take(40).collect();
        let hash = bytes.iter().fold(0x811c9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(16777619));
        let path = self.clips.join(format!("{slug}-{hash:08x}.rbxm"));
        std::fs::create_dir_all(&self.clips).and_then(|_| std::fs::write(&path, &bytes)).map_err(|e| format!("{}: {e}", path.display()))?;
        // (a relative path is read from the project's folder)
        let file = path.strip_prefix(&self.dir).unwrap_or(&path).to_string_lossy().into_owned();
        let mut e = roblox::from_file(&file, &bytes)?.remove(0);
        e.creator = "The director".into();
        e.source = "made".into();
        e.keywords = args["about"].as_str().map(|a| words(a).into_iter().collect()).unwrap_or_default();
        e.categorise();
        // Made again: whoever played the old one plays this one.
        let old: Vec<u64> = self.project.animations.iter().filter(|o| o.source == "made" && o.name == e.name && o.info.rigs == e.info.rigs && o.id != e.id).map(|o| o.id).collect();
        let mut used = 0;
        for c in self.project.scenes.iter_mut().flat_map(|s| &mut s.animations).filter(|c| old.contains(&c.animation_id)) {
            c.animation_id = e.id;
            used += 1;
        }
        self.project.animations.retain(|o| !old.contains(&o.id));
        self.library.merge(e.clone());
        self.adopt_animations();
        let mut v = json!({ "ok": true, "animation_id": e.id, "name": e.name, "seconds": e.info.duration, "loop": e.info.looped });
        if used > 0 {
            v["replaced_in_scenes"] = used.into();
        }
        Ok(v.into())
    }

    /// Somebody doing one animation on the empty stage, in six moments.
    fn try_animation(&mut self, args: &Value) -> Result<Outcome, String> {
        let id = args["animation_id"].as_u64().ok_or("animation_id must be a whole number")?;
        let e = self.library.get(id).or(self.project.animation(id)).cloned().ok_or("no such animation; search for one first")?;
        let who = match args["character"].as_str() {
            Some(c) => self.project.character(c).ok_or_else(|| format!("no character '{c}'"))?.clone(),
            None => match self.project.characters.iter().find(|c| e.supports(c.rig)) {
                Some(c) => c.clone(),
                None => parse(&json!({ "id": "model", "name": "Model", "rig": e.info.rigs.first().copied().unwrap_or_default(), "avatar": { "kind": "outfit", "shirt": 607785314, "pants": 398633812 } }))?,
            },
        };
        let length = if e.info.duration > 0.0 { e.info.duration.min(30.0) } else { 3.0 };
        let mut p = self.project.clone();
        if p.character(&who.id).is_none() {
            p.characters.push(who.clone());
        }
        let from = p.duration();
        p.scenes.push(Scene {
            id: "~try".into(),
            title: e.name.clone(),
            environment: "studio".into(),
            duration: length.max(1.0) + 0.5,
            cast: vec![Placement { character: who.id.clone(), at: Spot::Point([0.0, 0.0]), facing: Some(Facing::Yaw(180.0)), face: None }],
            animations: vec![Clip { character: who.id.clone(), animation_id: id, start: 0.0, duration: length, speed: 1.0, looped: None, layer: Layer::Full, fade_in: 0.0, fade_out: 0.0, weight: 1.0 }],
            cameras: vec![Shot { start: 0.0, duration: length, kind: ShotKind::Static, subject: who.id.clone(), size: Size::Full, angle: 35.0, height: 0.5, fov: 50.0, ..Default::default() }],
            transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 },
            ..Default::default()
        });
        adopt_animations(&mut p, &self.library);
        let mut c = compile::Compiled::default();
        compile::scene(&p, &self.library, p.scenes.last().unwrap(), 0.0, &mut c);
        if !c.problems.is_empty() {
            return Err(c.problems.join("\n"));
        }
        let engine = self.engine.clone().ok_or("no engine is running here, so nothing can be shown")?;
        engine.show(&p, &self.library, &self.dir)?;
        let times: Vec<f32> = (0..6).map(|i| length * i as f32 / 6.0 + 0.02).collect();
        let seen = engine.sheet(&times.iter().map(|t| from + t).collect::<Vec<_>>(), [360, 360], "return true");
        if !self.project.characters.is_empty() {
            let _ = engine.show(&self.project, &self.library, &self.dir);
        }
        Ok(Outcome { value: json!({ "animation": e.name, "seconds": e.info.duration, "times": times.iter().map(|t| tenth(*t)).collect::<Vec<_>>(), "order": "left to right, then down" }), png: Some(seen?.0) })
    }

    fn map(&self, id: &str) -> Result<&Map, String> {
        self.project.maps.iter().find(|m| m.id == id).ok_or_else(|| format!("no map '{id}'; there is: {}", self.project.maps.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", ")))
    }

    fn make_map(&mut self, args: &Value, more: bool) -> Result<Outcome, String> {
        let m: Map = if more {
            let mut m = json!(self.map(string(args, "id")?)?);
            let mut out: Vec<(String, usize)> = Vec::new();
            for r in args["remove"].as_array().into_iter().flatten() {
                let (l, i) = (string(r, "list")?, r["index"].as_u64().ok_or("'index' must be a whole number")? as usize);
                if m[l].as_array().is_none_or(|a| i >= a.len()) {
                    return Err(format!("the map has no {l} {i}"));
                }
                out.push((l.into(), i));
            }
            out.sort();
            out.dedup();
            for (l, i) in out.iter().rev() {
                m[l].as_array_mut().unwrap().remove(*i);
            }
            for (k, v) in args.as_object().unwrap() {
                match k.as_str() {
                    "remove" | "id" => {}
                    "scenery" | "parts" | "marks" => m[k].as_array_mut().unwrap().extend(v.as_array().cloned().unwrap_or_default()),
                    _ => m[k] = v.clone(),
                }
            }
            parse(&m)?
        } else {
            parse(args)?
        };
        let bad = maps::problems(&self.project, &m);
        if !bad.is_empty() {
            return Err(bad.join("\n"));
        }
        let s = maps::set(&m);
        let id = m.id.clone();
        self.attempt(|p| {
            match p.maps.iter_mut().find(|o| o.id == m.id) {
                Some(o) => *o = m,
                None => p.maps.push(m),
            }
            Ok(())
        })?;
        Ok(json!({ "ok": true, "environment": id, "parts_in_all": s.pieces.len(), "marks": s.marks.iter().map(|k| format!("{} [{}, {}]{}", k.name, tenth(k.at[0]), tenth(k.at[1]), if k.seat.is_some() { " seat" } else { "" })).collect::<Vec<_>>() }).into())
    }

    /// The effect some arguments mean, in the project or not yet.
    pub fn effect(&self, args: &Value, id: Option<&str>) -> Result<Vfx, String> {
        let plain = |s: &str| -> String { words(s).into_iter().collect::<Vec<_>>().join("_").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(32).collect() };
        if let Some(id) = id.filter(|i| i.is_empty() || !i.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))) {
            return Err(format!("'{id}' can't be an id: letters, digits, _ and -"));
        }
        if let Some(asset) = args["asset_id"].as_u64() {
            let n = args["effect"].as_u64().unwrap_or(0) as usize;
            let mut v = vfx::from_asset(&*self.http, &*self.assets, asset, n, "")?;
            v.id = id.map_or_else(|| format!("{}_{}", plain(&v.name), asset % 1000), String::from);
            return Ok(v);
        }
        let key = args["vfx"].as_str().ok_or("which one? give 'vfx' from search_vfx, or 'asset_id'")?;
        if let Some(e) = vfx::get(key) {
            return Ok(e.taken(id.unwrap_or(key)));
        }
        let mut v = self.project.vfx.iter().find(|v| v.id == key).cloned().ok_or_else(|| format!("no effect '{key}'; search_vfx finds them"))?;
        v.id = id.unwrap_or(key).into();
        Ok(v)
    }

    /// Shows moments of a scene that is no part of the film.
    fn try_scene(&mut self, mut p: Project, s: Scene, times: &[f32], size: [u32; 2]) -> Result<Vec<u8>, String> {
        p.scenes.retain(|o| o.id != s.id);
        let from = p.duration();
        p.scenes.push(s);
        let mut c = compile::Compiled::default();
        compile::scene(&p, &self.library, p.scenes.last().unwrap(), 0.0, &mut c);
        if !c.problems.is_empty() {
            return Err(c.problems.join("\n"));
        }
        let engine = self.engine.clone().ok_or("no engine is running here, so nothing can be shown")?;
        engine.show(&p, &self.library, &self.dir)?;
        let seen = engine.sheet(&times.iter().map(|t| from + t).collect::<Vec<_>>(), size, "return true");
        if !self.project.characters.is_empty() {
            let _ = engine.show(&self.project, &self.library, &self.dir);
        }
        Ok(seen?.0)
    }

    /// An effect on the empty stage, at several moments.
    fn try_vfx(&mut self, args: &Value) -> Result<Outcome, String> {
        let v = self.effect(args, Some("try_vfx"))?;
        let mut p = self.project.clone();
        p.vfx.retain(|o| o.id != v.id);
        let who = p.characters.first().map(|c| c.id.clone());
        let on = args["on_character"] == true && who.is_some();
        let scale = args["scale"].as_f64().unwrap_or(1.0).clamp(0.05, 20.0) as f32;
        let (away, up) = vfx::extent(&v);
        let length = if v.burst { (v.seconds + 0.3).max(1.0) } else { v.seconds.clamp(1.0, 6.0) + 3.0 };
        let times: Vec<f32> = if v.burst { [0.02, 0.1, 0.22, 0.4, 0.62, 0.85].iter().map(|k| (k * v.seconds).max(0.03)).collect() } else { [0.15, 0.5, 0.8, 1.0].iter().map(|k| k * (length - 0.2)).collect() };
        let s = Scene {
            id: "~try".into(),
            environment: "studio".into(),
            duration: length,
            clock: Some(17.6),
            cast: who.iter().map(|w| Placement { character: w.clone(), at: Spot::Point(if on { [0.0, 0.0] } else { [(away * 0.3 * scale).clamp(3.0, 20.0), -1.0] }), facing: None, face: None }).collect(),
            effects: vec![Effect { kind: "vfx".into(), start: 0.0, duration: length, at: Some(Spot::Point([0.0, 0.0])), strength: 1.0, vfx: v.id.clone(), on: if on { who.unwrap_or_default() } else { String::new() }, height: 0.0, yaw: 0.0, scale, every: 0.0, color: parse(&args["color"])? }],
            // Nothing to see, but something to look at.
            objects: vec![parse(&json!({ "id": "eye", "at": [0.0, up * scale, 0.0], "solid": false, "parts": [{ "at": [0, 0, 0], "size": [0.05, 0.05, 0.05], "transparency": 1.0 }] }))?],
            cameras: vec![Shot { start: 0.0, duration: length, kind: ShotKind::Static, subject: "eye".into(), size: Size::Full, angle: 20.0, height: away * scale * 0.12, fov: 45.0, distance: away * scale, ..Default::default() }],
            transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 },
            ..Default::default()
        };
        let told = json!({ "name": v.name, "from": v.by, "once": v.burst, "seconds": tenth(v.seconds), "times": times.iter().map(|t| tenth(*t)).collect::<Vec<_>>(), "order": "left to right, then down" });
        p.vfx.push(v);
        Ok(Outcome { png: Some(self.try_scene(p, s, &times, [420, 320])?), value: told })
    }

    /// A set from above and from its marks.
    fn try_map(&mut self, args: &Value) -> Result<Outcome, String> {
        let id = string(args, "id")?;
        let set = sets::of(&self.project, id).ok_or_else(|| format!("no set '{id}'; there is: {}", compile::places(&self.project)))?;
        let marks: Vec<&sets::Mark> = set.marks.iter().filter(|m| m.seat.is_none()).chain(set.marks.iter().filter(|m| m.seat.is_some())).collect();
        let [x0, z0, x1, z1] = set.bounds;
        let wide = (x1 - x0).max(z1 - z0);
        let shot = |i: usize, subject: &str, angle: f32, height: f32, distance: f32| Shot { start: i as f32, duration: 1.0, kind: ShotKind::Static, subject: subject.into(), size: Size::Wide, angle, height, fov: 60.0, distance, ..Default::default() };
        let middle = marks.iter().min_by(|a, b| { let d = |m: &sets::Mark| (m.at[0] - (x0 + x1) / 2.0).hypot(m.at[1] - (z0 + z1) / 2.0); d(a).total_cmp(&d(b)) }).ok_or("the set has no marks to look from")?;
        let mut cameras = Vec::new();
        let mut views = Vec::new();
        if set.outdoors {
            cameras.push(shot(0, &middle.name, 30.0, wide * 0.55, wide * 0.7));
            views.push("from above".to_string());
        }
        for (k, m) in marks.iter().take(6 - cameras.len()).enumerate() {
            cameras.push(shot(cameras.len(), &m.name, [180.0, 25.0, 150.0, -30.0, 205.0, 60.0][k % 6], 2.0, if set.outdoors { 22.0 } else { (wide * 0.5).min(16.0) }));
            views.push(format!("at {}, looking {}", m.name, if k % 2 == 0 { "where somebody there looks" } else { "back at them" }));
        }
        let n = cameras.len();
        let s = Scene { id: "~try".into(), environment: id.into(), duration: n as f32, clock: args["clock"].as_f64().map(|c| c as f32).or(Some(set.clock)), cameras, transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 }, ..Default::default() };
        let times: Vec<f32> = (0..n).map(|i| i as f32 + 0.5).collect();
        let png = self.try_scene(self.project.clone(), s, &times, [480, 300])?;
        Ok(Outcome { value: json!({ "views": views, "order": "left to right, then down" }), png: Some(png) })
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

fn tenth(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

/// At most `n` of them, evenly picked.
fn spread(mut v: Vec<f32>, n: usize) -> Vec<f32> {
    v.sort_by(f32::total_cmp);
    if v.len() <= n { v } else { (0..n).map(|i| v[i * (v.len() - 1) / (n - 1)]).collect() }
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
    fn maps_are_made_dressed_and_played_on() {
        let mut s = studio(project());
        s.http = Arc::new(textures::tests::Haven);
        s.dir = std::env::temp_dir().join(format!("reel-maps-{}", std::process::id()));
        let found = s.call("search_textures", &json!({ "query": "brick" })).unwrap().value;
        assert_eq!(found["results"][0]["texture"], "red_brick");
        let map = json!({
            "id": "yard", "size": [60, 60], "ground": { "color": [255, 255, 255], "material": "texture:red_brick" },
            "scenery": [{ "kind": "tree", "at": [-20, -20] }, { "kind": "bench", "at": [10, 0] }],
            "marks": [{ "name": "gate", "at": [0, 20], "yaw": 0 }]
        });
        assert!(s.call("create_map", &map).err().unwrap().contains("import_texture"));
        let t = s.call("import_texture", &json!({ "texture": "red_brick", "studs": 6 })).unwrap().value;
        assert_eq!((&t["material"], &t["studs"]), (&json!("texture:red_brick"), &json!(6.0)));
        let r = s.call("create_map", &map).unwrap().value;
        assert_eq!(r["marks"].as_array().unwrap().len(), 3, "the bench has two seats: {r}");
        s.call("extend_map", &json!({ "id": "yard", "remove": [{ "list": "scenery", "index": 0 }], "scenery": [{ "kind": "rock", "at": [5, -20] }], "clock": 20 })).unwrap();
        let m = &s.project.maps[0];
        assert_eq!((m.scenery.len(), m.scenery[1].kind.as_str(), m.clock), (2, "rock", 20.0));
        assert!(s.call("extend_map", &json!({ "id": "yard", "scenery": [{ "kind": "dragon" }] })).is_err());
        s.call("write_scene", &json!({ "id": "s9", "environment": "yard", "duration": 4, "cast": [{ "character": "leo", "at": "gate" }], "cameras": [{ "start": 0, "duration": 4, "kind": "static", "subject": "leo" }] })).unwrap();
        // a place people stand on can't go while they do
        assert!(s.call("extend_map", &json!({ "id": "yard", "remove": [{ "list": "marks", "index": 0 }] })).is_err());
        let part = s.call("inspect_set", &json!({ "environment": "yard" })).unwrap().value["parts"][0].clone();
        assert_eq!(part[5], "texture:red_brick");
        s.call("edit_set_part", &json!({ "environment": "yard", "part": part[0], "material": "Sand", "size": [80, 1, 80] })).unwrap();
        assert_eq!(sets::of(&s.project, "yard").unwrap().pieces[0].s, [80.0, 1.0, 80.0]);
        assert_eq!(s.call("inspect_map", &json!({ "id": "yard" })).unwrap().value["scenery"][1]["index"], 1);
        let _ = std::fs::remove_dir_all(&s.dir);
    }

    #[test]
    fn effects_are_brought_in_and_used() {
        let mut s = studio(project());
        s.http = Arc::new(textures::tests::Haven);
        s.dir = std::env::temp_dir().join(format!("reel-vfx-{}", std::process::id()));
        let found = s.call("search_vfx", &json!({ "query": "explosion" })).unwrap().value;
        let key = found["results"][0]["vfx"].clone();
        let add = json!({ "scene": "s1", "kind": "vfx", "vfx": "boom", "start": 3, "at": [2, 2] });
        assert!(s.call("add_effect", &add).err().unwrap().contains("import_vfx"));
        s.call("import_vfx", &json!({ "vfx": key, "id": "boom" })).unwrap();
        assert!(s.dir.join("sprites").exists());
        s.call("add_effect", &add).unwrap();
        s.call("add_effect", &json!({ "scene": "s1", "kind": "vfx", "vfx": "boom", "start": 4, "on": "leo", "scale": 0.5, "color": [90, 160, 255] })).unwrap();
        assert!(s.call("add_effect", &json!({ "scene": "s1", "kind": "rain", "start": 3 })).is_err(), "rain needs a length");
        assert!(s.call("preview_vfx", &json!({ "vfx": "boom" })).err().unwrap().contains("no engine"));
        assert!(s.call("import_vfx", &json!({})).is_err());
        let _ = std::fs::remove_dir_all(&s.dir);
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
