//! The sets: environments built from Roblox parts, with named marks for the
//! director to place people on and floor plans for them to walk around.
//!
//! Roblox's own template places need a sign-in to download, so a film that
//! must open for everyone can't rely on them; a user's own places and models
//! come in through `import_model` instead.

use rbx_dom_weak::{
    types::{CFrame, Color3, Color3uint8, Enum, Matrix3, UDim, UDim2, Vector3},
    InstanceBuilder,
};

use crate::{
    model::{Form, Object, PartEdit, Project},
    path::Block,
};

#[derive(Clone, Debug)]
pub struct Mark {
    pub name: String,
    pub at: [f32; 2],
    /// Which way someone standing here looks.
    pub yaw: f32,
    /// The top of the seat, for marks that are sat on.
    pub seat: Option<f32>,
    pub note: String,
}

pub struct Set {
    pub id: String,
    pub name: String,
    pub about: String,
    pub outdoors: bool,
    pub clock: f32,
    pub marks: Vec<Mark>,
    pub blocks: Vec<Block>,
    /// Walkable area.
    pub bounds: Block,
    pub pieces: Vec<Piece>,
    /// Which piece a block of `blocks` stands for.
    owners: Vec<(usize, usize)>,
}

/// The folders of a set: `Walls` are what a camera can't see through.
pub const FOLDERS: [&str; 3] = ["Parts", "Walls", "Lights"];

/// One part, as data: it becomes an instance in a place file, or a message
/// to a film that is already running.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub folder: &'static str,
    /// Its number in the folder. `Parts/12` names a part of a set.
    pub n: usize,
    pub name: String,
    pub c: [f32; 3],
    pub s: [f32; 3],
    pub turn: Matrix3,
    pub color: Rgb,
    pub material: u32,
    /// The project's texture it wears, over `material`.
    pub texture: String,
    pub form: Form,
    pub transparency: f32,
    pub shadow: bool,
    /// Range, brightness and colour of its light.
    pub light: Option<(f32, f32, Rgb)>,
    pub sign: Option<Sign>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub text: String,
    pub ink: Rgb,
    /// On the face looking along +Z, or -Z.
    pub back: bool,
}

impl Piece {
    pub fn key(&self) -> String {
        format!("{}/{}", self.folder, self.n)
    }

    /// A ball that isn't round or a cylinder that is flattened. Roblox draws
    /// those as round as their shortest side, unless a mesh fills them out.
    pub fn squeezed(&self) -> bool {
        let odd = |a: f32, b: f32| (a - b).abs() > 0.01 * a.max(b);
        match self.form {
            Form::Ball => odd(self.s[0], self.s[1]) || odd(self.s[1], self.s[2]),
            Form::Cylinder => odd(self.s[1], self.s[2]),
            _ => false,
        }
    }

    /// Enum.PartType value.
    pub fn shape(&self) -> u32 {
        match self.form {
            Form::Ball => 0,
            Form::Block => 1,
            Form::Cylinder => 2,
            Form::Wedge => 3,
        }
    }

    pub fn instance(&self) -> InstanceBuilder {
        let rgb = |c: Rgb| Color3::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
        let mut b = InstanceBuilder::new("Part")
            .with_name(self.name.clone())
            .with_property("Anchored", true)
            .with_property("Size", Vector3::new(self.s[0], self.s[1], self.s[2]))
            .with_property("CFrame", CFrame::new(Vector3::new(self.c[0], self.c[1], self.c[2]), self.turn))
            .with_property("Color", Color3uint8::new(self.color[0], self.color[1], self.color[2]))
            .with_property("Material", Enum::from_u32(self.material))
            .with_property("MaterialVariant", self.texture.clone())
            .with_property("TopSurface", Enum::from_u32(0))
            .with_property("BottomSurface", Enum::from_u32(0));
        if self.squeezed() {
            b = b.with_child(InstanceBuilder::new("SpecialMesh").with_name("Mesh").with_property("MeshType", Enum::from_u32(if self.form == Form::Ball { 3 } else { 4 })));
        } else if self.form != Form::Block {
            b = b.with_property("Shape", Enum::from_u32(self.shape()));
        }
        if self.transparency > 0.0 {
            b = b.with_property("Transparency", self.transparency).with_property("CastShadow", false);
        }
        if !self.shadow {
            b = b.with_property("CastShadow", false).with_property("CanCollide", false);
        }
        if let Some((range, brightness, color)) = self.light {
            b = b.with_child(InstanceBuilder::new("PointLight").with_property("Range", range).with_property("Brightness", brightness).with_property("Color", rgb(color)));
        }
        if let Some(s) = &self.sign {
            let label = InstanceBuilder::new("TextLabel")
                .with_name("Text")
                .with_property("Size", UDim2::new(UDim::new(0.92, 0), UDim::new(0.8, 0)))
                .with_property("Position", UDim2::new(UDim::new(0.04, 0), UDim::new(0.1, 0)))
                .with_property("BackgroundTransparency", 1.0f32)
                .with_property("TextColor3", rgb(s.ink))
                .with_property("TextScaled", true)
                .with_property("Text", s.text.clone());
            b = b.with_child(
                InstanceBuilder::new("SurfaceGui")
                    .with_name("Writing")
                    .with_property("Face", Enum::from_u32(if s.back { 2 } else { 5 }))
                    .with_property("SizingMode", Enum::from_u32(1))
                    .with_property("PixelsPerStud", 40.0f32)
                    .with_child(label),
            );
        }
        b
    }
}

pub fn mul(m: Matrix3, v: [f32; 3]) -> [f32; 3] {
    let dot = |a: Vector3| a.x * v[0] + a.y * v[1] + a.z * v[2];
    [dot(m.x), dot(m.y), dot(m.z)]
}

pub fn mul3(a: Matrix3, b: Matrix3) -> Matrix3 {
    let col = |v: [f32; 3]| mul(a, v);
    let (c0, c1, c2) = (col([b.x.x, b.y.x, b.z.x]), col([b.x.y, b.y.y, b.z.y]), col([b.x.z, b.y.z, b.z.z]));
    Matrix3::new(Vector3::new(c0[0], c1[0], c2[0]), Vector3::new(c0[1], c1[1], c2[1]), Vector3::new(c0[2], c1[2], c2[2]))
}

/// Half the size of the upright box around a turned one.
pub fn reach(turn: Matrix3, s: [f32; 3]) -> [f32; 3] {
    let r = |a: Vector3| (a.x.abs() * s[0] + a.y.abs() * s[1] + a.z.abs() * s[2]) / 2.0;
    [r(turn.x), r(turn.y), r(turn.z)]
}

/// What a walking body would hit of a part, if anything.
fn footprint(c: [f32; 3], turn: Matrix3, s: [f32; 3]) -> Option<Block> {
    let h = reach(turn, s);
    (c[1] - h[1] < 4.5 && c[1] + h[1] > 0.6).then(|| [c[0] - h[0], c[2] - h[2], c[0] + h[0], c[2] + h[2]])
}

/// How something stands: turned, then leaning.
pub fn stance(yaw: f32, tilt: [f32; 2]) -> Matrix3 {
    mul3(yawed(yaw), mul3(pitched(tilt[0]), rolled(tilt[1])))
}

/// How much longer the sides of a part get when what it belongs to, in
/// which it is turned by `m`, grows by `k`.
pub fn grown(m: Matrix3, k: [f32; 3]) -> [f32; 3] {
    let side = |a: [f32; 3]| (0..3).map(|i| (a[i] * k[i]).powi(2)).sum::<f32>().sqrt();
    [side([m.x.x, m.y.x, m.z.x]), side([m.x.y, m.y.y, m.z.y]), side([m.x.z, m.y.z, m.z.z])]
}

