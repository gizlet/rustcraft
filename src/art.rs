//! Every texture in the game: 16×16 pixel tiles painted by code from a fixed
//! seed per tile, baked at start into one 256×256 atlas (16×16 tiles), plus
//! the inventory icons (blocks as little cubes, items as sprites).

use crate::math::{hash, Rng};

pub const TILE: usize = 16;
pub const ATLAS_TILES: usize = 16;
pub const ATLAS: usize = TILE * ATLAS_TILES;

/// Tool and armor materials, in tier order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Wood,
    Stone,
    Copper,
    Iron,
    Crystal,
    Leather,
}

impl Mat {
    pub fn color(self) -> u32 {
        match self {
            Mat::Wood => 0xB98A55,
            Mat::Stone => 0x9A9EA3,
            Mat::Copper => 0xD7834A,
            Mat::Iron => 0xDDE1E5,
            Mat::Crystal => 0xB57BFF,
            Mat::Leather => 0x9A6A3E,
        }
    }
}

pub const CRYSTAL: u32 = 0xB57BFF;
pub const CRYSTAL_LIGHT: u32 = 0xD8B4FF;

macro_rules! tiles {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        #[allow(dead_code)]
        pub enum Tile { $($name),* }
        impl Tile {
            pub const ALL: &'static [Tile] = &[$(Tile::$name),*];
        }
    };
}

tiles! {
    GrassTop, GrassSide, Dirt, Stone, Cobble, Sand, Sandstone, SandstoneTop, Gravel, Snow, SnowSide, Ice,
    Bedrock, Water, Lava, Clay, LogOak, LogBirch, LogPine, LogTop, LeavesOak, LeavesBirch, LeavesPine,
    PlanksOak, PlanksBirch, PlanksPine, OreCoal, OreCopper, OreIron, OreGold, OreCrystal,
    WorkbenchTop, WorkbenchSide, FurnaceFront, FurnaceLit, FurnaceSide, ChestFront, ChestSide, ChestTop,
    Glass, Brick, StoneBrick, MossBrick, Basalt, Lamp, Wool0, Wool1, Wool2, Wool3, FarmDry, FarmWet,
    Torch, Ladder, DoorLow, DoorHigh, BedTop, BedFoot, BedSide, TallGrass, Daisy, Bluebell, Ember,
    SapOak, SapBirch, SapPine, Wheat0, Wheat1, Wheat2, Wheat3, CactusTop, CactusSide, GoldBlock,
    IronBlock, CrystalBlock, DeadBush, Crack0, Crack1, Crack2, Crack3,
    Stick, Coal, IngotCopper, IngotIron, IngotGold, CrystalGem, Shard, Flint, Feather, Leather,
    RawBird, CookedBird, RawBeef, CookedBeef, Apple, Bread, WheatItem, Seeds, Moss, Glowdust, ClayBall,
    BrickItem, Arrow, Bow, Shears, Bucket, WaterBucket, LavaBucket, DoorItem, BedItem,
    PickWood, PickStone, PickCopper, PickIron, PickCrystal,
    AxeWood, AxeStone, AxeCopper, AxeIron, AxeCrystal,
    ShovelWood, ShovelStone, ShovelCopper, ShovelIron, ShovelCrystal,
    SwordWood, SwordStone, SwordCopper, SwordIron, SwordCrystal,
    HoeWood, HoeStone, HoeCopper, HoeIron, HoeCrystal,
    HelmLeather, HelmIron, HelmCrystal, ChestLeather, ChestIron, ChestCrystal,
    LegsLeather, LegsIron, LegsCrystal, BootsLeather, BootsIron, BootsCrystal,
    Heart, HeartHalf, HeartEmpty, Food, FoodHalf, FoodEmpty, Bubble, Armor, Sun, Moon, Fence,
}

const TOOL_MATS: [Mat; 5] = [Mat::Wood, Mat::Stone, Mat::Copper, Mat::Iron, Mat::Crystal];
const ARMOR_MATS: [Mat; 3] = [Mat::Leather, Mat::Iron, Mat::Crystal];

/// One tile being painted: RGBA pixels and a generator seeded by the tile.
struct P<'a> {
    px: &'a mut [[u8; 4]; TILE * TILE],
    r: Rng,
}

fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

