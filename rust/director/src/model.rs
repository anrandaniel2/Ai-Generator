//! The project file: what the user edits, what NIM writes, what is compiled.
//! Times are seconds from the start of the scene. Positions are studs on the
//! set's floor, `[x, z]`. A yaw of 0 looks towards -Z, as a Roblox CFrame does.

use serde::{Deserialize, Serialize};

use crate::library::AnimationEntry;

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
    /// Animations imported into this project, with their metadata.
    pub animations: Vec<AnimationEntry>,
    /// Models and places imported from files or Roblox.
    pub models: Vec<ImportedModel>,
    pub scenes: Vec<Scene>,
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
    pub transition: Transition,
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
    /// `flash`, `spotlight`.
    pub kind: String,
    pub start: f32,
    pub duration: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Spot>,
    #[serde(default = "one")]
    pub strength: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub model: String,
    pub at: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    #[serde(default = "yes")]
    pub anchored: bool,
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