/// The parts of an object where they stand in the scene.
pub fn object(o: &Object) -> Vec<Piece> {
    let turn = stance(o.yaw, o.tilt);
    let big = o.stretch.map(|v| v * o.scale);
    o.parts
        .iter()
        .enumerate()
        .map(|(n, b)| {
            let p = mul(turn, [0, 1, 2].map(|i| b.at[i] * big[i]));
            let about = |deg: f32, m: fn(f32, f32) -> Matrix3| {
                let (s, c) = deg.to_radians().sin_cos();
                m(s, c)
            };
            let x = about(b.turn[0], |s, c| Matrix3::new(Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, c, -s), Vector3::new(0.0, s, c)));
            let z = about(b.turn[2], |s, c| Matrix3::new(Vector3::new(c, -s, 0.0), Vector3::new(s, c, 0.0), Vector3::new(0.0, 0.0, 1.0)));
            let own = mul3(yawed(b.turn[1]), mul3(x, z));
            let more = grown(own, big);
            let mut turn = mul3(turn, own);
            let mut s = [0, 1, 2].map(|i| (b.size[i] * more[i]).max(0.05));
            if b.shape == Form::Cylinder {
                (s, turn) = ([s[1], s[0], s[2]], mul3(turn, on_end()));
            }
            let glow = b.material.eq_ignore_ascii_case("neon");
            Piece {
                folder: FOLDERS[0],
                n,
                name: if b.name.is_empty() { format!("{:?}", b.shape) } else { b.name.clone() },
                c: [p[0] + o.at[0], p[1] + o.at[1], p[2] + o.at[2]],
                s,
                turn,
                color: b.color,
                material: material(&b.material).unwrap_or(mat::PLASTIC),
                texture: texture(&b.material).into(),
                form: b.shape,
                transparency: b.transparency.clamp(0.0, 1.0),
                shadow: !glow,
                light: (b.light > 0.0).then(|| (b.light.min(60.0), 1.2, b.color)),
                sign: (!b.text.is_empty()).then(|| Sign { text: b.text.clone(), ink: if b.color.iter().map(|v| *v as u32).sum::<u32>() > 380 { [30, 30, 34] } else { [245, 245, 245] }, back: false }),
            }
        })
        .collect()
}

/// A piece as the part of an object it could be, about the same point.
pub fn brick(p: &Piece) -> crate::model::Brick {
    let (mut s, mut m) = (p.s, p.turn);
    if p.form == Form::Cylinder {
        let lie = Matrix3::new(Vector3::new(0.0, 1.0, 0.0), Vector3::new(-1.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 1.0));
        (s, m) = ([s[1], s[0], s[2]], mul3(m, lie));
    }
    // around Y, then X, then Z, as `object` puts them together
    let x = (-m.y.z).clamp(-1.0, 1.0).asin();
    let (y, z) = if x.cos().abs() > 1e-3 { (m.x.z.atan2(m.z.z), m.y.x.atan2(m.y.y)) } else { ((-m.z.x).atan2(m.x.x), 0.0) };
    let tenth = |v: f32| (v.to_degrees() * 10.0).round() / 10.0 + 0.0;
    crate::model::Brick {
        name: p.name.clone(),
        shape: p.form,
        at: p.c,
        size: s,
        turn: [x, y, z].map(tenth),
        color: p.color,
        material: worn(p),
        transparency: p.transparency,
        light: p.light.map_or(0.0, |l| l.0),
        text: p.sign.as_ref().map(|s| s.text.clone()).unwrap_or_default(),
    }
}

/// Centre and size of the upright box around some parts.
pub fn bounds(pieces: &[Piece]) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in pieces {
        let h = reach(p.turn, p.s);
        for i in 0..3 {
            lo[i] = lo[i].min(p.c[i] - h[i]);
            hi[i] = hi[i].max(p.c[i] + h[i]);
        }
    }
    if pieces.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    ([0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0), [0, 1, 2].map(|i| hi[i] - lo[i]))
}

pub fn object_blocks(o: &Object) -> Vec<Block> {
    if !o.solid || !o.on.is_empty() { vec![] } else { object(o).iter().filter_map(|p| footprint(p.c, p.turn, p.s)).collect() }
}

impl Set {
    pub fn mark(&self, name: &str) -> Option<&Mark> {
        self.marks.iter().find(|m| m.name.eq_ignore_ascii_case(name))
    }

    /// The set's folders as instances.
    pub fn model(&self) -> Vec<InstanceBuilder> {
        FOLDERS.iter().map(|f| InstanceBuilder::new("Folder").with_name(*f).with_children(self.pieces.iter().filter(|p| p.folder == *f).map(|p| p.instance().with_property("Attributes", crate::place::keyed(&p.key()))))).collect()
    }

    /// Applies what the user or the director changed about its parts.
    pub fn edited(mut self, edits: &std::collections::BTreeMap<String, PartEdit>) -> Set {
        let mut gone = Vec::new();
        for (key, e) in edits {
            let Some(i) = self.pieces.iter().position(|p| p.key() == *key) else { continue };
            let p = &mut self.pieces[i];
            if let Some(at) = e.at {
                p.c = at;
            }
            p.turn = mul3(yawed(e.yaw), p.turn);
            if let Some(s) = e.size {
                p.s = s;
            }
            if let Some(t) = e.transparency {
                p.transparency = t.clamp(0.0, 1.0);
            }
            if let Some(k) = e.scale {
                p.s = p.s.map(|v| (v * k).max(0.05));
            }
            if let Some(c) = e.color {
                p.color = c;
                if let Some(l) = &mut p.light {
                    l.2 = c;
                }
            }
            if let Some(m) = e.material.as_deref().and_then(material) {
                p.material = m;
                p.texture = texture(e.material.as_deref().unwrap_or("")).into();
            }
            if let (Some(t), Some(s)) = (&e.text, &mut p.sign) {
                s.text = t.clone();
            }
            let spot = if e.hidden { None } else { footprint(p.c, p.turn, p.s) };
            // (off the map, so the others keep their numbers)
            for (b, _) in self.owners.iter().filter(|o| o.1 == i) {
                self.blocks[*b] = spot.unwrap_or([1e6, 1e6, 1e6, 1e6]);
            }
            if e.hidden {
                gone.push(i);
            }
        }
        let mut i = 0;
        self.pieces.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        self.owners.clear();
        self
    }
}

/// A built-in set or one of the project's maps, as it was made.
pub fn base(project: &Project, id: &str) -> Option<Set> {
    build(id).or_else(|| project.maps.iter().find(|m| m.id == id).map(crate::maps::set))
}

/// Every set this project can play on.
pub fn all(project: &Project) -> impl Iterator<Item = Set> + '_ {
    IDS.iter().filter_map(|i| build(i)).chain(project.maps.iter().map(crate::maps::set))
}

/// The same, as this project has changed it.
pub fn of(project: &Project, id: &str) -> Option<Set> {
    let s = base(project, id)?;
    Some(match project.set_edits.get(id) {
        Some(e) => s.edited(e),
        None => s,
    })
}

pub const IDS: &[&str] = &["classroom", "hallway", "schoolyard", "bedroom", "street", "school_stage", "forest", "studio"];

pub fn build(id: &str) -> Option<Set> {
    Some(match id {
        "classroom" => classroom(),
        "hallway" => hallway(),
        "schoolyard" => schoolyard(),
        "bedroom" => bedroom(),
        "street" => street(),
        "school_stage" => school_stage(),
        "forest" => forest(),
        "studio" => studio(),
        _ => return None,
    })
}

/// Materials by their Roblox name, for objects and edits.
pub const MATERIALS: &[(&str, u32)] = &[
    ("SmoothPlastic", 272),
    ("Plastic", 256),
    ("Neon", 288),
    ("Wood", 512),
    ("WoodPlanks", 528),
    ("Marble", 784),
    ("Slate", 800),
    ("Concrete", 816),
    ("Granite", 832),
    ("Pavement", 836),
    ("Brick", 848),
    ("Pebble", 864),
    ("Cobblestone", 880),
    ("Rock", 896),
    ("Sandstone", 912),
    ("DiamondPlate", 1056),
    ("Foil", 1072),
    ("Metal", 1088),
    ("Grass", 1280),
    ("LeafyGrass", 1284),
    ("Sand", 1296),
    ("Fabric", 1312),
    ("Snow", 1328),
    ("Mud", 1344),
    ("Ground", 1360),
    ("Asphalt", 1376),
    ("Ice", 1536),
    ("Glass", 1568),
    ("ForceField", 1584),
    ("Cardboard", 2304),
    ("Carpet", 2305),
    ("CeramicTiles", 2306),
    ("Leather", 2309),
    ("Plaster", 2310),
    ("Rubber", 2311),
];