impl P<'_> {
    fn set(&mut self, x: i32, y: i32, c: u32, k: f32, a: u8) {
        if !(0..16).contains(&x) || !(0..16).contains(&y) {
            return;
        }
        let c = rgb(c);
        self.px[(y * 16 + x) as usize] =
            [(c[0] * k).min(255.0) as u8, (c[1] * k).min(255.0) as u8, (c[2] * k).min(255.0) as u8, a];
    }
    fn dot(&mut self, x: i32, y: i32, c: u32) {
        self.set(x, y, c, 1.0, 255);
    }
    fn shade(&mut self, x: i32, y: i32, c: u32, k: f32) {
        self.set(x, y, c, k, 255);
    }
    fn jit(&mut self, amp: f32) -> f32 {
        1.0 + (self.r.f() - 0.5) * amp
    }
    fn noise(&mut self, base: u32, amp: f32) {
        for y in 0..16 {
            for x in 0..16 {
                let k = self.jit(amp);
                self.shade(x, y, base, k);
            }
        }
    }
    fn specks(&mut self, c: u32, n: u32) {
        for _ in 0..n {
            let (x, y) = (self.r.below(16) as i32, self.r.below(16) as i32);
            self.dot(x, y, c);
        }
    }
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32, k: f32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
            let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
            self.shade(x, y, c, k);
        }
    }
    fn blob(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: u32, amp: f32) {
        for y in 0..16 {
            for x in 0..16 {
                let dy = (y as f32 + 0.5 - cy) / ry;
                let d = ((x as f32 + 0.5 - cx) / rx).powi(2) + dy * dy;
                if d < 1.0 {
                    let k = (1.15 - 0.3 * (dy + 1.0) / 2.0) * self.jit(amp);
                    self.shade(x, y, c, k);
                }
            }
        }
    }
    fn frame(&mut self, c: u32) {
        for i in 0..16 {
            self.dot(i, 0, c);
            self.dot(i, 15, c);
            self.dot(0, i, c);
            self.dot(15, i, c);
        }
    }
    fn clear(&mut self) {
        for p in self.px.iter_mut() {
            *p = [0; 4];
        }
    }
    fn stone(&mut self) {
        self.noise(0x8E9297, 0.2);
        for _ in 0..9 {
            let (x, y) = (self.r.below(15) as i32, self.r.below(16) as i32);
            self.dot(x, y, 0x6F7378);
            self.dot(x + 1, y, 0x74787D);
        }
    }
    fn dirt(&mut self) {
        self.noise(0x8B5E3C, 0.32);
        self.specks(0x6E4A2E, 10);
    }
    fn ore(&mut self, c: u32) {
        self.stone();
        for _ in 0..4 {
            let (x, y) = (1 + self.r.below(12) as i32, 1 + self.r.below(12) as i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1), (1, 2)] {
                if self.r.chance(0.78) {
                    let k = 0.75 + self.r.f() * 0.5;
                    self.shade(x + dx, y + dy, c, k);
                }
            }
        }
    }
    fn log(&mut self, c: u32, mark: Option<u32>) {
        for x in 0..16 {
            let k = 0.82 + self.r.f() * 0.3;
            for y in 0..16 {
                let j = self.jit(0.1);
                self.shade(x, y, c, k * j);
            }
        }
        if let Some(m) = mark {
            for _ in 0..6 {
                let (x, y) = (self.r.below(13) as i32, self.r.below(16) as i32);
                let l = 1 + self.r.below(2) as i32;
                self.line(x, y, x + l, y, m, 1.0);
            }
        }
    }
    fn planks(&mut self, c: u32) {
        for y in 0..16 {
            let seam = ((y >> 2) * 7 + 3) % 16;
            for x in 0..16 {
                let k = if y % 4 == 3 || x == seam { 0.68 } else { 1.0 } * self.jit(0.1);
                self.shade(x, y, c, k);
            }
        }
    }
    fn leaves(&mut self, c: u32, dark: u32, light: u32) {
        self.noise(c, 0.42);
        self.specks(dark, 26);
        self.specks(light, 10);
    }
    fn bricks(&mut self, base: u32, mortar: u32, h: i32, w: i32) {
        for y in 0..16 {
            let off = if (y / h) % 2 == 1 { w / 2 } else { 0 };
            for x in 0..16 {
                let m = y % h == h - 1 || (x + off) % w == w - 1;
                let k = self.jit(0.15);
                self.shade(x, y, if m { mortar } else { base }, k);
            }
        }
    }
    fn wool(&mut self, c: u32) {
        self.noise(c, 0.1);
        for _ in 0..14 {
            let (x, y) = (self.r.below(15) as i32, self.r.below(15) as i32);
            self.shade(x, y, c, 0.88);
            self.shade(x + 1, y + 1, c, 0.88);
        }
    }
    fn farmland(&mut self, wet: bool) {
        let base = if wet { 0x5A3B22 } else { 0x7A5232 };
        self.noise(base, 0.25);
        for y in (1..16).step_by(4) {
            for x in 0..16 {
                self.shade(x, y, base, 0.7);
            }
        }
    }
    fn cross_plant(&mut self, stem: u32, head: Option<u32>) {
        self.clear();
        for i in 0..7 {
            let x = 2 + (self.r.below(12) as i32);
            let top = 3 + self.r.below(7) as i32;
            for y in top..16 {
                let k = 0.8 + 0.4 * (y - top) as f32 / 12.0;
                self.shade(x + if y < 8 && i % 2 == 0 { 1 } else { 0 }, y, stem, k);
            }
        }
        if let Some(h) = head {
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                self.dot(7 + dx, 5 + dy, h);
            }
            self.dot(7, 5, 0xFFE27A);
            for y in 7..16 {
                self.dot(7, y, 0x3F7F2A);
            }
        }
    }
    fn sapling(&mut self, leaf: u32, stem: u32) {
        self.clear();
        for y in 8..16 {
            self.dot(7, y, stem);
        }
        self.blob(7.5, 6.0, 4.5, 4.0, leaf, 0.4);
    }
    fn wheat(&mut self, stage: i32) {
        self.clear();
        let h = 4 + stage * 3;
        let col = if stage == 3 { 0xD9B44A } else { 0x6FAE3E };
        for x in [2, 5, 8, 11, 13] {
            for y in (16 - h)..16 {
                let k = 0.85 + 0.3 * self.r.f();
                self.shade(x, y, col, k);
            }
            if stage == 3 {
                self.dot(x - 1, 16 - h, 0xE8C45A);
                self.dot(x + 1, 17 - h, 0xE8C45A);
            }
        }
    }
    fn crack(&mut self, n: i32) {
        self.clear();
        let mut r = Rng::new(77);
        for i in 0..(4 + n * 5) {
            let (mut x, mut y) = (4 + r.below(8) as i32, 4 + r.below(8) as i32);
            for _ in 0..(2 + i % 4) {
                self.set(x, y, 0x101010, 1.0, 170);
                x += r.below(3) as i32 - 1;
                y += r.below(3) as i32 - 1;
            }
        }
    }
    fn pick(&mut self, c: u32) {
        self.clear();
        self.line(2, 14, 10, 6, 0x8A5E34, 1.0);
        self.line(3, 14, 10, 7, 0x5A3A1E, 1.0);
        let mut a = 12.0f32;
        while a <= 78.0 {
            let t = a.to_radians();
            self.shade((3.0 + 11.5 * t.cos()).round() as i32, (13.0 - 11.5 * t.sin()).round() as i32, c, 1.15);
            self.shade((3.0 + 10.5 * t.cos()).round() as i32, (13.0 - 10.5 * t.sin()).round() as i32, c, 0.78);
            a += 3.0;
        }
    }
    fn axe(&mut self, c: u32) {
        self.clear();
        self.line(3, 14, 11, 4, 0x8A5E34, 1.0);
        self.line(4, 14, 11, 5, 0x5A3A1E, 1.0);
        for y in 2..9 {
            for x in 9..14 {
                if (x - 9) + (y - 2) / 2 < 4 + (y - 2) % 3 {
                    self.shade(x, y, c, if x == 13 { 0.75 } else { 1.1 });
                }
            }
        }
    }
    fn shovel(&mut self, c: u32) {
        self.clear();
        self.line(2, 14, 9, 7, 0x8A5E34, 1.0);
        self.line(3, 14, 9, 8, 0x5A3A1E, 1.0);
        self.blob(11.5, 4.5, 3.0, 3.4, c, 0.15);
    }
    fn sword(&mut self, c: u32) {
        self.clear();
        self.line(5, 10, 13, 2, c, 1.2);
        self.line(6, 10, 14, 2, c, 0.9);
        self.line(5, 11, 13, 3, c, 0.7);
        self.line(3, 8, 7, 12, 0x5A3A1E, 1.0);
        self.line(2, 13, 4, 11, 0x8A5E34, 1.0);
        self.dot(1, 14, 0x5A3A1E);
    }
    fn hoe(&mut self, c: u32) {
        self.clear();
        self.line(3, 14, 11, 4, 0x8A5E34, 1.0);
        self.line(4, 14, 11, 5, 0x5A3A1E, 1.0);
        self.line(8, 3, 13, 3, c, 1.1);
        self.line(8, 4, 12, 4, c, 0.8);
    }
    fn ingot(&mut self, c: u32) {
        self.clear();
        for x in 5..=11 {
            self.shade(x, 6, c, 1.35);
        }
        for y in 7..=9 {
            for x in 4..=12 {
                self.shade(x, y, c, if x < 6 { 0.85 } else { 1.0 });
            }
        }
        for x in 3..=13 {
            self.shade(x, 10, c, 0.72);
            self.shade(x, 11, c, 0.55);
        }
    }
    fn gem(&mut self, c: u32, light: u32) {
        self.clear();
        for y in 3..=13 {
            let w = if y <= 6 { (y - 3) * 2 + 2 } else { ((13 - y) as f32 * 1.15).round() as i32 + 1 };
            for x in (8 - w / 2)..(8 + (w + 1) / 2) {
                self.shade(x, y, c, if y <= 6 { 1.2 } else if x < 8 { 1.0 } else { 0.75 });
            }
        }
        self.dot(6, 5, 0xFFFFFF);
        self.dot(7, 4, light);
    }
    fn armor(&mut self, c: u32, part: u8) {
        self.clear();
        let rows: [&str; 12] = match part {
            0 => ["", "", "  XXXXXXXXXX", " XXXXXXXXXXXX", " XXXXXXXXXXXX", " XXX      XXX", " XXX      XXX", " XX        XX", "", "", "", ""],
            1 => ["", " XXX    XXX", " XXXXXXXXXX", "XXXXXXXXXXXX", "XXXXXXXXXXXX", "XX XXXXXX XX", "XX XXXXXX XX", "   XXXXXX", "   XXXXXX", "   XXXXXX", "", ""],
            2 => ["", "  XXXXXXXX", "  XXXXXXXX", "  XXX  XXX", "  XXX  XXX", "  XXX  XXX", "  XXX  XXX", "  XXX  XXX", "  XXX  XXX", "", "", ""],
            _ => ["", "", "", "", "  XXX  XXX", "  XXX  XXX", "  XXX  XXX", "XXXXX  XXXXX", "XXXXX  XXXXX", "", "", ""],
        };
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch == 'X' {
                    let k = if y < 4 { 1.15 } else { 0.95 };
                    self.shade(x as i32 + 2, y as i32 + 2, c, k);
                }
            }
        }
    }
    fn pattern(&mut self, rows: &[&str], colors: &[(char, u32)]) {
        self.clear();
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if let Some((_, c)) = colors.iter().find(|(k, _)| *k == ch) {
                    self.dot(x as i32, y as i32, *c);
                }
            }
        }
    }
}

