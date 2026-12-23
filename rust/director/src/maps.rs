//! Sets made for one film. The director says what there is (ground, a room,
//! scenery by name, parts of its own) and this turns it into the pieces,
//! marks and floor plan every other set has too.

use crate::{
    model::{Form, Map, Opening, Project, Room, Scenery, Surface},
    sets::{self, mat, mul, mul3, on_end, reach, yawed, Kit, Mark, Rgb, Set},
};

/// What there is ready-made, and what it is good for.
pub const SCENERY: &[(&str, &str)] = &[
    ("tree", "a round leafy tree, 18 tall"),
    ("pine", "a tall fir, 24"),
    ("palm", "a palm, 18"),
    ("dead_tree", "bare branches, 14"),
    ("bush", "waist high"),
    ("flowers", "a small patch"),
    ("grass_tuft", "a few blades"),
    ("mushroom", "a red one, knee high"),
    ("cactus", "a desert one, 9"),
    ("rock", "a boulder, 5 wide"),
    ("hill", "a low round hill in the distance, 60 wide"),
    ("mountain", "far off, 160 wide and 110 tall"),
    ("cloud", "hangs 70 up"),
    ("bench", "seats two"),
    ("table", "4 wide, 3 tall"),
    ("chair", "faces its yaw"),
    ("bed", "4 by 8"),
    ("sofa", "7 wide"),
    ("bookshelf", "8 tall, faces its yaw"),
    ("crate", "a wooden box, 4"),
    ("barrel", "4 tall"),
    ("street_lamp", "14 tall and lit"),
    ("lantern", "a small light on a post"),
    ("campfire", "logs and stones, with a glow; add fire with a vfx"),
    ("fence", "10 long, runs along x"),
    ("stone_wall", "10 long and 4 tall, runs along x"),
    ("pillar", "a stone column, 14"),
    ("arch", "a stone gateway, 12 wide"),
    ("ruin", "a broken wall with rubble"),
    ("house", "a cottage 24 by 18, its door towards its yaw"),
    ("tower", "a round castle tower, 40 tall"),
    ("shop", "a shop front 26 wide, its door towards its yaw"),
    ("skyscraper", "90 tall with lit windows"),
    ("tent", "10 by 10"),
    ("car", "12 long, looks towards its yaw"),
    ("boat", "a rowing boat, 12 long"),
    ("well", "a stone well with a roof"),
    ("bridge", "wooden, 24 long, runs along x"),
    ("sign_post", "a wooden post with a blank board"),
    ("gravestone", "3 tall"),
    ("water", "a flat pool 40 across; scale makes it a lake"),
    ("path", "a strip of paving 10 long and 6 wide, runs along x"),
    ("rug", "10 by 7"),
];

const OUT: f32 = 320.0;
/// Pieces a map may have: more than this is slow on a phone.
pub const MOST: usize = 3000;
const MOST_EACH: u32 = 150;

/// A little randomness that comes out the same every time.
struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10_000) as f32 / 10_000.0
    }
    fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

/// Puts one thing down: its own directions, turned and moved to its place.
struct Put<'a> {
    k: &'a mut Kit,
    at: [f32; 2],
    yaw: f32,
    size: f32,
    color: Option<Rgb>,
}

impl Put<'_> {
    fn add(&mut self, name: &str, form: Form, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32, solid: bool, tilt: Option<sets::Turn>) {
        let turn = yawed(self.yaw);
        let p = mul(turn, c.map(|v| v * self.size));
        let mut t = tilt.map_or(turn, |x| mul3(turn, x));
        let mut s = s.map(|v| (v * self.size).max(0.05));
        if form == Form::Cylinder {
            (s, t) = ([s[1], s[0], s[2]], mul3(t, on_end()));
        }
        let piece = self.k.part("Parts", name, [p[0] + self.at[0], p[1], p[2] + self.at[1]], s, color, material, t);
        piece.form = form;
        if solid {
            self.k.takes_floor();
        }
    }
    fn block(&mut self, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32) {
        self.add(name, Form::Block, c, s, color, material, true, None);
    }
    fn deco(&mut self, name: &str, c: [f32; 3], s: [f32; 3], color: Rgb, material: u32) {
        self.add(name, Form::Block, c, s, color, material, false, None);
    }
    fn pole(&mut self, name: &str, c: [f32; 3], across: f32, tall: f32, color: Rgb, material: u32) {
        self.add(name, Form::Cylinder, c, [across, tall, across], color, material, true, None);
    }
    fn ball(&mut self, name: &str, c: [f32; 3], across: f32, color: Rgb, material: u32) {
        self.add(name, Form::Ball, c, [across; 3], color, material, false, None);
    }
    /// Its main colour: the one asked for, or the usual one.
    fn main(&self, usual: Rgb) -> Rgb {
        self.color.unwrap_or(usual)
    }
    fn shine(&mut self, y: f32, range: f32, brightness: f32, color: Rgb) {
        self.k.light([self.at[0], y * self.size, self.at[1]], range * self.size, brightness, color);
    }
    fn seat(&mut self, name: &str, c: [f32; 3], turn: f32) {
        let p = mul(yawed(self.yaw), c.map(|v| v * self.size));
        let mut n = 1;
        while self.k.marks.iter().any(|m| m.name == format!("{name}_{n}")) {
            n += 1;
        }
        self.k.marks.push(Mark { name: format!("{name}_{n}"), at: [p[0] + self.at[0], p[2] + self.at[1]], yaw: (self.yaw + turn).rem_euclid(360.0), seat: Some(p[1]), note: format!("on the {name}") });
    }
}

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