const TEXTURE: &str = "texture:";

/// The texture a material's name asks for, or nothing.
pub fn texture(name: &str) -> &str {
    name.strip_prefix(TEXTURE).unwrap_or("")
}

/// A piece's material as it is written in a project.
pub fn worn(p: &Piece) -> String {
    if p.texture.is_empty() { material_name(p.material).into() } else { format!("{TEXTURE}{}", p.texture) }
}

/// What is wrong with a material's name, if anything.
pub fn no_material(project: &Project, name: &str) -> Option<String> {
    let t = texture(name);
    if !t.is_empty() {
        let has = project.textures.iter().filter(|t| !crate::textures::is_sky(t)).map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ");
        return (!project.textures.iter().any(|x| x.id == t && !crate::textures::is_sky(x))).then(|| format!("the texture '{t}' isn't in this project{}; import_texture brings it in", if has.is_empty() { String::new() } else { format!(" (it has {has})") }));
    }
    material(name).is_none().then(|| format!("no material called '{name}'; there is: {}, or texture:<id>", MATERIALS.iter().map(|m| m.0).collect::<Vec<_>>().join(", ")))
}

pub fn material(name: &str) -> Option<u32> {
    // (a texture goes over one and the same material)
    if name.starts_with(TEXTURE) {
        return Some(256);
    }
    MATERIALS.iter().find(|m| m.0.eq_ignore_ascii_case(name)).map(|m| m.1)
}
pub fn material_name(value: u32) -> &'static str {
    MATERIALS.iter().find(|m| m.1 == value).map_or("SmoothPlastic", |m| m.0)
}

/// Enum.Material values.
pub(crate) mod mat {
    pub const PLASTIC: u32 = 272;
    pub const NEON: u32 = 288;
    pub const WOOD: u32 = 512;
    pub const PLANKS: u32 = 528;
    pub const SLATE: u32 = 800;
    pub const CONCRETE: u32 = 816;
    pub const PAVEMENT: u32 = 836;
    pub const BRICK: u32 = 848;
    pub const COBBLE: u32 = 880;
    pub const METAL: u32 = 1088;
    pub const GRASS: u32 = 1280;
    pub const LEAFY: u32 = 1284;
    pub const FABRIC: u32 = 1312;
    pub const GROUND: u32 = 1360;
    pub const ASPHALT: u32 = 1376;
    pub const GLASS: u32 = 1568;
    pub const CARPET: u32 = 2305;
    pub const TILES: u32 = 2306;
    pub const PLASTER: u32 = 2310;
}

pub(crate) type Rgb = [u8; 3];

#[derive(Default)]
pub(crate) struct Kit {
    pub pieces: Vec<Piece>,
    pub marks: Vec<Mark>,
    blocks: Vec<Block>,
    owners: Vec<(usize, usize)>,
}

pub(crate) fn upright() -> Matrix3 {
    CFrame::identity().orientation
}

pub fn yawed(deg: f32) -> Matrix3 {
    let (s, c) = deg.to_radians().sin_cos();
    Matrix3::new(Vector3::new(c, 0.0, s), Vector3::new(0.0, 1.0, 0.0), Vector3::new(-s, 0.0, c))
}

pub(crate) type Turn = Matrix3;

/// Around X: what looks along -Z looks up by so much.
pub(crate) fn pitched(deg: f32) -> Matrix3 {
    let (s, c) = deg.to_radians().sin_cos();
    Matrix3::new(Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, c, -s), Vector3::new(0.0, s, c))
}

/// Around Z.
pub(crate) fn rolled(deg: f32) -> Matrix3 {
    let (s, c) = deg.to_radians().sin_cos();
    Matrix3::new(Vector3::new(c, -s, 0.0), Vector3::new(s, c, 0.0), Vector3::new(0.0, 0.0, 1.0))
}

/// Stands a cylinder (whose axis is X) on its end.
pub(crate) fn on_end() -> Matrix3 {
    Matrix3::new(Vector3::new(0.0, -1.0, 0.0), Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 1.0))
}