const HEART: [&str; 16] = [
    "", "", "", "  XXX   XXX", " XXXXX XXXXX", " XXwXXXXXXXX", " XXXXXXXXXXX", " XXXXXXXXXXX", "  XXXXXXXXX", "   XXXXXXX",
    "    XXXXX", "     XXX", "      X", "", "", "",
];
const FOOD: [&str; 16] = [
    "", "", "", "    XXXXXX", "  XXXXXXXXXX", " XXXwXXdXXXXX", " XXXXXdXXXXXX", "XXXdXXXXXdXXXX", "XXXXdXXXXdXXXX",
    "XXXXXXXXXXXXXX", " XXXXXXXXXXXX", "  XXXXXXXXXX", "", "", "", "",
];

fn paint(t: Tile, p: &mut P) {
    use Tile::*;
    let tool = |i: usize| TOOL_MATS[i].color();
    match t {
        GrassTop => {
            p.noise(0x63A541, 0.28);
            p.specks(0x4E8A32, 14);
        }
        GrassSide | SnowSide => {
            p.dirt();
            let top = if t == SnowSide { 0xEEF3F6 } else { 0x63A541 };
            for x in 0..16 {
                let d = 3 + p.r.below(3) as i32;
                for y in 0..d {
                    let k = p.jit(0.2);
                    p.shade(x, y, top, k);
                }
            }
        }
        Dirt => p.dirt(),
        Stone => p.stone(),
        Cobble => {
            let mut s = [(0.0f32, 0.0f32, 1.0f32); 8];
            for c in &mut s {
                *c = (p.r.f() * 16.0, p.r.f() * 16.0, 0.78 + p.r.f() * 0.42);
            }
            for y in 0..16 {
                for x in 0..16 {
                    let (mut a, mut b, mut k) = (99.0f32, 99.0f32, 1.0);
                    for &(sx, sy, sk) in &s {
                        for ox in [-16.0, 0.0, 16.0] {
                            for oy in [-16.0, 0.0, 16.0] {
                                let d = (x as f32 + 0.5 - sx - ox).hypot(y as f32 + 0.5 - sy - oy);
                                if d < a {
                                    b = a;
                                    a = d;
                                    k = sk;
                                } else if d < b {
                                    b = d;
                                }
                            }
                        }
                    }
                    let kk = if b - a < 1.2 { 0.55 } else { k * p.jit(0.12) };
                    p.shade(x, y, 0x8A8E93, kk);
                }
            }
        }
        Sand => {
            p.noise(0xDDCB8F, 0.16);
            p.specks(0xC4B074, 10);
        }
        Sandstone | SandstoneTop => {
            p.noise(0xD6C08A, 0.1);
            if t == Sandstone {
                for y in [4, 9, 13] {
                    for x in 0..16 {
                        p.shade(x, y, 0xC2A870, 0.95);
                    }
                }
            }
        }
        Gravel => {
            p.noise(0x8A837E, 0.5);
            p.specks(0xB3ACA6, 12);
        }
        Snow => {
            p.noise(0xEEF3F6, 0.07);
            p.specks(0xD6E2EA, 8);
        }
        Ice => {
            p.noise(0x9CC8EC, 0.08);
            p.line(3, 12, 9, 4, 0xE6F4FF, 1.0);
            p.line(8, 14, 13, 8, 0xE6F4FF, 1.0);
        }
        Bedrock => p.noise(0x505056, 0.75),
        Water => {
            for y in 0..16 {
                for x in 0..16 {
                    let k = p.jit(0.12) + if (x + y * 3) % 11 < 2 { 0.2 } else { 0.0 };
                    p.set(x, y, 0x3A78C8, k, 200);
                }
            }
        }
        Lava => {
            p.noise(0xD4511D, 0.3);
            for _ in 0..7 {
                let (x, y) = (p.r.below(14) as i32, p.r.below(14) as i32);
                p.dot(x, y, 0xFFC23A);
                p.dot(x + 1, y, 0xFFB02E);
                p.dot(x, y + 1, 0xFF9A2A);
            }
        }
        Clay => {
            p.noise(0xA4A9B6, 0.12);
            p.specks(0x8E93A0, 8);
        }
        LogOak => p.log(0x7A5434, None),
        LogBirch => p.log(0xE3DED2, Some(0x3A3632)),
        LogPine => p.log(0x4E3524, None),
        LogTop => {
            for y in 0..16 {
                for x in 0..16 {
                    let d = (x as f32 - 7.5).abs().max((y as f32 - 7.5).abs());
                    let c = if d > 6.6 { 0x6B4A2E } else if (d as i32) % 2 == 1 { 0xB88A55 } else { 0xC99D66 };
                    let k = p.jit(0.1);
                    p.shade(x, y, c, k);
                }
            }
        }
        LeavesOak => p.leaves(0x4C8E35, 0x2D5A20, 0x6DB04A),
        LeavesBirch => p.leaves(0x6FA83E, 0x48782A, 0x92C85A),
        LeavesPine => p.leaves(0x3A6B3A, 0x22442A, 0x4F8550),
        PlanksOak => p.planks(0xB98A55),
        PlanksBirch => p.planks(0xD8C79A),
        PlanksPine => p.planks(0x8A6440),
        Fence => {
            p.planks(0xB98A55);
            p.frame(0x7A5634);
        }
        OreCoal => p.ore(0x2A2A2E),
        OreCopper => p.ore(0xD7834A),
        OreIron => p.ore(0xD9B79A),
        OreGold => p.ore(0xF2C744),
        OreCrystal => p.ore(CRYSTAL),
        WorkbenchTop => {
            p.planks(0xB98A55);
            for i in 0..16 {
                p.dot(5, i, 0x7A5634);
                p.dot(10, i, 0x7A5634);
                p.dot(i, 5, 0x7A5634);
                p.dot(i, 10, 0x7A5634);
            }
            p.frame(0x5E3F20);
        }
        WorkbenchSide => {
            p.planks(0xB98A55);
            for x in 0..16 {
                p.dot(x, 0, 0x5E3F20);
                p.dot(x, 1, 0x8A6238);
            }
            for x in 2..8 {
                p.dot(x, 5, 0xA9AEB3);
                p.dot(x, 6, if x % 2 == 1 { 0x7D8287 } else { 0xA9AEB3 });
            }
            p.line(12, 4, 12, 12, 0x5A3A1E, 1.0);
            for x in 10..=14 {
                p.dot(x, 3, 0x9AA0A6);
                p.dot(x, 4, 0x7D8287);
            }
        }
        FurnaceSide => p.bricks(0x858A8F, 0x5E6267, 8, 16),
        FurnaceFront | FurnaceLit => {
            p.bricks(0x858A8F, 0x5E6267, 8, 16);
            for y in 8..14 {
                for x in 4..12 {
                    if y >= 12 && t == FurnaceLit {
                        let k = p.jit(0.3);
                        p.shade(x, y, 0xF08A2A, k);
                    } else if y >= 11 && t == FurnaceLit {
                        p.dot(x, y, 0xC0501E);
                    } else {
                        p.dot(x, y, 0x1E1E22);
                    }
                }
            }
        }
        ChestFront | ChestSide | ChestTop => {
            p.noise(0xA0703F, 0.14);
            p.frame(0x5E3F20);
            if t != ChestTop {
                for i in 0..16 {
                    p.dot(i, 6, 0x5E3F20);
                }
            }
            if t == ChestFront {
                for y in 5..9 {
                    p.dot(7, y, 0xE8B83A);
                    p.dot(8, y, 0xC9962A);
                }
            }
        }
        Glass => {
            p.clear();
            for y in 0..16 {
                for x in 0..16 {
                    let e = x == 0 || y == 0 || x == 15 || y == 15;
                    if e {
                        p.set(x, y, 0xC4E6F0, 1.0, 255);
                    }
                }
            }
            p.line(3, 6, 6, 3, 0xFFFFFF, 1.0);
            p.line(4, 9, 9, 4, 0xF4FCFF, 1.0);
        }
        Brick => p.bricks(0xA04C38, 0xCFC2AE, 4, 8),
        StoneBrick => p.bricks(0x858A8F, 0x5E6267, 8, 16),
        MossBrick => {
            p.bricks(0x858A8F, 0x5E6267, 8, 16);
            for _ in 0..34 {
                let (x, y) = (p.r.below(16) as i32, p.r.below(16) as i32);
                let c = if p.r.chance(0.5) { 0x5E8A3A } else { 0x4A7230 };
                p.dot(x, y, c);
            }
        }
        Basalt => p.log(0x45464D, None),
        Lamp => {
            p.noise(0xF4D06A, 0.14);
            for i in 0..16 {
                p.dot(i, i, 0xFFF0B8);
                p.dot(15 - i, i, 0xFFF0B8);
            }
            p.frame(0xB8862E);
        }
        Wool0 => p.wool(0xECEAE3),
        Wool1 => p.wool(0x9A9A9E),
        Wool2 => p.wool(0x8A6446),
        Wool3 => p.wool(0x3A3836),
        FarmDry => p.farmland(false),
        FarmWet => p.farmland(true),
        Torch => {
            p.clear();
            for y in 6..16 {
                p.dot(7, y, 0x8A5E34);
                p.dot(8, y, 0x6B4524);
            }
            p.dot(8, 2, 0xFFF2C0);
            p.dot(7, 3, 0xFFE08A);
            p.dot(8, 3, 0xFFC23A);
            p.dot(7, 4, 0xFFC23A);
            p.dot(8, 4, 0xFF9A2A);
            p.dot(7, 5, 0xFF8A2A);
            p.dot(8, 5, 0xE8642B);
        }
        Ladder => {
            p.clear();
            for y in 0..16 {
                p.dot(2, y, 0x8A5E34);
                p.dot(3, y, 0x6B4524);
                p.dot(12, y, 0x8A5E34);
                p.dot(13, y, 0x6B4524);
            }
            for y in [2, 6, 10, 14] {
                for x in 2..14 {
                    p.dot(x, y, 0xA0703F);
                }
            }
        }
        DoorLow | DoorHigh => {
            p.planks(0xA0703F);
            p.frame(0x5E3F20);
            if t == DoorHigh {
                for y in 3..8 {
                    for x in 3..13 {
                        p.set(x, y, 0xBFE3EE, 1.0, 255);
                    }
                }
            } else {
                p.dot(12, 4, 0xE8B83A);
                p.dot(12, 5, 0xC9962A);
            }
        }
        BedTop | BedFoot => {
            p.noise(0xB8423A, 0.1);
            if t == BedTop {
                for y in 1..7 {
                    for x in 2..14 {
                        p.dot(x, y, 0xF0EEE6);
                    }
                }
            }
        }
        BedSide => {
            p.planks(0xA0703F);
            for y in 0..8 {
                for x in 0..16 {
                    p.shade(x, y, 0xB8423A, 0.9);
                }
            }
        }
        TallGrass => p.cross_plant(0x5DA03A, None),
        Daisy => p.cross_plant(0x4E9A34, Some(0xFFFFFF)),
        Bluebell => p.cross_plant(0x4E9A34, Some(0x5A78E0)),
        Ember => p.cross_plant(0x4E9A34, Some(0xE8442E)),
        SapOak => p.sapling(0x4C8E35, 0x6B4524),
        SapBirch => p.sapling(0x6FA83E, 0xE3DED2),
        SapPine => p.sapling(0x3A6B3A, 0x4E3524),
        Wheat0 => p.wheat(0),
        Wheat1 => p.wheat(1),
        Wheat2 => p.wheat(2),
        Wheat3 => p.wheat(3),
        CactusTop => {
            p.noise(0x5E9E48, 0.15);
            p.frame(0x3E7A30);
        }
        CactusSide => {
            p.noise(0x5E9E48, 0.15);
            for y in (1..16).step_by(3) {
                p.dot(3, y, 0xE8E0B0);
                p.dot(11, y + 1, 0xE8E0B0);
            }
        }
        GoldBlock => {
            p.noise(0xF2C744, 0.12);
            p.frame(0xC9962A);
        }
        IronBlock => {
            p.noise(0xDDE1E5, 0.06);
            p.frame(0xA9AEB3);
        }
        CrystalBlock => {
            p.noise(CRYSTAL, 0.14);
            for i in 0..16 {
                p.dot(i, i, CRYSTAL_LIGHT);
            }
            p.frame(0x8A4FD8);
        }
        DeadBush => {
            p.clear();
            for (a, b, c, d) in [(8, 15, 4, 6), (8, 15, 12, 5), (8, 15, 8, 4), (6, 10, 3, 9), (10, 11, 13, 9)] {
                p.line(a, b, c, d, 0x8A6A3E, 1.0);
            }
        }
        Crack0 => p.crack(0),
        Crack1 => p.crack(1),
        Crack2 => p.crack(2),
        Crack3 => p.crack(3),
        Stick => {
            p.clear();
            p.line(3, 13, 12, 4, 0x8A5E34, 1.0);
            p.line(4, 13, 12, 5, 0x6B4524, 1.0);
        }
        Coal => {
            p.clear();
            p.blob(8.0, 9.0, 5.6, 4.6, 0x38383E, 0.4);
            for _ in 0..6 {
                let (x, y) = (5 + p.r.below(6) as i32, 6 + p.r.below(5) as i32);
                p.dot(x, y, 0x6A6A72);
            }
        }
        IngotCopper => p.ingot(0xD7834A),
        IngotIron => p.ingot(0xD8DCE0),
        IngotGold => p.ingot(0xF2C744),
        CrystalGem => p.gem(CRYSTAL, CRYSTAL_LIGHT),
        Shard => {
            p.clear();
            for (x, y) in [(5, 9), (9, 6), (10, 11), (6, 5)] {
                p.dot(x, y, CRYSTAL_LIGHT);
                p.dot(x + 1, y, CRYSTAL);
                p.dot(x, y + 1, CRYSTAL);
            }
        }
        Flint => {
            p.clear();
            p.blob(8.0, 8.5, 4.5, 5.0, 0x3E3E46, 0.3);
            p.dot(6, 6, 0x8A8A96);
        }
        Feather => {
            p.clear();
            p.line(4, 13, 12, 3, 0xD8D4CC, 1.0);
            for i in 0..7 {
                p.line(5 + i, 11 - i, 8 + i, 12 - i, 0xF4F2EC, 1.0);
            }
        }
        Leather => {
            p.clear();
            p.blob(8.0, 8.0, 6.0, 5.5, 0x9A6A3E, 0.2);
        }
        RawBird | CookedBird => {
            p.clear();
            let c = if t == RawBird { 0xF0A898 } else { 0xC07A3A };
            p.blob(9.0, 7.0, 5.0, 4.5, c, 0.15);
            p.line(5, 10, 2, 13, 0xF2EEE6, 1.0);
            p.dot(2, 14, 0xF2EEE6);
            p.dot(1, 13, 0xF2EEE6);
        }
        RawBeef | CookedBeef => {
            p.clear();
            let (c, f) = if t == RawBeef { (0xC8423A, 0xF2C8B8) } else { (0x8A4A26, 0xC8905A) };
            p.blob(8.0, 8.5, 6.5, 5.0, c, 0.15);
            p.line(4, 7, 11, 10, f, 1.0);
        }
        Apple => {
            p.clear();
            p.blob(8.0, 9.5, 5.2, 5.0, 0xD2382E, 0.15);
            p.dot(6, 7, 0xFF9A88);
            p.dot(6, 8, 0xF26C5C);
            p.line(8, 2, 8, 4, 0x5A3A1E, 1.0);
            p.dot(9, 3, 0x4E9A34);
            p.dot(10, 3, 0x4E9A34);
            p.dot(10, 2, 0x62B044);
        }
        Bread => {
            p.clear();
            p.blob(8.0, 9.0, 6.8, 3.8, 0xC98B43, 0.15);
            for (x, y) in [(5, 7), (6, 6), (8, 7), (9, 6), (11, 7), (12, 6)] {
                p.dot(x, y, 0x8A5A26);
            }
        }
        WheatItem => {
            p.clear();
            for x in [5, 7, 9, 11] {
                p.line(x, 14, x - 1, 4, 0xD9B44A, 1.0);
                p.dot(x - 2, 4, 0xE8C45A);
                p.dot(x, 5, 0xE8C45A);
            }
        }
        Seeds => {
            p.clear();
            for (x, y) in [(5, 8), (8, 6), (10, 9), (7, 11), (11, 12), (4, 12)] {
                p.dot(x, y, 0x8A9A3A);
                p.dot(x + 1, y, 0x6A7A2A);
            }
        }
        Moss => {
            p.clear();
            p.blob(8.0, 9.0, 6.0, 4.5, 0x5E8A3A, 0.5);
        }
        Glowdust => {
            p.clear();
            for _ in 0..16 {
                let (x, y) = (3 + p.r.below(10) as i32, 4 + p.r.below(9) as i32);
                let c = if p.r.chance(0.5) { 0xFFE27A } else { 0xF6B23E };
                p.dot(x, y, c);
            }
        }
        ClayBall => {
            p.clear();
            p.blob(8.0, 8.5, 5.0, 4.5, 0xA4A9B6, 0.15);
        }
        BrickItem => {
            p.clear();
            for y in 6..11 {
                for x in 3..13 {
                    p.shade(x, y, 0xA04C38, if y == 6 { 1.2 } else { 1.0 });
                }
            }
        }
        Arrow => {
            p.clear();
            p.line(3, 13, 12, 4, 0x8A5E34, 1.0);
            p.dot(12, 3, 0x9AA0A6);
            p.dot(13, 3, 0x9AA0A6);
            p.dot(12, 4, 0x9AA0A6);
            p.line(2, 12, 4, 14, 0xF4F2EC, 1.0);
            p.line(3, 11, 5, 13, 0xF4F2EC, 1.0);
        }
        Bow => {
            p.clear();
            let mut a = 0.0f32;
            while a <= 90.0 {
                let r = a.to_radians();
                p.shade((3.0 + 10.0 * r.cos()).round() as i32, (13.0 - 10.0 * r.sin()).round() as i32, 0x8A5E34, 1.1);
                p.shade((3.0 + 9.0 * r.cos()).round() as i32, (13.0 - 9.0 * r.sin()).round() as i32, 0x6B4524, 1.0);
                a += 4.0;
            }
            p.line(3, 3, 13, 13, 0xD8D4CC, 1.0);
        }
        Shears => {
            p.clear();
            p.line(4, 4, 11, 11, 0xD8DCE0, 1.0);
            p.line(11, 4, 4, 11, 0xD8DCE0, 1.0);
            p.blob(3.5, 12.5, 2.0, 2.0, 0x8A5E34, 0.1);
            p.blob(12.5, 12.5, 2.0, 2.0, 0x8A5E34, 0.1);
        }
        Bucket | WaterBucket | LavaBucket => {
            p.clear();
            for y in 6..14 {
                let inset = (y - 6) / 3;
                for x in (3 + inset)..(13 - inset) {
                    p.shade(x, y, 0xD8DCE0, if x < 6 { 0.8 } else { 1.0 });
                }
            }
            p.line(3, 6, 8, 2, 0x9AA0A6, 1.0);
            p.line(8, 2, 12, 6, 0x9AA0A6, 1.0);
            if t != Bucket {
                let c = if t == WaterBucket { 0x3A78C8 } else { 0xF08A2A };
                for x in 4..12 {
                    p.dot(x, 6, c);
                }
            }
        }
        DoorItem => {
            p.clear();
            for y in 1..15 {
                for x in 4..12 {
                    p.shade(x, y, 0xA0703F, if y < 7 && x > 5 && x < 10 { 1.35 } else { 1.0 });
                }
            }
            p.dot(10, 8, 0xE8B83A);
        }
        BedItem => {
            p.clear();
            for y in 7..12 {
                for x in 1..15 {
                    p.shade(x, y, if x < 5 { 0xF0EEE6 } else { 0xB8423A }, 1.0);
                }
            }
            for x in 1..15 {
                p.dot(x, 12, 0x6B4524);
            }
        }
        PickWood | PickStone | PickCopper | PickIron | PickCrystal => p.pick(tool(t as usize - PickWood as usize)),
        AxeWood | AxeStone | AxeCopper | AxeIron | AxeCrystal => p.axe(tool(t as usize - AxeWood as usize)),
        ShovelWood | ShovelStone | ShovelCopper | ShovelIron | ShovelCrystal => {
            p.shovel(tool(t as usize - ShovelWood as usize))
        }
        SwordWood | SwordStone | SwordCopper | SwordIron | SwordCrystal => p.sword(tool(t as usize - SwordWood as usize)),
        HoeWood | HoeStone | HoeCopper | HoeIron | HoeCrystal => p.hoe(tool(t as usize - HoeWood as usize)),
        HelmLeather | HelmIron | HelmCrystal => p.armor(ARMOR_MATS[t as usize - HelmLeather as usize].color(), 0),
        ChestLeather | ChestIron | ChestCrystal => p.armor(ARMOR_MATS[t as usize - ChestLeather as usize].color(), 1),
        LegsLeather | LegsIron | LegsCrystal => p.armor(ARMOR_MATS[t as usize - LegsLeather as usize].color(), 2),
        BootsLeather | BootsIron | BootsCrystal => p.armor(ARMOR_MATS[t as usize - BootsLeather as usize].color(), 3),
        Heart | HeartHalf | HeartEmpty => {
            let fill = if t == HeartEmpty { 0x2A2026 } else { 0xE8443A };
            p.pattern(&HEART, &[('X', fill), ('w', if t == HeartEmpty { 0x2A2026 } else { 0xFFB0A8 })]);
            if t == HeartHalf {
                for y in 0..16 {
                    for x in 7..16 {
                        if p.px[y * 16 + x][3] > 0 {
                            p.dot(x as i32, y as i32, 0x2A2026);
                        }
                    }
                }
            }
            outline(p, 0x140E10);
        }
        Food | FoodHalf | FoodEmpty => {
            let (fill, dark) = if t == FoodEmpty { (0x2A2026, 0x2A2026) } else { (0xD99A4A, 0x8A5A26) };
            p.pattern(&FOOD, &[('X', fill), ('w', if t == FoodEmpty { 0x2A2026 } else { 0xF4C88A }), ('d', dark)]);
            if t == FoodHalf {
                for y in 0..16 {
                    for x in 7..16 {
                        if p.px[y * 16 + x][3] > 0 {
                            p.dot(x as i32, y as i32, 0x2A2026);
                        }
                    }
                }
            }
            outline(p, 0x140E10);
        }
        Bubble => {
            p.clear();
            p.blob(8.0, 8.0, 5.5, 5.5, 0x8FD0F4, 0.1);
            p.dot(6, 6, 0xFFFFFF);
            outline(p, 0x1A3A5A);
        }
        Armor => {
            p.armor(0xC8CCD2, 1);
            outline(p, 0x14161A);
        }
        Sun => {
            p.noise(0xFFF2B8, 0.06);
            p.frame(0xFFE27A);
        }
        Moon => {
            p.noise(0xE6E8F0, 0.08);
            for (x, y) in [(4, 5), (5, 5), (10, 9), (9, 10), (6, 11)] {
                p.dot(x, y, 0xB8BCC8);
            }
        }
    }
}

