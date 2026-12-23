//! The project file: what the user edits, what NIM writes, what is compiled.
//! Times are seconds from the start of the scene. Positions are studs on the
//! set's floor, `[x, z]`. A yaw of 0 looks towards -Z, as a Roblox CFrame does.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{library::AnimationEntry, voice::Take};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Rig {
    #[default]
    R15,
    R6,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub title: String,
    pub story: String,
    pub characters: Vec<Character>,
    /// The voice of narration, as in `Character::voice`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub narrator: String,
    /// Animations imported into this project, with their metadata.
    pub animations: Vec<AnimationEntry>,
    /// Models and places imported from files or Roblox.
    pub models: Vec<ImportedModel>,
    /// Particle effects brought into this project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vfx: Vec<Vfx>,
    /// Surfaces downloaded for it; a part wears one as `texture:<id>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<Texture>,
    /// Sets made for this film.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<Map>,
    pub scenes: Vec<Scene>,
    /// The picture the film is made for.
    pub frame: Frame,
    /// Changes to the built-in sets, by set and then by part
    /// (`Parts/12`). A set looks the same in every scene that plays on it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set_edits: BTreeMap<String, BTreeMap<String, PartEdit>>,
}

/// Shape, size and rate of the picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    /// Width to height, such as `16:9` or `9:16`.
    pub aspect: String,
    /// The shorter side in pixels: 1080 makes a 1920x1080 or a 1080x1920 film.
    pub resolution: u32,
    pub fps: u32,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { aspect: "16:9".into(), resolution: 1080, fps: 30 }
    }
}

impl Frame {
    /// Width over height; None for something that isn't a shape.
    pub fn ratio(&self) -> Option<f32> {
        let (w, h) = self.aspect.split_once(':')?;
        let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
        let r = w / h;
        (w > 0.0 && h > 0.0 && (0.4..=2.5).contains(&r)).then_some(r)
    }
    /// Pixels at a resolution, even as video needs them.
    pub fn at(&self, resolution: u32) -> [u32; 2] {
        let r = self.ratio().unwrap_or(16.0 / 9.0);
        let even = |v: f32| ((v / 2.0).round() as u32 * 2).clamp(160, 4096);
        let s = resolution.clamp(160, 2160) as f32;
        if r >= 1.0 { [even(s * r), even(s)] } else { [even(s), even(s / r)] }
    }
    pub fn size(&self) -> [u32; 2] {
        self.at(self.resolution)
    }
}

/// What was changed about one part of a built-in set.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartEdit {
    /// The part's centre, when it was moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 3]>,
    /// Degrees it was turned by.
    #[serde(skip_serializing_if = "is_zero")]
    pub yaw: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    /// Its size, before `scale`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transparency: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub rig: Rig,
    pub avatar: Avatar,
    /// Body height scale; children read as smaller than adults.
    #[serde(default = "one")]
    pub scale: f32,
    /// Who speaks for them, `EN-US.Mia`; empty for subtitles only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub voice: String,
    /// 1 is the actor's own; higher is younger, lower is bigger.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub pitch: f32,
    /// What is changed about the avatar and put on it.
    #[serde(default, skip_serializing_if = "Look::is_plain")]
    pub look: Look,
}

/// Everything about a character that comes on top of `Avatar`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Catalogue items they wear, bodies and heads among them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Worn>,
    /// Slots of the avatar's own that are taken off, by `avatar::SLOTS`, or
    /// `accessories`, `clothes`, `body`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
    /// Colours by `avatar::LIMBS`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, [u8; 3]>,
    /// Materials by limb, over the avatar's own surface.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, String>,
    /// Roblox's own body scales, by `avatar::BUILD`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub build: BTreeMap<String, f32>,
    /// Times the size of single limbs, `[wide, tall, deep]`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "each_sides")]
    pub shape: BTreeMap<String, [f32; 3]>,
    /// Things made from parts that they wear in every scene: `hold` says
    /// where, `at` is from there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<Object>,
    /// The animation they stand, walk, run or sit with, by name of the deed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub moves: BTreeMap<String, u64>,
    #[serde(skip_serializing_if = "is_zero")]
    pub transparency: f32,
    /// The colour they shine in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<[u8; 3]>,
}

impl Look {
    fn is_plain(&self) -> bool {
        *self == Look::default()
    }
}