impl Kit {
    pub fn part(&mut self, folder: &'static str, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32, turn: Matrix3) -> &mut Piece {
        let n = self.pieces.iter().filter(|p| p.folder == folder).count();
        self.pieces.push(Piece { folder, n, name: name.into(), c, s, turn, color, material, texture: String::new(), form: Form::Block, transparency: 0.0, shadow: true, light: None, sign: None });
        self.pieces.last_mut().unwrap()
    }
    /// Floor that is taken, by the last part when there was one just made.
    pub fn block(&mut self, c: [f32; 3], s: [f32; 3]) {
        // Only what a walking body would hit.
        if c[1] - s[1] / 2.0 < 4.5 && c[1] + s[1] / 2.0 > 0.6 {
            self.blocks.push([c[0] - s[0] / 2.0, c[2] - s[2] / 2.0, c[0] + s[0] / 2.0, c[2] + s[2] / 2.0]);
        }
    }
    /// The floor under the part made last, however it is turned.
    pub fn takes_floor(&mut self) {
        if let Some(b) = self.pieces.last().and_then(|p| footprint(p.c, p.turn, p.s)) {
            self.blocks.push(b);
            self.owners.push((self.blocks.len() - 1, self.pieces.len() - 1));
        }
    }
    /// The same, for the part made last: the floor frees up if that goes.
    fn block_own(&mut self, c: [f32; 3], s: [f32; 3]) {
        let n = self.blocks.len();
        self.block(c, s);
        if self.blocks.len() > n {
            self.owners.push((n, self.pieces.len() - 1));
        }
    }
    fn deco(&mut self, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32) {
        self.part("Parts", name, c, s, color, material, upright());
    }
    fn solid(&mut self, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32) {
        self.deco(name, c, s, color, material);
        self.block_own(c, s);
    }
    fn wall(&mut self, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32) {
        self.part("Walls", "Wall", c, s, color, material, upright());
        self.block_own(c, s);
    }
    fn glass(&mut self, c: [f32; 3], s: [f32; 3]) {
        self.part("Walls", "Glass", c, s, [200, 225, 235], mat::GLASS, upright()).transparency = 0.75;
    }
    fn pole(&mut self, name: &str, c: [f32; 3], height: f32, across: f32, color: Rgb, material: u32) {
        self.part("Parts", name, c, [height, across, across], color, material, on_end()).form = Form::Cylinder;
        self.block_own(c, [across, height, across]);
    }
    fn ball(&mut self, name: &str, c: [f32; 3], across: f32, color: Rgb, material: u32) {
        self.part("Parts", name, c, [across; 3], color, material, upright()).form = Form::Ball;
    }
    pub fn light(&mut self, at: [f32; 3], range: f32, brightness: f32, color: Rgb) {
        let p = self.part("Lights", "Lamp", at, [0.4; 3], color, mat::NEON, upright());
        (p.transparency, p.shadow, p.light) = (1.0, false, Some((range, brightness, color)));
    }
    /// A board with writing on the face looking along +Z (`back`) or -Z.
    fn sign(&mut self, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, ink: Rgb, text: &str, back: bool) {
        self.part("Parts", name, c, s, color, mat::PLASTIC, upright()).sign = Some(Sign { text: text.into(), ink, back });
    }
    fn mark(&mut self, name: &str, at: [f32; 2], yaw: f32, note: &'static str) {
        self.marks.push(Mark { name: name.into(), at, yaw, seat: None, note: note.into() });
    }
    fn seat(&mut self, name: &str, at: [f32; 2], yaw: f32, top: f32, note: &'static str) {
        self.marks.push(Mark { name: name.into(), at, yaw, seat: Some(top), note: note.into() });
    }
    fn tree(&mut self, x: f32, z: f32, k: f32) {
        self.pole("Trunk", [x, 5.0 * k, z], 10.0 * k, 1.8 * k, [106, 76, 52], mat::WOOD);
        for (dx, dy, dz, d, g) in [(0.0, 12.0, 0.0, 11.0, 122), (3.4, 10.4, 1.6, 8.0, 108), (-3.2, 10.8, -1.4, 8.4, 132), (0.6, 14.8, -2.0, 7.0, 142)] {
            self.ball("Leaves", [x + dx * k, dy * k, z + dz * k], d * k, [72, g, 58], mat::LEAFY);
        }
    }
    /// A row of windows in a wall running along Z at `x`, from z0 to z1.
    fn window_wall(&mut self, x: f32, z0: f32, z1: f32, h: f32, n: usize, color: Rgb) {
        let len = z1 - z0;
        let mid = (z0 + z1) / 2.0;
        self.wall([x, 1.75, mid], [1.0, 3.5, len], color, mat::PLASTER);
        self.wall([x, (h + 10.0) / 2.0, mid], [1.0, h - 10.0, len], color, mat::PLASTER);
        let pitch = len / n as f32;
        for i in 0..=n {
            let z = (z0 + i as f32 * pitch).clamp(z0 + 0.75, z1 - 0.75);
            self.wall([x, 6.75, z], [1.0, 6.5, 1.5], color, mat::PLASTER);
        }
        for i in 0..n {
            let z = z0 + (i as f32 + 0.5) * pitch;
            self.glass([x, 6.75, z], [0.2, 6.5, pitch - 1.5]);
            self.part("Walls", "Frame", [x, 6.75, z], [0.4, 6.5, 0.2], [240, 240, 236], mat::PLASTIC, upright());
            self.deco("Sill", [x + 0.6, 3.6, z], [0.8, 0.25, pitch - 1.4], [240, 240, 236], mat::PLASTIC);
        }
    }
    fn desk(&mut self, x: f32, z: f32) {
        let wood = [196, 148, 98];
        let leg = [70, 74, 82];
        self.solid("DeskTop", [x, 3.0, z], [4.4, 0.25, 2.4], wood, mat::WOOD);
        for (dx, dz) in [(-2.0, -1.0), (2.0, -1.0), (-2.0, 1.0), (2.0, 1.0)] {
            self.deco("Leg", [x + dx, 1.45, z + dz], [0.2, 2.9, 0.2], leg, mat::METAL);
        }
        self.deco("Shelf", [x, 2.3, z - 0.2], [4.0, 0.15, 1.8], leg, mat::METAL);
        // the chair behind it, facing the board
        let c = z + 2.7;
        self.solid("Seat", [x, 1.85, c], [2.0, 0.2, 1.9], [58, 110, 165], mat::PLASTIC);
        self.deco("Back", [x, 3.3, c + 0.95], [2.0, 1.6, 0.2], [58, 110, 165], mat::PLASTIC);
        for (dx, dz) in [(-0.85, -0.8), (0.85, -0.8), (-0.85, 0.9), (0.85, 0.9)] {
            self.deco("Leg", [x + dx, 0.9, c + dz], [0.16, 1.8, 0.16], leg, mat::METAL);
        }
    }
    fn bench(&mut self, name: &str, x: f32, z: f32, yaw: f32) {
        let turn = yawed(yaw);
        let (s, c) = yaw.to_radians().sin_cos();
        // local (x, z) turned by the yaw
        let at = |lx: f32, y: f32, lz: f32| [x + lx * c + lz * s, y, z - lx * s + lz * c];
        for dz in [-0.55, 0.0, 0.55] {
            self.part("Parts", "Slat", at(0.0, 1.85, dz), [7.0, 0.2, 0.45], [150, 104, 66], mat::PLANKS, turn);
        }
        for dy in [2.7, 3.35] {
            self.part("Parts", "Slat", at(0.0, dy, 0.95), [7.0, 0.45, 0.2], [150, 104, 66], mat::PLANKS, turn);
        }
        for dx in [-2.9, 2.9] {
            self.part("Parts", "Leg", at(dx, 0.9, 0.1), [0.3, 1.8, 1.8], [60, 62, 66], mat::METAL, turn);
        }
        let (w, d) = if (yaw / 90.0).round() as i32 % 2 == 0 { (7.0, 2.2) } else { (2.2, 7.0) };
        self.block([x, 1.0, z], [w, 2.0, d]);
        for (n, dx) in [("left", -1.7), ("right", 1.7)] {
            let p = at(dx, 0.0, -0.05);
            self.seat(&format!("{name}_{n}"), [p[0], p[2]], yaw, 1.95, "on the bench");
        }
    }
    pub fn finish(self, id: &str, name: &str, about: &str, outdoors: bool, clock: f32, bounds: Block) -> Set {
        Set {
            id: id.into(),
            name: name.into(),
            about: about.into(),
            outdoors,
            clock,
            marks: self.marks,
            blocks: self.blocks,
            bounds,
            pieces: self.pieces,
            owners: self.owners,
        }
    }
}

fn classroom() -> Set {
    let mut k = Kit::default();
    let wall = [226, 219, 200];
    let h = 13.0;
    k.solid("Floor", [0.0, -0.5, 0.0], [46.0, 1.0, 40.0], [186, 150, 110], mat::PLANKS);
    k.wall([0.0, h + 0.5, 0.0], [46.0, 1.0, 40.0], [240, 238, 232], mat::PLASTER);
    k.wall([0.0, h / 2.0, -19.5], [46.0, h, 1.0], wall, mat::PLASTER);
    k.wall([0.0, h / 2.0, 19.5], [46.0, h, 1.0], wall, mat::PLASTER);
    k.window_wall(-22.5, -19.0, 19.0, h, 4, wall);
    // right wall with the doorway at z = -12
    k.wall([22.5, h / 2.0, 5.0], [1.0, h, 28.0], wall, mat::PLASTER);
    k.wall([22.5, h / 2.0, -17.0], [1.0, h, 4.0], wall, mat::PLASTER);
    k.wall([22.5, 10.75, -12.0], [1.0, 4.5, 6.0], wall, mat::PLASTER);
    k.deco("DoorFrame", [22.0, 4.3, -15.1], [0.4, 8.6, 0.4], [120, 84, 54], mat::WOOD);
    k.deco("DoorFrame", [22.0, 4.3, -8.9], [0.4, 8.6, 0.4], [120, 84, 54], mat::WOOD);
    k.deco("DoorFrame", [22.0, 8.7, -12.0], [0.4, 0.4, 6.6], [120, 84, 54], mat::WOOD);
    k.solid("Door", [25.4, 4.2, -8.8], [5.4, 8.4, 0.3], [150, 100, 62], mat::WOOD);
    k.deco("Hall", [32.0, -0.5, -12.0], [19.0, 1.0, 14.0], [170, 172, 176], mat::TILES);
    k.wall([41.0, 6.5, -12.0], [1.0, 13.0, 14.0], [190, 200, 205], mat::PLASTER);
    // front of the room
    k.deco("BoardFrame", [-2.0, 6.6, -18.9], [21.0, 6.6, 0.3], [128, 90, 56], mat::WOOD);
    k.sign("Board", [-2.0, 6.6, -18.75], [20.0, 5.8, 0.3], [38, 74, 60], [236, 240, 232], "Welcome to Room 12\nToday: new classmate!", true);
    k.deco("ChalkRail", [-2.0, 3.4, -18.5], [20.0, 0.2, 0.5], [128, 90, 56], mat::WOOD);
    k.solid("TeacherDesk", [-13.0, 1.7, -12.5], [7.0, 3.4, 3.0], [130, 88, 54], mat::WOOD);
    k.deco("Books", [-15.0, 3.65, -12.6], [1.2, 0.5, 1.6], [176, 58, 52], mat::PLASTIC);
    k.deco("Apple", [-11.4, 3.7, -12.4], [0.5, 0.5, 0.5], [200, 40, 40], mat::PLASTIC);
    k.ball("Globe", [-10.4, 4.4, -13.0], 1.4, [70, 130, 190], mat::PLASTIC);
    k.sign("Clock", [12.5, 9.8, -18.9], [2.4, 2.4, 0.3], [246, 246, 244], [40, 40, 44], "8:30", true);
    // three rows of three
    let mut n = 0;
    for z in [-3.5f32, 3.5, 10.5] {
        for x in [-13.0f32, 0.0, 13.0] {
            n += 1;
            k.desk(x, z);
            k.seat(&format!("seat_{n}"), [x, z + 2.6], 0.0, 1.95, "a student's chair, facing the board");
            if n % 2 == 1 {
                k.deco("Notebook", [x - 0.8, 3.2, z], [1.1, 0.12, 1.4], [[70, 110, 190], [190, 80, 70], [90, 160, 90]][n / 2 % 3], mat::PLASTIC);
            }
        }
    }
    // back wall
    for (i, c) in [[196, 84, 78], [84, 134, 196], [226, 178, 74], [110, 170, 104]].into_iter().enumerate() {
        k.deco("Poster", [-15.0 + i as f32 * 7.0, 7.2, 18.85], [4.2, 5.2, 0.15], c, mat::PLASTIC);
    }
    k.solid("Shelf", [17.0, 2.4, 18.0], [8.0, 4.8, 1.8], [150, 104, 66], mat::WOOD);
    for (i, c) in [[176, 58, 52], [58, 96, 150], [70, 130, 84], [200, 156, 60]].into_iter().enumerate() {
        k.deco("Book", [14.4 + i as f32 * 1.2, 5.5, 18.0], [0.7, 1.4, 1.2], c, mat::PLASTIC);
    }
    for x in [-11.0, 11.0] {
        for z in [-9.0, 8.0] {
            k.deco("Panel", [x, 12.9, z], [6.0, 0.2, 2.0], [255, 252, 240], mat::NEON);
            k.light([x, 11.5, z], 30.0, 0.55, [255, 244, 222]);
        }
    }
    k.deco("Lawn", [-70.0, -1.0, 0.0], [94.0, 1.0, 160.0], [104, 150, 78], mat::GRASS);
    k.tree(-40.0, -10.0, 1.1);
    k.tree(-46.0, 14.0, 1.3);
    k.mark("outside_door", [30.0, -12.0], 90.0, "in the hall, about to come in");
    k.mark("door", [20.0, -12.0], 90.0, "just inside the doorway, looking across the front of the room");
    k.mark("front", [2.0, -12.5], 180.0, "in front of the board, facing the class");
    k.mark("teacher", [-6.5, -15.5], 180.0, "beside the teacher's desk, facing the class");
    k.mark("aisle_left", [-6.5, 2.0], 0.0, "between the left and middle desks");
    k.mark("aisle_right", [6.5, 2.0], 0.0, "between the middle and right desks");
    k.mark("window", [-19.5, -7.0], 90.0, "at the windows, looking out");
    k.mark("back", [6.5, 16.0], 0.0, "back of the room, facing the board");
    k.finish("classroom", "Classroom", "A sunny classroom: board and teacher's desk at the front, nine desks in rows (seat_1-3 front row left to right, 4-6 middle, 7-9 back), door at front right.", false, 9.5, [-21.5, -18.5, 39.0, 18.5])
}