/// Darkens transparent pixels next to opaque ones: a one-pixel outline.
fn outline(p: &mut P, c: u32) {
    let src = *p.px;
    for y in 0..16i32 {
        for x in 0..16i32 {
            if src[(y * 16 + x) as usize][3] != 0 {
                continue;
            }
            let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                (0..16).contains(&nx) && (0..16).contains(&ny) && src[(ny * 16 + nx) as usize][3] != 0
            });
            if near {
                p.dot(x, y, c);
            }
        }
    }
}

/// The pixels of one tile.
pub fn tile_pixels(t: Tile) -> [[u8; 4]; TILE * TILE] {
    let mut px = [[0u8; 4]; TILE * TILE];
    let mut p = P { px: &mut px, r: Rng::new(hash(0x61727400, t as u64)) };
    // Opaque tiles start from a full base; painters that clear start transparent.
    paint(t, &mut p);
    px
}

/// The whole atlas: `ATLAS`×`ATLAS` RGBA, tile `i` at column `i % 16`, row `i / 16`.
pub fn atlas() -> Vec<u8> {
    assert!(Tile::ALL.len() <= ATLAS_TILES * ATLAS_TILES);
    let mut out = vec![0u8; ATLAS * ATLAS * 4];
    for &t in Tile::ALL {
        let px = tile_pixels(t);
        let (tx, ty) = ((t as usize % ATLAS_TILES) * TILE, (t as usize / ATLAS_TILES) * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                let o = ((ty + y) * ATLAS + tx + x) * 4;
                out[o..o + 4].copy_from_slice(&px[y * TILE + x]);
            }
        }
    }
    out
}

