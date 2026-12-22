//! Reading animation files: what a KeyframeSequence or CurveAnimation holds,
//! without changing it.

use std::collections::BTreeSet;
use std::io::Read;

use rbx_dom_weak::{types::{Ref, Variant}, ustr, Instance, WeakDom};
use serde::{Deserialize, Serialize};

use crate::model::Rig;

/// What the keyframes say about a clip.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipInfo {
    /// `KeyframeSequence` or `CurveAnimation`.
    pub format: String,
    pub rigs: Vec<Rig>,
    /// Seconds; 0 when only the engine can tell (CurveAnimation).
    pub duration: f32,
    pub looped: bool,
    pub priority: String,
    pub keyframes: usize,
    pub joints: Vec<String>,
    pub easing: Vec<String>,
    /// How far the clip itself carries the body, in studs.
    pub root_motion: [f32; 3],
    pub markers: Vec<String>,
}

/// An animation found in a file.
pub enum Found {
    Clip { name: String, node: Ref, info: ClipInfo },
    /// An `Animation` instance pointing at another asset (emotes are these).
    Link { name: String, id: u64 },
}

pub fn gunzip(bytes: &[u8]) -> Vec<u8> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        if flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).is_ok() {
            return out;
        }
    }
    bytes.to_vec()
}

/// Any .rbxm/.rbxl or .rbxmx/.rbxlx file.
pub fn read_dom(bytes: &[u8]) -> Result<WeakDom, String> {
    let bytes = gunzip(bytes);
    if bytes.starts_with(b"<roblox!") {
        rbx_binary::from_reader(&bytes[..]).map_err(|e| format!("not a readable Roblox binary file: {e}"))
    } else if bytes.trim_ascii_start().starts_with(b"<roblox") {
        rbx_xml::from_reader_default(&bytes[..]).map_err(|e| format!("not a readable Roblox XML file: {e}"))
    } else {
        Err("not a Roblox model or place file".into())
    }
}

/// The number at the end of `rbxassetid://123` or `...asset/?id=123`.
pub fn asset_id(uri: &str) -> Option<u64> {
    if uri.starts_with("rbxasset://") || uri.starts_with("rbxtemp://") {
        return None;
    }
    let digits: String = uri.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().ok()
}

fn uri(i: &Instance, prop: &str) -> Option<String> {
    match i.properties.get(&ustr(prop))? {
        Variant::ContentId(c) => Some(c.as_str().to_string()),
        Variant::Content(c) => c.as_uri().map(str::to_string),
        Variant::String(s) => Some(s.clone()),
        _ => None,
    }
}

fn number(i: &Instance, prop: &str) -> f32 {
    match i.properties.get(&ustr(prop)) {
        Some(Variant::Float32(v)) => *v,
        Some(Variant::Float64(v)) => *v as f32,
        _ => 0.0,
    }
}

fn enumeration(i: &Instance, prop: &str) -> Option<u32> {
    match i.properties.get(&ustr(prop)) {
        Some(Variant::Enum(e)) => Some(e.to_u32()),
        _ => None,
    }
}

pub fn priority_name(v: u32) -> &'static str {
    match v {
        1000 => "Core",
        0 => "Idle",
        1 => "Movement",
        2 => "Action",
        3 => "Action2",
        4 => "Action3",
        5 => "Action4",
        _ => "Action",
    }
}

fn easing_name(v: u32) -> &'static str {
    match v {
        0 => "Linear",
        1 => "Constant",
        2 => "Elastic",
        3 => "Cubic",
        4 => "Bounce",
        5 => "CubicV2",
        _ => "Other",
    }
}

fn rigs_of(joints: &BTreeSet<String>) -> Vec<Rig> {
    let r15 = ["UpperTorso", "LowerTorso", "LeftUpperArm", "RightUpperArm", "LeftFoot", "RightFoot", "LeftHand", "RightHand"];
    let r6 = ["Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"];
    let mut out = Vec::new();
    if r15.iter().any(|j| joints.contains(*j)) {
        out.push(Rig::R15);
    }
    if r6.iter().any(|j| joints.contains(*j)) {
        out.push(Rig::R6);
    }
    out
}

