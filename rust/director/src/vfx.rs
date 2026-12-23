//! Particle effects: the catalogue, reading them out of Roblox models, and
//! the pictures they are made of.
//!
//! An effect is kept as data (`Vfx::spec`), not as a file: `reel_client.luau`
//! builds it from there, so one can be tried in the running film before it is
//! imported, and nothing but particles, beams and lights ever comes along.

use rbx_dom_weak::{
    types::{CFrame, Matrix3, Ref, Variant, Vector3},
    ustr, WeakDom,
};
use serde_json::{json, Map, Value};

use crate::{
    clip,
    sets::{mul, mul3},
};

/// What is taken over of each class; anything else in a model stays behind.
const KEPT: &[(&str, &[&str])] = &[
    (
        "ParticleEmitter",
        &[
            "Acceleration", "Brightness", "Color", "Drag", "EmissionDirection", "FlipbookFramerate", "FlipbookLayout", "FlipbookMode", "FlipbookStartRandom", "Lifetime", "LightEmission",
            "LightInfluence", "LockedToPart", "Orientation", "Rate", "RotSpeed", "Rotation", "Shape", "ShapeInOut", "ShapePartial", "ShapeStyle", "Size", "Speed", "SpreadAngle", "Squash", "Texture",
            "Transparency", "VelocityInheritance", "ZOffset",
        ],
    ),
    ("Beam", &["Brightness", "Color", "CurveSize0", "CurveSize1", "FaceCamera", "LightEmission", "LightInfluence", "Segments", "Texture", "TextureLength", "TextureMode", "TextureSpeed", "Transparency", "Width0", "Width1", "ZOffset"]),
    ("PointLight", &["Brightness", "Color", "Range"]),
    ("SpotLight", &["Angle", "Brightness", "Color", "Face", "Range"]),
    ("SurfaceLight", &["Angle", "Brightness", "Color", "Face", "Range"]),
    ("Fire", &["Color", "Heat", "SecondaryColor", "Size"]),
    ("Smoke", &["Color", "Opacity", "RiseVelocity", "Size"]),
    ("Sparkles", &["SparkleColor"]),
];

/// More than any effect needs, and what a phone can still draw.
const MOST: usize = 40;

fn r3(v: f32) -> f64 {
    (v as f64 * 1e3).round() / 1e3
}

/// A property as the client reads it back.
fn plain(v: &Variant) -> Option<Value> {
    Some(match v {
        Variant::Bool(b) => json!(b),
        Variant::Float32(v) if v.is_finite() => json!(r3(*v)),
        Variant::Float64(v) if v.is_finite() => json!(r3(*v as f32)),
        Variant::Int32(v) => json!(v),
        Variant::Int64(v) => json!(v),
        Variant::Enum(e) => json!({ "e": e.to_u32() }),
        Variant::Vector2(v) => json!({ "v2": [r3(v.x), r3(v.y)] }),
        Variant::Vector3(v) => json!({ "v3": [r3(v.x), r3(v.y), r3(v.z)] }),
        Variant::Color3(c) => json!({ "rgb": [r3(c.r), r3(c.g), r3(c.b)] }),
        Variant::Color3uint8(c) => json!({ "rgb": ([c.r, c.g, c.b].map(|v| r3(v as f32 / 255.0))) }),
        Variant::NumberRange(r) => json!({ "nr": [r3(r.min), r3(r.max)] }),
        Variant::NumberSequence(s) => json!({ "ns": s.keypoints.iter().map(|k| [r3(k.time), r3(k.value), r3(k.envelope)]).collect::<Vec<_>>() }),
        Variant::ColorSequence(s) => json!({ "cs": s.keypoints.iter().map(|k| [r3(k.time), r3(k.color.r), r3(k.color.g), r3(k.color.b)]).collect::<Vec<_>>() }),
        Variant::ContentId(c) => json!(c.as_str()),
        Variant::Content(c) => json!(c.as_uri()?),
        Variant::String(s) => json!(s),
        _ => return None,
    })
}