fn hallway() -> Set {
    let mut k = Kit::default();
    let h = 13.0;
    k.solid("Floor", [0.0, -0.5, 0.0], [90.0, 1.0, 18.0], [206, 208, 204], mat::TILES);
    for i in 0..9 {
        k.deco("Stripe", [-40.0 + i as f32 * 10.0, 0.02, 0.0], [0.5, 0.06, 16.0], [120, 150, 170], mat::TILES);
    }
    k.wall([0.0, h + 0.5, 0.0], [90.0, 1.0, 18.0], [240, 240, 238], mat::PLASTER);
    for z in [-9.0, 9.0] {
        k.wall([0.0, h / 2.0, z], [90.0, h, 1.0], [214, 220, 214], mat::PLASTER);
        k.deco("Trim", [0.0, 9.0, z * 0.94], [90.0, 0.4, 0.2], [70, 110, 150], mat::PLASTIC);
    }
    for x in [-45.0f32, 45.0] {
        k.wall([x, h / 2.0, 0.0], [1.0, h, 18.0], [214, 220, 214], mat::PLASTER);
        k.deco("ExitDoor", [x - x.signum() * 0.6, 4.4, 0.0], [0.3, 8.8, 8.0], [90, 60, 44], mat::WOOD);
        k.glass([x - x.signum() * 0.8, 6.0, -2.0], [0.2, 3.0, 2.4]);
        k.glass([x - x.signum() * 0.8, 6.0, 2.0], [0.2, 3.0, 2.4]);
    }
    let colors = [[62, 104, 158], [70, 116, 172]];
    for z in [-8.0f32, 8.0] {
        for i in 0..24 {
            let x = -36.0 + i as f32 * 2.4 + if i >= 12 { 14.4 } else { 0.0 };
            k.deco("Locker", [x, 3.9, z], [2.3, 7.8, 1.4], colors[i % 2], mat::METAL);
            k.deco("Vent", [x, 6.8, z - z.signum() * 0.72], [1.4, 0.7, 0.1], [40, 66, 104], mat::METAL);
            k.deco("Handle", [x + 0.7, 4.2, z - z.signum() * 0.75], [0.2, 0.8, 0.15], [200, 204, 210], mat::METAL);
        }
        k.block([-22.8, 4.0, z], [30.0, 8.0, 1.4]);
        k.block([22.8, 4.0, z], [30.0, 8.0, 1.4]);
        k.deco("RoomDoor", [0.0, 4.3, z * 1.04], [6.0, 8.6, 0.4], [150, 100, 62], mat::WOOD);
    }
    k.sign("RoomSign", [0.0, 9.9, -8.4], [4.0, 1.3, 0.2], [40, 52, 70], [250, 250, 250], "ROOM 12", true);
    k.sign("Banner", [-20.0, 10.4, -8.4], [16.0, 1.8, 0.2], [200, 70, 62], [255, 250, 235], "TALENT SHOW - FRIDAY", true);
    for x in [-36.0f32, -18.0, 0.0, 18.0, 36.0] {
        k.deco("Panel", [x, 12.9, 0.0], [6.0, 0.2, 2.0], [255, 252, 240], mat::NEON);
        k.light([x, 11.4, 0.0], 26.0, 0.8, [240, 246, 255]);
    }
    k.mark("left_end", [-39.0, 0.0], -90.0, "far left end, looking down the hall");
    k.mark("right_end", [39.0, 0.0], 90.0, "far right end, looking down the hall");
    k.mark("center", [0.0, 0.0], 0.0, "middle of the hall");
    k.mark("classroom_door", [0.0, -5.5], 180.0, "outside Room 12");
    k.mark("lockers_left", [-20.0, -5.4], 0.0, "at the left lockers, facing them");
    k.mark("lockers_right", [20.0, -5.4], 0.0, "at the right lockers, facing them");
    k.mark("across_left", [-20.0, 4.0], 0.0, "across from the left lockers");
    k.mark("across_right", [20.0, 4.0], 0.0, "across from the right lockers");
    k.finish("hallway", "School hallway", "A long school corridor lined with blue lockers, a classroom door in the middle.", false, 12.0, [-43.5, -8.0, 43.5, 8.0])
}

