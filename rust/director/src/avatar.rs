//! What a character's body is made of and what it can wear, and how the
//! catalogue's items, own shapes and own things reach the script that builds
//! it (`reel_server.luau`).

use serde_json::{json, Value};

use crate::{model::*, sets};

/// Slot, how `HumanoidDescription` calls it, the catalogue's asset types,
/// where to search (category, subcategory), what it is.
pub const SLOTS: &[(&str, &str, &[u32], (u32, u32), &str)] = &[
    ("shirt", "Shirt", &[11], (3, 56), "classic shirt"),
    ("pants", "Pants", &[12], (3, 57), "classic pants"),
    ("tshirt", "GraphicTShirt", &[2], (3, 55), "classic t-shirt: a picture on the chest"),
    ("face", "Face", &[18], (18, 10), "classic face"),
    ("hair", "Hair", &[41], (18, 20), "hair"),
    ("hat", "Hat", &[8], (11, 54), "hats, helmets, crowns, masks over the head"),
    ("face_accessory", "Face", &[42], (11, 21), "glasses, masks, beards"),
    ("neck", "Neck", &[43], (11, 22), "scarves, necklaces, ties"),
    ("shoulders", "Shoulder", &[44], (11, 23), "pets and pads on the shoulders"),
    ("front", "Front", &[45], (11, 24), "on the chest"),
    ("back", "Back", &[46], (11, 25), "capes, wings, swords, backpacks"),
    ("waist", "Waist", &[47], (11, 26), "belts, tails"),
    ("layered_tshirt", "TShirt", &[64], (3, 58), "3D t-shirt over the body"),
    ("layered_shirt", "Shirt", &[65], (3, 59), "3D shirt"),
    ("layered_pants", "Pants", &[66], (3, 60), "3D trousers"),
    ("jacket", "Jacket", &[67], (3, 61), "3D jacket, coat, robe"),
    ("sweater", "Sweater", &[68], (3, 62), "3D sweater, hoodie"),
    ("shorts", "Shorts", &[69], (3, 63), "3D shorts"),
    ("dress", "DressSkirt", &[72], (3, 65), "3D dress or skirt"),
    ("left_shoe", "LeftShoe", &[70], (3, 64), "3D shoe"),
    ("right_shoe", "RightShoe", &[71], (3, 64), "3D shoe"),
    ("head", "Head", &[17, 79], (18, 15), "the head's shape"),
    ("torso", "Torso", &[27], (0, 0), "body part"),
    ("left_arm", "LeftArm", &[29], (0, 0), "body part"),
    ("right_arm", "RightArm", &[28], (0, 0), "body part"),
    ("left_leg", "LeftLeg", &[30], (0, 0), "body part"),
    ("right_leg", "RightLeg", &[31], (0, 0), "body part"),
];

/// Bundles that can be searched for: a word, category and subcategory.
pub const BUNDLES: &[(&str, (u32, u32), &str)] = &[("body", (18, 37), "whole bodies, often with clothes"), ("animated_head", (18, 66), "heads with a face"), ("shoes", (3, 64), "a pair of 3D shoes")];

/// Words `without` takes besides the slots.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("accessories", &["hair", "hat", "face_accessory", "neck", "shoulders", "front", "back", "waist"]),
    ("clothes", &["shirt", "pants", "tshirt", "layered_tshirt", "layered_shirt", "layered_pants", "jacket", "sweater", "shorts", "dress", "left_shoe", "right_shoe"]),
    ("body", &["head", "torso", "left_arm", "right_arm", "left_leg", "right_leg"]),
];

