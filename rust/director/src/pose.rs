//! Animations the director makes itself: keyframes of joint angles, written
//! as a Roblox KeyframeSequence like any other clip. Angles are given the
//! way one would tell an actor ("arm out 90, elbow bent 60"), the same for
//! both sides and both rigs; here they become each rig's joint frames.

use std::collections::{BTreeMap, BTreeSet};

use rbx_dom_weak::{
    types::{CFrame, Enum, Matrix3, Vector3},
    InstanceBuilder, WeakDom,
};
use serde::Deserialize;

use crate::model::Rig;

/// A clip as the director describes it.
#[derive(Clone, Debug, Deserialize)]
pub struct Moves {
    pub name: String,
    #[serde(default)]
    pub rig: Rig,
    /// The last keyframe's time when 0.
    #[serde(default)]
    pub duration: f32,
    #[serde(default, rename = "loop")]
    pub looped: bool,
    pub keyframes: Vec<Key>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Key {
    pub time: f32,
    /// Three angles for each joint named.
    #[serde(default)]
    pub pose: BTreeMap<String, [f32; 3]>,
    /// The whole body: studs `[right, up, forward]` from where it stands.
    #[serde(default, rename = "move")]
    pub shift: Option<[f32; 3]>,
    /// How it goes on from here to the next keyframe.
    #[serde(default)]
    pub ease: String,
}

pub const EASES: &[&str] = &["smooth", "linear", "in", "out", "snap", "bounce", "elastic"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Stands up from its joint: leans forward, leans right, turns right.
    Trunk,
    /// Hangs from its joint: lifts forward, lifts out, turns inward.
    Limb,
    /// A knee: bends back.
    Knee,
}

/// Name, R15 part, R6 part, kind, side (1 right, -1 left).
const JOINTS: &[(&str, &str, &str, Kind, f32)] = &[
    ("body", "LowerTorso", "Torso", Kind::Trunk, 1.0),
    ("waist", "UpperTorso", "", Kind::Trunk, 1.0),
    ("head", "Head", "Head", Kind::Trunk, 1.0),
    ("right_arm", "RightUpperArm", "Right Arm", Kind::Limb, 1.0),
    ("right_elbow", "RightLowerArm", "", Kind::Limb, 1.0),
    ("right_hand", "RightHand", "", Kind::Limb, 1.0),
    ("left_arm", "LeftUpperArm", "Left Arm", Kind::Limb, -1.0),
    ("left_elbow", "LeftLowerArm", "", Kind::Limb, -1.0),
    ("left_hand", "LeftHand", "", Kind::Limb, -1.0),
    ("right_leg", "RightUpperLeg", "Right Leg", Kind::Limb, 1.0),
    ("right_knee", "RightLowerLeg", "", Kind::Knee, 1.0),
    ("right_foot", "RightFoot", "", Kind::Limb, 1.0),
    ("left_leg", "LeftUpperLeg", "Left Leg", Kind::Limb, -1.0),
    ("left_knee", "LeftLowerLeg", "", Kind::Knee, -1.0),
    ("left_foot", "LeftFoot", "", Kind::Limb, -1.0),
];

pub fn joints(rig: Rig) -> Vec<&'static str> {
    JOINTS.iter().filter(|j| rig == Rig::R15 || !j.2.is_empty()).map(|j| j.0).collect()
}

type Turn = [[f32; 3]; 3];

fn mul(a: &Turn, b: &Turn) -> Turn {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}
fn flip(a: &Turn) -> Turn {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}

/// A turn about an axis as long as its angle in degrees.
fn about(v: [f32; 3]) -> Turn {
    let deg = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if deg < 1e-4 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let [x, y, z] = v.map(|a| a / deg);
    let (s, c) = deg.to_radians().sin_cos();
    let k = 1.0 - c;
    [[c + x * x * k, x * y * k - z * s, x * z * k + y * s], [y * x * k + z * s, c + y * y * k, y * z * k - x * s], [z * x * k - y * s, z * y * k + x * s, c + z * z * k]]
}