fn put(p: &mut Put, kind: &str, d: &mut Dice) {
    let wood = [122, 84, 54];
    let stone = [140, 140, 138];
    match kind {
        "tree" => {
            let leaf = p.main([78, 132, 60]);
            p.pole("Trunk", [0.0, 5.0, 0.0], 1.8, 10.0, wood, mat::WOOD);
            for (x, y, z, a, k) in [(0.0, 12.0, 0.0, 11.0, 0.95), (3.4, 10.4, 1.6, 8.0, 0.85), (-3.2, 10.8, -1.4, 8.4, 1.02), (0.6, 14.8, -2.0, 7.0, 1.1)] {
                p.ball("Leaves", [x, y, z], a, shade(leaf, k), mat::LEAFY);
            }
        }
        "pine" => {
            let leaf = p.main([48, 92, 62]);
            p.pole("Trunk", [0.0, 3.0, 0.0], 1.4, 6.0, wood, mat::WOOD);
            for i in 0..5 {
                let (a, y) = (11.0 - i as f32 * 2.0, 6.0 + i as f32 * 3.6);
                p.add("Branches", Form::Cylinder, [0.0, y, 0.0], [a, 2.2, a], shade(leaf, 0.85 + i as f32 * 0.08), mat::LEAFY, false, None);
                p.add("Branches", Form::Cylinder, [0.0, y + 1.8, 0.0], [a * 0.7, 1.6, a * 0.7], shade(leaf, 0.9 + i as f32 * 0.08), mat::LEAFY, false, None);
            }
        }
        "palm" => {
            let leaf = p.main([92, 150, 70]);
            p.pole("Trunk", [0.0, 8.0, 0.0], 1.1, 16.0, [150, 118, 82], mat::WOOD);
            for i in 0..7 {
                let a = yawed(i as f32 * 51.4);
                let c = mul(a, [0.0, 0.0, -4.0]);
                p.add("Frond", Form::Block, [c[0], 15.6, c[2]], [1.6, 0.25, 8.0], shade(leaf, 0.9 + (i % 3) as f32 * 0.08), mat::LEAFY, false, Some(mul3(a, sets::pitched(-18.0))));
            }
            for (x, z) in [(0.6, 0.3), (-0.5, 0.5)] {
                p.ball("Coconut", [x, 15.0, z], 1.0, [96, 66, 44], mat::WOOD);
            }
        }
        "dead_tree" => {
            let c = p.main([92, 80, 72]);
            p.pole("Trunk", [0.0, 5.0, 0.0], 1.4, 10.0, c, mat::WOOD);
            for (yaw, y, l) in [(20.0, 8.0, 6.0), (150.0, 9.4, 5.0), (265.0, 6.6, 4.4)] {
                let a = yawed(yaw);
                let o = mul(a, [0.0, 0.0, -l * 0.4]);
                p.add("Branch", Form::Block, [o[0], y + l * 0.3, o[2]], [0.5, 0.5, l], c, mat::WOOD, false, Some(mul3(a, sets::pitched(42.0))));
            }
        }
        "bush" => {
            let leaf = p.main([86, 138, 70]);
            for (x, y, z, a) in [(0.0, 1.2, 0.0, 3.6), (1.5, 0.9, 0.6, 2.6), (-1.4, 1.0, -0.4, 2.8)] {
                p.ball("Leaves", [x, y, z], a, shade(leaf, 0.9 + a * 0.03), mat::LEAFY);
            }
            p.k.block([p.at[0], 1.0, p.at[1]], [3.2 * p.size, 2.0, 3.0 * p.size]);
        }
        "flowers" => {
            for i in 0..5 {
                let (x, z) = (d.within(-1.6, 1.6), d.within(-1.6, 1.6));
                let c = p.main([[236, 112, 140], [250, 214, 92], [170, 130, 226], [240, 240, 236]][i % 4]);
                p.deco("Stem", [x, 0.5, z], [0.1, 1.0, 0.1], [84, 140, 70], mat::PLASTIC);
                p.ball("Flower", [x, 1.1, z], 0.5, c, mat::PLASTIC);
            }
        }
        "grass_tuft" => {
            for i in 0..5 {
                let (x, z) = (d.within(-0.8, 0.8), d.within(-0.8, 0.8));
                let c = shade(p.main([104, 158, 78]), 0.9 + i as f32 * 0.05);
                p.add("Blade", Form::Block, [x, 0.6, z], [0.16, 1.3, 0.05], c, mat::PLASTIC, false, Some(mul3(yawed(i as f32 * 70.0), sets::pitched(d.within(-18.0, 18.0)))));
            }
        }
        "mushroom" => {
            let c = p.main([196, 60, 52]);
            p.add("Stem", Form::Cylinder, [0.0, 0.7, 0.0], [0.6, 1.4, 0.6], [236, 226, 206], mat::PLASTIC, false, None);
            p.add("Cap", Form::Cylinder, [0.0, 1.5, 0.0], [2.0, 0.5, 2.0], c, mat::PLASTIC, false, None);
            p.ball("Cap", [0.0, 1.6, 0.0], 1.5, c, mat::PLASTIC);
        }
        "cactus" => {
            let c = p.main([86, 134, 84]);
            p.pole("Cactus", [0.0, 4.5, 0.0], 1.6, 9.0, c, mat::PLASTIC);
            for (s, y, h) in [(1.0, 4.0, 3.4), (-1.0, 5.2, 2.6)] {
                p.deco("Arm", [s * 1.4, y, 0.0], [1.6, 0.9, 0.9], c, mat::PLASTIC);
                p.add("Arm", Form::Cylinder, [s * 2.2, y + h / 2.0 - 0.4, 0.0], [1.0, h, 1.0], c, mat::PLASTIC, false, None);
            }
        }
        "rock" => {
            let c = p.main([128, 126, 122]);
            let a = d.within(0.0, 90.0);
            p.add("Rock", Form::Block, [0.0, 1.0, 0.0], [5.0, 3.4, 4.2], c, 896, true, Some(mul3(yawed(a), sets::pitched(14.0))));
            p.add("Rock", Form::Block, [1.5, 0.7, 1.2], [3.0, 2.4, 3.0], shade(c, 0.9), 896, true, Some(mul3(yawed(a + 40.0), sets::pitched(-20.0))));
        }
        "hill" => {
            let c = p.main([104, 150, 80]);
            p.ball("Hill", [0.0, -20.0, 0.0], 64.0, c, mat::GRASS);
            p.ball("Hill", [22.0, -20.0, 8.0], 52.0, shade(c, 0.94), mat::GRASS);
            p.k.block([p.at[0], 1.0, p.at[1]], [50.0 * p.size, 2.0, 50.0 * p.size]);
        }
        "mountain" => {
            let c = p.main([112, 116, 124]);
            for (x, z, w, h, yaw) in [(0.0, 0.0, 120.0, 110.0, 45.0), (52.0, 14.0, 90.0, 74.0, 30.0), (-50.0, -10.0, 96.0, 82.0, 60.0)] {
                for i in 0..5 {
                    let k = 1.0 - i as f32 * 0.19;
                    let top = i == 4 || (i == 3 && h > 100.0);
                    p.add("Mountain", Form::Block, [x, h * (i as f32 + 0.5) / 5.0, z], [w * k, h / 5.0 + 1.0, w * k], if top { [240, 244, 250] } else { shade(c, 0.86 + i as f32 * 0.05) }, if top { 1328 } else { 896 }, false, Some(yawed(yaw + i as f32 * 14.0)));
                }
            }
        }
        "cloud" => {
            let c = p.main([250, 250, 252]);
            for (x, y, z, a) in [(0.0, 70.0, 0.0, 16.0), (11.0, 68.5, 2.0, 12.0), (-11.0, 68.8, -1.0, 13.0), (3.0, 73.0, 3.0, 11.0)] {
                p.ball("Cloud", [x, y, z], a, c, mat::PLASTIC);
            }
            let n = p.k.pieces.len();
            p.k.pieces[n - 4..].iter_mut().for_each(|p| (p.shadow, p.transparency) = (false, 0.12));
        }
        "bench" => {
            let c = p.main([150, 104, 66]);
            for z in [-0.55, 0.0, 0.55] {
                p.deco("Slat", [0.0, 1.85, z], [7.0, 0.2, 0.45], c, mat::PLANKS);
            }
            for y in [2.7, 3.35] {
                p.deco("Slat", [0.0, y, 0.95], [7.0, 0.45, 0.2], c, mat::PLANKS);
            }
            for x in [-2.9, 2.9] {
                p.block("Leg", [x, 0.9, 0.1], [0.3, 1.8, 1.8], [60, 62, 66], mat::METAL);
            }
            p.k.block([p.at[0], 1.0, p.at[1]], [5.0 * p.size, 2.0, 2.0 * p.size]);
            p.seat("bench", [-1.7, 1.95, -0.05], 0.0);
            p.seat("bench", [1.7, 1.95, -0.05], 0.0);
        }
        "table" => {
            let c = p.main([168, 118, 76]);
            p.block("TableTop", [0.0, 2.9, 0.0], [4.6, 0.3, 4.0], c, mat::WOOD);
            for (x, z) in [(-1.9, -1.6), (1.9, -1.6), (-1.9, 1.6), (1.9, 1.6)] {
                p.deco("Leg", [x, 1.4, z], [0.3, 2.8, 0.3], shade(c, 0.8), mat::WOOD);
            }
        }
        "chair" => {
            let c = p.main([150, 100, 62]);
            p.block("Seat", [0.0, 1.85, 0.0], [2.0, 0.25, 2.0], c, mat::WOOD);
            p.deco("Back", [0.0, 3.2, 0.9], [2.0, 2.4, 0.2], c, mat::WOOD);
            for (x, z) in [(-0.85, -0.85), (0.85, -0.85), (-0.85, 0.85), (0.85, 0.85)] {
                p.deco("Leg", [x, 0.9, z], [0.2, 1.8, 0.2], shade(c, 0.8), mat::WOOD);
            }
            p.seat("chair", [0.0, 1.98, -0.1], 0.0);
        }
        "bed" => {
            let c = p.main([92, 122, 176]);
            p.block("Frame", [0.0, 0.8, 0.0], [4.6, 0.8, 8.4], wood, mat::WOOD);
            p.deco("Mattress", [0.0, 1.6, 0.0], [4.3, 0.8, 8.0], [240, 238, 232], mat::FABRIC);
            p.deco("Blanket", [0.0, 1.75, 1.2], [4.5, 0.75, 5.6], c, mat::FABRIC);
            p.deco("Pillow", [0.0, 2.2, -3.0], [3.0, 0.5, 1.4], [250, 250, 250], mat::FABRIC);
            p.deco("Headboard", [0.0, 2.2, -4.3], [4.6, 3.4, 0.3], wood, mat::WOOD);
            p.seat("bed", [2.1, 2.1, 0.8], -90.0);
        }
        "sofa" => {
            let c = p.main([152, 74, 70]);
            p.block("Base", [0.0, 1.0, 0.0], [7.0, 1.7, 3.0], c, mat::FABRIC);
            p.deco("Back", [0.0, 2.6, 1.2], [7.0, 2.6, 0.8], shade(c, 0.92), mat::FABRIC);
            for x in [-3.3, 3.3] {
                p.deco("Arm", [x, 1.8, 0.0], [0.7, 1.8, 3.0], shade(c, 0.88), mat::FABRIC);
            }
            p.seat("sofa", [-1.6, 1.9, -0.3], 0.0);
            p.seat("sofa", [1.6, 1.9, -0.3], 0.0);
        }
        "bookshelf" => {
            let c = p.main([124, 84, 54]);
            p.block("Shelf", [0.0, 4.0, 0.5], [6.0, 8.0, 0.3], c, mat::WOOD);
            for x in [-2.9, 2.9] {
                p.deco("Side", [x, 4.0, 0.0], [0.25, 8.0, 1.3], c, mat::WOOD);
            }
            for i in 0..5 {
                let y = 0.2 + i as f32 * 1.9;
                p.deco("Board", [0.0, y, 0.0], [6.0, 0.2, 1.3], c, mat::WOOD);
                let mut x = -2.6;
                while i < 4 && x < 2.3 {
                    let (w, h) = (d.within(0.28, 0.5), d.within(1.1, 1.6));
                    p.deco("Book", [x + w / 2.0, y + 0.1 + h / 2.0, 0.0], [w, h, 0.9], [[156, 62, 58], [62, 96, 148], [78, 124, 82], [196, 160, 84], [106, 78, 128]][(d.roll() * 5.0) as usize % 5], mat::PLASTIC);
                    x += w + 0.06;
                }
            }
        }
        "crate" => {
            let c = p.main([164, 122, 78]);
            p.block("Crate", [0.0, 2.0, 0.0], [3.8, 3.8, 3.8], c, mat::PLANKS);
            for (x, z) in [(-1.9, -1.9), (1.9, -1.9), (-1.9, 1.9), (1.9, 1.9)] {
                p.deco("Edge", [x, 2.0, z], [0.4, 4.0, 0.4], shade(c, 0.75), mat::WOOD);
            }
        }
        "barrel" => {
            p.pole("Barrel", [0.0, 2.0, 0.0], 3.0, 4.0, p.color.unwrap_or([138, 96, 62]), mat::PLANKS);
            for y in [0.7, 3.3] {
                p.add("Hoop", Form::Cylinder, [0.0, y, 0.0], [3.15, 0.3, 3.15], [80, 82, 86], mat::METAL, false, None);
            }
        }
        "street_lamp" => {
            p.pole("LampPost", [0.0, 7.0, 0.0], 0.5, 14.0, [46, 50, 54], mat::METAL);
            p.ball("LampGlobe", [0.0, 14.4, 0.0], 1.8, p.color.unwrap_or([255, 232, 180]), mat::NEON);
            p.shine(13.0, 34.0, 1.6, p.color.unwrap_or([255, 214, 150]));
        }
        "lantern" => {
            p.pole("Post", [0.0, 3.0, 0.0], 0.35, 6.0, wood, mat::WOOD);
            p.deco("Lantern", [0.0, 6.4, 0.0], [0.9, 1.2, 0.9], p.color.unwrap_or([255, 206, 120]), mat::NEON);
            p.deco("Lid", [0.0, 7.1, 0.0], [1.2, 0.2, 1.2], [50, 46, 44], mat::METAL);
            p.shine(6.0, 22.0, 1.4, p.color.unwrap_or([255, 190, 110]));
        }
        "campfire" => {
            for i in 0..8 {
                let c = mul(yawed(i as f32 * 45.0), [0.0, 0.35, -2.0]);
                p.ball("Stone", c, 1.0, shade(stone, 0.85 + (i % 3) as f32 * 0.08), mat::SLATE);
            }
            for i in 0..3 {
                p.add("Log", Form::Block, [0.0, 0.5, 0.0], [0.6, 0.6, 3.0], wood, mat::WOOD, false, Some(yawed(i as f32 * 60.0)));
            }
            p.ball("Embers", [0.0, 0.4, 0.0], 1.4, [255, 130, 50], mat::NEON);
            p.k.block([p.at[0], 1.0, p.at[1]], [4.0 * p.size, 2.0, 4.0 * p.size]);
            p.shine(3.0, 26.0, 2.0, [255, 160, 80]);
        }
        "fence" => {
            let c = p.main([176, 146, 108]);
            for x in [-4.8, 0.0, 4.8] {
                p.deco("Post", [x, 1.8, 0.0], [0.5, 3.6, 0.5], c, mat::WOOD);
            }
            p.block("Rail", [0.0, 2.7, 0.0], [10.0, 0.5, 0.25], c, mat::WOOD);
            p.block("Rail", [0.0, 1.4, 0.0], [10.0, 0.5, 0.25], c, mat::WOOD);
        }
        "stone_wall" => p.block("StoneWall", [0.0, 2.0, 0.0], [10.0, 4.0, 1.4], p.color.unwrap_or(stone), mat::COBBLE),
        "pillar" => {
            let c = p.main([206, 200, 188]);
            p.block("Base", [0.0, 0.5, 0.0], [3.6, 1.0, 3.6], c, 784);
            p.pole("Pillar", [0.0, 7.0, 0.0], 2.4, 12.0, c, 784);
            p.deco("Top", [0.0, 13.5, 0.0], [3.6, 1.0, 3.6], c, 784);
        }
        "arch" => {
            let c = p.main(stone);
            for x in [-5.0, 5.0] {
                p.block("Post", [x, 6.0, 0.0], [2.4, 12.0, 2.4], c, mat::COBBLE);
            }
            p.deco("Lintel", [0.0, 13.0, 0.0], [13.4, 2.4, 2.8], c, mat::COBBLE);
        }
        "ruin" => {
            let c = p.main(stone);
            for (x, w, h) in [(-5.0, 4.0, 9.0), (-1.4, 3.4, 6.0), (2.0, 3.6, 3.6), (5.6, 3.6, 7.4)] {
                p.block("Wall", [x, h / 2.0, 0.0], [w, h, 1.4], shade(c, 0.9 + w * 0.02), mat::COBBLE);
            }
            for _ in 0..5 {
                let at = [d.within(-7.0, 7.0), 0.5, d.within(1.6, 4.0)];
                p.add("Rubble", Form::Block, at, [1.4, 1.0, 1.2], shade(c, 0.85), mat::COBBLE, false, Some(yawed(d.within(0.0, 90.0))));
            }
        }
        "house" => {
            let c = p.main([220, 206, 180]);
            let roof = [142, 78, 64];
            p.block("House", [0.0, 6.0, 0.0], [24.0, 12.0, 18.0], c, mat::PLASTER);
            for (z, turn) in [(-5.0, 0.0), (5.0, 180.0)] {
                p.add("Roof", Form::Wedge, [0.0, 16.0, z], [26.0, 8.0, 10.0], roof, mat::SLATE, false, Some(yawed(turn)));
            }
            p.deco("Door", [0.0, 4.0, -9.1], [4.4, 8.0, 0.3], wood, mat::WOOD);
            p.ball("Knob", [1.6, 4.0, -9.4], 0.4, [230, 196, 90], mat::METAL);
            for x in [-7.4, 7.4] {
                p.deco("Window", [x, 6.4, -9.1], [4.4, 4.4, 0.2], [255, 226, 160], mat::NEON);
                p.deco("Frame", [x, 6.4, -9.25], [4.6, 0.25, 0.15], [246, 246, 240], mat::PLASTIC);
                p.deco("Frame", [x, 6.4, -9.25], [0.25, 4.6, 0.15], [246, 246, 240], mat::PLASTIC);
            }
            p.deco("Step", [0.0, 0.3, -10.2], [6.0, 0.6, 2.0], stone, mat::CONCRETE);
            p.deco("Chimney", [7.0, 18.0, 3.0], [2.4, 8.0, 2.4], [150, 90, 76], mat::BRICK);
        }
        "tower" => {
            let c = p.main(stone);
            p.pole("Tower", [0.0, 18.0, 0.0], 16.0, 36.0, c, mat::COBBLE);
            p.add("Rim", Form::Cylinder, [0.0, 37.0, 0.0], [19.0, 2.4, 19.0], shade(c, 0.92), mat::COBBLE, false, None);
            for i in 0..10 {
                let a = yawed(i as f32 * 36.0);
                let at = mul(a, [0.0, 39.4, -8.6]);
                p.add("Battlement", Form::Block, at, [2.6, 2.6, 1.4], c, mat::COBBLE, false, Some(a));
            }
            p.deco("Door", [0.0, 4.5, -7.9], [5.0, 9.0, 0.8], wood, mat::WOOD);
            for y in [16.0, 26.0] {
                p.deco("Slit", [0.0, y, -7.9], [1.0, 4.0, 0.6], [255, 206, 120], mat::NEON);
            }
        }
        "shop" => {
            let c = p.main([168, 110, 84]);
            p.block("Shop", [0.0, 12.0, 0.0], [26.0, 24.0, 20.0], c, mat::BRICK);
            p.deco("Cornice", [0.0, 24.4, 0.0], [27.0, 1.0, 21.0], [90, 86, 84], mat::CONCRETE);
            p.deco("ShopWindow", [-4.0, 4.6, -10.1], [13.0, 6.4, 0.2], [255, 226, 170], mat::NEON);
            p.deco("ShopDoor", [8.0, 4.2, -10.1], [4.4, 8.2, 0.3], [84, 58, 44], mat::WOOD);
            p.deco("Awning", [0.0, 9.0, -11.6], [24.0, 0.5, 3.4], [64, 110, 150], mat::FABRIC);
            for x in [-8.0, 0.0, 8.0] {
                p.deco("Window", [x, 17.0, -10.1], [4.0, 5.0, 0.2], [250, 220, 150], mat::NEON);
            }
        }
        "skyscraper" => {
            let c = p.main([112, 128, 146]);
            p.block("Tower", [0.0, 45.0, 0.0], [30.0, 90.0, 30.0], c, mat::CONCRETE);
            for i in 0..10 {
                let y = 6.0 + i as f32 * 8.6;
                let lit = d.roll() > 0.4;
                let (c, m) = if lit { ([252, 226, 164], mat::NEON) } else { ([78, 98, 120], mat::GLASS) };
                p.deco("Windows", [0.0, y, 0.0], [30.3, 4.4, 26.0], c, m);
                p.deco("Windows", [0.0, y, 0.0], [26.0, 4.4, 30.3], c, m);
            }
        }
        "tent" => {
            let c = p.main([206, 120, 70]);
            for (z, turn) in [(-2.5, 0.0), (2.5, 180.0)] {
                p.add("Canvas", Form::Wedge, [0.0, 3.5, z], [10.0, 7.0, 5.0], c, mat::FABRIC, true, Some(yawed(turn)));
            }
            p.deco("Flap", [-5.05, 2.2, 0.0], [0.1, 4.4, 2.6], shade(c, 0.6), mat::FABRIC);
        }
        "car" => {
            let c = p.main([196, 60, 56]);
            p.block("Body", [0.0, 2.0, 0.0], [5.6, 2.0, 12.0], c, mat::PLASTIC);
            p.deco("Cabin", [0.0, 3.8, 0.6], [5.0, 1.8, 6.0], [70, 84, 98], mat::GLASS);
            p.deco("Roof", [0.0, 4.8, 0.6], [5.0, 0.3, 5.6], c, mat::PLASTIC);
            for (x, z) in [(-2.7, -3.8), (2.7, -3.8), (-2.7, 3.8), (2.7, 3.8)] {
                p.add("Wheel", Form::Cylinder, [x, 1.2, z], [2.4, 0.9, 2.4], [34, 34, 38], 2311, false, Some(sets::rolled(90.0)));
            }
            for x in [-1.9, 1.9] {
                p.deco("Headlight", [x, 2.2, -6.05], [1.0, 0.6, 0.1], [255, 246, 210], mat::NEON);
                p.deco("Taillight", [x, 2.2, 6.05], [1.0, 0.5, 0.1], [230, 50, 46], mat::NEON);
            }
        }
        "boat" => {
            let c = p.main([150, 100, 62]);
            p.block("Hull", [0.0, 0.6, 0.0], [4.4, 0.5, 11.0], c, mat::PLANKS);
            for x in [-2.2, 2.2] {
                p.deco("Side", [x, 1.4, 0.0], [0.3, 1.8, 11.0], shade(c, 0.88), mat::PLANKS);
            }
            for z in [-5.6, 5.6] {
                p.deco("End", [0.0, 1.5, z], [4.6, 2.0, 0.3], shade(c, 0.88), mat::PLANKS);
            }
            for z in [-2.0, 2.4] {
                p.deco("Plank", [0.0, 1.7, z], [4.2, 0.2, 1.2], c, mat::WOOD);
            }
            p.seat("boat", [0.0, 1.8, 2.4], 0.0);
        }
        "well" => {
            p.pole("Well", [0.0, 1.6, 0.0], 5.0, 3.2, p.color.unwrap_or(stone), mat::COBBLE);
            p.add("Water", Form::Cylinder, [0.0, 3.0, 0.0], [4.0, 0.5, 4.0], [60, 96, 130], mat::GLASS, false, None);
            for x in [-2.4, 2.4] {
                p.deco("Post", [x, 5.0, 0.0], [0.4, 7.0, 0.4], wood, mat::WOOD);
            }
            for (z, turn) in [(-1.6, 0.0), (1.6, 180.0)] {
                p.add("Roof", Form::Wedge, [0.0, 9.4, z], [6.4, 2.0, 3.2], [142, 78, 64], mat::SLATE, false, Some(yawed(turn)));
            }
        }
        "bridge" => {
            let c = p.main([150, 108, 70]);
            for i in 0..12 {
                p.deco("Plank", [-11.0 + i as f32 * 2.0, 0.3, 0.0], [1.9, 0.3, 7.0], shade(c, 0.92 + (i % 3) as f32 * 0.05), mat::PLANKS);
            }
            for z in [-3.4, 3.4] {
                p.deco("Rail", [0.0, 3.0, z], [24.0, 0.35, 0.35], c, mat::WOOD);
                for i in 0..5 {
                    p.deco("Post", [-11.6 + i as f32 * 5.8, 1.6, z], [0.4, 3.0, 0.4], c, mat::WOOD);
                }
            }
        }
        "sign_post" => {
            p.pole("Post", [0.0, 2.6, 0.0], 0.4, 5.2, wood, mat::WOOD);
            p.deco("Board", [0.0, 4.6, -0.3], [4.6, 1.8, 0.25], p.color.unwrap_or([176, 132, 86]), mat::PLANKS);
        }
        "gravestone" => {
            let c = p.main(stone);
            p.block("Gravestone", [0.0, 1.4, 0.0], [2.2, 2.8, 0.5], c, mat::SLATE);
            p.deco("Earth", [0.0, 0.1, -2.4], [2.4, 0.25, 4.4], [98, 80, 62], mat::GROUND);
        }
        "water" => {
            let c = p.main([64, 122, 158]);
            p.add("Water", Form::Cylinder, [0.0, 0.05, 0.0], [40.0, 0.12, 40.0], c, mat::GLASS, false, None);
            let w = p.k.pieces.last_mut().unwrap();
            (w.transparency, w.shadow) = (0.15, false);
            w.s[0] = 0.12;
            // (people go round it: a square a little smaller than the pool)
            let r = 15.0 * p.size;
            p.k.block([p.at[0], 1.0, p.at[1]], [r * 2.0, 2.0, r * 2.0]);
        }
        "path" => {
            p.deco("Path", [0.0, 0.05, 0.0], [10.2, 0.12, 6.0], p.color.unwrap_or([172, 166, 154]), mat::PAVEMENT);
            p.k.pieces.last_mut().unwrap().s[1] = 0.12;
        }
        "rug" => {
            let c = p.main([150, 60, 62]);
            p.deco("Rug", [0.0, 0.06, 0.0], [10.0, 0.1, 7.0], c, mat::CARPET);
            p.deco("Rug", [0.0, 0.08, 0.0], [8.8, 0.1, 5.8], shade(c, 1.25), mat::CARPET);
        }
        _ => {}
    }
}