/// Names for parts of a body: R15's, then R6's.
pub const LIMBS: &[(&str, &[&str], &[&str])] = &[
    ("head", &["Head"], &["Head"]),
    ("torso", &["UpperTorso", "LowerTorso"], &["Torso"]),
    ("arms", &["LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand"], &["Left Arm", "Right Arm"]),
    ("legs", &["LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot"], &["Left Leg", "Right Leg"]),
    ("left_arm", &["LeftUpperArm", "LeftLowerArm", "LeftHand"], &["Left Arm"]),
    ("right_arm", &["RightUpperArm", "RightLowerArm", "RightHand"], &["Right Arm"]),
    ("left_leg", &["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"], &["Left Leg"]),
    ("right_leg", &["RightUpperLeg", "RightLowerLeg", "RightFoot"], &["Right Leg"]),
    ("hands", &["LeftHand", "RightHand"], &[]),
    ("feet", &["LeftFoot", "RightFoot"], &[]),
    ("upper_torso", &["UpperTorso"], &["Torso"]),
    ("lower_torso", &["LowerTorso"], &[]),
    ("left_upper_arm", &["LeftUpperArm"], &[]),
    ("left_lower_arm", &["LeftLowerArm"], &[]),
    ("left_hand", &["LeftHand"], &[]),
    ("right_upper_arm", &["RightUpperArm"], &[]),
    ("right_lower_arm", &["RightLowerArm"], &[]),
    ("right_hand", &["RightHand"], &[]),
    ("left_upper_leg", &["LeftUpperLeg"], &[]),
    ("left_lower_leg", &["LeftLowerLeg"], &[]),
    ("left_foot", &["LeftFoot"], &[]),
    ("right_upper_leg", &["RightUpperLeg"], &[]),
    ("right_lower_leg", &["RightLowerLeg"], &[]),
    ("right_foot", &["RightFoot"], &[]),
];

/// Roblox's own body scales: name, property, least, most.
pub const BUILD: &[(&str, &str, f32, f32)] = &[
    ("height", "HeightScale", 0.1, 5.0),
    ("width", "WidthScale", 0.1, 5.0),
    ("depth", "DepthScale", 0.1, 5.0),
    ("head", "HeadScale", 0.1, 5.0),
    ("body_type", "BodyTypeScale", 0.0, 1.0),
    ("proportion", "ProportionScale", 0.0, 1.0),
];

/// Where on a body something can be worn or held.
pub const HOLDS: &[(&str, &str)] = &[
    ("right_hand", "in the palm; -Z points ahead while the arm hangs and up when it is held out, as a sword does; +Y goes up the arm"),
    ("left_hand", "the same on the left"),
    ("head", "the middle of the head; the face looks along -Z"),
    ("hat", "the top of the head"),
    ("face", "the front of the face"),
    ("neck", "the bottom of the neck"),
    ("front", "the middle of the chest, on it"),
    ("back", "the middle of the back, on it; +Z is away from the body"),
    ("left_shoulder", "on top of it"),
    ("right_shoulder", "on top of it"),
    ("waist", "the middle of the waist"),
    ("waist_front", "the front of the waist"),
    ("waist_back", "the back of the waist; +Z is away from the body"),
    ("left_foot", "under the ankle"),
    ("right_foot", "under the ankle"),
    ("root", "the middle of the body, not swinging with it"),
];

pub const DEEDS: &[&str] = &["idle", "walk", "run", "sit"];
const MOST_MADE: usize = 12;

pub fn slot(name: &str) -> Option<&'static (&'static str, &'static str, &'static [u32], (u32, u32), &'static str)> {
    SLOTS.iter().find(|s| s.0 == name)
}

/// The slot the catalogue's asset type goes into.
pub fn slot_of(asset_type: u64) -> Option<&'static str> {
    SLOTS.iter().find(|s| s.2.iter().any(|t| *t as u64 == asset_type)).map(|s| s.0)
}

/// How many of a slot can be worn at a time.
pub fn single(slot: &str) -> bool {
    matches!(slot, "shirt" | "pants" | "tshirt" | "face" | "left_shoe" | "right_shoe") || GROUPS[2].1.contains(&slot)
}

fn list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

pub fn limbs() -> String {
    list(LIMBS.iter().map(|l| l.0))
}
pub fn holds() -> String {
    list(HOLDS.iter().map(|l| l.0))
}