/// A catalogue item on a character.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worn {
    pub id: u64,
    /// One of `avatar::SLOTS`.
    pub slot: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Studs, degrees and times its size away from how it is made; layered
    /// clothing can't be moved.
    #[serde(default, skip_serializing_if = "no_turn")]
    pub at: [f32; 3],
    #[serde(default, skip_serializing_if = "no_turn")]
    pub turn: [f32; 3],
    #[serde(default = "ones", skip_serializing_if = "is_ones", deserialize_with = "sides")]
    pub scale: [f32; 3],
    /// How far layered clothing stands off, -1 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub puff: Option<f32>,
}

/// Where a character's look comes from. Both are loaded by the engine from
/// Roblox through the public avatar and asset services.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Avatar {
    /// A Roblox account's current avatar.
    User { user_id: u64 },
    /// An outfit put together from catalog asset IDs.
    Outfit {
        #[serde(default)]
        shirt: u64,
        #[serde(default)]
        pants: u64,
        #[serde(default)]
        face: u64,
        #[serde(default)]
        hair: Vec<u64>,
        #[serde(default)]
        hats: Vec<u64>,
        #[serde(default = "default_skin")]
        skin: [u8; 3],
    },
}

fn default_skin() -> [u8; 3] {
    [234, 184, 146]
}
fn one() -> f32 {
    1.0
}
fn ones() -> [f32; 3] {
    [1.0; 3]
}
fn is_ones(v: &[f32; 3]) -> bool {
    *v == [1.0; 3]
}
fn level(v: &[f32; 2]) -> bool {
    *v == [0.0; 2]
}

/// A size as a whole or side by side: `2` or `[1, 2, 1]`.
pub fn sides<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; 3], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Sides {
        All(f32),
        Each([f32; 3]),
    }
    Ok(match Sides::deserialize(d)? {
        Sides::All(k) => [k; 3],
        Sides::Each(v) => v,
    })
}
fn each_sides<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, [f32; 3]>, D::Error> {
    #[derive(Deserialize)]
    struct One(#[serde(deserialize_with = "sides")] [f32; 3]);
    Ok(BTreeMap::<String, One>::deserialize(d)?.into_iter().map(|(k, v)| (k, v.0)).collect())
}
fn some_sides<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[f32; 3]>, D::Error> {
    sides(d).map(Some)
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportedModel {
    pub id: String,
    pub name: String,
    /// The .rbxm/.rbxmx/.rbxl/.rbxlx file in the project folder.
    pub file: String,
    /// The Roblox asset it came from, 0 for a local file.
    #[serde(default)]
    pub asset_id: u64,
    /// A whole place, usable as a scene's environment.
    #[serde(default)]
    pub environment: bool,
}

/// A place on the set: one of its named marks, or floor coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Spot {
    Mark(String),
    Point([f32; 2]),
}

/// A direction: degrees, or the character or mark to look at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Facing {
    Yaw(f32),
    Toward(String),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    pub title: String,
    pub environment: String,
    pub duration: f32,
    /// Hour of the day, 0-24.
    pub clock: Option<f32>,
    /// `neutral`, `warm`, `cold`, `sad`, `tense`, `dream`, `night`.
    pub mood: String,
    pub cast: Vec<Placement>,
    pub moves: Vec<Move>,
    pub animations: Vec<Clip>,
    pub cameras: Vec<Shot>,
    pub dialogue: Vec<Line>,
    pub sounds: Vec<Cue>,
    pub effects: Vec<Effect>,
    pub props: Vec<Prop>,
    /// Things built from parts for this scene.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<Object>,
    /// Lighting and sky, by `light::SETTINGS`; what is left out follows from
    /// the hour and the mood.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub light: BTreeMap<String, Setting>,
    /// What moves, turns, grows or changes by itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
    pub transition: Transition,
}

/// One setting of the light.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Setting {
    On(bool),
    Number(f32),
    Color([u8; 3]),
    Text(String),
}

/// One thing's own movement through a scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// `object:ID`, `object:ID#2` for one of its parts, `model:ID`,
    /// `set:Parts/12`, `character:ID` or `light`. There is one track for each.
    pub id: String,
    pub keys: Vec<Key>,
    /// Seconds into the scene that its first moment is at.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start: f32,
    /// `loop` begins again, `swing` goes back and forth; empty stays.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repeat: String,
    /// What it turns and grows around, from its origin and in its own
    /// directions: a door's hinge.
    #[serde(default, skip_serializing_if = "no_turn")]
    pub pivot: [f32; 3],
}