fn paint(s: &Surface) -> (Rgb, u32, String) {
    (s.color, sets::material(&s.material).unwrap_or(mat::PLASTIC), sets::texture(&s.material).into())
}

fn slab(k: &mut Kit, folder: &'static str, name: &str, c: [f32; 3], s: [f32; 3], with: &Surface) {
    let (color, material, texture) = paint(with);
    k.part(folder, name, c, s, color, material, sets::upright()).texture = texture;
}

/// One wall, in pieces around its doors and windows. `along` maps a place on
/// the wall and its size to the room.
fn wall(k: &mut Kit, r: &Room, len: f32, openings: &[&Opening], along: impl Fn(f32, f32, f32) -> ([f32; 3], bool)) {
    let h = r.height;
    let mut from = -len / 2.0;
    // (middle along the wall, width, low, high)
    let mut bits: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut o: Vec<(f32, f32, &str)> = openings
        .iter()
        .map(|o| (o.at, if o.width > 0.0 { o.width } else if o.kind == "window" { 7.0 } else { 6.0 }, o.kind.as_str()))
        .collect();
    o.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (at, w, kind) in o {
        let (a, b) = ((at - w / 2.0).max(from), (at + w / 2.0).min(len / 2.0));
        if b - a < 1.0 {
            continue;
        }
        if a - from > 0.05 {
            bits.push(((from + a) / 2.0, a - from, 0.0, h));
        }
        let (low, high) = match kind {
            "window" => (3.4, (h - 2.0).min(10.0).max(5.0)),
            "gap" => (0.0, h),
            _ => (0.0, (h - 0.5).min(8.6)),
        };
        let mid = (a + b) / 2.0;
        if low > 0.0 {
            bits.push((mid, b - a, 0.0, low));
        }
        if high < h {
            bits.push((mid, b - a, high, h));
        }
        if kind == "window" {
            let (c, x) = along(mid, (low + high) / 2.0, 0.0);
            let s = if x { [b - a, high - low, 0.2] } else { [0.2, high - low, b - a] };
            k.part("Walls", "Glass", c, s, [200, 225, 235], mat::GLASS, sets::upright()).transparency = 0.7;
            k.takes_floor();
            let s = if x { [b - a, 0.25, 0.4] } else { [0.4, 0.25, b - a] };
            k.part("Walls", "Frame", c, s, [242, 242, 238], mat::PLASTIC, sets::upright());
        }
        from = b;
    }
    if len / 2.0 - from > 0.05 {
        bits.push(((from + len / 2.0) / 2.0, len / 2.0 - from, 0.0, h));
    }
    for (mid, w, low, high) in bits {
        let (c, x) = along(mid, (low + high) / 2.0, 0.0);
        let s = if x { [w, high - low, 1.0] } else { [1.0, high - low, w] };
        slab(k, "Walls", "Wall", c, s, &r.walls);
        k.takes_floor();
    }
}