fn schoolyard() -> Set {
    let mut k = Kit::default();
    k.solid("Lawn", [0.0, -0.5, 0.0], [700.0, 1.0, 700.0], [108, 156, 80], mat::GRASS);
    k.deco("Path", [0.0, 0.03, 4.0], [9.0, 0.1, 78.0], [186, 180, 168], mat::PAVEMENT);
    k.deco("Path", [0.0, 0.05, 6.0], [70.0, 0.1, 8.0], [186, 180, 168], mat::PAVEMENT);
    // the school
    k.wall([0.0, 13.0, -46.0], [110.0, 26.0, 16.0], [176, 96, 76], mat::BRICK);
    k.deco("Roof", [0.0, 26.6, -46.0], [113.0, 1.4, 18.5], [92, 90, 94], mat::SLATE);
    k.deco("Porch", [0.0, 11.0, -35.0], [18.0, 1.0, 8.0], [232, 228, 218], mat::CONCRETE);
    for x in [-8.0, 8.0] {
        k.pole("Column", [x, 5.3, -32.0], 10.6, 1.3, [240, 236, 228], mat::CONCRETE);
    }
    k.deco("Doors", [0.0, 4.6, -37.9], [8.0, 9.2, 0.3], [76, 98, 120], mat::METAL);
    k.sign("Name", [0.0, 13.0, -37.6], [26.0, 2.6, 0.4], [240, 236, 228], [70, 44, 38], "MAPLE GROVE SCHOOL", true);
    for floor in [6.5, 18.0] {
        for i in 0..5 {
            for side in [-1.0f32, 1.0] {
                let x = side * (15.0 + i as f32 * 8.6);
                k.deco("WindowFrame", [x, floor, -37.95], [5.0, 6.2, 0.3], [240, 238, 232], mat::PLASTIC);
                k.deco("Window", [x, floor, -37.85], [4.3, 5.5, 0.3], [132, 170, 196], mat::GLASS);
            }
        }
    }
    k.bench("bench", -16.0, 16.0, 0.0);
    k.bench("far_bench", 26.0, 14.0, 90.0);
    k.tree(-27.0, 20.0, 1.2);
    k.tree(32.0, 24.0, 1.4);
    k.tree(-44.0, -14.0, 1.5);
    k.tree(46.0, -12.0, 1.3);
    k.tree(-34.0, 46.0, 1.4);
    for i in 0..26 {
        let a = i as f32 * std::f32::consts::TAU / 26.0;
        let r = 130.0 + (i * 37 % 40) as f32;
        k.tree(a.cos() * r, a.sin() * r, 1.7 + (i % 4) as f32 * 0.25);
    }
    // the climbing frame
    for (x, z) in [(14.0, -14.0), (22.0, -14.0), (14.0, -22.0), (22.0, -22.0)] {
        k.pole("Post", [x, 4.5, z], 9.0, 0.6, [212, 82, 66], mat::METAL);
    }
    k.deco("Deck", [18.0, 5.0, -18.0], [8.6, 0.4, 8.6], [236, 188, 74], mat::PLANKS);
    k.deco("Canopy", [18.0, 9.4, -18.0], [9.6, 0.4, 9.6], [70, 130, 196], mat::PLASTIC);
    k.block([18.0, 2.0, -18.0], [9.0, 4.0, 9.0]);
    for i in 0..18 {
        let x = -68.0 + i as f32 * 8.0;
        if x.abs() > 6.0 {
            k.solid("Fence", [x, 2.0, 44.0], [7.4, 0.3, 0.3], [236, 236, 230], mat::WOOD);
            k.deco("Fence", [x, 3.2, 44.0], [7.4, 0.3, 0.3], [236, 236, 230], mat::WOOD);
            k.deco("Post", [x + 3.8, 2.0, 44.0], [0.5, 4.0, 0.5], [236, 236, 230], mat::WOOD);
        }
    }
    k.mark("gate", [0.0, 40.0], 0.0, "at the gate, looking up the path to the school");
    k.mark("path", [0.0, 14.0], 0.0, "on the path, facing the school");
    k.mark("center", [0.0, 6.0], 180.0, "where the paths cross, back to the school");
    k.mark("school_door", [0.0, -28.0], 180.0, "on the steps, facing the yard");
    k.mark("tree", [-23.0, 16.0], 180.0, "in the shade of the big tree");
    k.mark("near_bench", [-16.0, 10.5], 180.0, "standing in front of the bench, facing it");
    k.mark("playground", [8.0, -14.0], -90.0, "by the climbing frame");
    k.mark("lawn_left", [-10.0, -6.0], 180.0, "on the grass left of the path");
    k.mark("lawn_right", [11.0, 0.0], 180.0, "on the grass right of the path");
    k.finish("schoolyard", "Schoolyard", "The lawn in front of a brick school: a path from gate to doors, benches, trees, a climbing frame.", true, 15.5, [-60.0, -30.0, 60.0, 42.0])
}

fn bedroom() -> Set {
    let mut k = Kit::default();
    let h = 11.0;
    let wall = [120, 144, 172];
    k.solid("Floor", [0.0, -0.5, 0.0], [28.0, 1.0, 26.0], [156, 116, 82], mat::PLANKS);
    k.wall([0.0, h + 0.5, 0.0], [28.0, 1.0, 26.0], [232, 232, 236], mat::PLASTER);
    k.wall([0.0, h / 2.0, -12.5], [28.0, h, 1.0], wall, mat::PLASTER);
    k.wall([0.0, h / 2.0, 12.5], [28.0, h, 1.0], wall, mat::PLASTER);
    k.wall([13.5, h / 2.0, 0.0], [1.0, h, 26.0], wall, mat::PLASTER);
    k.window_wall(-13.5, -12.0, 12.0, h, 2, wall);
    k.deco("Rug", [1.0, 0.04, 1.0], [11.0, 0.12, 9.0], [176, 74, 72], mat::CARPET);
    // bed along the right wall, head to the back
    k.solid("BedFrame", [9.5, 0.9, -6.0], [6.4, 1.4, 11.0], [110, 76, 50], mat::WOOD);
    k.deco("Mattress", [9.5, 1.75, -6.0], [6.0, 0.7, 10.6], [240, 240, 244], mat::FABRIC);
    k.deco("Blanket", [9.5, 1.95, -4.0], [6.3, 0.55, 7.0], [64, 92, 150], mat::FABRIC);
    k.deco("Pillow", [9.5, 2.35, -10.0], [4.0, 0.7, 1.9], [250, 250, 252], mat::FABRIC);
    k.deco("Headboard", [9.5, 2.6, -11.7], [6.6, 4.2, 0.5], [110, 76, 50], mat::WOOD);
    k.solid("Nightstand", [4.6, 1.2, -10.8], [2.4, 2.4, 2.2], [130, 92, 60], mat::WOOD);
    k.pole("LampBase", [4.6, 2.9, -10.8], 1.0, 0.4, [210, 190, 140], mat::METAL);
    k.ball("LampShade", [4.6, 3.9, -10.8], 1.5, [255, 226, 170], mat::NEON);
    k.light([4.6, 4.6, -10.4], 18.0, 1.4, [255, 206, 140]);
    // desk under the window
    k.solid("Desk", [-9.5, 3.0, -9.5], [6.0, 0.3, 3.4], [168, 122, 80], mat::WOOD);
    for (x, z) in [(-12.2, -11.0), (-6.8, -11.0), (-12.2, -8.0), (-6.8, -8.0)] {
        k.deco("Leg", [x, 1.4, z], [0.3, 2.9, 0.3], [90, 64, 44], mat::WOOD);
    }
    k.deco("Laptop", [-9.5, 3.25, -9.6], [1.9, 0.12, 1.3], [60, 62, 70], mat::METAL);
    k.deco("Screen", [-9.5, 3.95, -10.2], [1.9, 1.3, 0.1], [120, 190, 235], mat::NEON);
    k.light([-9.5, 4.2, -8.8], 9.0, 0.7, [150, 200, 255]);
    k.solid("Stool", [-9.5, 0.95, -6.4], [2.0, 1.9, 2.0], [70, 74, 86], mat::FABRIC);
    k.solid("Wardrobe", [9.8, 4.2, 9.8], [6.0, 8.4, 3.4], [146, 104, 70], mat::WOOD);
    for (x, c) in [(-4.0, [226, 150, 60]), (0.0, [92, 170, 160]), (4.0, [190, 90, 150])] {
        k.deco("Poster", [x, 6.8, 11.9], [3.2, 4.4, 0.12], c, mat::PLASTIC);
    }
    k.deco("Door", [-9.0, 4.2, 11.95], [4.8, 8.4, 0.2], [226, 222, 212], mat::WOOD);
    k.deco("Yard", [-60.0, -1.0, 0.0], [92.0, 1.0, 140.0], [92, 128, 76], mat::GRASS);
    k.tree(-32.0, 4.0, 1.2);
    k.mark("door", [-9.0, 9.0], 0.0, "just inside the door");
    k.mark("rug", [1.0, 1.0], 180.0, "middle of the room, back to the bed wall");
    k.mark("window", [-10.5, 4.0], 90.0, "at the window, looking out");
    k.mark("bedside", [4.4, -4.0], -90.0, "standing beside the bed, facing it");
    k.seat("bed", [6.9, -3.0], 90.0, 2.2, "sitting on the edge of the bed, facing the room");
    k.seat("desk", [-9.5, -6.4], 0.0, 1.95, "at the desk, on the laptop");
    k.finish("bedroom", "Bedroom", "A kid's bedroom: bed with a lamp, desk with a laptop under big windows, posters.", false, 19.0, [-12.5, -11.5, 12.5, 11.5])
}