/// What is wrong with a look, if anything.
pub fn problems(project: &Project, rig: Rig, l: &Look) -> Vec<String> {
    let mut out = Vec::new();
    for w in &l.items {
        if slot(&w.slot).is_none() {
            out.push(format!("no slot '{}'; there is: {}", w.slot, list(SLOTS.iter().map(|s| s.0))));
        }
        if w.scale.iter().any(|v| !(0.1..=4.0).contains(v)) || w.at.iter().any(|v| !v.is_finite() || v.abs() > 20.0) || w.turn.iter().any(|v| !v.is_finite()) {
            out.push(format!("item {}: its scale goes from 0.1 to 4 and 'at' up to 20 studs", w.id));
        }
    }
    for w in &l.without {
        if slot(w).is_none() && !GROUPS.iter().any(|g| g.0 == w) {
            out.push(format!("nothing called '{w}' to take off; there is: {}, {}", list(GROUPS.iter().map(|g| g.0)), list(SLOTS.iter().map(|s| s.0))));
        }
    }
    for n in l.colors.keys().chain(l.materials.keys()).chain(l.shape.keys()) {
        match LIMBS.iter().find(|x| x.0 == n) {
            None => out.push(format!("no limb '{n}'; there is: {}", limbs())),
            Some(x) if rig == Rig::R6 && x.2.is_empty() => out.push(format!("an R6 body has no {n}; make them R15 for that")),
            _ => {}
        }
    }
    out.extend(l.materials.values().filter_map(|m| sets::no_material(project, m)));
    for (n, v) in &l.shape {
        if v.iter().any(|v| !v.is_finite() || !(0.05..=10.0).contains(v)) {
            out.push(format!("the shape of {n} goes from 0.05 to 10 times"));
        }
    }
    for (n, v) in &l.build {
        match BUILD.iter().find(|b| b.0 == n) {
            None => out.push(format!("no '{n}' in 'build'; there is: {}", list(BUILD.iter().map(|b| b.0)))),
            Some(b) if !(b.2..=b.3).contains(v) => out.push(format!("'{n}' goes from {} to {}", b.2, b.3)),
            _ => {}
        }
    }
    for n in l.moves.keys().filter(|n| !DEEDS.contains(&n.as_str())) {
        out.push(format!("no '{n}' in 'moves'; there is: {}", DEEDS.join(", ")));
    }
    if l.made.len() > MOST_MADE {
        out.push(format!("{} own things are too many; {MOST_MADE} at most", l.made.len()));
    }
    for (i, o) in l.made.iter().enumerate() {
        out.extend(crate::compile::object_problems(project, o));
        if !HOLDS.iter().any(|h| h.0 == o.hold) {
            out.push(format!("'{}' has to say where it is worn; 'hold' is one of: {}", o.id, holds()));
        }
        if l.made[..i].iter().any(|p| p.id == o.id) {
            out.push(format!("two own things are called '{}'", o.id));
        }
    }
    out
}

