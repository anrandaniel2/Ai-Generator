//! Project -> timeline: every named mark becomes a position, every walk a
//! route around the furniture with a matching walk cycle, every gap an idle,
//! and overlapping animations are layered or refused. The result is plain
//! data, evaluated by `reel_client.luau` as a function of time, so the film
//! can be scrubbed and always plays the same.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::{
    avatar,
    library::{self, stride_speed, Access, AnimationEntry, Library},
    light,
    model::*,
    path,
    sets::{self, Set},
    track::{self, Held, Run},
    tunes, voice,
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Motion {
    pub segs: Vec<Seg>,
    /// `[time, yaw]`: which way they face when not walking.
    pub yaws: Vec<[f32; 2]>,
    /// `[from, to, seat top]`.
    pub seats: Vec<[f32; 3]>,
    pub at: [f32; 2],
}

#[derive(Clone, Debug, Serialize)]
pub struct Seg {
    pub t0: f32,
    pub t1: f32,
    pub pts: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Play {
    pub id: u64,
    pub t0: f32,
    pub t1: f32,
    pub speed: f32,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub len: f32,
    pub fi: f32,
    pub fo: f32,
    pub w: f32,
    /// Enum.AnimationPriority name.
    pub pri: &'static str,
    /// Legs and hips are left to the clip below.
    pub upper: bool,
    /// Ground speed the cycle was made for: it advances with distance walked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stride: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Actor {
    pub id: String,
    pub motion: Motion,
    pub clips: Vec<Play>,
}

/// What a camera looks at: a character, or a point with a facing.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Aim {
    Actor { c: String },
    Point {
        p: [f32; 3],
        yaw: f32,
        /// The thing it is on, which may move.
        #[serde(skip_serializing_if = "Option::is_none")]
        m: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Cam {
    pub t0: f32,
    pub t1: f32,
    pub kind: ShotKind,
    pub a: Aim,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<Aim>,
    pub dist: f32,
    pub angle: f32,
    pub height: f32,
    pub fov: f32,
    pub hand: bool,
    #[serde(skip_serializing_if = "zero")]
    pub roll: f32,
    /// The field of view it ends with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f32>,
    /// `[time, x, y, z, fov, roll, look x, y, z]`; without the last three it
    /// looks at the subject.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Vec<f32>>,
}

fn zero(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Clone, Debug, Serialize)]
pub struct Sfx {
    pub id: String,
    pub t0: f32,
    pub t1: f32,
    pub vol: f32,
    #[serde(rename = "loop")]
    pub looped: bool,
    /// Somebody speaking: long sounds make room for it.
    pub voice: bool,
}

/// How far long sounds step back while somebody speaks.
pub const DUCK: f32 = 0.6;

impl Sfx {
    /// 1 while this voice speaks, with a moment before and after; `t` counts
    /// from the start of the scene. `reel_client.luau` does the same.
    pub fn talk(&self, t: f32) -> f32 {
        ((t - self.t0 + 0.3) / 0.3).min((self.t1 - 0.3 - t) / 0.4).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Fx {
    pub kind: String,
    pub t0: f32,
    pub t1: f32,
    pub p: [f32; 2],
    pub k: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vfx: Option<Burst>,
}

/// A particle effect of the project's own, where and how it plays.
#[derive(Clone, Debug, Serialize)]
pub struct Burst {
    pub spec: serde_json::Value,
    /// Height of its middle, turn and size.
    pub y: f32,
    pub yaw: f32,
    pub s: f32,
    /// The character it goes along with.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub on: String,
    /// It goes off at the start, and again after so many seconds.
    pub once: bool,
    pub every: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<[u8; 3]>,
}

impl Burst {
    pub fn of(v: &Vfx, e: &Effect) -> Burst {
        Burst { spec: crate::textures::numbered(&v.spec), y: e.height + v.lift * e.scale, yaw: e.yaw, s: e.scale.clamp(0.05, 20.0), on: e.on.clone(), once: v.burst, every: if e.every > 0.0 { e.every.max(0.2) } else { 0.0 }, tint: e.color }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Say {
    pub t0: f32,
    pub t1: f32,
    pub who: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Reel {
    pub id: String,
    pub title: String,
    pub set: String,
    pub outdoors: bool,
    pub clock: f32,
    pub mood: String,
    /// Where on the film's timeline the scene starts.
    pub t0: f32,
    pub dur: f32,
    pub actors: Vec<Actor>,
    pub cams: Vec<Cam>,
    pub says: Vec<Say>,
    pub sfx: Vec<Sfx>,
    pub fx: Vec<Fx>,
    /// Lighting and sky over the look its hour and mood give it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub light: BTreeMap<String, serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Run>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    pub enter: String,
    pub exit: String,
    pub cut: f32,
}

#[derive(Default)]
pub struct Compiled {
    pub scenes: Vec<Reel>,
    pub clips: BTreeSet<u64>,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

const WALK: f32 = 6.5;
const RUN_FROM: f32 = 10.0;

fn yaw_to(from: [f32; 2], to: [f32; 2]) -> f32 {
    (-(to[0] - from[0])).atan2(-(to[1] - from[1])).to_degrees()
}

impl Motion {
    pub fn position(&self, t: f32) -> [f32; 2] {
        let mut at = self.at;
        for s in &self.segs {
            if t < s.t0 {
                break;
            }
            let total = path::length(&s.pts);
            let mut left = total * ((t - s.t0) / (s.t1 - s.t0).max(1e-3)).min(1.0);
            at = s.pts[s.pts.len() - 1];
            for w in s.pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                if left <= d {
                    let k = if d > 0.0 { left / d } else { 0.0 };
                    at = [w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k];
                    break;
                }
                left -= d;
            }
        }
        at
    }
    /// Which way they look, in degrees.
    pub fn facing(&self, t: f32) -> f32 {
        if let Some(s) = self.segs.iter().find(|s| t >= s.t0 && t < s.t1 && s.pts.len() > 1) {
            let (a, b) = (self.position(t), self.position((t + 0.1).min(s.t1)));
            if (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-3 {
                return yaw_to(a, b);
            }
        }
        self.yaws.iter().filter(|y| y[0] <= t + 1e-3).last().map_or(180.0, |y| y[1])
    }
    fn seated(&self, t0: f32, t1: f32) -> bool {
        self.seats.iter().any(|s| t0 < s[1] - 0.2 && t1 > s[0] + 0.2)
    }
    fn walking(&self, t0: f32, t1: f32) -> bool {
        self.segs.iter().any(|s| s.pts.len() > 1 && t0 < s.t1 - 0.1 && t1 > s.t0 + 0.1)
    }
}

/// The set a scene plays on, with an imported place reduced to open floor.
pub fn set_of(project: &Project, scene: &Scene) -> Option<Set> {
    let things = scene.objects.iter().flat_map(sets::object_blocks);
    if let Some(mut s) = sets::of(project, &scene.environment) {
        s.blocks.extend(things);
        return Some(s);
    }
    let m = project.models.iter().find(|m| m.environment && m.id == scene.environment)?;
    let mut s = sets::build("studio")?;
    s.pieces.clear();
    s.blocks = things.collect();
    s.bounds = [-500.0, -500.0, 500.0, 500.0];
    let _ = m;
    Some(s)
}

struct Work<'a> {
    project: &'a Project,
    lib: &'a Library,
    scene: &'a Scene,
    set: Set,
    motions: BTreeMap<String, Motion>,
    problems: Vec<String>,
    notes: Vec<String>,
}

impl Work<'_> {
    fn bad(&mut self, what: String) {
        self.problems.push(format!("scene '{}': {what}", self.scene.id));
    }
    fn marks(&self) -> String {
        self.set.marks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")
    }
    fn entry(&self, id: u64) -> Option<&AnimationEntry> {
        self.project.animation(id).or_else(|| self.lib.get(id))
    }

    /// Position, facing and seat of a spot.
    fn spot(&mut self, s: &Spot) -> Option<([f32; 2], Option<f32>, Option<f32>)> {
        match s {
            Spot::Point(p) => {
                let b = self.set.bounds;
                if p[0] < b[0] || p[0] > b[2] || p[1] < b[1] || p[1] > b[3] {
                    self.bad(format!("position {p:?} is off the {} floor (x {} to {}, z {} to {})", self.set.id, b[0], b[2], b[1], b[3]));
                    return None;
                }
                Some((*p, None, None))
            }
            Spot::Mark(name) => match self.set.mark(name) {
                Some(m) => Some((m.at, Some(m.yaw), m.seat)),
                None => {
                    let marks = self.marks();
                    self.bad(format!("'{name}' is not a mark of {}; it has: {marks}", self.set.id));
                    None
                }
            },
        }
    }

    fn facing(&mut self, f: &Facing, from: [f32; 2], t: f32, me: &str) -> Option<f32> {
        match f {
            Facing::Yaw(y) => Some(*y),
            Facing::Toward(who) => {
                let to = if let Some(m) = self.motions.get(who) {
                    m.position(t)
                } else if let Some(m) = self.set.mark(who) {
                    m.at
                } else if let Some(o) = self.scene.objects.iter().find(|o| o.id == *who) {
                    [o.at[0], o.at[2]]
                } else if who == "camera" {
                    return None;
                } else {
                    self.bad(format!("{me} can't face '{who}': no such character in the scene, nor mark"));
                    return None;
                };
                ((to[0] - from[0]).hypot(to[1] - from[1]) > 0.3).then(|| yaw_to(from, to))
            }
        }
    }

    fn block_out(&mut self) {
        let end = self.scene.duration;
        // Where everybody goes, then which way they look (which can depend on
        // where somebody else is).
        let mut turns: Vec<(String, f32, [f32; 2], Option<Facing>, Option<f32>)> = Vec::new();
        for p in &self.scene.cast {
            if self.project.character(&p.character).is_none() {
                self.bad(format!("'{}' is not a character of this project", p.character));
                continue;
            }
            if self.motions.contains_key(&p.character) {
                self.bad(format!("{} is placed twice", p.character));
                continue;
            }
            let Some((at, yaw, seat)) = self.spot(&p.at) else { continue };
            let taken = self.motions.iter().find(|(_, m)| (m.at[0] - at[0]).hypot(m.at[1] - at[1]) < 1.6).map(|(n, _)| n.clone());
            if let Some(other) = taken {
                self.bad(format!("{} and {other} start on the same spot", p.character));
            }
            turns.push((p.character.clone(), 0.0, at, p.facing.clone(), yaw.or(Some(180.0))));
            let mut m = Motion { at, ..Default::default() };
            if let Some(h) = seat {
                m.seats.push([0.0, end, h]);
            }
            self.motions.insert(p.character.clone(), m);
        }
        let mut moves: Vec<&Move> = self.scene.moves.iter().collect();
        moves.sort_by(|a, b| a.start.total_cmp(&b.start));
        for mv in moves {
            let Some(m) = self.motions.get(&mv.character).cloned() else {
                self.bad(format!("a move uses '{}', who is not in this scene's cast", mv.character));
                continue;
            };
            if mv.start < 0.0 || mv.start >= end {
                self.bad(format!("{}'s move at {}s is outside the {end}s scene", mv.character, mv.start));
                continue;
            }
            let from = m.position(mv.start);
            if m.segs.last().is_some_and(|s| s.t1 > mv.start + 0.05) {
                self.bad(format!("{} is still walking until {:.1}s when the move at {:.1}s starts", mv.character, m.segs.last().unwrap().t1, mv.start));
                continue;
            }
            let Some(to) = &mv.to else {
                turns.push((mv.character.clone(), mv.start, from, mv.facing.clone(), None));
                continue;
            };
            let Some((to, yaw, seat)) = self.spot(to) else { continue };
            let pts = if mv.via.is_empty() {
                path::route(&self.set.blocks, self.set.bounds, from, to)
            } else {
                std::iter::once(from).chain(mv.via.iter().copied()).chain([to]).collect()
            };
            let len = path::length(&pts);
            if len < 0.2 {
                self.notes.push(format!("scene '{}': {} is already there at {}s", self.scene.id, mv.character, mv.start));
                continue;
            }
            // The pace of the clip chosen for it, if one was.
            let pace = self
                .scene
                .animations
                .iter()
                .filter(|c| c.character == mv.character && c.start <= mv.start + 0.6 && (c.duration == 0.0 || c.start + c.duration > mv.start + 0.3))
                .find_map(|c| Some(stride_speed(self.entry(c.animation_id)?)? * c.speed))
                .unwrap_or(WALK);
            let mut dur = if mv.duration > 0.0 { mv.duration } else { len / pace };
            let speed = len / dur;
            if speed > 26.0 {
                self.bad(format!("{} would have to move {len:.0} studs in {dur:.1}s; give it at least {:.1}s", mv.character, len / 20.0));
            } else if speed < 1.2 {
                dur = len / 1.2;
                self.notes.push(format!("scene '{}': {}'s walk at {}s was too slow to look like walking; it now takes {dur:.1}s", self.scene.id, mv.character, mv.start));
            }
            let t1 = mv.start + dur;
            if t1 > end + 0.05 {
                self.bad(format!("{}'s walk at {:.1}s is {len:.0} studs and ends at {t1:.1}s, after the scene ({end}s); start earlier, shorten it or lengthen the scene", mv.character, mv.start));
            }
            let last = pts[pts.len() - 2];
            let m = self.motions.get_mut(&mv.character).unwrap();
            if let Some(s) = m.seats.last_mut() {
                s[1] = s[1].min(mv.start);
            }
            if let Some(h) = seat {
                m.seats.push([t1, end, h]);
            }
            m.segs.push(Seg { t0: mv.start, t1, pts });
            turns.push((mv.character.clone(), t1, to, mv.facing.clone(), if seat.is_some() { yaw } else { yaw.or(Some(yaw_to(last, to))) }));
        }
        for (who, t, at, facing, fallback) in turns {
            let y = facing.and_then(|f| self.facing(&f, at, t, &who)).or(fallback);
            if let Some(y) = y {
                self.motions.get_mut(&who).unwrap().yaws.push([t, y]);
            }
        }
        for m in self.motions.values_mut() {
            m.yaws.sort_by(|a, b| a[0].total_cmp(&b[0]));
        }
        // Two people can't end up in one place.
        let names: Vec<String> = self.motions.keys().cloned().collect();
        for (i, a) in names.iter().enumerate() {
            for b in &names[i + 1..] {
                let (p, q) = (self.motions[a].position(end), self.motions[b].position(end));
                let started = (self.motions[a].at, self.motions[b].at);
                if (p[0] - q[0]).hypot(p[1] - q[1]) < 1.6 && (started.0 != p || started.1 != q) {
                    self.bad(format!("{a} and {b} end up on the same spot"));
                }
            }
        }
    }

    fn clips(&mut self, who: &Character) -> Vec<Play> {
        let end = self.scene.duration;
        let m = self.motions[&who.id].clone();
        let mut out = Vec::new();
        for (deed, id) in &who.look.moves {
            match self.entry(*id) {
                Some(e) if e.supports(who.rig) => {}
                Some(e) => {
                    let what = format!("{} can't {deed} with '{}': it is made for {:?}", who.id, e.name, e.info.rigs);
                    self.bad(what);
                }
                None => self.bad(format!("{} can't {deed} with {id}: it is not in the library; search for one first", who.id)),
            }
        }
        // Their own way of doing it, or everybody's.
        let default = |w: &Work, what: &str| {
            let id = who.look.moves.get(what).copied().unwrap_or_else(|| library::default_id(what, who.rig));
            (id, w.entry(id).map_or(0.0, |e| e.info.duration))
        };
        let (idle, len) = default(self, "idle");
        out.push(Play { id: idle, t0: 0.0, t1: end, speed: 1.0, looped: true, len, fi: 0.0, fo: 0.0, w: 1.0, pri: "Idle", upper: false, stride: None });
        for s in &m.seats {
            let (id, len) = default(self, "sit");
            out.push(Play { id, t0: (s[0] - 0.1).max(0.0), t1: s[1], speed: 1.0, looped: true, len, fi: if s[0] > 0.0 { 0.35 } else { 0.0 }, fo: 0.3, w: 1.0, pri: "Movement", upper: false, stride: None });
        }

        let mut mine: Vec<&Clip> = self.scene.animations.iter().filter(|c| c.character == who.id).collect();
        mine.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut full: Vec<(f32, f32, String)> = Vec::new();
        let mut upper: Vec<(f32, f32, String)> = Vec::new();
        let mut paced: Vec<(f32, f32)> = Vec::new();
        for c in mine {
            let Some(e) = self.entry(c.animation_id).cloned() else {
                self.bad(format!("animation {} is not in the library; search for one first", c.animation_id));
                continue;
            };
            if !e.supports(who.rig) {
                self.bad(format!("'{}' ({}) is made for {:?}, but {} is {:?}", e.name, e.id, e.info.rigs, who.id, who.rig));
                continue;
            }
            if e.access == Access::SignIn {
                self.notes.push(format!("scene '{}': '{}' ({}) needs a Roblox sign-in that may use it", self.scene.id, e.name, e.id));
            }
            if c.start < 0.0 || c.start >= end {
                self.bad(format!("'{}' on {} at {}s is outside the {end}s scene", e.name, who.id, c.start));
                continue;
            }
            let speed = if c.speed > 0.0 { c.speed } else { 1.0 };
            let natural = if e.info.duration > 0.0 { e.info.duration / speed } else { 0.0 };
            let stride = stride_speed(&e).filter(|_| m.walking(c.start, if c.duration > 0.0 { c.start + c.duration } else { end }));
            let mut looped = c.looped.unwrap_or(e.info.looped || stride.is_some());
            let mut dur = c.duration;
            if dur <= 0.0 {
                dur = if stride.is_some() {
                    m.segs.iter().filter(|s| s.t1 > c.start).map(|s| s.t1).next().unwrap_or(end) - c.start
                } else if natural > 0.0 && (!looped || natural > 1.5) {
                    natural
                } else {
                    3.0
                };
            } else if !looped && natural > 0.0 && dur > natural * 1.25 && c.looped.is_none() {
                looped = true;
            } else if !looped && natural > 0.0 {
                dur = dur.min(natural);
            }
            let t1 = (c.start + dur).min(end);
            // Sitting or walking, the legs are spoken for.
            let layer = if stride.is_none() && c.layer == Layer::Full && (m.seated(c.start, t1) || m.walking(c.start, t1)) { Layer::Upper } else { c.layer };
            let lane = if layer == Layer::Full { &mut full } else { &mut upper };
            let clash = lane.iter().find(|(a, b, _)| c.start < b - 0.35 && t1 > a + 0.35).cloned();
            lane.push((c.start, t1, e.name.clone()));
            if let Some((a, b, other)) = clash {
                self.bad(format!(
                    "{} would play '{}' ({:.1}-{t1:.1}s) over '{other}' ({a:.1}-{b:.1}s) on the same {}; move or shorten one, or put one on the upper layer",
                    who.id,
                    e.name,
                    c.start,
                    if layer == Layer::Full { "body" } else { "upper body" }
                ));
                continue;
            }
            if stride.is_some() {
                paced.push((c.start, t1));
            }
            out.push(Play {
                id: e.id,
                t0: c.start,
                t1,
                speed,
                looped,
                len: e.info.duration,
                fi: c.fade_in.clamp(0.0, dur / 2.0),
                fo: c.fade_out.clamp(0.0, dur / 2.0),
                w: c.weight.clamp(0.0, 1.0),
                pri: if stride.is_some() { "Movement" } else if layer == Layer::Upper { "Action2" } else { "Action" },
                upper: layer == Layer::Upper,
                stride,
            });
        }
        // Nobody glides: a walk with no walking clip gets the default one.
        for s in &m.segs {
            let covered = paced.iter().any(|(a, b)| a.max(s.t0) < b.min(s.t1) && (b.min(s.t1) - a.max(s.t0)) > (s.t1 - s.t0) * 0.6);
            if covered {
                continue;
            }
            let running = path::length(&s.pts) / (s.t1 - s.t0) > RUN_FROM;
            let (id, len) = default(self, if running { "run" } else { "walk" });
            let own = who.look.moves.get(if running { "run" } else { "walk" }).and_then(|id| stride_speed(self.entry(*id)?));
            let stride = own.unwrap_or(match (who.rig, running) {
                (Rig::R6, _) => 14.5,
                (_, true) => 12.8,
                _ => 6.4,
            });
            out.push(Play { id, t0: s.t0, t1: s.t1, speed: 1.0, looped: true, len, fi: 0.2, fo: 0.25, w: 1.0, pri: "Movement", upper: false, stride: Some(stride) });
        }
        out
    }

    fn aim(&mut self, name: &str) -> Option<Aim> {
        if self.motions.contains_key(name) {
            return Some(Aim::Actor { c: name.into() });
        }
        if let Some(m) = self.set.mark(name) {
            return Some(Aim::Point { p: [m.at[0], 4.0, m.at[1]], yaw: m.yaw, m: None });
        }
        if let Some(o) = self.scene.objects.iter().find(|o| o.id == name) {
            if self.motions.contains_key(&o.on) {
                return Some(Aim::Actor { c: o.on.clone() });
            }
            let (c, _) = sets::bounds(&sets::object(o));
            return Some(Aim::Point { p: c, yaw: o.yaw, m: Some(track::object_name(&self.scene.id, name)) });
        }
        if let Some((i, p)) = self.scene.props.iter().enumerate().find(|(_, p)| p.name() == name) {
            if self.motions.contains_key(&p.on) {
                return Some(Aim::Actor { c: p.on.clone() });
            }
            return Some(Aim::Point { p: [p.at[0], p.at[1] + 3.0 * p.size()[1].min(4.0), p.at[2]], yaw: p.yaw, m: Some(track::prop_name(&self.scene.id, i, p)) });
        }
        let marks = self.marks();
        self.bad(format!("a camera looks at '{name}', which is nobody in the scene, none of its objects or models and none of its marks ({marks})"));
        None
    }

    fn cameras(&mut self) -> Vec<Cam> {
        let end = self.scene.duration;
        let mut shots: Vec<Shot> = self.scene.cameras.iter().filter(|s| s.start < end).cloned().collect();
        shots.sort_by(|a, b| a.start.total_cmp(&b.start));
        if shots.is_empty() {
            if let Some(p) = self.scene.cast.first() {
                self.notes.push(format!("scene '{}' has no cameras; it gets one wide shot", self.scene.id));
                shots.push(Shot { duration: end, kind: ShotKind::PushIn, subject: p.character.clone(), size: Size::Wide, angle: 25.0, height: 1.0, ..Default::default() });
            }
        }
        let mut out = Vec::new();
        for (i, s) in shots.iter().enumerate() {
            // The film is never without a camera: each shot runs to the next.
            let t0 = if i == 0 { 0.0 } else { s.start };
            let t1 = shots.get(i + 1).map_or(end, |n| n.start);
            if t1 - t0 < 0.05 {
                continue;
            }
            if s.start + s.duration > t1 + 0.6 && i + 1 < shots.len() {
                self.notes.push(format!("scene '{}': the shot at {:.1}s is cut short by the next one at {t1:.1}s", self.scene.id, s.start));
            }
            let Some(a) = self.aim(&s.subject) else { continue };
            let b = match &s.subject2 {
                Some(n) => match self.aim(n) {
                    Some(b) => Some(b),
                    None => continue,
                },
                None => None,
            };
            if b.is_none() && matches!(s.kind, ShotKind::Pan | ShotKind::OverShoulder) {
                self.bad(format!("the {:?} shot at {:.1}s needs a subject2", s.kind, s.start));
                continue;
            }
            let dist = match s.size {
                _ if s.distance > 0.0 => s.distance.clamp(2.0, 400.0),
                Size::ExtremeClose => 3.4,
                Size::Close => 5.2,
                Size::Medium => 8.0,
                Size::Full => 12.0,
                Size::Wide => 20.0,
                Size::Establishing => 36.0,
            };
            let lens = |v: f32| if v > 0.0 { v.clamp(5.0, 110.0) } else { 50.0 };
            let mut path = Vec::new();
            if s.kind == ShotKind::Path {
                let ok = s.path.len() >= 2 && s.path.windows(2).all(|p| p[0].time < p[1].time);
                if !ok || s.path.iter().any(|p| p.at.iter().chain(p.look.iter().flatten()).any(|v| !v.is_finite() || v.abs() > 2000.0)) {
                    self.bad(format!("the path shot at {:.1}s needs a 'path' of two or more stops, each later than the one before: {{\"time\": 0, \"at\": [x, y, z], \"look\": [x, y, z]}}", s.start));
                    continue;
                }
                for p in &s.path {
                    let mut stop = vec![p.time, p.at[0], p.at[1], p.at[2], lens(p.fov.unwrap_or(s.fov)), p.roll + s.roll];
                    stop.extend(p.look.iter().flatten());
                    path.push(stop);
                }
            }
            out.push(Cam { t0, t1, kind: s.kind, a, b, dist, angle: s.angle, height: s.height, fov: lens(s.fov), hand: s.handheld, roll: s.roll, zoom: (s.zoom > 0.0).then(|| lens(s.zoom)), path });
        }
        out
    }
}

/// Content id for a named or numbered sound.
pub fn sound_uri(lib: &Library, name: &str) -> Option<String> {
    let id = name.strip_prefix("asset:").or(name.strip_prefix("rbxassetid://")).and_then(|n| n.trim().parse::<u64>().ok());
    if let Some(id) = id {
        return Some(format!("rbxassetid://{id}"));
    }
    if let Some(t) = tunes::get(name) {
        return Some(tunes::uri(t.key));
    }
    let s = lib.sounds.iter().find(|s| s.key.eq_ignore_ascii_case(name))?;
    Some(if s.synth { crate::sfx::uri(&s.key) } else { format!("rbxassetid://{}", s.id) })
}

/// The middle of a 50 stud square of weather against the outer side of the
/// wall nearest to `p`.
fn outside(b: [f32; 4], p: [f32; 2]) -> [f32; 2] {
    const OFF: f32 = 28.0;
    let gaps = [p[0] - b[0], p[1] - b[1], b[2] - p[0], b[3] - p[1]];
    let near = (0..4).min_by(|&i, &j| gaps[i].total_cmp(&gaps[j])).unwrap();
    match near {
        0 => [b[0] - OFF, p[1]],
        1 => [p[0], b[1] - OFF],
        2 => [b[2] + OFF, p[1]],
        _ => [p[0], b[3] + OFF],
    }
}

pub const EFFECTS: &[&str] = &["rain", "snow", "leaves", "dust", "confetti", "sparkles", "shake", "flash", "spotlight", "vfx"];
pub const MOODS: &[&str] = &["neutral", "warm", "cold", "sad", "tense", "dream", "night"];
pub const TRANSITIONS: &[&str] = &["cut", "fade", "white", "wipe"];

pub fn scene(project: &Project, lib: &Library, scene: &Scene, t0: f32, out: &mut Compiled) {
    let Some(set) = set_of(project, scene) else {
        out.problems.push(format!("scene '{}': no environment called '{}'; use one of {}, make one with create_map, or import a place", scene.id, scene.environment, places(project)));
        return;
    };
    if !(1.0..=180.0).contains(&scene.duration) {
        out.problems.push(format!("scene '{}': duration must be 1 to 180 seconds, not {}", scene.id, scene.duration));
        return;
    }
    let end = scene.duration;
    let (outdoors, clock) = (set.outdoors, set.clock);
    let mut w = Work { project, lib, scene, set, motions: BTreeMap::new(), problems: vec![], notes: vec![] };
    w.block_out();
    let cast: Vec<Character> = scene.cast.iter().filter_map(|p| project.character(&p.character)).filter(|c| w.motions.contains_key(&c.id)).cloned().collect();
    let mut actors = Vec::new();
    for c in &cast {
        if actors.iter().any(|a: &Actor| a.id == c.id) {
            continue;
        }
        let clips = w.clips(c);
        out.clips.extend(clips.iter().map(|c| c.id));
        actors.push(Actor { id: c.id.clone(), motion: w.motions[&c.id].clone(), clips });
    }
    for c in &scene.animations {
        if !actors.iter().any(|a| a.id == c.character) {
            w.bad(format!("an animation is on '{}', who is not in this scene's cast", c.character));
        }
    }
    let cams = w.cameras();

    let mut says: Vec<Say> = Vec::new();
    let mut spoken: Vec<Sfx> = Vec::new();
    for l in &scene.dialogue {
        if !l.character.is_empty() && project.character(&l.character).is_none() {
            w.bad(format!("a line is spoken by '{}', who doesn't exist", l.character));
        }
        if l.start >= end {
            w.bad(format!("the line \"{}\" starts after the scene ends", l.text));
        }
        if !l.tone.is_empty() && !voice::TONES.contains(&l.tone.as_str()) {
            w.bad(format!("no tone called '{}'; there is: {}", l.tone, voice::TONES.join(", ")));
        }
        let mut shown = l.duration.max(0.8);
        if let Some((id, seconds)) = project.recording(l) {
            // (sounds fade over their last 0.6 s: words don't)
            spoken.push(Sfx { id, t0: l.start, t1: l.start + seconds + 0.7, vol: 1.0, looped: false, voice: true });
            shown = shown.max(seconds + 0.2);
            if l.start + seconds > end + 0.1 {
                w.notes.push(format!("scene '{}': \"{}\" is spoken until {:.1}s, but the scene ends at {end}s; start it earlier or lengthen the scene", scene.id, l.text, l.start + seconds));
            }
        } else if project.take(l).is_some() {
            w.notes.push(format!("scene '{}': \"{}\" isn't recorded yet; record_voices does it", scene.id, l.text));
        }
        let need = l.text.split_whitespace().count() as f32 / 4.2;
        if shown < need * 0.75 {
            w.notes.push(format!("scene '{}': \"{}\" is on screen {:.1}s; reading it takes about {need:.1}s", scene.id, l.text, l.duration));
        }
        says.push(Say {
            t0: l.start,
            t1: (l.start + shown).min(end),
            who: project.character(&l.character).map_or(String::new(), |c| c.name.clone()),
            text: l.text.clone(),
        });
    }
    says.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    for i in 1..says.len() {
        if says[i].t0 < says[i - 1].t1 - 0.05 {
            says[i - 1].t1 = says[i].t0;
        }
    }

    spoken.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    for p in spoken.windows(2) {
        let done = p[0].t1 - 0.7;
        if p[1].t0 < done - 0.05 {
            w.notes.push(format!("scene '{}': the line at {:.1}s is still being spoken until {done:.1}s when the next one starts at {:.1}s; leave room for it", scene.id, p[0].t0, p[1].t0));
        }
    }
    let mut sfx = spoken;
    for s in &scene.sounds {
        match sound_uri(lib, &s.sound) {
            Some(id) => {
                let level = tunes::get(&s.sound).map_or(1.0, |t| t.volume());
                sfx.push(Sfx { id, t0: s.start, t1: if s.duration > 0.0 { (s.start + s.duration).min(end) } else { end }, vol: s.volume.clamp(0.0, 2.0) * level, looped: s.looped, voice: false })
            }
            None => w.bad(format!("no sound called '{}'; search_sounds finds them", s.sound)),
        }
    }
    let mut fx = Vec::new();
    for e in &scene.effects {
        if !EFFECTS.contains(&e.kind.as_str()) {
            w.bad(format!("no effect called '{}'; there is: {}", e.kind, EFFECTS.join(", ")));
            continue;
        }
        let p = match &e.at {
            Some(Spot::Mark(n)) if w.motions.contains_key(n) => w.motions[n].position(e.start),
            Some(s) => match w.spot(s) {
                Some(s) => s.0,
                None => continue,
            },
            None => [0.0, 0.0],
        };
        // Weather stays outside a room, off the wall nearest its mark.
        let p = if !w.set.outdoors && matches!(e.kind.as_str(), "rain" | "snow" | "leaves") { outside(w.set.bounds, p) } else { p };
        let mut long = e.duration;
        let mut own = None;
        if e.kind == "vfx" {
            let Some(v) = project.vfx.iter().find(|v| v.id == e.vfx) else {
                let has = project.vfx.iter().map(|v| v.id.as_str()).collect::<Vec<_>>().join(", ");
                w.bad(format!("no effect '{}' in this project{}; search_vfx finds them and import_vfx brings them in", e.vfx, if has.is_empty() { String::new() } else { format!(" (it has {has})") }));
                continue;
            };
            if !e.on.is_empty() && !w.motions.contains_key(&e.on) {
                w.bad(format!("the effect '{}' is on '{}', who is not in this scene's cast", e.vfx, e.on));
                continue;
            }
            if v.burst && e.every == 0.0 || long <= 0.0 {
                long = long.max(v.seconds.max(0.5));
            }
            own = Some(Burst::of(v, e));
        } else if long <= 0.0 {
            w.bad(format!("the {} at {}s has no duration", e.kind, e.start));
            continue;
        }
        fx.push(Fx { kind: e.kind.clone(), t0: e.start, t1: (e.start + long).min(end), p, k: e.strength, vfx: own });
    }
    if !scene.mood.is_empty() && !MOODS.contains(&scene.mood.as_str()) {
        w.bad(format!("no mood called '{}'; there is: {}", scene.mood, MOODS.join(", ")));
    }
    for t in [&scene.transition.enter, &scene.transition.exit] {
        if !TRANSITIONS.contains(&t.as_str()) {
            w.bad(format!("no transition called '{t}'; there is: {}", TRANSITIONS.join(", ")));
        }
    }
    for (i, o) in scene.objects.iter().enumerate() {
        object_problems(project, o).into_iter().for_each(|p| w.bad(p));
        if scene.objects[..i].iter().any(|p| p.id == o.id) {
            w.bad(format!("two objects are called '{}'", o.id));
        }
    }
    let mut held = Vec::new();
    let things = scene.objects.iter().map(|o| (o.id.as_str(), &o.on, &o.hold, track::object_name(&scene.id, &o.id), track::origin(o.at, o.yaw, o.tilt), o.sway));
    let models = scene.props.iter().enumerate().map(|(i, p)| (p.name(), &p.on, &p.hold, track::prop_name(&scene.id, i, p), track::origin(p.at, p.yaw, p.tilt), 0.0));
    for (id, on, hold, m, o, sway) in things.chain(models).filter(|t| !t.1.is_empty() || !t.2.is_empty()) {
        if !w.motions.contains_key(on) {
            w.bad(format!("'{id}' is on '{on}', who is not in this scene's cast"));
        } else if !avatar::HOLDS.iter().any(|h| h.0 == hold) {
            w.bad(format!("'{id}' has to say where {on} has it; 'hold' is one of: {}", avatar::holds()));
        } else {
            held.push(Held { m, who: on.clone(), hold: hold.clone(), o, sway: sway.clamp(0.0, 3.0) });
        }
    }
    for (i, p) in scene.props.iter().enumerate() {
        if !project.models.iter().any(|m| m.id == p.model) {
            w.bad(format!("prop '{}' is not an imported model", p.model));
        }
        if p.size().iter().any(|v| !(0.01..=100.0).contains(v)) || p.at.iter().any(|v| !v.is_finite() || v.abs() > FAR) {
            w.bad(format!("model '{}' is out of reach: keep it within {FAR} studs, at 0.01 to 100 times its size", p.name()));
        }
        if !p.id.is_empty() && scene.props[..i].iter().any(|q| q.name() == p.id) {
            w.bad(format!("two models are called '{}'", p.id));
        }
    }
    let (light, wrong) = light::all(project, &scene.light);
    wrong.into_iter().for_each(|p| w.bad(p));
    let mut tracks = Vec::new();
    for (i, t) in scene.tracks.iter().enumerate() {
        if scene.tracks[..i].iter().any(|o| o.id == t.id) {
            w.bad(format!("'{}' is animated twice; put all its keys into one", t.id));
            continue;
        }
        match track::compile(project, scene, &w.set, t) {
            Ok(r) => tracks.push(r),
            Err(e) => e.into_iter().for_each(|p| w.bad(p)),
        }
    }
    out.problems.append(&mut w.problems);
    out.notes.append(&mut w.notes);
    out.scenes.push(Reel {
        id: scene.id.clone(),
        title: scene.title.clone(),
        set: scene.environment.clone(),
        outdoors,
        clock: scene.clock.unwrap_or(clock),
        mood: scene.mood.clone(),
        t0,
        dur: end,
        actors,
        cams,
        says,
        sfx,
        fx,
        light,
        tracks,
        held,
        enter: scene.transition.enter.clone(),
        exit: scene.transition.exit.clone(),
        cut: scene.transition.seconds.clamp(0.0, 2.0).min(end / 3.0),
    });
}

/// Parts one object may have, and how far things may be from the middle.
pub const MOST_PARTS: usize = 150;
const FAR: f32 = 600.0;

/// The names of everywhere this project can play.
pub fn places(project: &Project) -> String {
    sets::IDS.iter().copied().chain(project.maps.iter().map(|m| m.id.as_str())).collect::<Vec<_>>().join(", ")
}

/// What is wrong with some parts, called after what they belong to.
pub fn bricks_problems(project: &Project, of: &str, parts: &[Brick]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, b) in parts.iter().enumerate() {
        out.extend(sets::no_material(project, &b.material).map(|p| format!("{of}, part {i}: {p}")));
        if b.size.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v > 2048.0) || b.at.iter().chain(&b.turn).any(|v| !v.is_finite() || v.abs() > 2048.0) {
            out.push(format!("{of}, part {i}: sizes must be above 0 and at most 2048 studs"));
        }
    }
    out
}

pub fn object_problems(project: &Project, o: &Object) -> Vec<String> {
    let mut out = Vec::new();
    let id = &o.id;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        out.push(format!("'{id}' can't be an object's id: use letters, digits and _"));
    }
    if o.parts.is_empty() || o.parts.len() > MOST_PARTS {
        out.push(format!("object '{id}' has {} parts; give it 1 to {MOST_PARTS}", o.parts.len()));
    }
    if o.at.iter().any(|v| !v.is_finite() || v.abs() > FAR) || o.stretch.iter().any(|v| !(0.01..=100.0).contains(&(v * o.scale))) {
        out.push(format!("object '{id}' is out of reach: keep it within {FAR} studs, at 0.01 to 100 times its size"));
    }
    out.extend(bricks_problems(project, &format!("object '{id}'"), &o.parts));
    out
}

/// The scene shown before there is one: everybody made so far, in a line.
pub const LINEUP: &str = "~cast";

pub fn lineup(project: &Project) -> Project {
    let n = project.characters.len() as f32;
    let cast = project
        .characters
        .iter()
        .enumerate()
        .map(|(i, c)| Placement { character: c.id.clone(), at: Spot::Point([(i as f32 - (n - 1.0) / 2.0) * 4.5, 0.0]), facing: Some(Facing::Yaw(180.0)), face: None })
        .collect();
    let scene = Scene { id: LINEUP.into(), title: "The cast".into(), environment: "studio".into(), duration: 180.0, cast, transition: Transition { enter: "cut".into(), exit: "cut".into(), seconds: 0.0 }, ..Default::default() };
    Project { characters: project.characters.clone(), scenes: vec![scene], ..Default::default() }
}

pub fn compile(project: &Project, lib: &Library) -> Compiled {
    let mut out = Compiled::default();
    let mut t = 0.0;
    for s in &project.scenes {
        scene(project, lib, s, t, &mut out);
        t += s.duration;
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::library::tests::library;
    use serde_json::json;

    pub fn project() -> Project {
        serde_json::from_value(json!({
            "title": "Test",
            "characters": [
                {"id": "leo", "name": "Leo", "rig": "R15", "avatar": {"kind": "outfit", "shirt": 607785314u64}},
                {"id": "mia", "name": "Mia", "rig": "R15", "avatar": {"kind": "user", "user_id": 1}},
                {"id": "sam", "name": "Sam", "rig": "R6", "avatar": {"kind": "user", "user_id": 1000}}
            ],
            "scenes": [{
                "id": "s1", "environment": "classroom", "duration": 14.0,
                "cast": [
                    {"character": "leo", "at": "door"},
                    {"character": "mia", "at": "seat_2"},
                    {"character": "sam", "at": "seat_4", "facing": "leo"}
                ],
                "moves": [{"character": "leo", "start": 1.0, "to": "seat_5"}],
                "animations": [
                    {"character": "leo", "animation_id": 507777826, "start": 1.0},
                    {"character": "mia", "animation_id": 10714350889u64, "start": 2.0, "duration": 5.0},
                    {"character": "sam", "animation_id": 129423131, "start": 2.0, "duration": 4.0}
                ],
                "cameras": [
                    {"start": 0, "duration": 3, "kind": "static", "subject": "leo", "size": "wide"},
                    {"start": 3, "duration": 6, "kind": "follow", "subject": "leo"}
                ],
                "dialogue": [{"character": "mia", "start": 2.0, "duration": 2.0, "text": "Look at him!"}]
            }]
        }))
        .unwrap()
    }

    #[test]
    fn the_classroom_example() {
        let c = compile(&project(), &library());
        assert_eq!(c.problems, Vec::<String>::new());
        let s = &c.scenes[0];
        let leo = &s.actors[0];
        // round the desks, then sat down facing the board
        assert!(leo.motion.segs[0].pts.len() > 2, "{:?}", leo.motion);
        assert_eq!(leo.motion.seats.len(), 1);
        assert_eq!(leo.motion.yaws.last().unwrap()[1], 0.0);
        let walk = leo.clips.iter().find(|c| c.id == 507777826).unwrap();
        assert!(walk.stride.is_some() && (walk.t1 - leo.motion.segs[0].t1).abs() < 0.01);
        assert_eq!(leo.clips.iter().filter(|c| c.stride.is_some()).count(), 1, "no second walk cycle");
        // Mia laughs without getting up
        let laugh = s.actors[1].clips.iter().find(|c| c.id == 10714350889).unwrap();
        assert!(laugh.upper && laugh.looped);
        assert!(s.actors[1].clips.iter().any(|c| c.id == 2506281703));
        // the last shot runs to the end of the scene
        assert_eq!(s.cams.last().unwrap().t1, 14.0);
    }

    #[test]
    fn mistakes_are_explained() {
        let mut p = project();
        let s = &mut p.scenes[0];
        s.animations[2].animation_id = 10714350889; // R15 clip on an R6 rig
        s.moves[0].to = Some(Spot::Mark("moon".into()));
        s.cameras[0].subject = "nobody".into();
        s.animations.push(Clip { start: 3.0, ..s.animations[1].clone() });
        let c = compile(&p, &library());
        let all = c.problems.join("\n");
        for want in ["made for [R15]", "'moon' is not a mark", "'nobody'", "over 'Haha'"] {
            assert!(all.contains(want), "{want} missing from\n{all}");
        }
    }

    #[test]
    fn a_wave_can_go_over_a_walk() {
        let mut p = project();
        let s = &mut p.scenes[0];
        s.animations.push(Clip { character: "leo".into(), animation_id: 10714392876, start: 2.0, duration: 2.0, speed: 1.0, looped: None, layer: Layer::Full, fade_in: 0.2, fade_out: 0.2, weight: 1.0 });
        let c = compile(&p, &library());
        assert!(c.problems.is_empty(), "{:?}", c.problems);
        let sad = c.scenes[0].actors[0].clips.iter().find(|c| c.id == 10714392876).unwrap();
        assert!(sad.upper, "legs keep walking");
    }

    #[test]
    fn positions_follow_the_route() {
        let m = Motion { at: [0.0, 0.0], segs: vec![Seg { t0: 1.0, t1: 3.0, pts: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]] }], ..Default::default() };
        assert_eq!(m.position(0.0), [0.0, 0.0]);
        assert_eq!(m.position(2.0), [4.0, 0.0]);
        assert_eq!(m.position(9.0), [4.0, 4.0]);
        assert!((yaw_to([0.0, 0.0], [0.0, -5.0])).abs() < 1e-4);
        assert!((yaw_to([0.0, 0.0], [-5.0, 0.0]) - 90.0).abs() < 1e-3);
    }
}