fn street() -> Set {
    let mut k = Kit::default();
    k.solid("Ground", [0.0, -0.6, 0.0], [700.0, 1.0, 700.0], [112, 140, 92], mat::GRASS);
    k.deco("Road", [0.0, -0.05, 8.0], [700.0, 0.2, 26.0], [70, 72, 76], mat::ASPHALT);
    for i in 0..40 {
        k.deco("Line", [-195.0 + i as f32 * 10.0, 0.07, 8.0], [5.0, 0.06, 0.5], [236, 220, 130], mat::PLASTIC);
    }
    for z in [-11.0, 27.0] {
        k.deco("Sidewalk", [0.0, 0.0, z], [700.0, 0.5, 11.0], [176, 176, 174], mat::PAVEMENT);
    }
    let fronts: [(f32, f32, f32, Rgb, &str); 6] = [
        (-62.0, 30.0, 26.0, [150, 86, 72], "BAKERY"),
        (-31.0, 28.0, 34.0, [196, 176, 140], "BOOKS"),
        (0.0, 30.0, 24.0, [110, 130, 146], "MUSIC SHOP"),
        (31.0, 28.0, 38.0, [168, 110, 84], "CAFE"),
        (62.0, 30.0, 28.0, [140, 150, 128], "TOYS"),
        (94.0, 30.0, 34.0, [172, 160, 150], "HOTEL"),
    ];
    for (i, (x, w, h, c, name)) in fronts.into_iter().enumerate() {
        k.wall([x, h / 2.0, -29.0], [w, h, 24.0], c, if i % 2 == 0 { mat::BRICK } else { mat::CONCRETE });
        k.deco("Cornice", [x, h + 0.4, -28.6], [w + 1.0, 1.0, 25.0], [90, 86, 84], mat::CONCRETE);
        k.deco("ShopWindow", [x - 4.0, 4.6, -16.95], [w * 0.5, 6.4, 0.2], [255, 226, 170], mat::NEON);
        k.deco("ShopDoor", [x + w * 0.3, 4.2, -16.9], [4.4, 8.2, 0.3], [84, 58, 44], mat::WOOD);
        k.deco("Awning", [x, 9.0, -15.2], [w * 0.9, 0.5, 3.4], [[190, 70, 62], [64, 110, 150], [96, 140, 84]][i % 3], mat::FABRIC);
        k.sign("ShopSign", [x, 11.0, -16.8], [w * 0.7, 2.4, 0.3], [40, 40, 46], [255, 240, 210], name, true);
        let mut y = 16.0;
        while y < h - 3.0 {
            for j in -1i32..=1 {
                let lit = (i * 3 + (j + 1) as usize + y as usize) % 3 != 0;
                k.deco("Window", [x + j as f32 * w * 0.3, y, -16.9], [4.0, 5.0, 0.2], if lit { [250, 220, 150] } else { [90, 108, 130] }, if lit { mat::NEON } else { mat::GLASS });
            }
            y += 8.5;
        }
    }
    for x in [-50.0f32, -18.0, 14.0, 46.0, 78.0] {
        k.pole("LampPost", [x, 7.0, -7.4], 14.0, 0.5, [46, 50, 54], mat::METAL);
        k.ball("LampGlobe", [x, 14.4, -7.4], 1.8, [255, 232, 180], mat::NEON);
        k.light([x, 13.0, -7.4], 34.0, 1.6, [255, 214, 150]);
    }
    k.bench("bench", 5.0, -13.0, 180.0);
    // far side
    for (i, x) in (-3..=4).map(|i| (i, i as f32 * 30.0)) {
        k.tree(x + 8.0, 40.0, 1.2 + (i & 1) as f32 * 0.2);
        k.wall([x, 11.0, 66.0], [26.0, 22.0, 20.0], [130 + ((i + 3) * 11 % 40) as u8, 120, 124], mat::BRICK);
    }
    k.mark("left", [-34.0, -10.5], -90.0, "left along the sidewalk, looking right");
    k.mark("right", [36.0, -10.5], 90.0, "right along the sidewalk, looking left");
    k.mark("center", [-3.0, -9.5], 180.0, "on the sidewalk, facing the road");
    k.mark("shop_door", [9.0, -14.0], 180.0, "outside the music shop");
    k.mark("curb", [0.0, -7.0], 180.0, "at the edge of the road");
    k.mark("across", [0.0, 25.0], 0.0, "on the far sidewalk, facing the shops");
    k.finish("street", "Town street", "A shopping street with lit windows, lamp posts and a bench. Good at night and in the rain.", true, 18.4, [-90.0, -16.0, 90.0, 32.0])
}

fn school_stage() -> Set {
    let mut k = Kit::default();
    let h = 24.0;
    let dark = [66, 58, 66];
    k.solid("Floor", [0.0, -0.5, 10.0], [64.0, 1.0, 70.0], [116, 84, 60], mat::PLANKS);
    k.wall([0.0, h + 0.5, 10.0], [64.0, 1.0, 70.0], [40, 38, 44], mat::PLASTER);
    k.wall([-31.5, h / 2.0, 10.0], [1.0, h, 70.0], dark, mat::PLASTER);
    k.wall([31.5, h / 2.0, 10.0], [1.0, h, 70.0], dark, mat::PLASTER);
    k.wall([0.0, h / 2.0, -24.5], [64.0, h, 1.0], dark, mat::PLASTER);
    k.wall([0.0, h / 2.0, 44.5], [64.0, h, 1.0], dark, mat::PLASTER);
    // The stage floor is level with the hall, marked by its boards and light:
    // everyone in a scene walks on one plane.
    k.deco("Boards", [0.0, 0.05, -14.0], [46.0, 0.14, 19.0], [186, 132, 82], mat::PLANKS);
    k.deco("Lip", [0.0, 0.1, -4.3], [46.0, 0.24, 0.5], [240, 200, 110], mat::NEON);
    k.deco("Backdrop", [0.0, 11.0, -23.6], [46.0, 20.0, 0.4], [44, 52, 96], mat::FABRIC);
    for i in 0..18 {
        let s = [1.1, 0.7, 0.9][i % 3];
        k.deco("Star", [-20.0 + (i * 41 % 40) as f32, 6.0 + (i * 29 % 14) as f32, -23.3], [s, s, 0.1], [255, 226, 140], mat::NEON);
    }
    k.sign("ShowSign", [0.0, 17.0, -23.0], [28.0, 3.4, 0.3], [170, 44, 52], [255, 240, 200], "TALENT SHOW", true);
    for x in [-1.0f32, 1.0] {
        for i in 0..6 {
            k.solid("Curtain", [x * (17.6 + i as f32 * 1.15), 10.0, -8.0 - (i % 2) as f32 * 0.6], [1.2, 20.0, 1.0], [150 - (i % 2) as u8 * 22, 26, 38], mat::FABRIC);
        }
    }
    k.deco("Valance", [0.0, 20.4, -7.6], [48.0, 3.4, 1.0], [150, 26, 38], mat::FABRIC);
    k.pole("MicStand", [3.4, 2.1, -10.6], 4.2, 0.14, [50, 52, 58], mat::METAL);
    k.blocks.pop();
    k.owners.pop();
    k.ball("Mic", [3.4, 4.35, -10.6], 0.45, [40, 40, 44], mat::METAL);
    for (x, c) in [(-11.0, [255, 196, 120]), (0.0, [255, 244, 224]), (11.0, [150, 176, 255])] {
        k.light([x, 15.0, -10.0], 26.0, 1.4, c);
        k.pole("Can", [x, 19.0, -7.0], 1.8, 1.2, [34, 34, 38], mat::METAL);
    }
    k.light([0.0, 14.0, 20.0], 40.0, 0.45, [190, 170, 220]);
    let mut n = 0;
    for (r, z) in [8.0f32, 15.0, 22.0].into_iter().enumerate() {
        for x in [-15.0f32, -9.0, -3.0, 3.0, 9.0, 15.0] {
            n += 1;
            k.solid("Chair", [x, 1.0, z], [2.4, 1.8, 2.0], [122, 34, 44], mat::FABRIC);
            k.deco("ChairBack", [x, 3.0, z + 1.05], [2.4, 2.6, 0.3], [122, 34, 44], mat::FABRIC);
            if r < 2 {
                k.seat(&format!("audience_{n}"), [x, z - 0.05], 0.0, 1.95, "an audience seat facing the stage");
            }
        }
    }
    k.mark("center_stage", [0.0, -12.6], 180.0, "middle of the stage, facing the audience");
    k.mark("stage_left", [-9.0, -13.0], 180.0, "left of the microphone, facing the audience");
    k.mark("stage_right", [9.0, -13.0], 180.0, "right of the microphone, facing the audience");
    k.mark("wings", [-15.0, -18.0], -90.0, "in the wings at stage left, looking onto the stage");
    k.mark("wings_right", [15.0, -18.0], 90.0, "in the wings at stage right, looking onto the stage");
    k.mark("aisle", [0.0, 2.0], 0.0, "in front of the first row, facing the stage");
    k.mark("side_aisle", [24.0, 12.0], 0.0, "standing at the side of the hall");
    k.finish("school_stage", "School theatre", "A school hall with a lit stage, red curtains, a microphone and rows of seats (audience_1-6 front row, 7-12 second).", false, 20.0, [-30.0, -22.5, 30.0, 43.0])
}