/// A joint's turn seen from the part it hangs on: X right, Y up, -Z forward.
fn turn(kind: Kind, side: f32, [a, b, c]: [f32; 3]) -> Turn {
    let (swing, twist) = match kind {
        Kind::Trunk => ([-a, 0.0, -b], -c),
        Kind::Limb => ([a, 0.0, b * side], c * side),
        Kind::Knee => ([-a, 0.0, b * side], c * side),
    };
    mul(&about(swing), &about([0.0, twist, 0.0]))
}

/// How an R6 joint's own frame is turned (its C0 and C1).
fn frame(part: &str) -> Turn {
    match part {
        "Torso" | "Head" => [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
        "Right Arm" | "Right Leg" => [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
        "Left Arm" | "Left Leg" => [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        _ => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn cframe(part: &str, rig: Rig, r: Turn, at: [f32; 3]) -> CFrame {
    let (mut r, mut at) = (r, at);
    if rig == Rig::R6 {
        let (f, back) = (frame(part), flip(&frame(part)));
        r = mul(&mul(&back, &r), &f);
        at = std::array::from_fn(|i| (0..3).map(|k| back[i][k] * at[k]).sum());
    }
    let row = |i: usize| Vector3::new(r[i][0], r[i][1], r[i][2]);
    CFrame::new(Vector3::new(at[0], at[1], at[2]), Matrix3::new(row(0), row(1), row(2)))
}

impl Moves {
    fn check(&self) -> Result<f32, String> {
        if self.name.trim().is_empty() || self.name.chars().count() > 60 {
            return Err("give the animation a name of up to 60 characters: what the character does".into());
        }
        if !(1..=120).contains(&self.keyframes.len()) {
            return Err("an animation has 1 to 120 keyframes".into());
        }
        let known = joints(self.rig);
        let mut before = -1.0;
        for (i, k) in self.keyframes.iter().enumerate() {
            if !(0.0..=60.0).contains(&k.time) || k.time <= before {
                return Err(format!("keyframe {i}: times run from 0 to 60 s, each later than the one before"));
            }
            before = k.time;
            for (j, a) in &k.pose {
                if !known.contains(&j.as_str()) {
                    return Err(format!("keyframe {i}: {:?} has no joint '{j}'; it has {}", self.rig, known.join(", ")));
                }
                if a.iter().any(|v| !v.is_finite() || v.abs() > 360.0) {
                    return Err(format!("keyframe {i}: the angles of {j} must be between -360 and 360 degrees"));
                }
            }
            if k.shift.is_some_and(|m| m.iter().any(|v| !v.is_finite() || v.abs() > 30.0)) {
                return Err(format!("keyframe {i}: 'move' is in studs, 30 at most; to walk somewhere use move_character"));
            }
            if !k.ease.is_empty() && !EASES.contains(&k.ease.as_str()) {
                return Err(format!("keyframe {i}: no ease called '{}'; there is {}", k.ease, EASES.join(", ")));
            }
        }
        if self.keyframes.iter().all(|k| k.pose.is_empty() && k.shift.is_none()) {
            return Err("no keyframe has a 'pose' or a 'move'".into());
        }
        let end = self.duration.max(before);
        if !(0.05..=60.0).contains(&end) {
            return Err("give the animation a 'duration' of up to 60 s, or a second keyframe".into());
        }
        Ok(end)
    }

    /// The clip as a .rbxm file.
    pub fn file(&self) -> Result<Vec<u8>, String> {
        let end = self.check()?;
        let mut keys = self.keyframes.clone();
        let used: BTreeSet<String> = keys.iter().flat_map(|k| k.pose.keys().cloned()).collect();
        let moves = keys.iter().any(|k| k.shift.is_some());
        // It starts from somewhere: a joint without a first pose hangs as it is.
        if keys[0].time > 0.0 {
            keys.insert(0, Key { time: 0.0, pose: BTreeMap::new(), shift: None, ease: String::new() });
        }
        for j in &used {
            keys[0].pose.entry(j.clone()).or_default();
        }
        if moves {
            keys[0].shift.get_or_insert_default();
        }
        // A loop comes back to its first pose; the rest hold their last one.
        let last = keys.last().unwrap().time;
        if end > last + 0.01 {
            let from = if self.looped { &keys[0] } else { keys.last().unwrap() };
            keys.push(Key { time: end, ..from.clone() });
        }
        let mut seq = InstanceBuilder::new("KeyframeSequence").with_name(self.name.trim()).with_property("Loop", self.looped).with_property("Priority", Enum::from_u32(2));
        for k in &keys {
            seq.add_child(InstanceBuilder::new("Keyframe").with_name("Keyframe").with_property("Time", k.time).with_child(self.poses(k)));
        }
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(seq));
        let mut out = Vec::new();
        rbx_binary::to_writer(&mut out, &dom, dom.root().children()).map_err(|e| e.to_string())?;
        Ok(out)
    }

    fn poses(&self, k: &Key) -> InstanceBuilder {
        let (style, dir) = match k.ease.as_str() {
            "linear" => (0, 0),
            "in" => (5, 0),
            "out" => (5, 1),
            "snap" => (1, 1),
            "bounce" => (4, 1),
            "elastic" => (2, 1),
            _ => (5, 2),
        };
        let pose = |part: &str| -> InstanceBuilder {
            let b = InstanceBuilder::new("Pose").with_name(part).with_property("EasingStyle", Enum::from_u32(style)).with_property("EasingDirection", Enum::from_u32(dir));
            let j = JOINTS.iter().find(|j| if self.rig == Rig::R15 { j.1 == part } else { j.2 == part });
            let angles = j.and_then(|j| k.pose.get(j.0));
            let shift = k.shift.filter(|_| j.is_some_and(|j| j.0 == "body"));
            match j {
                Some(j) if angles.is_some() || shift.is_some() => {
                    let [right, up, forward] = shift.unwrap_or_default();
                    b.with_property("CFrame", cframe(part, self.rig, turn(j.3, j.4, angles.copied().unwrap_or_default()), [right, up, -forward])).with_property("Weight", 1.0f32)
                }
                // (only there to hold what hangs on it)
                _ => b.with_property("Weight", 0.0f32),
            }
        };
        let chain = |parts: &[&str]| parts.iter().rev().fold(None::<InstanceBuilder>, |below, p| Some(below.into_iter().fold(pose(p), |b, c| b.with_child(c)))).unwrap();
        let mut body;
        if self.rig == Rig::R15 {
            let chest = pose("UpperTorso").with_child(pose("Head")).with_child(chain(&["RightUpperArm", "RightLowerArm", "RightHand"])).with_child(chain(&["LeftUpperArm", "LeftLowerArm", "LeftHand"]));
            body = pose("LowerTorso").with_child(chest).with_child(chain(&["RightUpperLeg", "RightLowerLeg", "RightFoot"])).with_child(chain(&["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"]));
        } else {
            body = pose("Torso");
            for p in ["Head", "Right Arm", "Left Arm", "Right Leg", "Left Leg"] {
                body.add_child(pose(p));
            }
        }
        InstanceBuilder::new("Pose").with_name("HumanoidRootPart").with_property("Weight", 0.0f32).with_child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::{self, Found};
    use rbx_dom_weak::{types::Variant, ustr};
    use serde_json::json;

    fn at(t: &Turn, v: [f32; 3]) -> [i32; 3] {
        std::array::from_fn(|i| ((0..3).map(|k| t[i][k] * v[k]).sum::<f32>() * 100.0).round() as i32)
    }

    #[test]
    fn angles_mean_what_they_say() {
        let down = [0.0, -1.0, 0.0];
        assert_eq!(at(&turn(Kind::Limb, 1.0, [90.0, 0.0, 0.0]), down), [0, 0, -100], "forward");
        assert_eq!(at(&turn(Kind::Limb, 1.0, [0.0, 90.0, 0.0]), down), [100, 0, 0], "the right arm goes out to the right");
        assert_eq!(at(&turn(Kind::Limb, -1.0, [0.0, 90.0, 0.0]), down), [-100, 0, 0], "the left one to the left");
        assert_eq!(at(&turn(Kind::Limb, 1.0, [180.0, 0.0, 0.0]), down), [0, 100, 0], "overhead");
        assert_eq!(at(&turn(Kind::Knee, 1.0, [90.0, 0.0, 0.0]), down), [0, 0, 100], "a heel goes back");
        let up = [0.0, 1.0, 0.0];
        assert_eq!(at(&turn(Kind::Trunk, 1.0, [90.0, 0.0, 0.0]), up), [0, 0, -100], "a bow");
        assert_eq!(at(&turn(Kind::Trunk, 1.0, [0.0, 90.0, 0.0]), up), [100, 0, 0]);
        let ahead = [0.0, 0.0, -1.0];
        assert_eq!(at(&turn(Kind::Trunk, 1.0, [0.0, 0.0, 90.0]), ahead), [100, 0, 0], "looks right");
        assert_eq!(at(&turn(Kind::Limb, 1.0, [0.0, 0.0, 90.0]), ahead), [-100, 0, 0], "turns in");
        assert_eq!(at(&turn(Kind::Limb, -1.0, [0.0, 0.0, 90.0]), ahead), [100, 0, 0]);
    }

    fn wave(rig: &str) -> Moves {
        let far = if rig == "R15" { json!({ "right_arm": [0, 90, 0], "right_elbow": [0, 80, 0] }) } else { json!({ "right_arm": [0, 150, 0] }) };
        serde_json::from_value(json!({ "name": "Big wave", "rig": rig, "loop": true, "duration": 1.2, "keyframes": [
            { "time": 0.3, "pose": far }, { "time": 0.8, "pose": { "body": [5, 0, 0] }, "move": [0, 0.5, 0], "ease": "out" }
        ] }))
        .unwrap()
    }

    #[test]
    fn a_made_clip_reads_like_any_other() {
        for (rig, r, arm, body) in [("R15", Rig::R15, "RightUpperArm", "LowerTorso"), ("R6", Rig::R6, "Right Arm", "Torso")] {
            let dom = clip::read_dom(&wave(rig).file().unwrap()).unwrap();
            let Found::Clip { name, info, .. } = &clip::find(&dom)[0] else { panic!() };
            assert_eq!((name.as_str(), info.duration, info.looped, info.keyframes), ("Big wave", 1.2, true, 4));
            assert_eq!(info.rigs, [r]);
            assert!(!info.joints.contains(&"Head".to_string()), "the rest is left to other clips");
            let of = |part: &str| -> Vec<CFrame> { dom.descendants().filter(|i| i.name == part && matches!(i.properties.get(&ustr("Weight")), Some(Variant::Float32(w)) if *w > 0.0)).map(|i| match i.properties[&ustr("CFrame")] { Variant::CFrame(c) => c, _ => panic!() }).collect() };
            assert_eq!(of(arm).len(), 3, "start, pose and the way back");
            assert_eq!(of(arm)[0], of(arm)[2]);
            // up by half a stud, along the joint's own axes
            let p = of(body)[1].position;
            assert!((p.y - if r == Rig::R15 { 0.5 } else { 0.0 }).abs() < 1e-5 && (p.z - if r == Rig::R6 { 0.5 } else { 0.0 }).abs() < 1e-5, "{p:?}");
        }
    }

    #[test]
    fn slips_are_named() {
        let bad = |k: serde_json::Value| serde_json::from_value::<Moves>(json!({ "name": "x", "rig": "R6", "keyframes": k })).unwrap().file().unwrap_err();
        assert!(bad(json!([{ "time": 0, "pose": { "right_elbow": [1, 2, 3] } }])).contains("right_arm"));
        assert!(bad(json!([{ "time": 1, "pose": { "head": [1, 2, 3] } }, { "time": 1 }])).contains("later"));
        assert!(bad(json!([{ "time": 0, "pose": { "head": [1, 2, 3] } }])).contains("duration"));
        assert!(bad(json!([{ "time": 0, "pose": { "head": [1, 2, 3] }, "ease": "wobbly" }])).contains("elastic"));
    }
}