fn room(k: &mut Kit, r: &Room, w: f32, d: f32) {
    let on = |side: &str| r.openings.iter().filter(|o| o.wall.eq_ignore_ascii_case(side)).collect::<Vec<_>>();
    // (standing just outside the floor people have)
    let (x, z) = (w / 2.0 + 0.5, d / 2.0 + 0.5);
    wall(k, r, w + 2.0, &on("north"), |a, y, _| ([a, y, -z], true));
    wall(k, r, w + 2.0, &on("south"), |a, y, _| ([a, y, z], true));
    wall(k, r, d, &on("west"), |a, y, _| ([-x, y, a], false));
    wall(k, r, d, &on("east"), |a, y, _| ([x, y, a], false));
    let top = r.ceiling.clone().unwrap_or(Surface { color: [240, 238, 232], material: "Plaster".into() });
    slab(k, "Walls", "Ceiling", [0.0, r.height + 0.5, 0.0], [w + 2.0, 1.0, d + 2.0], &top);
    if r.light > 0.0 {
        let (nx, nz) = (((w / 26.0).round() as i32).clamp(1, 4), ((d / 26.0).round() as i32).clamp(1, 4));
        for i in 0..nx {
            for j in 0..nz {
                let at = [(i as f32 + 0.5) * w / nx as f32 - w / 2.0, 0.0, (j as f32 + 0.5) * d / nz as f32 - d / 2.0];
                k.part("Parts", "Lamp", [at[0], r.height - 0.1, at[2]], [5.0, 0.2, 2.0], [255, 250, 236], mat::NEON, sets::upright()).shadow = false;
                k.light([at[0], r.height - 1.8, at[2]], (r.height * 2.0).clamp(20.0, 50.0), 0.9 * r.light.min(4.0), [255, 246, 228]);
            }
        }
    }
}