fn forest() -> Set {
    let mut k = Kit::default();
    k.solid("Ground", [0.0, -0.5, 0.0], [700.0, 1.0, 700.0], [84, 116, 62], mat::GRASS);
    for i in 0..12 {
        let z = 55.0 - i as f32 * 10.0;
        k.deco("Trail", [(i as f32 * 0.7).sin() * 3.0, 0.03, z], [9.0, 0.1, 11.5], [122, 96, 68], mat::GROUND);
    }
    let mut n = 0u32;
    for gx in -9i32..=9 {
        for gz in -9i32..=9 {
            n = n.wrapping_mul(1103515245).wrapping_add((12345 + gx * 31 + gz) as u32);
            let (jx, jz) = ((n >> 16) % 9, (n >> 20) % 9);
            let (x, z) = (gx as f32 * 15.0 + jx as f32 - 4.0, gz as f32 * 15.0 + jz as f32 - 4.0);
            // keep the trail and the clearing open
            if x.abs() < 11.0 || x.hypot(z) < 24.0 {
                continue;
            }
            k.tree(x, z, 1.4 + ((n >> 24) % 5) as f32 * 0.18);
        }
    }
    k.ball("Rock", [-13.0, 0.6, -6.0], 4.6, [126, 128, 126], mat::SLATE);
    k.ball("Rock", [-10.0, 0.3, -9.0], 2.6, [118, 120, 118], mat::SLATE);
    k.blocks.push([-15.3, -10.5, -8.7, -3.7]);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        k.deco("Stone", [9.0 + a.cos() * 2.4, 0.3, a.sin() * 2.4], [1.1, 0.8, 1.1], [130, 128, 124], mat::COBBLE);
    }
    k.ball("Embers", [9.0, 0.3, 0.0], 2.2, [255, 128, 48], mat::NEON);
    k.blocks.push([6.0, -3.0, 12.0, 3.0]);
    k.light([9.0, 2.4, 0.0], 28.0, 2.2, [255, 150, 70]);
    k.bench("log", 9.0, 7.0, 0.0);
    k.mark("trail_start", [0.0, 48.0], 0.0, "far down the trail, walking in");
    k.mark("trail_end", [0.0, -46.0], 180.0, "the far end of the trail");
    k.mark("clearing", [0.0, 0.0], 180.0, "middle of the clearing");
    k.mark("campfire", [4.0, 0.0], -90.0, "beside the campfire, facing it");
    k.mark("rock", [-6.0, -7.0], 90.0, "facing the big rock");
    k.finish("forest", "Forest", "A trail through tall trees to a clearing with a campfire and a rock.", true, 17.0, [-24.0, -60.0, 24.0, 60.0])
}

fn studio() -> Set {
    let mut k = Kit::default();
    k.solid("Floor", [0.0, -0.5, 0.0], [240.0, 1.0, 240.0], [104, 110, 122], mat::PLASTIC);
    for i in -6i32..=6 {
        k.deco("Grid", [i as f32 * 10.0, 0.01, 0.0], [0.12, 0.03, 120.0], [134, 142, 156], mat::PLASTIC);
        k.deco("Grid", [0.0, 0.01, i as f32 * 10.0], [120.0, 0.03, 0.12], [134, 142, 156], mat::PLASTIC);
    }
    k.mark("center", [0.0, 0.0], 180.0, "centre of the floor");
    k.mark("left", [-8.0, 0.0], -90.0, "left, facing right");
    k.mark("right", [8.0, 0.0], 90.0, "right, facing left");
    k.mark("back", [0.0, -14.0], 180.0, "upstage");
    k.finish("studio", "Empty studio", "A plain floor, for animation previews and abstract scenes.", true, 13.0, [-60.0, -60.0, 60.0, 60.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path;

    #[test]
    fn every_mark_can_be_walked_to_from_every_other() {
        for id in IDS {
            let s = build(id).unwrap();
            assert_eq!(s.id, *id);
            for a in &s.marks {
                assert!(a.at[0] >= s.bounds[0] && a.at[0] <= s.bounds[2] && a.at[1] >= s.bounds[1] && a.at[1] <= s.bounds[3], "{id}.{} is outside", a.name);
                for b in &s.marks {
                    if a.name == b.name {
                        continue;
                    }
                    let r = path::route(&s.blocks, s.bounds, a.at, b.at);
                    let direct = (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
                    // (a two-point route is either clear floor or no route
                    // at all; between neighbours it may cut a chair's edge)
                    assert!(r.len() > 2 || direct < 9.0 || path::clear_line(&s.blocks, a.at, b.at), "{id}: no way from {} to {}", a.name, b.name);
                }
            }
        }
    }

    #[test]
    fn a_part_can_be_moved_or_taken_away() {
        let s = build("classroom").unwrap();
        let desk = s.pieces.iter().find(|p| p.name == "TeacherDesk").unwrap().clone();
        let stands = |s: &Set, at: [f32; 2]| s.blocks.iter().any(|b| at[0] > b[0] && at[0] < b[2] && at[1] > b[1] && at[1] < b[3]);
        assert!(stands(&s, [desk.c[0], desk.c[2]]));
        let mut p = Project::default();
        let mut edit = |e: PartEdit| {
            p.set_edits.entry("classroom".into()).or_default().insert(desk.key(), e);
            of(&p, "classroom").unwrap()
        };
        let moved = edit(PartEdit { at: Some([10.0, desk.c[1], -12.0]), yaw: 90.0, color: Some([1, 2, 3]), ..Default::default() });
        let now = moved.pieces.iter().find(|p| p.name == "TeacherDesk").unwrap();
        assert_eq!((now.color, now.c[0]), ([1, 2, 3], 10.0));
        assert!(!stands(&moved, [desk.c[0], desk.c[2]]) && stands(&moved, [10.0, -9.0]), "it blocks the way where it is now, turned");
        let gone = edit(PartEdit { hidden: true, ..Default::default() });
        assert_eq!(gone.pieces.len(), s.pieces.len() - 1);
        assert!(!stands(&gone, [desk.c[0], desk.c[2]]));
        assert!(MATERIALS.iter().all(|m| material(m.0) == Some(m.1)));
        assert!(s.pieces.iter().all(|p| MATERIALS.iter().any(|m| m.1 == p.material)), "every material used has a name");
    }

    #[test]
    fn standing_marks_are_on_free_floor() {
        for id in IDS {
            let s = build(id).unwrap();
            for m in s.marks.iter().filter(|m| m.seat.is_none()) {
                let hit = s.blocks.iter().any(|b| m.at[0] > b[0] && m.at[0] < b[2] && m.at[1] > b[1] && m.at[1] < b[3]);
                assert!(!hit, "{id}.{} is inside furniture", m.name);
            }
        }
    }
}