/// How something is at a moment; what is left out isn't touched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    pub time: f32,
    /// How it gets here from the moment before, one of `track::EASES`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ease: String,
    /// Studs from where it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<[f32; 3]>,
    /// Degrees around its own X, Y and Z; 720 is twice around.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<[f32; 3]>,
    /// Times its size.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some_sides")]
    pub scale: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// 0 as it is, 1 gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transparency: Option<f32>,
    /// Times how bright its lamps are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<f32>,
    /// For `light`: any of its numbers and colours.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub light: BTreeMap<String, Setting>,
}

/// Something put together from parts: a cake, a car, a throne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Where its origin stands: `[x, y, z]`, with y 0 on the floor; or from
    /// the place on the body that holds it.
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    /// Degrees it leans over around X and Z.
    #[serde(default, skip_serializing_if = "level")]
    pub tilt: [f32; 2],
    #[serde(default = "one")]
    pub scale: f32,
    /// Times its size along each of its own sides, on top of `scale`.
    #[serde(default = "ones", skip_serializing_if = "is_ones", deserialize_with = "sides")]
    pub stretch: [f32; 3],
    /// The character who has it, and where on the body (`avatar::HOLDS`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hold: String,
    /// How much it swings with the one who wears it, as cloth does.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sway: f32,
    /// People walk around it.
    #[serde(default = "yes")]
    pub solid: bool,
    pub parts: Vec<Brick>,
}

impl Default for Object {
    fn default() -> Self {
        Object { id: String::new(), name: String::new(), at: [0.0; 3], yaw: 0.0, tilt: [0.0; 2], scale: 1.0, stretch: [1.0; 3], on: String::new(), hold: String::new(), sway: 0.0, solid: true, parts: vec![] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Block,
    Ball,
    /// Stands upright: `size` is `[across, height, across]`.
    Cylinder,
    /// Slopes up towards +Z.
    Wedge,
}

/// One part of an object, placed from the object's origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brick {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub shape: Form,
    /// Its centre.
    pub at: [f32; 3],
    pub size: [f32; 3],
    /// Degrees around X, Y and Z.
    #[serde(default, skip_serializing_if = "no_turn")]
    pub turn: [f32; 3],
    #[serde(default = "grey")]
    pub color: [u8; 3],
    /// An Enum.Material name.
    #[serde(default = "plastic")]
    pub material: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub transparency: f32,
    /// How far it shines, in studs; 0 for not at all.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub light: f32,
    /// Writing on its front (-Z) face.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

fn no_turn(t: &[f32; 3]) -> bool {
    *t == [0.0; 3]
}
fn grey() -> [u8; 3] {
    [163, 162, 165]
}
fn plastic() -> String {
    "SmoothPlastic".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub character: String,
    pub at: Spot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<Facing>,
    /// A face (catalog ID) to wear in this scene instead of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub character: String,
    pub start: f32,
    /// Filled from the walking speed when left at 0.
    #[serde(default)]
    pub duration: f32,
    /// None turns in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Spot>,
    /// Which way to end up facing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<Facing>,
    /// Points to pass through; planned around furniture when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// Whole body. Two of these can't overlap on one character.
    #[default]
    Full,
    /// Everything above the hips, over whatever the legs are doing.
    Upper,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub character: String,
    pub animation_id: u64,
    pub start: f32,
    /// 0 plays the clip once through.
    #[serde(default)]
    pub duration: f32,
    #[serde(default = "one")]
    pub speed: f32,
    /// None keeps the animation's own loop setting.
    #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
    pub looped: Option<bool>,
    #[serde(default)]
    pub layer: Layer,
    #[serde(default = "fade")]
    pub fade_in: f32,
    #[serde(default = "fade")]
    pub fade_out: f32,
    #[serde(default = "one")]
    pub weight: f32,
}

fn fade() -> f32 {
    0.25
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShotKind {
    #[default]
    Static,
    PushIn,
    PullOut,
    /// Swings from `subject` to `subject2`.
    Pan,
    Orbit,
    /// Keeps its distance as the subject moves.
    Follow,
    CraneUp,
    CraneDown,
    /// Goes along `path`.
    Path,
    /// Slides sideways past the subject.
    Track,
    /// Past `subject2`'s shoulder onto `subject`.
    OverShoulder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    ExtremeClose,
    Close,
    #[default]
    Medium,
    Full,
    Wide,
    Establishing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub start: f32,
    pub duration: f32,
    #[serde(default)]
    pub kind: ShotKind,
    /// A character or a mark.
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject2: Option<String>,
    #[serde(default)]
    pub size: Size,
    /// Degrees around the subject from straight in front; positive is towards
    /// the subject's left.
    #[serde(default)]
    pub angle: f32,
    /// Studs above eye level.
    #[serde(default)]
    pub height: f32,
    #[serde(default = "fov")]
    pub fov: f32,
    #[serde(default)]
    pub handheld: bool,
    /// Studs from the subject, instead of what `size` stands for; 0 for that.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub distance: f32,
    /// Degrees the picture leans to a side.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f32,
    /// The field of view at its end; 0 for no zoom.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub zoom: f32,
    /// For `path`: where the camera itself is, moment by moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Stop>,
}

impl Default for Shot {
    fn default() -> Self {
        Shot { start: 0.0, duration: 0.0, kind: ShotKind::Static, subject: String::new(), subject2: None, size: Size::Medium, angle: 0.0, height: 0.0, fov: fov(), handheld: false, distance: 0.0, roll: 0.0, zoom: 0.0, path: vec![] }
    }
}

/// A moment of a camera's own way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    /// Seconds into the shot.
    pub time: f32,
    pub at: [f32; 3],
    /// The point it looks at; without one, the shot's subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov: Option<f32>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f32,
}

fn fov() -> f32 {
    50.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Empty for narration.
    #[serde(default)]
    pub character: String,
    pub start: f32,
    pub duration: f32,
    pub text: String,
    /// One of `voice::TONES`; empty for neutral.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
    /// The recording made of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<Spoken>,
}

/// A line's recording: good for as long as the voice, the tone and the words
/// are those it was made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spoken {
    pub id: String,
    pub seconds: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// A name from the sound list, or `asset:<id>`.
    pub sound: String,
    pub start: f32,
    /// 0 plays it once through.
    #[serde(default)]
    pub duration: f32,
    #[serde(default = "volume")]
    pub volume: f32,
    #[serde(default)]
    pub looped: bool,
}

fn volume() -> f32 {
    0.5
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// `rain`, `snow`, `leaves`, `dust`, `confetti`, `sparkles`, `shake`,
    /// `flash`, `spotlight`, or `vfx` for an effect of the project.
    pub kind: String,
    pub start: f32,
    #[serde(default)]
    pub duration: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Spot>,
    #[serde(default = "one")]
    pub strength: f32,
    /// The rest is for `vfx`: which one, by its id in the project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vfx: String,
    /// A character it goes along with, instead of `at`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on: String,
    /// Studs above the floor, or the feet of who it is on.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub height: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub yaw: f32,
    /// Times its size.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// A burst goes off again after so many seconds; 0 for once.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub every: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

/// A particle effect, as `vfx.rs` reads it: data, never a script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vfx {
    pub id: String,
    pub name: String,
    /// Whom it is from, and where.
    #[serde(default)]
    pub by: String,
    /// It is over after one go.
    #[serde(default)]
    pub burst: bool,
    /// How long one go is to be seen.
    #[serde(default)]
    pub seconds: f32,
    /// How far its middle belongs above the floor.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lift: f32,
    pub spec: serde_json::Value,
}

/// A surface from Poly Haven, as image files in the project's folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texture {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub by: String,
    /// How many studs one tile covers.
    pub studs: f32,
    /// `color`, `normal` and `rough`, with the address each came from.
    pub maps: BTreeMap<String, String>,
}