/// One thing of the scenery as the parts of an object.
pub fn bricks(kind: &str) -> Option<Vec<crate::model::Brick>> {
    SCENERY.iter().find(|s| s.0 == kind)?;
    let mut k = Kit::default();
    put(&mut Put { k: &mut k, at: [0.0; 2], yaw: 0.0, size: 1.0, color: None }, kind, &mut Dice(0x9e37_79b9));
    Some(k.pieces.iter().map(sets::brick).collect())
}

/// The map as a set.
pub fn set(m: &Map) -> Set {
    let mut k = Kit::default();
    let [w, d] = m.size.map(|v| v.clamp(10.0, 600.0));
    match &m.room {
        Some(r) => {
            slab(&mut k, "Parts", "Floor", [0.0, -0.5, 0.0], [w + 2.0, 1.0, d + 2.0], &m.ground);
            room(&mut k, r, w, d);
            // what is to be seen through a door or window
            if !r.openings.is_empty() {
                k.part("Parts", "Outside", [0.0, -1.05, 0.0], [w + OUT, 1.0, d + OUT], [108, 156, 80], mat::GRASS, sets::upright());
            }
        }
        None => slab(&mut k, "Parts", "Ground", [0.0, -0.5, 0.0], [w + OUT * 2.0, 1.0, d + OUT * 2.0], &m.ground),
    }
    // Numbers that stay as they are when more is added: a change made by
    // hand is kept under them.
    k.pieces.iter_mut().filter(|p| p.folder == "Parts").enumerate().for_each(|(i, p)| p.n = i);
    k.marks.extend(m.marks.iter().map(|a| Mark { name: a.name.clone(), at: a.at, yaw: a.yaw, seat: a.seat, note: a.note.clone() }));
    let free: Vec<[f32; 2]> = m.marks.iter().map(|a| a.at).collect();
    for (i, s) in m.scenery.iter().enumerate() {
        let before = k.pieces.len();
        let mut dice = Dice(0x9e37_79b9 ^ (i as u32 + 1).wrapping_mul(2_654_435_761));
        for n in 0..s.count.clamp(1, MOST_EACH) {
            let (mut at, mut yaw, mut size) = (s.at, s.yaw, s.scale);
            if let Some([x0, z0, x1, z1]) = s.area {
                // (somewhere nobody stands; after a few tries it is left out)
                let spot = (0..12).map(|_| [dice.within(x0, x1), dice.within(z0, z1)]).find(|p| !free.iter().any(|f| (f[0] - p[0]).hypot(f[1] - p[1]) < 5.0 + 2.0 * s.scale));
                let Some(p) = spot else { continue };
                at = p;
                yaw += dice.within(0.0, 360.0);
                size *= dice.within(0.8, 1.25);
            } else if let Some(step) = s.step {
                at = [at[0] + step[0] * n as f32, at[1] + step[1] * n as f32];
            }
            put(&mut Put { k: &mut k, at, yaw, size: size.clamp(0.1, 20.0), color: s.color }, &s.kind, &mut dice);
        }
        k.pieces[before..].iter_mut().enumerate().for_each(|(j, p)| p.n = (i + 1) * 100_000 + j);
    }
    let own = crate::model::Object { id: String::new(), name: String::new(), at: [0.0; 3], yaw: 0.0, scale: 1.0, solid: true, parts: m.parts.clone() };
    for mut p in sets::object(&own) {
        p.n += 10_000;
        // What stands up like a wall is one to the camera too.
        let h = reach(p.turn, p.s);
        if m.room.is_some() && h[1] > 3.5 && h[0].min(h[2]) < 1.3 && h[0].max(h[2]) > 3.0 && p.transparency < 0.5 {
            p.folder = "Walls";
        }
        k.pieces.push(p);
        k.takes_floor();
    }
    if m.marks.is_empty() {
        k.marks.push(Mark { name: "center".into(), at: [0.0, 0.0], yaw: 180.0, seat: None, note: "the middle".into() });
    }
    k.finish(&m.id, if m.name.is_empty() { &m.id } else { &m.name }, &m.about, m.room.is_none(), m.clock, [-w / 2.0 + 1.0, -d / 2.0 + 1.0, w / 2.0 - 1.0, d / 2.0 - 1.0])
}