fn frame(dom: &WeakDom, r: Ref) -> CFrame {
    match dom.get_by_ref(r).and_then(|i| i.properties.get(&ustr("CFrame"))) {
        Some(Variant::CFrame(c)) => *c,
        _ => CFrame::identity(),
    }
}

fn joined(a: CFrame, b: CFrame) -> CFrame {
    let p = mul(a.orientation, [b.position.x, b.position.y, b.position.z]);
    CFrame::new(Vector3::new(a.position.x + p[0], a.position.y + p[1], a.position.z + p[2]), mul3(a.orientation, b.orientation))
}

fn is_part(dom: &WeakDom, r: Ref) -> bool {
    dom.get_by_ref(r).is_some_and(|i| matches!(i.properties.get(&ustr("Size")), Some(Variant::Vector3(_))))
}

/// Where something that gives off particles stands, and how large it is.
fn stand(dom: &WeakDom, r: Ref) -> (CFrame, [f32; 3]) {
    let mut at = CFrame::identity();
    let mut size = [0.0; 3];
    let mut next = Some(r);
    while let Some(n) = next.and_then(|n| dom.get_by_ref(n)) {
        if is_part(dom, n.referent()) {
            if n.referent() == r {
                if let Some(Variant::Vector3(s)) = n.properties.get(&ustr("Size")) {
                    size = [s.x, s.y, s.z].map(|v| v.min(60.0));
                }
            }
            return (joined(frame(dom, n.referent()), at), size);
        }
        if n.class == "Attachment" || n.class == "Bone" {
            at = joined(frame(dom, n.referent()), at);
        }
        next = Some(n.parent());
    }
    (at, size)
}

fn attribute(dom: &WeakDom, r: Ref, names: &[&str]) -> Option<f32> {
    let Some(Variant::Attributes(a)) = dom.get_by_ref(r)?.properties.get(&ustr("Attributes")) else { return None };
    names.iter().find_map(|n| match a.get(*n)? {
        Variant::Float64(v) => Some(*v as f32),
        Variant::Float32(v) => Some(*v),
        Variant::Int32(v) => Some(*v as f32),
        _ => None,
    })
}

fn gives(dom: &WeakDom, r: Ref) -> bool {
    dom.get_by_ref(r).is_some_and(|i| KEPT.iter().any(|k| i.class == k.0))
}

/// How many things under a node are worth keeping.
pub fn count(dom: &WeakDom, root: Ref) -> usize {
    dom.descendants_of(root).filter(|i| gives(dom, i.referent())).count()
}