/// The parts some limbs stand for, the general names first, so `arms` can be
/// put right by `left_hand`.
fn spread<'a, T>(rig: Rig, of: impl Iterator<Item = (&'a String, T)>) -> Vec<(&'static str, T)>
where
    T: Clone,
{
    let mut named: Vec<(usize, T)> = of.filter_map(|(n, v)| Some((LIMBS.iter().position(|l| l.0 == n)?, v))).collect();
    named.sort_by_key(|n| n.0);
    let mut out: Vec<(&'static str, T)> = Vec::new();
    for (i, v) in named {
        for part in if rig == Rig::R6 { LIMBS[i].2 } else { LIMBS[i].1 } {
            out.retain(|o| o.0 != *part);
            out.push((part, v.clone()));
        }
    }
    out
}

/// A look as the script that builds the character takes it; nothing for a
/// plain one.
pub fn spec(rig: Rig, l: &Look) -> Option<Value> {
    if *l == Look::default() {
        return None;
    }
    let bare: Vec<&str> = l
        .without
        .iter()
        .flat_map(|w| match GROUPS.iter().find(|g| g.0 == w) {
            Some(g) => g.1.to_vec(),
            None => vec![w.as_str()],
        })
        .collect();
    let map = |v: Vec<(&'static str, Value)>| Value::Object(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    let mut order = 0;
    let items: Vec<Value> = l
        .items
        .iter()
        .filter_map(|w| {
            let s = slot(&w.slot)?;
            let layered = ["layered_tshirt", "layered_shirt", "layered_pants", "jacket", "sweater", "shorts", "dress", "left_shoe", "right_shoe"].contains(&s.0);
            order += 1;
            Some(json!({ "id": w.id, "slot": s.0, "type": s.1, "layer": layered.then_some(order), "at": w.at, "turn": w.turn, "scale": w.scale, "puff": w.puff }))
        })
        .collect();
    Some(json!({
        "bare": bare,
        "items": items,
        "colors": map(spread(rig, l.colors.iter().map(|(k, v)| (k, json!(v))))),
        "materials": map(spread(rig, l.materials.iter().map(|(k, v)| (k, json!([sets::material(v).map_or("Plastic", sets::material_name), sets::texture(v)]))))),
        "shape": map(spread(rig, l.shape.iter().map(|(k, v)| (k, json!(v))))),
        "build": l.build.iter().filter_map(|(k, v)| Some((BUILD.iter().find(|b| b.0 == k)?.1.to_string(), json!(v)))).collect::<serde_json::Map<_, _>>(),
        "made": l.made.iter().map(|o| json!({ "id": o.id, "hold": o.hold, "sway": o.sway, "o": crate::track::origin(o.at, o.yaw, o.tilt), "parts": sets::object(o).iter().map(|p| crate::live::spec(p, 0.0)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "fade": l.transparency.clamp(0.0, 1.0),
        "glow": l.glow
    }))
}

/// Ready-made things to wear, built from parts: name, where they go, sway.
pub const READY: &[(&str, &str, f32)] = &[
    ("cape", "neck", 1.0),
    ("long_cape", "neck", 1.0),
    ("wings", "back", 0.0),
    ("halo", "hat", 0.0),
    ("crown", "hat", 0.0),
    ("horns", "hat", 0.0),
    ("backpack", "back", 0.0),
    ("belt", "waist", 0.0),
    ("tail", "waist_back", 0.6),
    ("glasses", "face", 0.0),
    ("scarf", "neck", 0.0),
    ("sword", "right_hand", 0.0),
    ("shield", "left_hand", 0.0),
    ("staff", "right_hand", 0.0),
    ("torch", "right_hand", 0.0),
];

fn brick(name: &str, shape: &str, at: [f32; 3], size: [f32; 3], turn: [f32; 3], color: [u8; 3], material: &str) -> Brick {
    serde_json::from_value(json!({ "name": name, "shape": shape, "at": at, "size": size, "turn": turn, "color": color, "material": material })).expect("a part")
}

/// One of `READY`, in two colours.
pub fn ready(kind: &str, main: Option<[u8; 3]>, trim: Option<[u8; 3]>) -> Option<Object> {
    let (_, hold, sway) = READY.iter().find(|r| r.0 == kind)?;
    let c = |v: [u8; 3]| main.unwrap_or(v);
    let t = |v: [u8; 3]| trim.unwrap_or(v);
    let gold = [236, 190, 72];
    let mut p = Vec::new();
    match kind {
        "cape" | "long_cape" => {
            // Strips from the shoulders down, each hung on the one above.
            let n = if kind == "cape" { 7 } else { 9 };
            let red = c([168, 28, 36]);
            for i in 0..n {
                let k = i as f32;
                let wide = 1.9 + k * 0.09;
                p.push(brick("Cloth", "block", [0.0, -0.2 - k * 0.42, 0.66 + k * 0.035], [wide, 0.46, 0.09], [0.0; 3], red.map(|v| (v as f32 * (1.0 - k * 0.012)) as u8), "Fabric"));
            }
            let last = n as f32 - 1.0;
            p.push(brick("Hem", "block", [0.0, -0.45 - last * 0.42, 0.665 + last * 0.035], [1.92 + last * 0.09, 0.1, 0.11], [0.0; 3], t(gold), "Fabric"));
            p.push(brick("Collar", "block", [0.0, 0.02, 0.5], [2.0, 0.24, 0.34], [0.0; 3], t(gold), "Fabric"));
            for s in [-1.0, 1.0] {
                p.push(brick("Clasp", "ball", [0.75 * s, 0.0, -0.52], [0.28; 3], [0.0; 3], t(gold), "Metal"));
                p.push(brick("Strap", "block", [0.86 * s, 0.05, 0.0], [0.26, 0.12, 1.0], [0.0; 3], red, "Fabric"));
            }
        }
        "wings" => {
            for s in [-1.0f32, 1.0] {
                for (i, (long, lean)) in [(3.4, 58.0), (3.1, 72.0), (2.6, 88.0), (2.0, 104.0), (1.4, 122.0)].iter().enumerate() {
                    let r = f32::to_radians(*lean);
                    let (x, y) = (r.sin() * long / 2.0 + 0.35, r.cos() * long / 2.0 + 0.4);
                    p.push(brick("Feather", "ball", [x * s, y, 0.25 + i as f32 * 0.07], [0.62, *long, 0.14], [0.0, 0.0, -lean * s], c([244, 244, 250]), "SmoothPlastic"));
                }
                p.push(brick("Joint", "ball", [0.35 * s, 0.4, 0.2], [0.5, 0.7, 0.4], [0.0; 3], t([224, 224, 236]), "SmoothPlastic"));
            }
        }
        "halo" => {
            for i in 0..12 {
                let a = i as f32 * 30.0;
                let r = a.to_radians();
                p.push(brick("Ring", "block", [r.sin() * 0.85, 0.75, r.cos() * 0.85], [0.47, 0.12, 0.12], [0.0, a, 0.0], c([255, 236, 150]), "Neon"));
            }
            p[0].light = 9.0;
        }
        "crown" => {
            for i in 0..10 {
                let a = i as f32 * 36.0;
                let r = a.to_radians();
                p.push(brick("Band", "block", [r.sin() * 0.66, 0.1, r.cos() * 0.66], [0.46, 0.36, 0.1], [0.0, a, 0.0], c(gold), "Metal"));
                if i % 2 == 0 {
                    p.push(brick("Point", "block", [r.sin() * 0.66, 0.4, r.cos() * 0.66], [0.2, 0.3, 0.09], [0.0, a, 0.0], c(gold), "Metal"));
                    p.push(brick("Jewel", "ball", [r.sin() * 0.7, 0.6, r.cos() * 0.7], [0.18; 3], [0.0; 3], t([196, 30, 58]), "Glass"));
                }
            }
        }
        "horns" => {
            for s in [-1.0f32, 1.0] {
                for i in 0..4 {
                    let k = i as f32;
                    p.push(brick("Horn", "cylinder", [(0.42 + k * 0.13) * s, 0.02 + k * 0.24, -0.1 + k * 0.03], [0.34 - k * 0.075, 0.32, 0.34 - k * 0.075], [0.0, 0.0, (-32.0 + k * 9.0) * s], c([74, 40, 36]), "SmoothPlastic"));
                }
            }
        }
        "backpack" => {
            p.push(brick("Bag", "block", [0.0, -0.1, 0.5], [1.5, 1.8, 0.85], [0.0; 3], c([58, 92, 148]), "Fabric"));
            p.push(brick("Flap", "block", [0.0, 0.72, 0.52], [1.54, 0.3, 0.92], [0.0; 3], t([40, 62, 104]), "Fabric"));
            p.push(brick("Pocket", "block", [0.0, -0.4, 1.0], [1.05, 0.85, 0.24], [0.0; 3], t([40, 62, 104]), "Fabric"));
            for s in [-1.0, 1.0] {
                p.push(brick("Strap", "block", [0.55 * s, 0.1, -1.04], [0.22, 1.6, 0.1], [0.0; 3], t([40, 62, 104]), "Fabric"));
                p.push(brick("Strap", "block", [0.55 * s, 0.93, -0.48], [0.22, 0.12, 1.2], [0.0; 3], t([40, 62, 104]), "Fabric"));
            }
        }
        "belt" => {
            p.push(brick("Belt", "block", [0.0; 3], [2.1, 0.28, 1.12], [0.0; 3], c([74, 48, 32]), "Fabric"));
            p.push(brick("Buckle", "block", [0.0, 0.0, -0.58], [0.42, 0.36, 0.08], [0.0; 3], t(gold), "Metal"));
        }
        "tail" => {
            for i in 0..7 {
                let k = i as f32;
                p.push(brick("Tail", "ball", [0.0, -0.1 - k * 0.2 + k * k * 0.03, 0.2 + k * 0.36], [0.46 - k * 0.025; 3], [0.0; 3], if i == 6 { t([244, 238, 228]) } else { c([206, 120, 52]) }, "SmoothPlastic"));
            }
        }
        "glasses" => {
            for s in [-1.0, 1.0] {
                p.push(brick("Lens", "block", [0.27 * s, 0.1, -0.05], [0.42, 0.26, 0.05], [0.0; 3], c([26, 28, 34]), "Glass"));
                p.push(brick("Arm", "block", [0.6 * s, 0.14, 0.4], [0.05, 0.07, 0.95], [0.0; 3], t([20, 20, 22]), "SmoothPlastic"));
            }
            p.push(brick("Bridge", "block", [0.0, 0.17, -0.05], [1.2, 0.07, 0.06], [0.0; 3], t([20, 20, 22]), "SmoothPlastic"));
        }
        "scarf" => {
            for i in 0..10 {
                let a = i as f32 * 36.0;
                let r = a.to_radians();
                p.push(brick("Wrap", "block", [r.sin() * 0.62, 0.1, r.cos() * 0.6], [0.44, 0.36, 0.24], [0.0, a, 0.0], if i % 2 == 0 { c([190, 44, 44]) } else { t([238, 230, 214]) }, "Fabric"));
            }
            for i in 0..4 {
                p.push(brick("End", "block", [0.38, -0.2 - i as f32 * 0.32, -0.62], [0.42, 0.33, 0.12], [0.0; 3], if i % 2 == 0 { c([190, 44, 44]) } else { t([238, 230, 214]) }, "Fabric"));
            }
        }
        "sword" => {
            p.push(brick("Grip", "cylinder", [0.0; 3], [0.2, 0.9, 0.2], [90.0, 0.0, 0.0], t([70, 44, 30]), "Fabric"));
            p.push(brick("Guard", "block", [0.0, 0.0, -0.5], [1.0, 0.2, 0.16], [0.0; 3], t(gold), "Metal"));
            p.push(brick("Blade", "block", [0.0, 0.0, -2.2], [0.34, 0.09, 3.3], [0.0; 3], c([212, 218, 228]), "Metal"));
            p.push(brick("Point", "wedge", [0.0, 0.0, -4.05], [0.09, 0.34, 0.42], [0.0, 0.0, 90.0], c([212, 218, 228]), "Metal"));
            p.push(brick("Pommel", "ball", [0.0, 0.0, 0.52], [0.3; 3], [0.0; 3], t(gold), "Metal"));
        }
        "shield" => {
            p.push(brick("Board", "cylinder", [-0.35, 0.0, 0.0], [2.9, 0.2, 2.9], [0.0, 0.0, 90.0], c([52, 84, 150]), "Wood"));
            p.push(brick("Rim", "cylinder", [-0.3, 0.0, 0.0], [3.15, 0.16, 3.15], [0.0, 0.0, 90.0], t([176, 180, 190]), "Metal"));
            p.push(brick("Boss", "ball", [-0.45, 0.0, 0.0], [0.4, 0.9, 0.9], [0.0; 3], t([176, 180, 190]), "Metal"));
        }
        "staff" => {
            p.push(brick("Pole", "cylinder", [0.0, 0.9, 0.0], [0.22, 6.0, 0.22], [0.0; 3], c([98, 66, 42]), "Wood"));
            p.push(brick("Gem", "ball", [0.0, 4.1, 0.0], [0.75; 3], [0.0; 3], t([120, 210, 255]), "Neon"));
            p[1].light = 12.0;
        }
        "torch" => {
            p.push(brick("Pole", "cylinder", [0.0, 0.0, -0.6], [0.24, 2.4, 0.24], [90.0, 0.0, 0.0], c([98, 66, 42]), "Wood"));
            p.push(brick("Flame", "ball", [0.0, 0.0, -1.95], [0.5, 0.5, 0.8], [0.0; 3], t([255, 158, 48]), "Neon"));
            p[1].light = 18.0;
        }
        _ => return None,
    }
    Some(Object { id: kind.into(), hold: hold.to_string(), sway: *sway, solid: false, parts: p, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_checked_and_spread() {
        let p = Project::default();
        let l: Look = serde_json::from_value(json!({
            "items": [{ "id": 5, "slot": "jacket" }, { "id": 6, "slot": "back", "scale": 1.5 }],
            "without": ["accessories"], "colors": { "arms": [1, 2, 3], "left_hand": [9, 9, 9] },
            "shape": { "arms": [2, 1, 2], "head": 1.5 }, "build": { "height": 1.4 }
        }))
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(problems(&p, Rig::R15, &l).is_empty(), "{:?}", problems(&p, Rig::R15, &l));
        let v = spec(Rig::R15, &l).unwrap();
        assert_eq!(v["colors"]["LeftHand"], json!([9, 9, 9]));
        assert_eq!(v["colors"]["RightHand"], json!([1, 2, 3]));
        assert_eq!(v["shape"]["LeftUpperArm"], json!([2.0, 1.0, 2.0]));
        assert_eq!((&v["items"][0]["layer"], &v["items"][1]["layer"], &v["items"][1]["scale"][2]), (&json!(1), &json!(null), &json!(1.5)));
        assert!(v["bare"].as_array().unwrap().contains(&json!("hat")));
        assert_eq!(v["build"]["HeightScale"], json!(1.4f32));
        assert!(spec(Rig::R6, &l).unwrap()["shape"].get("Left Arm").is_some());
        assert!(problems(&p, Rig::R6, &l).iter().any(|p| p.contains("left_hand")));
        assert!(spec(Rig::R15, &Look::default()).is_none());
        assert_eq!(slot_of(46), Some("back"));
    }

    #[test]
    fn ready_things_can_be_worn() {
        let p = Project::default();
        for (k, ..) in READY {
            let l = Look { made: vec![ready(k, Some([200, 30, 30]), None).unwrap()], ..Default::default() };
            assert_eq!(problems(&p, Rig::R15, &l), Vec::<String>::new(), "{k}");
        }
        assert!(ready("moon", None, None).is_none());
    }
}