/// What stops a map from being used.
pub fn problems(project: &Project, m: &Map) -> Vec<String> {
    let id = &m.id;
    let mut out = Vec::new();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        out.push(format!("'{id}' can't be a map's id: use letters, digits and _"));
    }
    if sets::IDS.contains(&id.as_str()) || project.models.iter().any(|m| m.id == *id) {
        out.push(format!("'{id}' is already the name of another place; pick another id"));
    }
    if m.size.iter().any(|v| !(10.0..=600.0).contains(v)) {
        out.push(format!("map '{id}': its size must be 10 to 600 studs each way"));
    }
    let mut stuff = vec![&m.ground.material];
    if let Some(r) = &m.room {
        stuff.push(&r.walls.material);
        stuff.extend(r.ceiling.as_ref().map(|c| &c.material));
        if !(6.0..=80.0).contains(&r.height) {
            out.push(format!("map '{id}': a room is 6 to 80 studs high"));
        }
        for o in &r.openings {
            if !["north", "south", "east", "west"].contains(&o.wall.to_ascii_lowercase().as_str()) || !["door", "window", "gap"].contains(&o.kind.as_str()) {
                out.push(format!("map '{id}': an opening is a door, window or gap in the north, south, east or west wall, not a {} in '{}'", o.kind, o.wall));
            }
        }
    }
    out.extend(stuff.into_iter().filter_map(|s| sets::no_material(project, s)));
    for s in &m.scenery {
        if !SCENERY.iter().any(|k| k.0 == s.kind) {
            out.push(format!("map '{id}': no scenery called '{}'; there is: {}", s.kind, SCENERY.iter().map(|k| k.0).collect::<Vec<_>>().join(", ")));
        }
        if s.count > MOST_EACH || !(0.1..=20.0).contains(&s.scale) || s.at.iter().chain(s.step.iter().flatten()).chain(s.area.iter().flatten()).any(|v| !v.is_finite() || v.abs() > 700.0) {
            out.push(format!("map '{id}': {}: at most {MOST_EACH} at once, scale 0.1 to 20, within 700 studs", s.kind));
        }
    }
    if !out.is_empty() {
        return out;
    }
    out.extend(crate::compile::bricks_problems(project, &format!("map '{id}'"), &m.parts));
    for (i, a) in m.marks.iter().enumerate() {
        if a.name.is_empty() || m.marks[..i].iter().any(|b| b.name.eq_ignore_ascii_case(&a.name)) {
            out.push(format!("map '{id}': two marks are called '{}'", a.name));
        }
        if a.at[0].abs() > m.size[0] / 2.0 - 1.0 || a.at[1].abs() > m.size[1] / 2.0 - 1.0 {
            out.push(format!("map '{id}': the mark '{}' is off the floor, which reaches {} by {} studs from the middle", a.name, m.size[0] / 2.0, m.size[1] / 2.0));
        }
    }
    let s = set(m);
    if s.pieces.len() > MOST {
        out.push(format!("map '{id}' would have {} parts; {MOST} is the most a phone can take. Use fewer trees or larger pieces", s.pieces.len()));
    }
    // Someone who stands inside a wall can't walk anywhere.
    for a in m.marks.iter().filter(|a| a.seat.is_none()) {
        if s.blocks.iter().any(|b| a.at[0] > b[0] - 0.4 && a.at[0] < b[2] + 0.4 && a.at[1] > b[1] - 0.4 && a.at[1] < b[3] + 0.4) {
            out.push(format!("map '{id}': something stands on the mark '{}' at [{}, {}]; move one of them", a.name, a.at[0], a.at[1]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile, compile::tests::project, library::tests::library, model::*};
    use serde_json::json;

    fn village() -> Map {
        serde_json::from_value(json!({
            "id": "village", "name": "Village green", "size": [120, 100],
            "scenery": [
                { "kind": "house", "at": [-30, -30], "yaw": 180 }, { "kind": "well", "at": [0, -10] }, { "kind": "bench", "at": [14, 0] },
                { "kind": "tree", "count": 30, "area": [-58, 20, 58, 48] }, { "kind": "fence", "at": [-40, 18], "count": 6, "step": [10, 0] }
            ],
            "parts": [{ "at": [20, 1, 20], "size": [4, 2, 4] }],
            "marks": [{ "name": "green", "at": [0, 5], "yaw": 180 }, { "name": "gate", "at": [30, 30] }]
        }))
        .unwrap()
    }

    #[test]
    fn scenery_as_an_object_is_the_same_thing() {
        for (kind, _) in SCENERY {
            let mut k = Kit::default();
            put(&mut Put { k: &mut k, at: [0.0; 2], yaw: 0.0, size: 1.0, color: None }, kind, &mut Dice(0x9e37_79b9));
            let parts = bricks(kind).unwrap();
            assert!(!parts.is_empty() && parts.len() <= compile::MOST_PARTS, "{kind}: {}", parts.len());
            let o = Object { id: String::new(), name: String::new(), at: [0.0; 3], yaw: 0.0, scale: 1.0, solid: true, parts };
            for (a, b) in k.pieces.iter().zip(sets::object(&o)) {
                let (h, g) = (reach(a.turn, a.s), reach(b.turn, b.s));
                assert!((0..3).all(|i| (h[i] - g[i]).abs() < 0.2 && (a.c[i] - b.c[i]).abs() < 1e-3), "{kind}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_film_plays_on_a_map_of_its_own() {
        let mut p = project();
        p.maps.push(village());
        assert_eq!(problems(&p, &p.maps[0]), Vec::<String>::new());
        let s = &mut p.scenes[0];
        s.environment = "village".into();
        s.cast = serde_json::from_value(json!([{ "character": "leo", "at": "green" }, { "character": "mia", "at": "bench_1" }, { "character": "sam", "at": [5, 5] }])).unwrap();
        s.moves = serde_json::from_value(json!([{ "character": "leo", "start": 1, "to": "gate" }])).unwrap();
        let c = compile::compile(&p, &library());
        assert_eq!(c.problems, Vec::<String>::new());
        assert!(c.scenes[0].outdoors && c.scenes[0].actors[0].motion.position(14.0) == [30.0, 30.0]);
        assert_eq!(c.scenes[0].actors[1].motion.seats.len(), 1, "a bench can be sat on");
        // more of it leaves what was there under its number
        let before = set(&p.maps[0]);
        let mut more = p.maps[0].clone();
        more.scenery.push(Scenery { kind: "rock".into(), at: [40.0, 0.0], yaw: 0.0, scale: 1.0, count: 1, step: None, area: None, color: None });
        more.parts.push(more.parts[0].clone());
        let after = set(&more);
        for o in &before.pieces {
            assert_eq!(after.pieces.iter().find(|n| n.key() == o.key()), Some(o));
        }
        let mut keys: Vec<_> = after.pieces.iter().map(|p| p.key()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), after.pieces.len(), "every key is one part's");
    }

    #[test]
    fn all_scenery_can_be_built() {
        for (kind, _) in SCENERY {
            let m = Map { id: "m".into(), scenery: vec![Scenery { kind: kind.to_string(), at: [0.0, 0.0], yaw: 30.0, scale: 1.0, count: 1, step: None, area: None, color: None }], ..Default::default() };
            let s = set(&m);
            assert!(s.pieces.len() > 1, "{kind}");
            assert!(s.pieces.iter().all(|p| p.s.iter().all(|v| *v > 0.0 && v.is_finite())), "{kind}");
        }
    }

    #[test]
    fn rooms_have_walls_with_holes() {
        let m: Map = serde_json::from_value(json!({ "id": "attic", "size": [30, 24], "room": { "height": 12, "openings": [{ "wall": "north", "kind": "door", "at": 5 }, { "wall": "west", "kind": "window" }] } })).unwrap();
        assert_eq!(problems(&project(), &m), Vec::<String>::new());
        let s = set(&m);
        assert!(!s.outdoors);
        let blocked = |x: f32, z: f32| s.blocks.iter().any(|b| x > b[0] && x < b[2] && z > b[1] && z < b[3]);
        assert!(blocked(-5.0, -12.5) && !blocked(5.0, -12.5), "one can go out by the door");
        assert!(blocked(-15.5, 0.0), "but not through the window");
    }

    #[test]
    fn mistakes_are_told() {
        let mut m = village();
        m.id = "forest".into();
        m.ground.material = "texture:moss".into();
        m.scenery[0].kind = "spaceship".into();
        let all = problems(&project(), &m).join("\n");
        for want in ["another place", "import_texture", "spaceship"] {
            assert!(all.contains(want), "{want} missing from {all}");
        }
        let mut m = village();
        m.marks[0].at = [0.0, -10.0];
        assert!(problems(&project(), &m)[0].contains("stands on the mark"));
    }
}
