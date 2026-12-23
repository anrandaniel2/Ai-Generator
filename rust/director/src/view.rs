//! Looking around a film while it is being made: a free camera, finding what
//! a finger points at, handles to move and turn it with, and the change to
//! the project that follows. All of it is arithmetic on the project; the
//! engine only gets a camera and some lines to draw.
//!
//! Positions here are the scene's own; `Eye::x` is where its set stands.
//! Points on the screen are 0 to 1 from the top left.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rbx_dom_weak::{types::{Matrix3, Variant}, ustr};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    clip,
    compile::{self, Compiled, Motion},
    library::Library,
    live::Show,
    model::*,
    sets::{self, mul, yawed},
};

type V = [f32; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn by(a: V, k: f32) -> V {
    a.map(|v| v * k)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
/// By the transpose: into a turned box's own directions.
fn unmul(m: Matrix3, v: V) -> V {
    [m.x.x * v[0] + m.y.x * v[1] + m.z.x * v[2], m.x.y * v[0] + m.y.y * v[1] + m.z.y * v[2], m.x.z * v[0] + m.y.z * v[1] + m.z.z * v[2]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Character,
    Object,
    /// An imported model.
    Model,
    /// A part of the set.
    Part,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Its box: middle, size and turn.
    pub c: V,
    pub s: V,
    pub turn: Matrix3,
    pub yaw: f32,
}

impl Item {
    fn corners(&self) -> [V; 8] {
        std::array::from_fn(|i| {
            let k = |b: usize, s: f32| if i >> b & 1 == 1 { s / 2.0 } else { -s / 2.0 };
            add(self.c, mul(self.turn, [k(0, self.s[0]), k(1, self.s[1]), k(2, self.s[2])]))
        })
    }

    /// How far along a ray it is hit.
    fn hit(&self, from: V, dir: V) -> Option<f32> {
        let (o, d) = (unmul(self.turn, sub(from, self.c)), unmul(self.turn, dir));
        let (mut near, mut far) = (0.0f32, f32::MAX);
        for i in 0..3 {
            // (a thumb is wide: thin things are a little thicker to it)
            let h = (self.s[i] / 2.0).max(0.12);
            if d[i].abs() < 1e-6 {
                if o[i].abs() > h {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-h - o[i]) / d[i], (h - o[i]) / d[i]);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        // (from inside a room's walls, its box isn't in the way)
        (near <= far && near > 0.01).then_some(near)
    }

    /// Floors and skies: there to stand on, not to be taken hold of.
    fn ground(&self) -> bool {
        self.kind == Kind::Part && self.s[1] < 2.0 && self.s[0] * self.s[2] > 600.0
    }

    /// The name of its model in the place, and of its part when it is one.
    fn place(&self, scene: &str, set: &str) -> (String, String) {
        match self.id.split_once(':') {
            Some(("object", id)) => (format!("prop:{scene}:{id}"), String::new()),
            Some(("model", id)) => (format!("prop:{scene}:{id}"), String::new()),
            Some(("part", key)) => (set.into(), key.into()),
            _ => (String::new(), self.id.trim_start_matches("character:").into()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Camera {
    pos: V,
    yaw: f32,
    pitch: f32,
}

const FOV: f32 = 60.0;

impl Camera {
    fn axes(&self) -> (V, V, V) {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let ahead = [-sy * cp, sp, -cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [sy * sp, cp, cy * sp];
        (right, up, ahead)
    }
    /// Along the screen and into it.
    fn local(&self, p: V) -> V {
        let (r, u, a) = self.axes();
        let d = sub(p, self.pos);
        [dot(d, r), dot(d, u), dot(d, a)]
    }
    fn screen(q: V, aspect: f32) -> [f32; 2] {
        let t = (FOV.to_radians() / 2.0).tan() * q[2].max(1e-3);
        [0.5 + q[0] / (t * aspect) / 2.0, 0.5 - q[1] / t / 2.0]
    }
    fn ray(&self, at: [f32; 2], aspect: f32) -> V {
        let (r, u, a) = self.axes();
        let t = (FOV.to_radians() / 2.0).tan();
        let d = add(a, add(by(r, (at[0] * 2.0 - 1.0) * t * aspect), by(u, (1.0 - at[1] * 2.0) * t)));
        by(d, 1.0 / len(d))
    }
    fn towards(pos: V, at: V) -> Camera {
        let d = sub(at, pos);
        Camera { pos, yaw: (-d[0]).atan2(-d[2]), pitch: d[1].atan2(d[0].hypot(d[2])) }
    }
}

/// A line to draw over the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub color: [u8; 4],
    /// In thousandths of the picture's height.
    pub width: f32,
}

/// What the engine should do for this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eye {
    /// The film is looked at in a loop, scene by scene.
    pub on: bool,
    /// Position, a point looked at and the field of view, in the place.
    pub camera: Option<[f32; 7]>,
    pub lines: Vec<Line>,
    pub seek: Option<f32>,
    /// Arguments for the client's `ReelNudge`, when something is held.
    pub nudge: Option<Nudge>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Nudge {
    pub model: String,
    pub part: String,
    pub by: V,
    pub yaw: f32,
    pub pivot: V,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// Over the floor, at the height it was taken hold of.
    Floor(V),
    /// Along one direction, from this far along it.
    Axis(usize, f32),
    Ring(f32),
}

#[derive(Clone, Copy, Debug)]
enum Touch {
    Look([f32; 2], f32),
    Hold(Grip),
}

struct Scene3 {
    id: String,
    title: String,
    set: String,
    x: f32,
    t0: f32,
    dur: f32,
    outdoors: bool,
    bounds: [f32; 4],
    items: Vec<Item>,
    /// `(id, name, size, way)`.
    people: Vec<(String, String, V, Motion)>,
}

pub struct View {
    /// The film is looked at through here, not through its own cameras.
    pub on: bool,
    /// Through the film's camera all the same.
    pub film: bool,
    /// The camera goes where the director is working.
    pub follow: bool,
    pub snap: bool,
    scenes: Vec<Scene3>,
    scene: String,
    now: Camera,
    want: Camera,
    walk: V,
    selected: String,
    touch: Option<Touch>,
    held: (V, f32),
    /// Let go of, until the film shows the change.
    settling: bool,
    /// Things that just appeared or changed, and how long they still glow.
    glow: HashMap<String, f32>,
    /// Seconds into the scene.
    pub time: f32,
    jump: Option<f32>,
    deaf: u8,
    boxes: HashMap<String, (V, V)>,
    /// Counts what `list` would answer differently.
    pub revision: u64,
    /// Seconds since the user last touched anything, and since the camera
    /// followed the director to this scene.
    idle: f32,
    dwell: f32,
}

impl Default for View {
    fn default() -> Self {
        let c = Camera::towards([14.0, 9.0, 20.0], [0.0, 3.0, 0.0]);
        View {
            on: false,
            film: false,
            follow: true,
            snap: true,
            scenes: vec![],
            scene: String::new(),
            now: c,
            want: c,
            walk: [0.0; 3],
            selected: String::new(),
            touch: None,
            held: ([0.0; 3], 0.0),
            settling: false,
            glow: HashMap::new(),
            time: 0.0,
            jump: None,
            deaf: 0,
            boxes: HashMap::new(),
            revision: 0,
            idle: 99.0,
            dwell: 99.0,
        }
    }
}

const GLOW: f32 = 1.6;
const AXES: [[u8; 4]; 3] = [[255, 92, 92, 255], [122, 230, 120, 255], [96, 160, 255, 255]];
const LIT: [u8; 4] = [255, 255, 255, 255];

/// Middle and size of an imported model, as its file has it.
fn file_box(file: &Path) -> Option<(V, V)> {
    let dom = clip::read_dom(&std::fs::read(file).ok()?).ok()?;
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in dom.descendants() {
        let (Some(Variant::CFrame(c)), Some(Variant::Vector3(s))) = (i.properties.get(&ustr("CFrame")), i.properties.get(&ustr("Size"))) else { continue };
        let h = sets::reach(c.orientation, [s.x, s.y, s.z]);
        for (k, v) in [c.position.x, c.position.y, c.position.z].into_iter().enumerate() {
            lo[k] = lo[k].min(v - h[k]);
            hi[k] = hi[k].max(v + h[k]);
        }
    }
    (lo[0] <= hi[0]).then(|| ([0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0), [0, 1, 2].map(|i| hi[i] - lo[i])))
}

impl View {
    /// Takes in the project as it now is.
    pub fn load(&mut self, project: &Project, c: &Compiled, show: &Show, dir: &Path) {
        let before: BTreeMap<String, Item> = self.at().map(|s| s.items.iter().map(|i| (i.id.clone(), i.clone())).collect()).unwrap_or_default();
        let people: Vec<String> = self.at().map(|s| s.people.iter().map(|p| p.0.clone()).collect()).unwrap_or_default();
        let first = self.scenes.is_empty();
        let when = self.at().map(|s| (s.t0, s.dur));
        self.scenes = c
            .scenes
            .iter()
            .map(|r| {
                let s = project.scene(&r.id);
                let set = sets::of(project, &r.set);
                let mut items = Vec::new();
                for p in set.iter().flat_map(|s| &s.pieces) {
                    items.push(Item { id: format!("part:{}", p.key()), name: p.name.clone(), kind: Kind::Part, c: p.c, s: p.s, turn: p.turn, yaw: project.set_edits.get(&r.set).and_then(|e| e.get(&p.key())).map_or(0.0, |e| e.yaw) });
                }
                for o in s.iter().flat_map(|s| &s.objects) {
                    // the box in the object's own directions, then turned
                    let (c, size) = sets::bounds(&sets::object(&Object { at: [0.0; 3], yaw: 0.0, ..o.clone() }));
                    let turn = yawed(o.yaw);
                    items.push(Item { id: format!("object:{}", o.id), name: if o.name.is_empty() { o.id.clone() } else { o.name.clone() }, kind: Kind::Object, c: add(o.at, mul(turn, c)), s: size, turn, yaw: o.yaw });
                }
                for (i, p) in s.iter().flat_map(|s| s.props.iter().enumerate()) {
                    let Some(m) = project.models.iter().find(|m| m.id == p.model) else { continue };
                    let (c, size) = *self.boxes.entry(m.file.clone()).or_insert_with(|| file_box(&dir.join(&m.file)).unwrap_or(([0.0, 1.0, 0.0], [2.0; 3])));
                    let turn = yawed(p.yaw);
                    items.push(Item { id: format!("model:{}#{i}", p.model), name: m.name.clone(), kind: Kind::Model, c: add(p.at, mul(turn, c)), s: size, turn, yaw: p.yaw });
                }
                let people = r
                    .actors
                    .iter()
                    .filter_map(|a| {
                        let c = project.character(&a.id)?;
                        let tall = if c.rig == Rig::R6 { 5.0 } else { 5.6 * c.scale };
                        Some((a.id.clone(), c.name.clone(), [2.6 * c.scale, tall, 1.8 * c.scale], a.motion.clone()))
                    })
                    .collect();
                let bounds = set.as_ref().map_or([-500.0, -500.0, 500.0, 500.0], |s| s.bounds);
                Scene3 { id: r.id.clone(), title: r.title.clone(), set: r.set.clone(), x: show.origin(&r.set), t0: r.t0, dur: r.dur, outdoors: r.outdoors, bounds, items, people }
            })
            .collect();
        self.revision += 1;
        self.settling = false;
        if !matches!(self.touch, Some(Touch::Hold(_))) {
            self.held = ([0.0; 3], 0.0);
        }
        if self.at().is_none() || self.scene == compile::LINEUP && self.scenes[0].id != compile::LINEUP {
            if let Some(id) = self.scenes.first().map(|s| s.id.clone()) {
                self.enter(&id);
            }
        } else if !first {
            let s = self.at().unwrap();
            // The scene may have moved along the film.
            if when != Some((s.t0, s.dur)) {
                self.jump = Some(self.time);
            }
            let s = self.at().unwrap();
            let fresh: Vec<String> = s
                .items
                .iter()
                .filter(|i| before.get(&i.id) != Some(*i))
                .map(|i| i.id.clone())
                .chain(s.people.iter().filter(|p| !people.contains(&p.0)).map(|p| format!("character:{}", p.0)))
                .collect();
            // (a whole new set isn't news part by part)
            if fresh.len() < 40 {
                self.glow.extend(fresh.into_iter().map(|id| (id, GLOW)));
            }
        }
        if !self.selected.is_empty() && self.item(&self.selected.clone()).is_none() {
            self.selected.clear();
        }
    }

    fn at(&self) -> Option<&Scene3> {
        self.scenes.iter().find(|s| s.id == self.scene)
    }

    pub fn scene(&self) -> &str {
        &self.scene
    }

    /// Goes to a scene, to a place with a view of its people.
    pub fn enter(&mut self, id: &str) {
        if !self.scenes.iter().any(|s| s.id == id) || self.scene == id {
            return;
        }
        self.scene = id.into();
        self.selected.clear();
        self.glow.clear();
        self.touch = None;
        self.held = ([0.0; 3], 0.0);
        self.jump = Some(0.0);
        self.time = 0.0;
        self.revision += 1;
        let s = self.at().unwrap();
        let n = s.people.len().max(1) as f32;
        let sum = s.people.iter().fold([0.0, 0.0], |a, p| [a[0] + p.3.at[0], a[1] + p.3.at[1]]);
        let mid = [sum[0] / n, 3.0, sum[1] / n];
        let far = s.people.iter().map(|p| (p.3.at[0] - mid[0]).hypot(p.3.at[1] - mid[2])).fold(6.0, f32::max).min(26.0);
        let pos = self.inside([mid[0] + far * 0.9, 5.0 + far * 0.35, mid[2] + far * 1.5]);
        self.now = Camera::towards(pos, mid);
        self.want = self.now;
    }

    /// Keeps a starting point within a room's walls.
    fn inside(&self, p: V) -> V {
        match self.at() {
            Some(s) if !s.outdoors => [p[0].clamp(s.bounds[0] + 1.0, s.bounds[2] - 1.0), p[1].min(9.0), p[2].clamp(s.bounds[1] + 1.0, s.bounds[3] - 1.0)],
            _ => p,
        }
    }

    fn person(p: &(String, String, V, Motion), t: f32) -> Item {
        let at = p.3.position(t);
        let seat = p.3.seats.iter().find(|s| t >= s[0] - 0.1 && t <= s[1]).map(|s| s[2]);
        let (low, tall) = seat.map_or((0.0, p.2[1]), |h| (h * 0.2, p.2[1] * 0.62 + h * 0.8));
        let yaw = p.3.facing(t);
        Item { id: format!("character:{}", p.0), name: p.1.clone(), kind: Kind::Character, c: [at[0], low + tall / 2.0, at[1]], s: [p.2[0], tall, p.2[2]], turn: yawed(yaw), yaw }
    }

    pub fn item(&self, id: &str) -> Option<Item> {
        let s = self.at()?;
        match id.strip_prefix("character:") {
            Some(who) => s.people.iter().find(|p| p.0 == who).map(|p| Self::person(p, self.time)),
            None => s.items.iter().find(|i| i.id == id).cloned(),
        }
    }

    /// The selected thing where the finger has it.
    fn in_hand(&self) -> Option<Item> {
        let mut i = self.item(&self.selected)?;
        i.c = add(i.c, self.held.0);
        i.turn = sets::mul3(yawed(self.held.1), i.turn);
        Some(i)
    }

    pub fn pick(&self, at: [f32; 2], aspect: f32) -> Option<Item> {
        let s = self.at()?;
        let dir = self.now.ray(at, aspect);
        let mut best: Option<(f32, Item)> = None;
        for i in s.items.iter().filter(|i| !i.ground()).cloned().chain(s.people.iter().map(|p| Self::person(p, self.time))) {
            if let Some(d) = i.hit(self.now.pos, dir) {
                // someone in a chair comes before the chair
                let d = if i.kind == Kind::Character { d - 1.2 } else { d };
                if best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, i));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn select(&mut self, id: &str) {
        self.selected = if self.item(id).is_some() { id.into() } else { String::new() };
        self.held = ([0.0; 3], 0.0);
        self.revision += 1;
    }

    /// A finger has hold of something.
    pub fn holding(&self) -> bool {
        matches!(self.touch, Some(Touch::Hold(_)))
    }

    pub fn selected(&self) -> &str {
        &self.selected
    }

    /// Flies to a thing.
    pub fn focus(&mut self, id: &str) {
        let Some(i) = self.item(id) else { return };
        let (_, _, ahead) = Camera { pitch: -0.32, ..self.want }.axes();
        let dist = (len(i.s) * 1.3 + 3.0).clamp(5.0, 70.0);
        let pos = self.inside(sub(i.c, by(ahead, dist)));
        self.want = Camera::towards([pos[0], pos[1].max(1.0), pos[2]], i.c);
        // the short way round
        self.want.yaw = self.now.yaw + (self.want.yaw - self.now.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    }

    /// The director has just worked on this.
    pub fn attend(&mut self, scene: &str, id: &str) {
        if !self.follow || self.idle < 4.0 {
            return;
        }
        if self.scene != scene {
            // Several may be at work at once: stay a while with each.
            if self.dwell < 5.0 {
                return;
            }
            self.enter(scene);
            self.dwell = 0.0;
        }
        if !id.is_empty() && self.scene == scene {
            self.focus(id);
            self.glow.insert(id.into(), GLOW);
        }
    }

    fn reach(&self, i: &Item) -> f32 {
        len(sub(i.c, self.now.pos)) * 0.16
    }

    /// Screen distance in shares of the height.
    fn near(p: [f32; 2], q: [f32; 2], aspect: f32) -> f32 {
        ((p[0] - q[0]) * aspect).hypot(p[1] - q[1])
    }

    fn grip(&self, at: [f32; 2], aspect: f32) -> Option<Grip> {
        let i = self.item(&self.selected)?;
        let l = self.reach(&i);
        let on = |p: V| {
            let q = self.now.local(p);
            (q[2] > 0.1).then(|| Camera::screen(q, aspect))
        };
        for (k, _) in AXES.iter().enumerate().filter(|a| a.0 != 1 || i.kind != Kind::Character) {
            let mut d = [0.0; 3];
            d[k] = 1.0;
            for step in 3..=11 {
                if on(add(i.c, by(d, l * step as f32 / 10.0))).is_some_and(|p| Self::near(p, at, aspect) < 0.035) {
                    return Some(Grip::Axis(k, self.along(&i, k, at, aspect)?));
                }
            }
        }
        for a in 0..48 {
            let (s, c) = (a as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            if on(add(i.c, [s * l * 0.7, 0.0, c * l * 0.7])).is_some_and(|p| Self::near(p, at, aspect) < 0.028) {
                return Some(Grip::Ring(self.around(&i, at, aspect)?));
            }
        }
        let hit = self.pick(at, aspect)?;
        if hit.id != i.id {
            return None;
        }
        let dir = self.now.ray(at, aspect);
        let p = add(self.now.pos, by(dir, i.hit(self.now.pos, dir)?));
        Some(Grip::Floor(p))
    }

    /// How far along an axis through the item the ray passes closest.
    fn along(&self, i: &Item, axis: usize, at: [f32; 2], aspect: f32) -> Option<f32> {
        let d = self.now.ray(at, aspect);
        let mut a = [0.0; 3];
        a[axis] = 1.0;
        let w = sub(i.c, self.now.pos);
        let b = dot(a, d);
        let den = 1.0 - b * b;
        (den > 1e-3).then(|| (b * dot(d, w) - dot(a, w)) / den)
    }

    fn on_floor(&self, height: f32, at: [f32; 2], aspect: f32) -> Option<V> {
        let d = self.now.ray(at, aspect);
        let t = (height - self.now.pos[1]) / d[1];
        (d[1].abs() > 1e-3 && t > 0.0 && t < 400.0).then(|| add(self.now.pos, by(d, t)))
    }

    fn around(&self, i: &Item, at: [f32; 2], aspect: f32) -> Option<f32> {
        let p = self.on_floor(i.c[1], at, aspect)?;
        Some((p[0] - i.c[0]).atan2(p[2] - i.c[2]).to_degrees())
    }

    /// One finger. Answers the change to make when it lets go of something.
    pub fn touch(&mut self, phase: &str, at: [f32; 2], aspect: f32) -> Option<Edit> {
        self.idle = 0.0;
        match (phase, self.touch) {
            ("down", _) => {
                self.held = ([0.0; 3], 0.0);
                self.touch = Some(self.grip(at, aspect).map_or(Touch::Look(at, 0.0), Touch::Hold));
                None
            }
            ("move", Some(Touch::Look(from, far))) => {
                let k = FOV.to_radians();
                let d = [at[0] - from[0], at[1] - from[1]];
                self.want.yaw += d[0] * k * aspect;
                self.want.pitch = (self.want.pitch + d[1] * k).clamp(-1.5, 1.5);
                self.touch = Some(Touch::Look(at, far + (d[0] * aspect).hypot(d[1])));
                None
            }
            ("move", Some(Touch::Hold(g))) => {
                let i = self.item(&self.selected)?;
                let snap = |v: f32, to: f32| if self.snap { (v / to).round() * to } else { v };
                match g {
                    Grip::Floor(p) => {
                        let q = self.on_floor(p[1], at, aspect)?;
                        self.held.0 = [snap(q[0] - p[0], 0.25), 0.0, snap(q[2] - p[2], 0.25)];
                    }
                    Grip::Axis(k, from) => {
                        let d = (self.along(&i, k, at, aspect)? - from).clamp(-300.0, 300.0);
                        self.held.0 = [0.0; 3];
                        self.held.0[k] = snap(d, 0.25);
                    }
                    Grip::Ring(from) => {
                        let d = (self.around(&i, at, aspect)? - from + 540.0).rem_euclid(360.0) - 180.0;
                        self.held.1 = snap(d, 15.0);
                    }
                }
                None
            }
            // A finger that hardly moved was a tap.
            ("up", Some(Touch::Look(_, far))) => {
                self.touch = None;
                if far < 0.02 {
                    let id = self.pick(at, aspect).map(|i| i.id).unwrap_or_default();
                    self.select(&id);
                }
                None
            }
            ("up", Some(Touch::Hold(_))) => {
                self.touch = None;
                let (d, yaw) = self.held;
                if len(d) < 0.01 && yaw.abs() < 0.1 {
                    return None;
                }
                self.settling = true;
                Some(Edit { by: Some(d), turn: Some(yaw), ..Default::default() })
            }
            _ => {
                self.touch = None;
                self.held = ([0.0; 3], 0.0);
                None
            }
        }
    }

    /// The change couldn't be made: back where it was.
    pub fn put_back(&mut self) {
        self.settling = false;
        self.held = ([0.0; 3], 0.0);
    }

    /// Two fingers: slides the camera and moves it closer.
    pub fn pan(&mut self, d: [f32; 2], zoom: f32, aspect: f32) {
        self.idle = 0.0;
        let far = match self.item(&self.selected) {
            Some(i) => len(sub(i.c, self.now.pos)),
            None => 14.0,
        }
        .clamp(4.0, 60.0);
        let (r, u, a) = self.want.axes();
        let k = far * 2.0 * (FOV.to_radians() / 2.0).tan();
        let go = add(add(by(r, -d[0] * k * aspect), by(u, d[1] * k)), by(a, (1.0 - 1.0 / zoom.clamp(0.5, 2.0)) * far));
        self.want.pos = self.kept(add(self.want.pos, go));
    }

    fn kept(&self, p: V) -> V {
        [p[0].clamp(-700.0, 700.0), p[1].clamp(0.4, 300.0), p[2].clamp(-700.0, 700.0)]
    }

    /// The stick: right, up and ahead, -1 to 1, until told otherwise.
    pub fn walk(&mut self, v: V) {
        self.idle = 0.0;
        self.walk = v.map(|v| v.clamp(-1.0, 1.0));
    }

    pub fn seek(&mut self, t: f32) {
        if let Some(d) = self.at().map(|s| s.dur) {
            self.time = t.clamp(0.0, (d - 0.05).max(0.0));
            self.jump = Some(self.time);
        }
    }

    /// Moves on by `dt`; `film` is the film's own clock.
    pub fn step(&mut self, dt: f32, film: f32, aspect: f32) -> Eye {
        if !self.on {
            return Eye::default();
        }
        self.idle += dt;
        self.dwell += dt;
        let mut eye = Eye { on: true, ..Eye::default() };
        let Some((x, t0, dur, scene, set)) = self.at().map(|s| (s.x, s.t0, s.dur, s.id.clone(), s.set.clone())) else {
            return eye;
        };
        if let Some(t) = self.jump.take() {
            self.time = t.min(dur - 0.05).max(0.0);
            eye.seek = Some(t0 + self.time);
            self.deaf = 3;
        } else if self.deaf > 0 {
            self.deaf -= 1;
        } else {
            self.time = film - t0;
            // It plays this scene over and over.
            if self.time < -0.1 || self.time > dur - 0.03 {
                eye.seek = Some(t0);
                self.time = 0.0;
                self.deaf = 3;
            }
        }
        if self.walk != [0.0; 3] {
            self.idle = 0.0;
            let (r, _, a) = self.want.axes();
            let go = add(add(by(r, self.walk[0]), by(a, self.walk[2])), [0.0, self.walk[1], 0.0]);
            self.want.pos = self.kept(add(self.want.pos, by(go, 18.0 * dt)));
        }
        let k = 1.0 - (-12.0 * dt).exp();
        self.now.pos = add(self.now.pos, by(sub(self.want.pos, self.now.pos), k));
        self.now.yaw += (self.want.yaw - self.now.yaw) * k;
        self.now.pitch += (self.want.pitch - self.now.pitch) * k;
        self.glow.retain(|_, v| {
            *v -= dt;
            *v > 0.0
        });
        if let Some(i) = self.item(&self.selected).filter(|_| self.held != ([0.0; 3], 0.0)) {
            let (model, part) = i.place(&scene, &set);
            eye.nudge = Some(Nudge { model, part, by: self.held.0, yaw: self.held.1, pivot: add(i.c, [x, 0.0, 0.0]) });
        }
        if self.film {
            return eye;
        }
        let (_, _, ahead) = self.now.axes();
        let (p, l) = (self.now.pos, add(self.now.pos, by(ahead, 10.0)));
        eye.camera = Some([p[0] + x, p[1], p[2], l[0] + x, l[1], l[2], FOV]);

        for (id, left) in &self.glow {
            if let Some(i) = self.item(id).filter(|i| i.id != self.selected && !i.ground()) {
                let k = left / GLOW;
                // it closes in on the thing as it fades
                let grown = Item { s: i.s.map(|v| v + 0.2 + 1.6 * k * k), ..i };
                self.cage(&grown, [120, 235, 200, (230.0 * k.sqrt()) as u8], 2.6, aspect, &mut eye.lines);
            }
        }
        if let Some(i) = self.in_hand() {
            self.cage(&Item { s: i.s.map(|v| v + 0.12), ..i.clone() }, [255, 255, 255, 235], 2.6, aspect, &mut eye.lines);
            let l = self.reach(&i);
            let grip = match self.touch {
                Some(Touch::Hold(g)) => Some(g),
                _ => None,
            };
            for (k, color) in AXES.iter().enumerate().filter(|a| a.0 != 1 || i.kind != Kind::Character) {
                let mut d = [0.0; 3];
                d[k] = 1.0;
                let color = if matches!(grip, Some(Grip::Axis(g, _)) if g == k) { LIT } else { *color };
                let tip = add(i.c, by(d, l * 1.1));
                self.line(i.c, tip, color, 5.0, aspect, &mut eye.lines);
                let side = if k == 1 { [1.0, 0.0, 0.0] } else { [d[2], 0.0, d[0]] };
                for s in [-1.0, 1.0] {
                    self.line(tip, add(sub(tip, by(d, l * 0.16)), by(side, s * l * 0.08)), color, 5.0, aspect, &mut eye.lines);
                }
            }
            let ring = |a: usize| {
                let (s, c) = (a as f32 / 32.0 * std::f32::consts::TAU).sin_cos();
                add(i.c, [s * l * 0.7, 0.0, c * l * 0.7])
            };
            let color = if matches!(grip, Some(Grip::Ring(_))) { LIT } else { [255, 214, 102, 230] };
            for a in 0..32 {
                self.line(ring(a), ring(a + 1), color, 3.6, aspect, &mut eye.lines);
            }
        }
        eye
    }

    fn cage(&self, i: &Item, color: [u8; 4], width: f32, aspect: f32, out: &mut Vec<Line>) {
        let c = i.corners();
        for a in 0..8 {
            for b in [1, 2, 4] {
                if a & b == 0 {
                    self.line(c[a], c[a | b], color, width, aspect, out);
                }
            }
        }
    }

    fn line(&self, a: V, b: V, color: [u8; 4], width: f32, aspect: f32, out: &mut Vec<Line>) {
        const NEAR: f32 = 0.2;
        let (mut p, mut q) = (self.now.local(a), self.now.local(b));
        if p[2] < NEAR && q[2] < NEAR {
            return;
        }
        let cut = |p: V, q: V| add(p, by(sub(q, p), (NEAR - p[2]) / (q[2] - p[2])));
        if p[2] < NEAR {
            p = cut(p, q);
        } else if q[2] < NEAR {
            q = cut(q, p);
        }
        out.push(Line { a: Camera::screen(p, aspect), b: Camera::screen(q, aspect), color, width });
    }

    /// Everything there is in the scene, for a list.
    pub fn list(&self) -> Value {
        let Some(s) = self.at() else { return json!([]) };
        let people = s.people.iter().map(|p| Self::person(p, self.time));
        let rank = |k: Kind| match k {
            Kind::Object => 0,
            Kind::Model => 1,
            _ => 2,
        };
        let mut things: Vec<&Item> = s.items.iter().collect();
        things.sort_by_key(|i| rank(i.kind));
        people.chain(things.into_iter().cloned()).map(|i| json!({ "id": i.id, "name": i.name, "kind": i.kind })).collect()
    }

    /// What the app shows around the picture.
    pub fn state(&self, project: &Project) -> Value {
        json!({
            "scene": self.scene, "revision": self.revision, "film": self.film, "follow": self.follow, "snap": self.snap,
            "time": self.time, "length": self.at().map_or(0.0, |s| s.dur),
            "scenes": self.scenes.iter().map(|s| json!({ "id": s.id, "title": if s.title.is_empty() { &s.id } else { &s.title } })).collect::<Vec<_>>(),
            "holding": matches!(self.touch, Some(Touch::Hold(_))) || self.settling,
            "selected": self.in_hand().map(|i| describe(project, self, &i)),
        })
    }
}

fn describe(project: &Project, v: &View, i: &Item) -> Value {
    let s = v.at().unwrap();
    let at = i.c.map(|v| (v * 100.0).round() / 100.0);
    let mut out = json!({ "id": i.id, "name": i.name, "kind": i.kind, "at": at, "yaw": (i.yaw + v.held.1).round(), "size": i.s.map(|v| (v * 100.0).round() / 100.0) });
    match i.id.split_once(':') {
        Some(("part", key)) => {
            if let Some(p) = sets::of(project, &s.set).and_then(|t| t.pieces.into_iter().find(|p| p.key() == key)) {
                out["color"] = json!(p.color);
                out["material"] = sets::material_name(p.material).into();
                if let Some(w) = p.sign {
                    out["text"] = w.text.into();
                }
            }
            out["changed"] = project.set_edits.get(&s.set).is_some_and(|e| e.contains_key(key)).into();
        }
        Some(("object", id)) => {
            if let Some(o) = project.scene(&s.id).and_then(|s| s.objects.iter().find(|o| o.id == id)) {
                out["scale"] = json!(o.scale);
                out["parts"] = o.parts.len().into();
                if let Some(b) = o.parts.iter().max_by(|a, b| (a.size[0] * a.size[1] * a.size[2]).total_cmp(&(b.size[0] * b.size[1] * b.size[2]))) {
                    out["color"] = json!(b.color);
                    out["material"] = b.material.clone().into();
                }
            }
        }
        Some(("character", id)) => {
            if let Some(c) = project.character(id) {
                out["scale"] = json!(c.scale);
            }
        }
        _ => {}
    }
    out
}

/// A change made by hand to one thing in a scene.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Edit {
    /// Studs to move it.
    pub by: Option<V>,
    /// Degrees to turn it.
    pub turn: Option<f32>,
    /// Times its size.
    pub scale: Option<f32>,
    pub color: Option<[u8; 3]>,
    pub material: Option<String>,
    pub text: Option<String>,
    pub name: Option<String>,
    /// Back to how the set has it.
    pub reset: bool,
    pub delete: bool,
    pub duplicate: bool,
}

fn round(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// Makes a change in the project. `t` is the moment of the scene that is on
/// show: someone who has walked somewhere by then is moved there, not where
/// they started. Answers the id to select next.
pub fn change(project: &mut Project, lib: &Library, scene: &str, id: &str, t: f32, e: &Edit) -> Result<String, String> {
    let before = project.clone();
    let r = make(project, lib, scene, id, t, e).and_then(|next| {
        let problems = |p: &Project| {
            let mut c = Compiled::default();
            if let Some(s) = p.scene(scene) {
                compile::scene(p, lib, s, 0.0, &mut c);
            }
            c.problems
        };
        let old = problems(&before);
        let new: Vec<String> = problems(project).into_iter().filter(|p| !old.contains(p)).collect();
        if new.is_empty() { Ok(next) } else { Err(new.join("\n")) }
    });
    if r.is_err() {
        *project = before;
    }
    r
}

fn make(project: &mut Project, lib: &Library, scene: &str, id: &str, t: f32, e: &Edit) -> Result<String, String> {
    let (kind, key) = id.split_once(':').ok_or("nothing is selected")?;
    let environment = project.scene(scene).ok_or("that scene is gone")?.environment.clone();
    if let Some(m) = e.material.as_deref().filter(|m| sets::material(m).is_none()) {
        return Err(format!("no material called '{m}'"));
    }
    let d = e.by.unwrap_or([0.0; 3]);
    let turn = e.turn.unwrap_or(0.0);
    let k = e.scale.unwrap_or(1.0);
    let gone = || format!("'{key}' is no longer there");
    match kind {
        "part" => {
            let base = sets::build(&environment).and_then(|s| s.pieces.into_iter().find(|p| p.key() == key)).ok_or_else(gone)?;
            let edits = project.set_edits.entry(environment.clone()).or_default();
            if e.reset {
                edits.remove(key);
            } else {
                let p = edits.entry(key.into()).or_default();
                if d != [0.0; 3] {
                    p.at = Some(add(p.at.unwrap_or(base.c), d).map(round));
                }
                p.yaw = (p.yaw + turn).rem_euclid(360.0);
                if k != 1.0 {
                    p.scale = Some(round((p.scale.unwrap_or(1.0) * k).clamp(0.05, 20.0)));
                }
                p.color = e.color.or(p.color);
                p.material = e.material.clone().or(p.material.take());
                p.text = e.text.clone().or(p.text.take());
                p.hidden |= e.delete;
            }
            if edits.is_empty() {
                project.set_edits.remove(&environment);
            }
            Ok(if e.delete { String::new() } else { id.into() })
        }
        "object" => {
            let list = &mut project.scene_mut(scene).unwrap().objects;
            let i = list.iter().position(|o| o.id == key).ok_or_else(gone)?;
            if e.delete {
                list.remove(i);
                return Ok(String::new());
            }
            if e.duplicate {
                let mut o = list[i].clone();
                let stem = key.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_').to_string();
                o.id = (2..).map(|n| format!("{stem}_{n}")).find(|n| !list.iter().any(|o| o.id == *n)).unwrap();
                o.at[0] += 3.0;
                let next = format!("object:{}", o.id);
                list.push(o);
                return Ok(next);
            }
            let o = &mut list[i];
            o.at = add(o.at, d).map(round);
            o.yaw = (o.yaw + turn).rem_euclid(360.0);
            o.scale = round((o.scale * k).clamp(0.05, 20.0));
            if let Some(n) = &e.name {
                o.name = n.clone();
            }
            if e.color.is_some() || e.material.is_some() {
                // The colour it mostly has changes; details keep theirs.
                let main = o.parts.iter().max_by(|a, b| (a.size[0] * a.size[1] * a.size[2]).total_cmp(&(b.size[0] * b.size[1] * b.size[2]))).map(|b| (b.color, b.material.clone()));
                if let Some((color, material)) = main {
                    for b in &mut o.parts {
                        if b.color == color {
                            b.color = e.color.unwrap_or(color);
                        }
                        if b.material == material {
                            b.material = e.material.clone().unwrap_or(material.clone());
                        }
                    }
                }
            }
            Ok(id.into())
        }
        "model" => {
            let i: usize = key.rsplit_once('#').and_then(|k| k.1.parse().ok()).ok_or_else(gone)?;
            let list = &mut project.scene_mut(scene).unwrap().props;
            let p = list.get_mut(i).ok_or_else(gone)?;
            if e.delete {
                list.remove(i);
                return Ok(String::new());
            }
            if e.duplicate {
                let mut p = p.clone();
                p.at[0] += 4.0;
                let next = format!("model:{}#{}", p.model, list.len());
                list.push(p);
                return Ok(next);
            }
            p.at = add(p.at, d).map(round);
            p.yaw = (p.yaw + turn).rem_euclid(360.0);
            Ok(id.into())
        }
        "character" => {
            if k != 1.0 {
                let c = project.characters.iter_mut().find(|c| c.id == key).ok_or_else(gone)?;
                c.scale = round((c.scale * k).clamp(0.6, 1.3));
            }
            if let (Some(n), Some(c)) = (&e.name, project.characters.iter_mut().find(|c| c.id == key)) {
                c.name = n.clone();
            }
            if e.delete {
                let s = project.scene_mut(scene).unwrap();
                s.cast.retain(|p| p.character != key);
                s.moves.retain(|m| m.character != key);
                s.animations.retain(|a| a.character != key);
                // Shots of them look at someone who is still there.
                let other = s.cast.first().map(|p| p.character.clone());
                s.cameras.retain_mut(|c| {
                    if c.subject2.as_deref() == Some(key) {
                        c.subject2 = None;
                        if matches!(c.kind, ShotKind::Pan | ShotKind::OverShoulder) {
                            c.kind = ShotKind::Static;
                        }
                    }
                    if c.subject == key {
                        let Some(o) = &other else { return false };
                        c.subject = o.clone();
                    }
                    true
                });
                for x in s.moves.iter_mut().map(|m| &mut m.facing).chain(s.cast.iter_mut().map(|p| &mut p.facing)) {
                    if matches!(x, Some(Facing::Toward(w)) if w == key) {
                        *x = None;
                    }
                }
                return Ok(String::new());
            }
            if d == [0.0; 3] && turn == 0.0 {
                return Ok(id.into());
            }
            let mut c = Compiled::default();
            compile::scene(project, lib, project.scene(scene).unwrap(), 0.0, &mut c);
            let bounds = compile::set_of(project, project.scene(scene).unwrap()).map_or([-500.0, -500.0, 500.0, 500.0], |s| s.bounds);
            let m = c.scenes.first().and_then(|s| s.actors.iter().find(|a| a.id == key)).ok_or_else(gone)?.motion.clone();
            let s = project.scene_mut(scene).unwrap();
            // The last walk under way or done by now, else where they start.
            let walk = s.moves.iter_mut().filter(|m| m.character == key && m.to.is_some() && m.start <= t).max_by(|a, b| a.start.total_cmp(&b.start));
            let (from, yaw) = match &walk {
                Some(w) => {
                    let seg = m.segs.iter().filter(|s| s.t0 <= w.start + 0.01).last();
                    let end = seg.map_or(t, |s| s.t1);
                    (seg.and_then(|s| s.pts.last().copied()).unwrap_or(m.at), m.facing(end + 0.01))
                }
                None => (m.at, m.facing(0.0)),
            };
            let to = Spot::Point([round((from[0] + d[0]).clamp(bounds[0], bounds[2])), round((from[1] + d[2]).clamp(bounds[1], bounds[3]))]);
            let moved = d != [0.0; 3];
            let face = Some(Facing::Yaw((yaw + turn).rem_euclid(360.0).round()));
            match walk {
                Some(w) => {
                    if moved {
                        w.to = Some(to);
                        w.via.clear();
                    }
                    w.facing = face;
                }
                None => {
                    let p = s.cast.iter_mut().find(|p| p.character == key).ok_or_else(gone)?;
                    if moved {
                        p.at = to;
                    }
                    // Someone who looks at a person goes on doing so.
                    if turn != 0.0 || p.facing.is_none() {
                        p.facing = face;
                    }
                }
            }
            Ok(id.into())
        }
        _ => Err(gone()),
    }
}

/// Brings one editor's change into a project that has moved on: whatever
/// differs between `base` and `mine` is put into `theirs`. Lists are matched
/// by `id`, or by place when their entries have none.
pub fn merge(base: &Value, mine: &Value, theirs: &Value) -> Value {
    if base == mine || theirs == mine {
        return theirs.clone();
    }
    if base == theirs {
        return mine.clone();
    }
    match (base, mine, theirs) {
        (Value::Object(b), Value::Object(m), Value::Object(t)) => {
            let mut out = t.clone();
            // (an empty list may simply not be written down)
            let none = |like: &Value| match like {
                Value::Array(_) => json!([]),
                Value::Object(_) => json!({}),
                _ => Value::Null,
            };
            for k in m.keys().chain(b.keys().filter(|k| !m.contains_key(*k))) {
                let (b, m, t) = (b.get(k), m.get(k), t.get(k));
                if b == m {
                    continue;
                }
                let empty = none(m.or(b).unwrap());
                let new = match (m, t) {
                    (Some(m), None) if empty.is_null() => m.clone(),
                    (None, _) if empty.is_null() => Value::Null,
                    _ => merge(b.unwrap_or(&empty), m.unwrap_or(&empty), t.unwrap_or(&empty)),
                };
                if m.is_none() && new == empty {
                    out.remove(k);
                } else {
                    out.insert(k.clone(), new);
                }
            }
            out.into()
        }
        (Value::Array(b), Value::Array(m), Value::Array(t)) => {
            // (a position or a colour is one thing, not a list)
            if b.iter().chain(m).chain(t).any(|v| !v.is_object()) {
                return mine.clone();
            }
            let id = |v: &Value| v.get("id").filter(|i| i.is_string() || i.is_number()).cloned();
            if [b, m, t].iter().any(|l| l.iter().any(|v| id(v).is_none())) {
                // What was added or taken out by hand, and the rest as it is.
                let mut out: Vec<Value> = t.iter().filter(|v| !b.contains(v) || m.contains(v)).cloned().collect();
                let extra = m.iter().filter(|v| !b.contains(v) && !out.contains(v)).cloned().collect::<Vec<_>>();
                out.extend(extra);
                return out.into();
            }
            let find = |l: &[Value], i: &Value| l.iter().find(|v| id(v).as_ref() == Some(i)).cloned();
            let mut out = Vec::new();
            // In the order of whoever changed it, new ones at the end.
            let ids = |l: &[Value]| l.iter().filter_map(id).collect::<Vec<_>>();
            let (first, second) = if ids(b) == ids(t) { (m, t) } else { (t, m) };
            for i in ids(first).into_iter().chain(ids(second)) {
                if out.iter().any(|v| id(v).as_ref() == Some(&i)) {
                    continue;
                }
                match (find(b, &i), find(m, &i), find(t, &i)) {
                    (Some(b), Some(m), Some(t)) => out.push(merge(&b, &m, &t)),
                    (None, Some(m), Some(t)) => out.push(merge(&Value::Null, &m, &t)),
                    (None, Some(v), None) | (None, None, Some(v)) => out.push(v),
                    // taken out by one of the two
                    _ => {}
                }
            }
            out.into()
        }
        _ => mine.clone(),
    }
}

/// `merge` for whole projects. What can't be brought together stays `mine`.
pub fn merged(base: &Project, mine: &Project, theirs: &Project) -> Project {
    serde_json::from_value(merge(&json!(base), &json!(mine), &json!(theirs))).unwrap_or_else(|_| mine.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::tests::project, library::tests::library, live};

    const WIDE: f32 = 16.0 / 9.0;

    fn look(p: &Project) -> View {
        let c = compile::compile(p, &library());
        let mut show = Show::default();
        show.update(p, &library(), &c);
        let mut v = View { on: true, ..Default::default() };
        v.load(p, &c, &show, Path::new("."));
        v
    }

    fn cake(p: &mut Project) {
        p.scenes[0].objects.push(serde_json::from_value(json!({ "id": "cake", "at": [18.0, 0.0, 14.0], "parts": [{ "at": [0, 1, 0], "size": [2, 2, 2] }] })).unwrap());
    }

    fn on_screen(v: &View, p: V) -> [f32; 2] {
        Camera::screen(v.now.local(p), WIDE)
    }

    #[test]
    fn a_point_and_its_ray_agree() {
        let c = Camera::towards([3.0, 5.0, 8.0], [-4.0, 1.0, -6.0]);
        let p = [-2.0, 3.0, -9.0];
        let d = c.ray(Camera::screen(c.local(p), WIDE), WIDE);
        let far = len(sub(p, c.pos));
        assert!(len(sub(add(c.pos, by(d, far)), p)) < 0.01);
        let mid = Camera::screen(c.local([-4.0, 1.0, -6.0]), WIDE);
        assert!((mid[0] - 0.5).abs() < 1e-3 && (mid[1] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn something_is_tapped_dragged_and_put_down() {
        let mut p = project();
        cake(&mut p);
        let mut v = look(&p);
        v.focus("object:cake");
        for _ in 0..200 {
            v.step(0.03, v.time, WIDE);
        }
        let at = on_screen(&v, [18.0, 1.6, 14.0]);
        assert!(v.touch("down", at, WIDE).is_none());
        assert!(v.touch("up", at, WIDE).is_none());
        assert_eq!(v.selected(), "object:cake");
        // taken by the arrow that points right
        let i = v.item("object:cake").unwrap();
        let l = v.reach(&i);
        let tip = on_screen(&v, add(i.c, [l, 0.0, 0.0]));
        let to = on_screen(&v, add(i.c, [l + 3.0, 0.0, 0.0]));
        v.touch("down", tip, WIDE);
        v.touch("move", to, WIDE);
        let eye = v.step(0.03, v.time, WIDE);
        assert_eq!(eye.nudge.as_ref().unwrap().model, "prop:s1:cake");
        assert!(!eye.lines.is_empty());
        let e = v.touch("up", to, WIDE).unwrap();
        let d = e.by.unwrap();
        assert!((d[0] - 3.0).abs() < 0.3 && d[1] == 0.0 && d[2] == 0.0, "{d:?}");
        change(&mut p, &library(), "s1", "object:cake", 0.0, &e).unwrap();
        assert_eq!(p.scenes[0].objects[0].at[0], 18.0 + d[0]);
        // on bare floor a finger looks around
        let yaw = v.want.yaw;
        v.select("");
        v.touch("down", [0.5, 0.95], WIDE);
        v.touch("move", [0.7, 0.95], WIDE);
        assert!(v.touch("up", [0.7, 0.95], WIDE).is_none() && v.want.yaw != yaw);
    }

    #[test]
    fn people_are_moved_where_they_are_at_the_time() {
        let mut p = project();
        let step = Edit { by: Some([0.0, 0.0, 1.0]), ..Default::default() };
        change(&mut p, &library(), "s1", "character:leo", 0.0, &step).unwrap();
        assert!(matches!(p.scenes[0].cast[0].at, Spot::Point(_)));
        assert!(matches!(&p.scenes[0].moves[0].to, Some(Spot::Mark(m)) if m == "seat_5"));
        change(&mut p, &library(), "s1", "character:leo", 13.0, &Edit { by: Some([2.0, 0.0, 0.0]), ..Default::default() }).unwrap();
        assert!(matches!(p.scenes[0].moves[0].to, Some(Spot::Point(_))));
        change(&mut p, &library(), "s1", "character:leo", 0.0, &Edit { delete: true, ..Default::default() }).unwrap();
        let c = compile::compile(&p, &library());
        assert!(c.problems.is_empty() && c.scenes[0].actors.len() == 2, "{:?}", c.problems);
    }

    #[test]
    fn a_change_that_breaks_the_scene_is_taken_back() {
        let mut p = project();
        let was = p.clone();
        let mia = look(&p).item("character:mia").unwrap().c;
        let sam = look(&p).item("character:sam").unwrap().c;
        let e = Edit { by: Some(sub(sam, mia)), ..Default::default() };
        assert!(change(&mut p, &library(), "s1", "character:mia", 0.0, &e).unwrap_err().contains("same spot"));
        assert_eq!(p, was);
        let e = Edit { color: Some([10, 20, 30]), turn: Some(30.0), ..Default::default() };
        change(&mut p, &library(), "s1", "part:Parts/3", 0.0, &e).unwrap();
        assert_eq!(p.set_edits["classroom"]["Parts/3"].color, Some([10, 20, 30]));
        change(&mut p, &library(), "s1", "part:Parts/3", 0.0, &Edit { reset: true, ..Default::default() }).unwrap();
        assert_eq!(p, was);
    }

    #[test]
    fn new_things_glow_and_the_camera_goes_there() {
        let mut p = project();
        let mut v = look(&p);
        cake(&mut p);
        let c = compile::compile(&p, &library());
        let mut show = Show::default();
        show.update(&p, &library(), &c);
        v.load(&p, &c, &show, Path::new("."));
        assert!(v.glow.contains_key("object:cake") && v.glow.len() == 1);
        v.attend("s1", "object:cake");
        for _ in 0..200 {
            v.step(0.03, v.time, WIDE);
        }
        let s = on_screen(&v, [18.0, 1.0, 14.0]);
        assert!((s[0] - 0.5).abs() < 0.05 && (s[1] - 0.5).abs() < 0.05, "{s:?}");
        assert_eq!(v.list()[0]["kind"], "character");
        assert_eq!(v.state(&p)["scenes"].as_array().unwrap().len(), 1);
        // the lineup gives way to the first scene
        p.scenes.clear();
        let (own, c) = live::compiled(&p, &library());
        v.load(own.as_ref().unwrap(), &c, &show, Path::new("."));
        assert_eq!(v.scene(), compile::LINEUP);
        let p = project();
        v.load(&p, &compile::compile(&p, &library()), &show, Path::new("."));
        assert_eq!(v.scene(), "s1");
    }

    #[test]
    fn a_list_that_was_empty() {
        let base = json!({ "scenes": [{ "id": "1" }] });
        let with = |n: &[&str]| json!({ "scenes": [{ "id": "1", "objects": n.iter().map(|n| json!({ "id": n })).collect::<Vec<_>>() }] });
        assert_eq!(merge(&base, &with(&["a"]), &with(&["b"])), with(&["b", "a"]));
        // taking back the first keeps the other's
        assert_eq!(merge(&with(&["a"]), &base, &with(&["a", "b"])), with(&["b"]));
        assert_eq!(merge(&with(&["a"]), &base, &with(&["a"])), base);
    }

    #[test]
    fn two_editors() {
        let base = json!({ "title": "A", "scenes": [{ "id": "1", "d": 3, "cues": [{ "s": 1 }] }, { "id": "2", "d": 4 }] });
        let mut mine = base.clone();
        mine["title"] = json!("B");
        mine["scenes"][0]["d"] = json!(9);
        mine["scenes"][0]["cues"].as_array_mut().unwrap().push(json!({ "s": 5 }));
        let mut theirs = base.clone();
        theirs["scenes"].as_array_mut().unwrap().push(json!({ "id": "3", "d": 1 }));
        theirs["scenes"][0]["cues"].as_array_mut().unwrap().push(json!({ "s": 2 }));
        theirs["scenes"][1]["d"] = json!(8);
        let m = merge(&base, &mine, &theirs);
        assert_eq!(m, json!({ "title": "B", "scenes": [{ "id": "1", "d": 9, "cues": [{ "s": 1 }, { "s": 2 }, { "s": 5 }] }, { "id": "2", "d": 8 }, { "id": "3", "d": 1 }] }));
        // one deletes a scene while the other goes on
        let mut mine = base.clone();
        mine["scenes"].as_array_mut().unwrap().remove(1);
        assert_eq!(merge(&base, &mine, &theirs)["scenes"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect::<Vec<_>>(), ["1", "3"]);
    }
}