/// A set made for this film: ground, a room if it is one, scenery by name
/// and parts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The floor people can walk on, `[along x, along z]` around the middle.
    pub size: [f32; 2],
    pub clock: f32,
    pub ground: Surface,
    /// Four walls and a ceiling; without it the map is outdoors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room: Option<Room>,
    pub scenery: Vec<Scenery>,
    pub parts: Vec<Brick>,
    pub marks: Vec<MapMark>,
}

impl Default for Map {
    fn default() -> Self {
        Map { id: String::new(), name: String::new(), about: String::new(), size: [120.0, 120.0], clock: 14.0, ground: Surface { color: [108, 156, 80], material: "Grass".into() }, room: None, scenery: vec![], parts: vec![], marks: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    #[serde(default = "grey")]
    pub color: [u8; 3],
    #[serde(default = "plastic")]
    pub material: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub height: f32,
    pub walls: Surface,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<Surface>,
    /// How bright its lamps are; 0 for none.
    pub light: f32,
    pub openings: Vec<Opening>,
}

impl Default for Room {
    fn default() -> Self {
        Room { height: 13.0, walls: Surface { color: [226, 219, 200], material: "Plaster".into() }, ceiling: None, light: 1.0, openings: vec![] }
    }
}

/// A door or window in one of a room's walls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// `north` is -Z, `south` +Z, `east` +X and `west` -X.
    pub wall: String,
    /// `door`, `window` or `gap`.
    pub kind: String,
    /// Along the wall, from its middle.
    #[serde(default)]
    pub at: f32,
    #[serde(default)]
    pub width: f32,
}

/// Something ready-made: a tree, a house, a bench.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scenery {
    pub kind: String,
    #[serde(default)]
    pub at: [f32; 2],
    #[serde(default, skip_serializing_if = "is_zero")]
    pub yaw: f32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// How many of them, each `step` further on, or strewn over `area`.
    #[serde(default = "single", skip_serializing_if = "is_single")]
    pub count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<[f32; 2]>,
    /// `[x0, z0, x1, z1]`; marks are left free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapMark {
    pub name: String,
    pub at: [f32; 2],
    #[serde(default)]
    pub yaw: f32,
    /// The top of a seat, for marks that are sat on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<f32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn single() -> u32 {
    1
}
fn is_single(n: &u32) -> bool {
    *n == 1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub model: String,
    /// Its own name in the scene; the model's when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Where it stands, or from the place on the body that holds it.
    #[serde(default)]
    pub at: [f32; 3],
    /// Who has it and where, as an object.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hold: String,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default, skip_serializing_if = "level")]
    pub tilt: [f32; 2],
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// Times its size along each of its own sides, on top of `scale`.
    #[serde(default = "ones", skip_serializing_if = "is_ones", deserialize_with = "sides")]
    pub stretch: [f32; 3],
    #[serde(default = "yes")]
    pub anchored: bool,
}