/// The effect below `root`, around its own middle. None when there is
/// nothing to see.
pub fn spec(dom: &WeakDom, root: Ref) -> Option<Value> {
    let mut holders: Vec<(Ref, CFrame, [f32; 3], Vec<Value>)> = Vec::new();
    for i in dom.descendants_of(root) {
        let r = i.referent();
        let Some((class, props)) = KEPT.iter().find(|k| i.class == k.0) else { continue };
        if holders.iter().map(|h| h.3.len()).sum::<usize>() >= MOST {
            break;
        }
        let mut p = Map::new();
        for name in *props {
            // (newer files say `TextureContent`)
            let v = i.properties.get(&ustr(name)).or_else(|| i.properties.get(&ustr(&format!("{name}Content"))));
            if let Some(v) = v.and_then(plain) {
                p.insert(name.to_string(), v);
            }
        }
        if *class == "ParticleEmitter" && p.get("Texture").is_none_or(|t| t.as_str().is_none_or(str::is_empty)) {
            p.remove("Texture");
        }
        let mut node = json!({ "c": class, "p": p });
        let on = !matches!(i.properties.get(&ustr("Enabled")), Some(Variant::Bool(false)));
        let given = attribute(dom, r, &["EmitCount", "emitCount", "Count", "Amount"]);
        if *class == "ParticleEmitter" && (!on || given.is_some()) {
            let rate = i.properties.get(&ustr("Rate")).and_then(plain).and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
            node["emit"] = json!(given.unwrap_or((rate * 0.25).clamp(1.0, 30.0)).round().clamp(0.0, 200.0));
            if let Some(d) = attribute(dom, r, &["EmitDelay", "emitDelay", "Delay"]).filter(|d| *d > 0.0) {
                node["delay"] = json!(r3(d.min(10.0)));
            }
        } else if !on && *class != "ParticleEmitter" {
            continue;
        }
        let place = if *class == "Beam" {
            let end = |k: &str| match i.properties.get(&ustr(k)) {
                Some(Variant::Ref(a)) if a.is_some() => Some(stand(dom, *a).0),
                _ => None,
            };
            let (Some(a), Some(b)) = (end("Attachment0"), end("Attachment1")) else { continue };
            // (kept from the first end; the holder stands there)
            let turn = a.orientation;
            let d = [b.position.x - a.position.x, b.position.y - a.position.y, b.position.z - a.position.z];
            let back = |m: Matrix3, v: [f32; 3]| [m.x.x * v[0] + m.y.x * v[1] + m.z.x * v[2], m.x.y * v[0] + m.y.y * v[1] + m.z.y * v[2], m.x.z * v[0] + m.y.z * v[1] + m.z.z * v[2]];
            node["to"] = json!(back(turn, d).map(r3));
            (r, a, [0.0; 3])
        } else {
            let (at, size) = stand(dom, i.parent());
            (i.parent(), at, size)
        };
        match holders.iter_mut().find(|h| h.0 == place.0) {
            Some(h) => h.3.push(node),
            None => holders.push((place.0, place.1, place.2, vec![node])),
        }
    }
    if holders.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for h in &holders {
        for (k, v) in [h.1.position.x, h.1.position.y, h.1.position.z].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
    }
    let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
    Some(
        holders
            .into_iter()
            .map(|(_, c, size, make)| {
                let t = c.orientation;
                let mut h = json!({ "at": [r3(c.position.x - mid[0]), r3(c.position.y - mid[1]), r3(c.position.z - mid[2])], "make": make });
                if size != [0.0; 3] {
                    h["size"] = json!(size.map(r3));
                }
                if t != CFrame::identity().orientation {
                    h["turn"] = json!([t.x.x, t.x.y, t.x.z, t.y.x, t.y.y, t.y.z, t.z.x, t.z.y, t.z.z].map(r3));
                }
                h
            })
            .collect(),
    )
}

/// Whether it is over after one burst, and after how many seconds the last
/// of it is gone.
pub fn length(spec: &Value) -> (bool, f32) {
    let (mut burst, mut end) = (true, 0.0f32);
    for n in spec.as_array().into_iter().flatten().flat_map(|h| h["make"].as_array().into_iter().flatten()) {
        if n["c"] != "ParticleEmitter" {
            continue;
        }
        burst &= n.get("emit").is_some();
        let life = n["p"]["Lifetime"]["nr"][1].as_f64().unwrap_or(5.0) as f32;
        end = end.max(life + n["delay"].as_f64().unwrap_or(0.0) as f32);
    }
    let any = end > 0.0;
    (burst && any, if any { end.clamp(0.2, 20.0) } else { 4.0 })
}

/// The effects in a model file, with their names: everything as one, or each
/// child for itself where a file is a whole collection.
pub fn read(bytes: &[u8]) -> Result<Vec<(String, Value)>, String> {
    let dom = clip::read_dom(bytes)?;
    let mut at = dom.root_ref();
    loop {
        let with: Vec<Ref> = dom.get_by_ref(at).unwrap().children().iter().copied().filter(|c| gives(&dom, *c) || count(&dom, *c) > 0).collect();
        match &with[..] {
            [] => return Ok(vec![]),
            [one] if !gives(&dom, *one) && !is_part(&dom, *one) => at = *one,
            _ if count(&dom, at) <= 14 => {
                let name = dom.get_by_ref(if with.len() == 1 { with[0] } else { at }).unwrap().name.clone();
                return Ok(spec(&dom, at).map(|s| (name, s)).into_iter().collect());
            }
            many => return Ok(many.iter().filter_map(|r| Some((dom.get_by_ref(*r)?.name.clone(), spec(&dom, *r)?))).take(150).collect()),
        }
    }
}