/// Draws an isometric cube of `size`×`size` pixels with the given faces into
/// `out` (RGBA, row length `stride` pixels) at (`ox`, `oy`).
pub fn cube_icon(out: &mut [u8], stride: usize, ox: usize, oy: usize, size: usize, top: Tile, left: Tile, right: Tile) {
    let tops = tile_pixels(top);
    let lefts = tile_pixels(left);
    let rights = tile_pixels(right);
    let s = size as f32;
    // Corners: top face is a rhombus from (s/2, 0) .. ; side faces below.
    let w2 = s / 2.0;
    let q = s / 4.0;
    for py in 0..size {
        for px in 0..size {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            // Top face: point = (w2, 0) + u*(w2, q) + v*(-w2, q), u,v in 0..1.
            let (dx, dy) = (x - w2, y);
            let u = (dx / w2 + dy / q) * 0.5;
            let v = (dy / q - dx / w2) * 0.5;
            let mut color: Option<([u8; 4], f32)> = None;
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                color = Some((tops[((v * 16.0) as usize).min(15) * 16 + ((u * 16.0) as usize).min(15)], 1.0));
            } else if x >= w2 {
                // Right face: (w2, 2q) + u*(w2, -q) + t*(0, 2q).
                let u = (x - w2) / w2;
                let t = (y - (2.0 * q - u * q)) / (2.0 * q);
                if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&t) {
                    color = Some((rights[((t * 16.0) as usize).min(15) * 16 + ((u * 16.0) as usize).min(15)], 0.62));
                }
            } else {
                // Left face: (0, q) + u*(w2, q) + t*(0, 2q).
                let u = x / w2;
                let t = (y - (q + u * q)) / (2.0 * q);
                if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&t) {
                    color = Some((lefts[((t * 16.0) as usize).min(15) * 16 + ((u * 16.0) as usize).min(15)], 0.8));
                }
            }
            if let Some((c, k)) = color {
                if c[3] == 0 {
                    continue;
                }
                let o = ((oy + py) * stride + ox + px) * 4;
                out[o] = (c[0] as f32 * k) as u8;
                out[o + 1] = (c[1] as f32 * k) as u8;
                out[o + 2] = (c[2] as f32 * k) as u8;
                out[o + 3] = 255;
            }
        }
    }
}

/// Draws a 16×16 tile scaled up into `out`.
pub fn sprite_icon(out: &mut [u8], stride: usize, ox: usize, oy: usize, size: usize, t: Tile) {
    let px = tile_pixels(t);
    for py in 0..size {
        for qx in 0..size {
            let c = px[(py * 16 / size) * 16 + qx * 16 / size];
            if c[3] == 0 {
                continue;
            }
            let o = ((oy + py) * stride + ox + qx) * 4;
            out[o..o + 4].copy_from_slice(&c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tile_fits_the_atlas_and_paints_something() {
        assert!(Tile::ALL.len() <= 256);
        for &t in Tile::ALL {
            let px = tile_pixels(t);
            assert!(px.iter().any(|p| p[3] > 0), "{t:?} is empty");
        }
    }

    #[test]
    fn painting_is_deterministic() {
        assert_eq!(tile_pixels(Tile::Cobble), tile_pixels(Tile::Cobble));
    }
}