impl Default for Prop {
    fn default() -> Self {
        Prop { model: String::new(), id: String::new(), at: [0.0; 3], on: String::new(), hold: String::new(), yaw: 0.0, tilt: [0.0; 2], scale: 1.0, stretch: [1.0; 3], anchored: true }
    }
}

impl Prop {
    /// What it goes by in its scene.
    pub fn name(&self) -> &str {
        if self.id.is_empty() { &self.model } else { &self.id }
    }
    /// Times its size along each side.
    pub fn size(&self) -> [f32; 3] {
        self.stretch.map(|v| v * self.scale)
    }
}

/// How a scene comes in and goes out: `cut`, `fade`, `white`, `wipe`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transition {
    pub enter: String,
    pub exit: String,
    pub seconds: f32,
}

impl Default for Transition {
    fn default() -> Self {
        Transition { enter: "fade".into(), exit: "fade".into(), seconds: 0.6 }
    }
}

impl Project {
    pub fn duration(&self) -> f32 {
        self.scenes.iter().map(|s| s.duration).sum()
    }
    pub fn character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }
    /// How a line is to be spoken; None when nobody gives it a voice.
    pub fn take(&self, l: &Line) -> Option<Take> {
        let (voice, pitch) = match self.character(&l.character) {
            Some(c) => (&c.voice, c.pitch),
            None => (&self.narrator, 1.0),
        };
        (!voice.is_empty() && l.text.chars().any(char::is_alphanumeric)).then(|| Take { voice: voice.clone(), tone: l.tone.clone(), pitch, text: l.text.clone() })
    }
    /// Its recording and how long that is, if there is one that still fits.
    pub fn recording(&self, l: &Line) -> Option<(String, f32)> {
        let take = self.take(l)?;
        l.spoken.as_ref().filter(|s| s.id == take.id()).map(|s| (take.uri(), s.seconds))
    }
    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }
    pub fn scene_mut(&mut self, id: &str) -> Option<&mut Scene> {
        self.scenes.iter_mut().find(|s| s.id == id)
    }
    pub fn animation(&self, id: u64) -> Option<&AnimationEntry> {
        self.animations.iter().find(|a| a.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames() {
        let f = |a: &str, r| Frame { aspect: a.into(), resolution: r, fps: 30 };
        assert_eq!(f("16:9", 1080).size(), [1920, 1080]);
        assert_eq!(f("9:16", 1080).size(), [1080, 1920]);
        assert_eq!(f("1:1", 720).size(), [720, 720]);
        assert_eq!(f("21:9", 1080).size(), [2520, 1080]);
        assert_eq!(f("4:5", 1080).size(), [1080, 1350]);
        assert!(f("wide", 720).ratio().is_none() && f("1:9", 720).ratio().is_none());
        // a project from before there was a format opens
        let p: Project = serde_json::from_str("{\"title\":\"x\"}").unwrap();
        assert_eq!(p.frame, Frame::default());
    }
}