fn sequence_info(dom: &WeakDom, node: &Instance) -> ClipInfo {
    let mut info = ClipInfo {
        format: node.class.to_string(),
        looped: matches!(node.properties.get(&ustr("Loop")), Some(Variant::Bool(true))),
        priority: priority_name(enumeration(node, "Priority").unwrap_or(2)).into(),
        ..Default::default()
    };
    let (mut joints, mut easing, mut markers) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    // (time, body position) of the joint that carries the whole body
    let mut body: Vec<(f32, [f32; 3])> = Vec::new();
    if node.class == "KeyframeSequence" {
        for k in node.children().iter().filter_map(|r| dom.get_by_ref(*r)).filter(|k| k.class == "Keyframe") {
            let time = number(k, "Time");
            info.duration = info.duration.max(time);
            info.keyframes += 1;
            for d in dom.descendants_of(k.referent()) {
                if d.class == "Pose" {
                    // (a weight of 0 is a pose that only holds its children)
                    let weighted = !matches!(d.properties.get(&ustr("Weight")), Some(Variant::Float32(w)) if *w <= 0.0);
                    if weighted && d.name != "HumanoidRootPart" {
                        joints.insert(d.name.clone());
                    }
                    if weighted {
                        if let Some(e) = enumeration(d, "EasingStyle") {
                            easing.insert(easing_name(e).to_string());
                        }
                    }
                    if d.name == "LowerTorso" || d.name == "Torso" {
                        if let Some(Variant::CFrame(c)) = d.properties.get(&ustr("CFrame")) {
                            body.push((time, [c.position.x, c.position.y, c.position.z]));
                        }
                    }
                } else if d.class == "KeyframeMarker" {
                    markers.insert(d.name.clone());
                }
            }
        }
    } else {
        for d in dom.descendants_of(node.referent()) {
            if d.class == "Folder" {
                joints.insert(d.name.clone());
            } else if d.class == "MarkerCurve" {
                markers.insert(d.name.clone());
            } else if d.class == "FloatCurve" || d.class == "RotationCurve" {
                info.keyframes += 1;
            }
        }
    }
    body.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let (Some(a), Some(b)) = (body.first(), body.last()) {
        info.root_motion = [b.1[0] - a.1[0], b.1[1] - a.1[1], b.1[2] - a.1[2]];
    }
    info.rigs = rigs_of(&joints);
    info.joints = joints.into_iter().collect();
    info.easing = easing.into_iter().collect();
    info.markers = markers.into_iter().collect();
    info
}

/// Every animation in a file: clips with their keyframes, and links to assets.
pub fn find(dom: &WeakDom) -> Vec<Found> {
    let mut out = Vec::new();
    for i in dom.descendants() {
        if i.class == "KeyframeSequence" || i.class == "CurveAnimation" {
            out.push(Found::Clip { name: i.name.clone(), node: i.referent(), info: sequence_info(dom, i) });
        } else if i.class == "Animation" {
            // (newer files keep the link in a Content property instead)
            let link = uri(i, "AnimationId").or_else(|| i.properties.keys().find_map(|k| uri(i, k).filter(|u| asset_id(u).is_some())));
            if let Some(id) = link.and_then(|u| asset_id(&u)) {
                // Animation packs keep "walk"/"run" on the parent folder.
                let name = match dom.get_by_ref(i.parent()) {
                    Some(p) if p.class == "StringValue" => format!("{} {}", p.name, i.name),
                    _ => i.name.clone(),
                };
                out.push(Found::Link { name, id });
            }
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rbx_dom_weak::{types::{CFrame, Enum, Vector3}, InstanceBuilder};

    pub fn sample(rig: Rig) -> WeakDom {
        let (body, limb) = if rig == Rig::R15 { ("LowerTorso", "UpperTorso") } else { ("Torso", "Left Arm") };
        let mut seq = InstanceBuilder::new("KeyframeSequence")
            .with_name("Step")
            .with_property("Loop", true)
            .with_property("Priority", Enum::from_u32(1));
        for (t, z) in [(0.0f32, 0.0f32), (0.5, -1.0), (1.25, -4.0)] {
            let at = CFrame::new(Vector3::new(0.0, 0.0, z), CFrame::identity().orientation);
            seq.add_child(
                InstanceBuilder::new("Keyframe").with_name("Keyframe").with_property("Time", t).with_child(
                    InstanceBuilder::new("Pose").with_name("HumanoidRootPart").with_property("Weight", 0.0f32).with_child(
                        InstanceBuilder::new("Pose")
                            .with_name(body)
                            .with_property("CFrame", at)
                            .with_property("Weight", 1.0f32)
                            .with_property("EasingStyle", Enum::from_u32(3))
                            .with_child(InstanceBuilder::new("Pose").with_name(limb).with_property("Weight", 1.0f32)),
                    ),
                ),
            );
        }
        WeakDom::new(InstanceBuilder::new("DataModel").with_child(seq))
    }

    pub fn bytes(dom: &WeakDom) -> Vec<u8> {
        let mut out = Vec::new();
        rbx_binary::to_writer(&mut out, dom, dom.root().children()).unwrap();
        out
    }

    #[test]
    fn keyframes_survive_a_round_trip() {
        for rig in [Rig::R15, Rig::R6] {
            let dom = read_dom(&bytes(&sample(rig))).unwrap();
            let found = find(&dom);
            let Found::Clip { name, info, .. } = &found[0] else { panic!("no clip") };
            assert_eq!(name, "Step");
            assert_eq!(info.rigs, vec![rig]);
            assert_eq!((info.duration, info.looped, info.keyframes), (1.25, true, 3));
            assert_eq!(info.priority, "Movement");
            assert!(info.easing.contains(&"Cubic".to_string()));
            assert_eq!(info.root_motion[2], -4.0);
        }
    }

    #[test]
    fn asset_ids() {
        assert_eq!(asset_id("rbxassetid://507770818"), Some(507770818));
        assert_eq!(asset_id("http://www.roblox.com/asset/?id=42"), Some(42));
        assert_eq!(asset_id("rbxasset://sounds/a.mp3"), None);
    }
}
