//! Creatures, dropped items, arrows, fireballs and particles.
//!
//! Every creature is built from boxes that turn as whole pieces (legs swing,
//! heads bob): no skinning. Hostile ones never break blocks.

use crate::art::Tile;
use crate::content::{self, b, it};
use crate::inv::Stack;
use crate::math::{angle_diff, v3, Rng, M4, V3};
use crate::player::Body;
use crate::render::BoxDraw;
use crate::text::{t, Text};
use crate::world::World;
use std::collections::{BinaryHeap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Puffbird = 0,
    Hornox = 1,
    Fluffle = 2,
    Mossling = 3,
    Shardmite = 4,
    Wisp = 5,
    // These numbers are stored in world columns. Append new kinds at the end.
    Cat = 6,
    Dog = 7,
    Pony = 8,
}

impl Kind {
    pub fn from(n: u8) -> Option<Kind> {
        use Kind::*;
        [Puffbird, Hornox, Fluffle, Mossling, Shardmite, Wisp, Cat, Dog, Pony].get(n as usize).copied()
    }
    pub fn likes_wheat(self) -> bool {
        matches!(self, Kind::Puffbird | Kind::Hornox | Kind::Fluffle)
    }
    pub fn hostile(self) -> bool {
        matches!(self, Kind::Mossling | Kind::Shardmite | Kind::Wisp)
    }
    pub fn def(self) -> &'static KindDef {
        &KINDS[self as usize]
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Anim {
    Still,
    LegA,
    LegB,
    Head,
    Bob,
    ArmA,
    ArmB,
}

pub struct Part {
    /// Box center relative to the feet, facing −z, in blocks.
    pub at: (f32, f32, f32),
    pub size: (f32, f32, f32),
    pub color: u32,
    pub anim: Anim,
    pub glow: bool,
}

const fn p(at: (f32, f32, f32), size: (f32, f32, f32), color: u32, anim: Anim) -> Part {
    Part { at, size, color, anim, glow: false }
}
const fn g(at: (f32, f32, f32), size: (f32, f32, f32), color: u32, anim: Anim) -> Part {
    Part { at, size, color, anim, glow: true }
}

pub struct KindDef {
    pub name: Text,
    pub health: f32,
    pub speed: f32,
    pub half: f32,
    pub height: f32,
    pub damage: f32,
    pub parts: &'static [Part],
}

use Anim::*;

pub static KINDS: [KindDef; 9] = [
    KindDef {
        name: t("团子鸟", "Puffbird"),
        health: 4.0,
        speed: 1.6,
        half: 0.3,
        height: 0.7,
        damage: 0.0,
        parts: &[
            p((0.0, 0.42, 0.0), (0.66, 0.6, 0.66), 0xF4D46A, Bob),
            p((0.0, 0.76, 0.0), (0.4, 0.1, 0.4), 0xF7DE86, Bob),
            p((0.0, 0.48, -0.36), (0.16, 0.1, 0.16), 0xE8823A, Bob),
            p((-0.15, 0.56, -0.34), (0.08, 0.08, 0.02), 0x1B1B1F, Bob),
            p((0.15, 0.56, -0.34), (0.08, 0.08, 0.02), 0x1B1B1F, Bob),
            p((-0.34, 0.42, 0.04), (0.04, 0.28, 0.4), 0xE6BE52, ArmA),
            p((0.34, 0.42, 0.04), (0.04, 0.28, 0.4), 0xE6BE52, ArmB),
            p((-0.12, 0.06, 0.0), (0.08, 0.12, 0.08), 0xE8823A, LegA),
            p((0.12, 0.06, 0.0), (0.08, 0.12, 0.08), 0xE8823A, LegB),
            p((0.0, 0.8, 0.06), (0.08, 0.14, 0.08), 0xE9B844, Bob),
        ],
    },
    KindDef {
        name: t("角牛", "Hornox"),
        health: 10.0,
        speed: 1.3,
        half: 0.45,
        height: 1.4,
        damage: 0.0,
        parts: &[
            p((0.0, 0.78, 0.1), (0.82, 0.62, 1.3), 0x6B4A2E, Still),
            p((0.0, 0.5, 0.1), (0.88, 0.14, 1.34), 0x5A3D25, Still),
            p((0.0, 1.12, 0.2), (0.5, 0.08, 0.9), 0x7E5A3A, Still),
            p((0.0, 0.92, -0.72), (0.5, 0.44, 0.42), 0x4E3520, Head),
            p((-0.12, 1.0, -0.94), (0.08, 0.08, 0.02), 0x121212, Head),
            p((0.12, 1.0, -0.94), (0.08, 0.08, 0.02), 0x121212, Head),
            p((-0.33, 1.18, -0.7), (0.18, 0.1, 0.1), 0xE9DFC8, Head),
            p((0.33, 1.18, -0.7), (0.18, 0.1, 0.1), 0xE9DFC8, Head),
            p((-0.41, 1.3, -0.7), (0.08, 0.18, 0.08), 0xE9DFC8, Head),
            p((0.41, 1.3, -0.7), (0.08, 0.18, 0.08), 0xE9DFC8, Head),
            p((-0.24, 0.24, -0.38), (0.2, 0.48, 0.2), 0x4A3220, LegA),
            p((0.24, 0.24, -0.38), (0.2, 0.48, 0.2), 0x4A3220, LegB),
            p((-0.24, 0.24, 0.56), (0.2, 0.48, 0.2), 0x4A3220, LegB),
            p((0.24, 0.24, 0.56), (0.2, 0.48, 0.2), 0x4A3220, LegA),
        ],
    },
    KindDef {
        name: t("毛团", "Fluffle"),
        health: 8.0,
        speed: 1.2,
        half: 0.42,
        height: 1.0,
        damage: 0.0,
        parts: &[
            p((0.0, 0.58, 0.0), (0.92, 0.8, 0.92), 0xEDEBE4, Bob),
            p((0.0, 0.6, -0.47), (0.46, 0.4, 0.04), 0x3A3530, Bob),
            p((-0.1, 0.66, -0.495), (0.08, 0.08, 0.02), 0xF2F0EA, Bob),
            p((0.1, 0.66, -0.495), (0.08, 0.08, 0.02), 0xF2F0EA, Bob),
            p((-0.3, 1.04, -0.2), (0.12, 0.16, 0.1), 0xD9D5CB, Bob),
            p((0.3, 1.04, -0.2), (0.12, 0.16, 0.1), 0xD9D5CB, Bob),
            p((-0.25, 0.09, -0.25), (0.18, 0.18, 0.18), 0x3A3530, LegA),
            p((0.25, 0.09, -0.25), (0.18, 0.18, 0.18), 0x3A3530, LegB),
            p((-0.25, 0.09, 0.25), (0.18, 0.18, 0.18), 0x3A3530, LegB),
            p((0.25, 0.09, 0.25), (0.18, 0.18, 0.18), 0x3A3530, LegA),
        ],
    },
    KindDef {
        name: t("苔行者", "Mossling"),
        health: 20.0,
        speed: 2.4,
        half: 0.3,
        height: 1.8,
        damage: 3.0,
        parts: &[
            p((-0.12, 0.36, 0.0), (0.22, 0.72, 0.22), 0x2F4A26, LegA),
            p((0.12, 0.36, 0.0), (0.22, 0.72, 0.22), 0x2F4A26, LegB),
            p((0.0, 1.04, 0.0), (0.56, 0.66, 0.34), 0x4C7A3A, Still),
            p((0.0, 1.56, 0.0), (0.5, 0.42, 0.46), 0x3F6A30, Head),
            g((-0.12, 1.6, -0.235), (0.1, 0.08, 0.02), 0xD7F36B, Head),
            g((0.12, 1.6, -0.235), (0.1, 0.08, 0.02), 0xD7F36B, Head),
            p((-0.36, 1.22, -0.28), (0.16, 0.16, 0.62), 0x4C7A3A, ArmA),
            p((0.36, 1.22, -0.28), (0.16, 0.16, 0.62), 0x4C7A3A, ArmB),
            p((-0.1, 1.82, 0.0), (0.2, 0.12, 0.2), 0x6FA34A, Head),
            p((0.14, 1.84, 0.08), (0.16, 0.16, 0.16), 0x6FA34A, Head),
        ],
    },
    KindDef {
        name: t("晶刺虫", "Shardmite"),
        health: 8.0,
        speed: 3.6,
        half: 0.4,
        height: 0.55,
        damage: 2.0,
        parts: &[
            p((0.0, 0.26, 0.05), (0.7, 0.28, 0.95), 0x3F3550, Still),
            p((0.0, 0.24, -0.5), (0.45, 0.22, 0.22), 0x352C45, Head),
            g((-0.11, 0.3, -0.615), (0.08, 0.06, 0.02), 0xFF5A4A, Head),
            g((0.11, 0.3, -0.615), (0.08, 0.06, 0.02), 0xFF5A4A, Head),
            g((-0.15, 0.56, 0.05), (0.12, 0.38, 0.12), 0xB57BFF, Still),
            g((0.12, 0.6, -0.18), (0.12, 0.48, 0.12), 0xB57BFF, Still),
            g((0.02, 0.52, 0.34), (0.1, 0.3, 0.1), 0xD8B4FF, Still),
            p((-0.4, 0.07, -0.2), (0.12, 0.14, 0.08), 0x2A2238, LegA),
            p((0.4, 0.07, -0.2), (0.12, 0.14, 0.08), 0x2A2238, LegB),
            p((-0.4, 0.07, 0.25), (0.12, 0.14, 0.08), 0x2A2238, LegB),
            p((0.4, 0.07, 0.25), (0.12, 0.14, 0.08), 0x2A2238, LegA),
        ],
    },
    KindDef {
        name: t("灯笼灵", "Lanternwisp"),
        health: 12.0,
        speed: 2.6,
        half: 0.3,
        height: 0.9,
        damage: 3.0,
        parts: &[
            g((0.0, 0.12, 0.0), (0.12, 0.24, 0.12), 0xF6D06E, Bob),
            p((0.0, 0.3, 0.0), (0.55, 0.12, 0.55), 0x3B2C24, Bob),
            g((0.0, 0.6, 0.0), (0.5, 0.5, 0.5), 0xF6B23E, Bob),
            p((-0.11, 0.66, -0.255), (0.1, 0.1, 0.02), 0x3B2C24, Bob),
            p((0.11, 0.66, -0.255), (0.1, 0.1, 0.02), 0x3B2C24, Bob),
            p((0.0, 0.9, 0.0), (0.6, 0.12, 0.6), 0x3B2C24, Bob),
            p((0.0, 1.0, 0.0), (0.2, 0.12, 0.2), 0x3B2C24, Bob),
        ],
    },
    KindDef {
        name: t("小猫", "Cat"),
        health: 6.0,
        speed: 1.65,
        half: 0.26,
        height: 0.73,
        damage: 0.0,
        parts: &[
            // Ginger tabby with a cream bib, striped back and upturned tail.
            p((0.0, 0.32, 0.04), (0.34, 0.3, 0.65), 0xED953E, Still),
            p((0.0, 0.31, -0.25), (0.3, 0.29, 0.16), 0xFFF1D5, Still),
            p((0.0, 0.41, 0.03), (0.35, 0.14, 0.065), 0xAE5025, Still),
            p((0.0, 0.41, 0.2), (0.35, 0.14, 0.065), 0xAE5025, Still),
            p((0.0, 0.51, -0.32), (0.45, 0.35, 0.34), 0xF5A44D, Head),
            p((-0.155, 0.735, -0.31), (0.125, 0.16, 0.13), 0xB2592A, Head),
            p((0.155, 0.735, -0.31), (0.125, 0.16, 0.13), 0xB2592A, Head),
            p((-0.122, 0.52, -0.497), (0.066, 0.09, 0.025), 0x22322F, Head),
            p((0.122, 0.52, -0.497), (0.066, 0.09, 0.025), 0x22322F, Head),
            p((0.0, 0.423, -0.5), (0.224, 0.116, 0.08), 0xFFF1D5, Head),
            p((0.0, 0.465, -0.548), (0.06, 0.04, 0.024), 0xA94F46, Head),
            p((-0.11, 0.11, -0.19), (0.105, 0.22, 0.11), 0xFFF1D5, LegA),
            p((0.11, 0.11, -0.19), (0.105, 0.22, 0.11), 0xFFF1D5, LegB),
            p((-0.11, 0.11, 0.27), (0.105, 0.22, 0.11), 0xD47732, LegB),
            p((0.11, 0.11, 0.27), (0.105, 0.22, 0.11), 0xD47732, LegA),
            p((0.0, 0.52, 0.39), (0.09, 0.4, 0.1), 0xD47732, Bob),
            p((0.0, 0.73, 0.44), (0.09, 0.1, 0.2), 0xFFF1D5, Bob),
        ],
    },
    KindDef {
        name: t("小狗", "Dog"),
        health: 8.0,
        speed: 1.95,
        half: 0.31,
        height: 0.87,
        damage: 0.0,
        parts: &[
            p((0.0, 0.45, 0.06), (0.43, 0.42, 0.77), 0xFFF0CC, Still),
            p((0.0, 0.54, 0.14), (0.45, 0.27, 0.49), 0x52352C, Still),
            p((0.0, 0.66, -0.375), (0.48, 0.45, 0.39), 0xBD6B37, Head),
            p((-0.26, 0.65, -0.31), (0.115, 0.39, 0.26), 0x4B2C26, Head),
            p((0.26, 0.65, -0.31), (0.115, 0.39, 0.26), 0x4B2C26, Head),
            p((0.0, 0.74, -0.573), (0.097, 0.28, 0.022), 0xFFF0CC, Head),
            p((-0.13, 0.689, -0.58), (0.067, 0.08, 0.028), 0x271D26, Head),
            p((0.13, 0.689, -0.58), (0.067, 0.08, 0.028), 0x271D26, Head),
            p((0.0, 0.545, -0.6), (0.315, 0.19, 0.215), 0xFFF0CC, Head),
            p((0.0, 0.607, -0.713), (0.13, 0.083, 0.06), 0x30212B, Head),
            p((0.0, 0.44, -0.68), (0.09, 0.095, 0.055), 0xF08077, Head),
            p((-0.136, 0.148, -0.21), (0.14, 0.296, 0.15), 0xF1DBB5, LegA),
            p((0.136, 0.148, -0.21), (0.14, 0.296, 0.15), 0xF1DBB5, LegB),
            p((-0.136, 0.148, 0.32), (0.14, 0.296, 0.15), 0xF1DBB5, LegB),
            p((0.136, 0.148, 0.32), (0.14, 0.296, 0.15), 0xF1DBB5, LegA),
            p((0.0, 0.62, 0.49), (0.12, 0.28, 0.14), 0xB56230, Bob),
            p((0.0, 0.77, 0.55), (0.13, 0.13, 0.2), 0xFFF0CC, Bob),
        ],
    },
    KindDef {
        name: t("小马", "Pony"),
        health: 16.0,
        speed: 1.8,
        half: 0.47,
        height: 1.65,
        damage: 0.0,
        parts: &[
            // Chestnut coat, dark mane, cream blaze and a two-tone saddle blanket.
            p((0.0, 0.925, 0.04), (0.75, 0.57, 1.31), 0xAA5935, Still),
            p((0.0, 1.1, 0.03), (0.78, 0.26, 0.67), 0x146D72, Still),
            p((0.0, 0.975, 0.03), (0.79, 0.046, 0.68), 0xFFD075, Still),
            p((0.0, 1.25, -0.49), (0.44, 0.68, 0.42), 0xB9663D, Still),
            p((0.0, 1.45, -0.32), (0.25, 0.52, 0.18), 0x482835, Still),
            p((0.0, 1.54, -0.69), (0.49, 0.44, 0.54), 0xBD693E, Head),
            p((0.0, 1.76, -0.59), (0.23, 0.09, 0.58), 0x482835, Head),
            p((-0.17, 1.84, -0.54), (0.096, 0.2, 0.115), 0x8A462D, Head),
            p((0.17, 1.84, -0.54), (0.096, 0.2, 0.115), 0x8A462D, Head),
            p((-0.242, 1.56, -0.8), (0.039, 0.091, 0.085), 0x271D26, Head),
            p((0.242, 1.56, -0.8), (0.039, 0.091, 0.085), 0x271D26, Head),
            p((0.0, 1.56, -0.958), (0.13, 0.39, 0.04), 0xFFF0D3, Head),
            p((0.0, 1.32, -0.946), (0.45, 0.235, 0.41), 0xE4AF84, Head),
            p((-0.13, 1.32, -1.155), (0.064, 0.056, 0.022), 0x492A24, Head),
            p((0.13, 1.32, -1.155), (0.064, 0.056, 0.022), 0x492A24, Head),
            p((-0.23, 0.34, -0.38), (0.18, 0.68, 0.2), 0x733920, LegA),
            p((0.23, 0.34, -0.38), (0.18, 0.68, 0.2), 0x733920, LegB),
            p((-0.23, 0.34, 0.48), (0.18, 0.68, 0.2), 0x733920, LegB),
            p((0.23, 0.34, 0.48), (0.18, 0.68, 0.2), 0x733920, LegA),
            p((0.0, 0.82, 0.735), (0.22, 0.75, 0.22), 0x482835, Bob),
        ],
    },
];

const WOOL_COLORS: [u32; 4] = [0xEDEBE4, 0x9A9A9E, 0x8A6446, 0x3A3836];
const WOOL_BLOCKS: [u8; 4] = [b::WOOL, b::WOOL_GREY, b::WOOL_BROWN, b::WOOL_BLACK];

#[derive(Clone, Debug)]
pub struct Mob {
    pub id: u32,
    pub kind: Kind,
    pub body: Body,
    pub yaw: f32,
    pub health: f32,
    /// Red flash after a hit.
    pub hurt: f32,
    pub attack_cd: f32,
    pub walk: f32,
    pub target: Option<V3>,
    pub think: f32,
    pub flee: f32,
    pub love: f32,
    /// Negative while young; grows up at 0.
    pub age: f32,
    /// Wool color (low 2 bits), sheared (bit 2).
    pub flags: u8,
    pub sun: f32,
    pub path: Vec<(i32, i32, i32)>,
    pub repath: f32,
    pub fire_cd: f32,
}

impl Mob {
    pub fn new(id: u32, kind: Kind, pos: V3, rng: &mut Rng) -> Mob {
        let d = kind.def();
        Mob {
            id,
            kind,
            body: Body::new(pos, d.half, d.height),
            yaw: rng.f() * std::f32::consts::TAU,
            health: d.health,
            hurt: 0.0,
            attack_cd: 1.0,
            walk: 0.0,
            target: None,
            think: rng.f() * 3.0,
            flee: 0.0,
            love: 0.0,
            age: 0.0,
            flags: rng.below(4) as u8,
            sun: 0.0,
            path: Vec::new(),
            repath: 0.0,
            fire_cd: 2.0 + rng.f() * 2.0,
        }
    }

    pub fn scale(&self) -> f32 {
        if self.age < 0.0 {
            0.55
        } else {
            1.0
        }
    }

    pub fn aabb(&self) -> (V3, V3) {
        let s = self.scale();
        let h = self.body.half * s;
        (self.body.pos - v3(h, 0.0, h), self.body.pos + v3(h, self.body.height * s, h))
    }

    pub fn center(&self) -> V3 {
        self.body.pos + v3(0.0, self.body.height * self.scale() * 0.5, 0.0)
    }

    /// What it drops when it dies.
    pub fn drops(&self, rng: &mut Rng) -> Vec<Stack> {
        let mut out = Vec::new();
        let mut add = |id: u16, lo: u32, hi: u32, rng: &mut Rng| {
            let n = lo + rng.below(hi - lo + 1);
            if n > 0 {
                out.push(Stack::of(id, n as u8));
            }
        };
        if self.age < 0.0 {
            return out;
        }
        match self.kind {
            Kind::Puffbird => {
                add(it::FEATHER, 1, 2, rng);
                add(it::RAW_BIRD, 1, 1, rng);
            }
            Kind::Hornox => {
                add(it::LEATHER, 0, 2, rng);
                add(it::RAW_BEEF, 1, 3, rng);
            }
            Kind::Fluffle => {
                if self.flags & 4 == 0 {
                    add(WOOL_BLOCKS[(self.flags & 3) as usize] as u16, 1, 1, rng);
                }
            }
            Kind::Mossling => add(it::MOSS, 1, 2, rng),
            Kind::Shardmite => add(it::SHARD, 0, 2, rng),
            Kind::Wisp => add(it::GLOWDUST, 1, 2, rng),
            Kind::Cat | Kind::Dog | Kind::Pony => {}
        }
        out
    }

    pub fn shear(&mut self, rng: &mut Rng) -> Option<Stack> {
        if self.kind != Kind::Fluffle || self.flags & 4 != 0 || self.age < 0.0 {
            return None;
        }
        self.flags |= 4;
        Some(Stack::of(WOOL_BLOCKS[(self.flags & 3) as usize] as u16, 1 + rng.below(3) as u8))
    }

    /// Draws the creature's boxes.
    pub fn draw(&self, light: (f32, f32), out: &mut Vec<BoxDraw>) {
        let d = self.kind.def();
        let s = self.scale();
        let base = M4::translate(self.body.pos).mul(&M4::rot_y(-self.yaw)).mul(&M4::scale(v3(s, s, s)));
        let swing = (self.walk * 7.0).sin() * 0.6 * (self.body.vel.x.hypot(self.body.vel.z) / d.speed).min(1.0);
        let bob = (self.walk * 3.0).sin() * 0.03 + if self.kind == Kind::Wisp { (self.walk * 0.7).sin() * 0.08 } else { 0.0 };
        let flash = self.hurt > 0.0;
        for part in d.parts {
            let mut color = if self.kind == Kind::Fluffle && part.color == 0xEDEBE4 {
                if self.flags & 4 != 0 {
                    0xC9B8A8
                } else {
                    WOOL_COLORS[(self.flags & 3) as usize]
                }
            } else {
                part.color
            };
            if flash {
                color = 0xFF5040;
            }
            let at = v3(part.at.0, part.at.1, part.at.2);
            let size = v3(part.size.0, part.size.1, part.size.2);
            let m = match part.anim {
                LegA | LegB | ArmA | ArmB => {
                    let a = if matches!(part.anim, LegA | ArmA) { swing } else { -swing };
                    let a = if matches!(part.anim, ArmA | ArmB) && self.kind == Kind::Mossling { a * 0.3 } else { a };
                    let pivot = v3(at.x, at.y + size.y * 0.5, at.z);
                    M4::translate(pivot).mul(&M4::rot_x(a)).mul(&M4::translate(at - pivot)).mul(&M4::scale(size))
                }
                Head => M4::translate(at + v3(0.0, bob, 0.0)).mul(&M4::scale(size)),
                Bob => M4::translate(at + v3(0.0, bob, 0.0)).mul(&M4::scale(size)),
                Still => M4::translate(at).mul(&M4::scale(size)),
            };
            let li = if part.glow { (1.0, 1.0) } else { light };
            out.push(BoxDraw { model: base.mul(&m), color: rgba(color, 1.0), light: li, tile: None });
        }
    }
}

pub fn rgba(c: u32, a: f32) -> [f32; 4] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, a]
}

#[derive(Clone, Debug)]
pub struct ItemEnt {
    pub stack: Stack,
    pub body: Body,
    pub age: f32,
    pub spin: f32,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub pos: V3,
    pub vel: V3,
    pub age: f32,
    /// Arrows from the player; otherwise a wisp's fireball.
    pub arrow: bool,
    pub damage: f32,
    pub stuck: bool,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: V3,
    pub vel: V3,
    pub life: f32,
    pub color: u32,
    pub size: f32,
    pub tile: Option<u8>,
}

/// Something that happened, for sounds, the journal and damage.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A creature or fireball hits the player (the game applies it).
    Attack { damage: f32, from: V3, burn: f32 },
    /// The player took damage (for sound and the red flash).
    HurtPlayer { damage: f32, from: V3, burn: f32 },
    Broke(u8),
    Placed(u8),
    Door,
    ToolBroke,
    Eat,
    Shoot,
    MobHurt(Kind, V3),
    MobDied(Kind, V3, bool),
    MobSound(Kind, V3),
    Pickup(Stack),
    BabyBorn,
    ShotWisp,
    Fireball(V3),
}

pub struct Entities {
    pub mobs: Vec<Mob>,
    pub items: Vec<ItemEnt>,
    pub shots: Vec<Shot>,
    pub particles: Vec<Particle>,
    pub next_id: u32,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities { mobs: Vec::new(), items: Vec::new(), shots: Vec::new(), particles: Vec::new(), next_id: 1 }
    }
}

pub struct Ctx<'a> {
    pub world: &'a World,
    pub player: V3,
    pub player_alive: bool,
    pub player_holds_wheat: bool,
    /// 0 at night … 1 at noon.
    pub daylight: f32,
    pub difficulty: u8,
}

impl Entities {
    pub fn spawn(&mut self, kind: Kind, pos: V3, rng: &mut Rng) -> &mut Mob {
        let id = self.next_id;
        self.next_id += 1;
        self.mobs.push(Mob::new(id, kind, pos, rng));
        self.mobs.last_mut().unwrap()
    }

    pub fn drop_item(&mut self, stack: Stack, pos: V3, vel: V3) {
        if stack.is_empty() {
            return;
        }
        let mut body = Body::new(pos, 0.12, 0.25);
        body.vel = vel;
        self.items.push(ItemEnt { stack, body, age: 0.0, spin: (pos.x * 7.0 + pos.z * 3.0) % 6.28 });
    }

    pub fn burst(&mut self, at: V3, tile: Option<u8>, color: u32, n: usize, rng: &mut Rng) {
        if self.particles.len() > 80 {
            return;
        }
        for _ in 0..n {
            self.particles.push(Particle {
                pos: at + v3(rng.range(-0.3, 0.3), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)),
                vel: v3(rng.range(-2.0, 2.0), rng.range(1.0, 4.0), rng.range(-2.0, 2.0)),
                life: rng.range(0.4, 0.9),
                color,
                size: rng.range(0.08, 0.16),
                tile,
            });
        }
    }

    /// One frame of movement and behavior.
    pub fn update(&mut self, cx: &Ctx, dt: f32, rng: &mut Rng, events: &mut Vec<Event>) {
        let world = cx.world;
        // Items: fall, merge, get picked up (the game picks up; here they move).
        for item in &mut self.items {
            item.age += dt;
            item.spin += dt * 1.6;
            if !world.loaded(item.body.pos.x.floor() as i32, item.body.pos.z.floor() as i32) {
                continue;
            }
            item.body.vel.y -= 18.0 * dt;
            item.body.vel.x *= 1.0 - (4.0 * dt).min(1.0) * if item.body.on_ground { 1.0 } else { 0.2 };
            item.body.vel.z *= 1.0 - (4.0 * dt).min(1.0) * if item.body.on_ground { 1.0 } else { 0.2 };
            if item.body.in_water {
                item.body.vel.y = item.body.vel.y.max(0.6);
            }
            item.body.step(world, dt, false);
            if item.body.stuck(world) {
                item.body.pos.y += 4.0 * dt;
            }
        }
        self.items.retain(|i| i.age < 300.0 && i.body.pos.y > -10.0);
        // Merge items lying close together.
        if self.items.len() > 1 {
            let mut i = 0;
            while i < self.items.len() {
                let mut j = i + 1;
                while j < self.items.len() {
                    let (a, b2) = (&self.items[i], &self.items[j]);
                    if a.stack.joins(&b2.stack)
                        && (a.body.pos - b2.body.pos).len() < 0.8
                        && a.stack.n as u16 + b2.stack.n as u16 <= a.stack.max() as u16
                    {
                        let n = self.items[j].stack.n;
                        self.items[i].stack.n += n;
                        self.items.swap_remove(j);
                    } else {
                        j += 1;
                    }
                }
                i += 1;
            }
        }
        // Particles.
        for p in &mut self.particles {
            p.vel.y -= 14.0 * dt;
            p.pos = p.pos + p.vel * dt;
            p.life -= dt;
            let (x, y, z) = p.pos.floor_i();
            if world.solid(x, y, z) {
                p.vel = V3::ZERO;
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        // Shots.
        let mut hits: Vec<(usize, f32, V3)> = Vec::new();
        for s in self.shots.iter_mut() {
            s.age += dt;
            if s.stuck {
                continue;
            }
            if s.arrow {
                s.vel.y -= 16.0 * dt;
            }
            // In steps of at most a quarter block, so a fast arrow in a slow
            // frame cannot pass through a wall or a creature.
            let n = ((s.vel.len() * dt / 0.25).ceil() as usize).clamp(1, 64);
            let step = s.vel * (dt / n as f32);
            'path: for _ in 0..n {
                let next = s.pos + step;
                let (x, y, z) = next.floor_i();
                if world.solid(x, y, z) {
                    if s.arrow {
                        s.stuck = true;
                    } else {
                        s.age = 99.0;
                    }
                    break;
                }
                s.pos = next;
                if s.arrow {
                    for (mi, m) in self.mobs.iter().enumerate() {
                        let (lo, hi) = m.aabb();
                        if s.pos.x > lo.x - 0.1 && s.pos.x < hi.x + 0.1 && s.pos.y > lo.y && s.pos.y < hi.y && s.pos.z > lo.z - 0.1 && s.pos.z < hi.z + 0.1 {
                            hits.push((mi, s.damage, s.vel));
                            s.age = 99.0;
                            break 'path;
                        }
                    }
                } else if cx.player_alive {
                    let d = s.pos - (cx.player + v3(0.0, 0.9, 0.0));
                    if d.x.abs() < 0.45 && d.y.abs() < 1.0 && d.z.abs() < 0.45 {
                        events.push(Event::Attack { damage: 3.0, from: s.pos - s.vel, burn: 2.0 });
                        s.age = 99.0;
                        break;
                    }
                }
            }
        }
        for (mi, dmg, vel) in hits {
            if self.mobs[mi].kind == Kind::Wisp {
                events.push(Event::ShotWisp);
            }
            let from = self.mobs[mi].body.pos - vel.norm();
            self.hurt_mob(mi, dmg, from, true, rng, events);
        }
        self.shots.retain(|s| s.age < if s.stuck { 60.0 } else { 8.0 });
        // Creatures.
        let n = self.mobs.len();
        let mut wisp_shots = Vec::new();
        for i in 0..n {
            let partner = if self.mobs[i].love > 0.0 {
                let me = &self.mobs[i];
                self.mobs.iter().enumerate().find(|(j, o)| *j != i && o.kind == me.kind && o.love > 0.0 && (o.body.pos - me.body.pos).len() < 8.0).map(|(_, o)| o.body.pos)
            } else {
                None
            };
            let m = &mut self.mobs[i];
            if !world.loaded(m.body.pos.x.floor() as i32 - 1, m.body.pos.z.floor() as i32 - 1)
                || !world.loaded(m.body.pos.x.floor() as i32 + 1, m.body.pos.z.floor() as i32 + 1)
            {
                continue;
            }
            m.hurt = (m.hurt - dt).max(0.0);
            m.attack_cd -= dt;
            m.think -= dt;
            m.flee -= dt;
            m.repath -= dt;
            if m.age < 0.0 {
                m.age = (m.age + dt).min(0.0);
            }
            if m.love > 0.0 {
                m.love -= dt;
            }
            let d = m.kind.def();
            let to_player = cx.player - m.body.pos;
            let dist = to_player.len();
            let mut want = V3::ZERO;
            let mut speed = d.speed;
            match m.kind {
                Kind::Puffbird | Kind::Hornox | Kind::Fluffle | Kind::Cat | Kind::Dog | Kind::Pony => {
                    if m.flee > 0.0 {
                        let away = v3(-to_player.x, 0.0, -to_player.z).norm();
                        want = away;
                        speed *= 2.0;
                    } else if let Some(pp) = partner {
                        want = v3(pp.x - m.body.pos.x, 0.0, pp.z - m.body.pos.z);
                        if want.len() < 1.2 {
                            want = V3::ZERO;
                        }
                    } else if cx.player_holds_wheat && m.kind.likes_wheat() && dist < 8.0 && dist > 2.0 && m.age >= 0.0 {
                        want = v3(to_player.x, 0.0, to_player.z);
                    } else {
                        if m.think <= 0.0 {
                            m.think = 3.0 + rng.f() * 5.0;
                            m.target = if rng.chance(0.6) {
                                Some(m.body.pos + v3(rng.range(-6.0, 6.0), 0.0, rng.range(-6.0, 6.0)))
                            } else {
                                None
                            };
                            if rng.chance(0.15) {
                                events.push(Event::MobSound(m.kind, m.body.pos));
                            }
                        }
                        if let Some(tg) = m.target {
                            want = v3(tg.x - m.body.pos.x, 0.0, tg.z - m.body.pos.z);
                            if want.len() < 0.6 {
                                m.target = None;
                                want = V3::ZERO;
                            }
                        }
                    }
                }
                Kind::Mossling | Kind::Shardmite => {
                    let sight = if m.kind == Kind::Mossling { 16.0 } else { 12.0 };
                    let hunting = cx.player_alive && dist < sight && cx.difficulty > 0;
                    // Mosslings walk into shade by day and wither in the sun.
                    let (sky, _) = world.light(m.body.pos.x.floor() as i32, (m.body.pos.y + 1.0).floor() as i32, m.body.pos.z.floor() as i32);
                    let sunny = m.kind == Kind::Mossling && sky as f32 * cx.daylight >= 12.0;
                    if sunny {
                        m.sun += dt;
                    } else {
                        m.sun = (m.sun - dt).max(0.0);
                    }
                    if hunting && !(sunny && m.sun > 2.0) {
                        if m.repath <= 0.0 || m.path.is_empty() {
                            m.repath = 1.0;
                            m.path = find_path(world, m.body.pos, cx.player, 24, 300).unwrap_or_default();
                        }
                        while let Some(&(px, py, pz)) = m.path.first() {
                            let c = v3(px as f32 + 0.5, py as f32, pz as f32 + 0.5);
                            if v3(c.x - m.body.pos.x, 0.0, c.z - m.body.pos.z).len() < 0.45 && (py as f32 - m.body.pos.y).abs() < 1.2 {
                                m.path.remove(0);
                            } else {
                                break;
                            }
                        }
                        want = match m.path.first() {
                            Some(&(px, _, pz)) => v3(px as f32 + 0.5 - m.body.pos.x, 0.0, pz as f32 + 0.5 - m.body.pos.z),
                            None => v3(to_player.x, 0.0, to_player.z),
                        };
                        let reach = 0.9 + d.half;
                        if v3(to_player.x, 0.0, to_player.z).len() < reach && to_player.y.abs() < 1.6 && m.attack_cd <= 0.0 {
                            m.attack_cd = 1.0;
                            events.push(Event::Attack { damage: d.damage, from: m.body.pos, burn: 0.0 });
                        }
                    } else if sunny && m.sun > 2.0 {
                        // Look for shade: wander, and fade away after a while.
                        if m.think <= 0.0 {
                            m.think = 2.0;
                            m.target = Some(m.body.pos + v3(rng.range(-8.0, 8.0), 0.0, rng.range(-8.0, 8.0)));
                        }
                        if let Some(tg) = m.target {
                            want = v3(tg.x - m.body.pos.x, 0.0, tg.z - m.body.pos.z);
                        }
                        if m.sun > 30.0 {
                            m.health = 0.0;
                        }
                    } else if m.think <= 0.0 {
                        m.think = 4.0 + rng.f() * 4.0;
                        m.target = Some(m.body.pos + v3(rng.range(-5.0, 5.0), 0.0, rng.range(-5.0, 5.0)));
                        if rng.chance(0.3) {
                            events.push(Event::MobSound(m.kind, m.body.pos));
                        }
                    } else if let Some(tg) = m.target {
                        want = v3(tg.x - m.body.pos.x, 0.0, tg.z - m.body.pos.z);
                        if want.len() < 0.6 {
                            m.target = None;
                        }
                        speed *= 0.4;
                    }
                }
                Kind::Wisp => {
                    m.fire_cd -= dt;
                    if cx.daylight > 0.6 {
                        m.health = 0.0; // fades at sunrise
                    }
                    let hover = if cx.player_alive && dist < 24.0 && cx.difficulty > 0 {
                        let side = v3(-to_player.z, 0.0, to_player.x).norm() * (m.walk * 0.4).sin() * 3.0;
                        cx.player + v3(0.0, 4.0, 0.0) - v3(to_player.x, 0.0, to_player.z).norm() * 7.0 + side
                    } else {
                        m.target.unwrap_or(m.body.pos)
                    };
                    let dv = hover - m.body.pos;
                    m.body.vel = m.body.vel.lerp(dv.norm() * d.speed.min(dv.len() * 1.5), (2.0 * dt).min(1.0));
                    if cx.player_alive && dist < 15.0 && m.fire_cd <= 0.0 && cx.difficulty > 0 {
                        m.fire_cd = 3.0 + rng.f() * 1.5;
                        let from = m.center();
                        let aim = (cx.player + v3(0.0, 1.0, 0.0) - from).norm();
                        wisp_shots.push(Shot { pos: from, vel: aim * 8.0, age: 0.0, arrow: false, damage: 3.0, stuck: false });
                        events.push(Event::Fireball(from));
                    }
                    m.yaw = to_player.x.atan2(-to_player.z);
                    m.walk += dt;
                    m.body.pos = m.body.pos + m.body.vel * dt;
                    let (x, y, z) = (m.body.pos + v3(0.0, 0.5, 0.0)).floor_i();
                    if world.solid(x, y, z) {
                        m.body.pos.y += 2.0 * dt;
                    }
                    continue;
                }
            }
            // Walk toward `want`.
            let wl = want.len();
            let (tx, tz) = if wl > 0.05 { (want.x / wl * speed, want.z / wl * speed) } else { (0.0, 0.0) };
            let k = (8.0 * dt).min(1.0);
            m.body.vel.x += (tx - m.body.vel.x) * k;
            m.body.vel.z += (tz - m.body.vel.z) * k;
            if wl > 0.05 {
                let goal = want.x.atan2(-want.z);
                m.yaw += angle_diff(m.yaw, goal) * (6.0 * dt).min(1.0);
            }
            if m.body.in_water {
                m.body.vel.y = (m.body.vel.y + 14.0 * dt).min(2.0);
            } else {
                m.body.vel.y -= 28.0 * dt;
            }
            m.body.step(world, dt, false);
            if m.body.bumped && m.body.on_ground && wl > 0.05 {
                m.body.vel.y = 8.2;
            }
            m.walk += dt * (m.body.vel.x.hypot(m.body.vel.z));
            if m.body.in_lava {
                m.health -= 4.0 * dt;
                m.hurt = 0.2;
            }
            if m.body.pos.y < -20.0 {
                m.health = 0.0;
            }
        }
        self.shots.extend(wisp_shots);
        // Babies.
        let mut born = Vec::new();
        for i in 0..self.mobs.len() {
            if self.mobs[i].love <= 0.0 {
                continue;
            }
            for j in i + 1..self.mobs.len() {
                let (a, b2) = (&self.mobs[i], &self.mobs[j]);
                if a.kind == b2.kind && b2.love > 0.0 && (a.body.pos - b2.body.pos).len() < 1.6 {
                    born.push((a.kind, (a.body.pos + b2.body.pos) * 0.5));
                    self.mobs[i].love = 0.0;
                    self.mobs[j].love = 0.0;
                    break;
                }
            }
        }
        for (k, pos) in born {
            let m = self.spawn(k, pos, rng);
            m.age = -600.0;
            events.push(Event::BabyBorn);
        }
        // The dead.
        let mut i = 0;
        while i < self.mobs.len() {
            if self.mobs[i].health <= 0.0 {
                let m = self.mobs.swap_remove(i);
                let killed = m.sun < 30.0 && !(m.kind == Kind::Wisp && cx.daylight > 0.6);
                if killed {
                    for s in m.drops(rng) {
                        self.drop_item(s, m.center(), v3(rng.range(-1.0, 1.0), 3.0, rng.range(-1.0, 1.0)));
                    }
                }
                self.burst(m.center(), None, 0xDDDDDD, 8, rng);
                events.push(Event::MobDied(m.kind, m.body.pos, killed));
            } else {
                i += 1;
            }
        }
    }

    /// Damages creature `i`; from the player when `by_player`.
    pub fn hurt_mob(&mut self, i: usize, damage: f32, from: V3, by_player: bool, _rng: &mut Rng, events: &mut Vec<Event>) {
        let m = &mut self.mobs[i];
        m.health -= damage;
        m.hurt = 0.3;
        let away = v3(m.body.pos.x - from.x, 0.0, m.body.pos.z - from.z).norm();
        m.body.vel = m.body.vel + away * 6.0 + v3(0.0, 4.0, 0.0);
        if by_player && !m.kind.hostile() {
            m.flee = 4.0;
        }
        events.push(Event::MobHurt(m.kind, m.body.pos));
    }

    pub fn hostile_count(&self) -> usize {
        self.mobs.iter().filter(|m| m.kind.hostile()).count()
    }
    pub fn passive_count(&self) -> usize {
        self.mobs.iter().filter(|m| !m.kind.hostile()).count()
    }

    /// Item boxes, shots and particles to draw.
    pub fn draw_small(&self, world: &World, out: &mut Vec<BoxDraw>) {
        for item in &self.items {
            let light = light_at(world, item.body.pos + v3(0.0, 0.2, 0.0));
            let bob = (item.spin * 1.3).sin() * 0.06 + 0.18;
            let at = item.body.pos + v3(0.0, bob, 0.0);
            let is_block = item.stack.id < 256 && content::block(item.stack.id as u8).shape == content::Shape::Cube;
            let base = M4::translate(at).mul(&M4::rot_y(item.spin));
            let tile = if is_block { content::block(item.stack.id as u8).side as u8 } else { content::item(item.stack.id).map_or(Tile::Stick, |d| d.icon) as u8 };
            let scale = if is_block { v3(0.25, 0.25, 0.25) } else { v3(0.4, 0.4, 0.04) };
            out.push(BoxDraw { model: base.mul(&M4::scale(scale)), color: [1.0; 4], light, tile: Some(tile) });
        }
        for s in &self.shots {
            let light = if s.arrow { light_at(world, s.pos) } else { (1.0, 1.0) };
            let dir = s.vel.norm();
            let yaw = dir.x.atan2(-dir.z);
            let pitch = dir.y.asin();
            let m = M4::translate(s.pos).mul(&M4::rot_y(-yaw)).mul(&M4::rot_x(pitch));
            if s.arrow {
                out.push(BoxDraw { model: m.mul(&M4::scale(v3(0.05, 0.05, 0.6))), color: rgba(0x8A5E34, 1.0), light, tile: None });
                out.push(BoxDraw { model: m.mul(&M4::translate(v3(0.0, 0.0, 0.28))).mul(&M4::scale(v3(0.12, 0.12, 0.08))), color: rgba(0xF4F2EC, 1.0), light, tile: None });
            } else {
                out.push(BoxDraw { model: M4::translate(s.pos).mul(&M4::scale(v3(0.3, 0.3, 0.3))), color: rgba(0xFF8A2A, 1.0), light, tile: None });
            }
        }
        for p in &self.particles {
            let light = light_at(world, p.pos);
            out.push(BoxDraw { model: M4::translate(p.pos).mul(&M4::scale(v3(p.size, p.size, p.size))), color: rgba(p.color, 1.0), light, tile: p.tile });
        }
    }
}

/// Sky and block light (0–1) at a point.
pub fn light_at(world: &World, p: V3) -> (f32, f32) {
    let (s, b2) = world.light(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    (s as f32 / 15.0, b2 as f32 / 15.0)
}

/// Whether a creature can stand with its feet in (x, y, z).
pub fn standable(world: &World, x: i32, y: i32, z: i32) -> bool {
    let below = world.get(x, y - 1, z);
    (content::block(below).solid || below == b::WATER) && !world.solid(x, y, z) && !world.solid(x, y + 1, z) && world.get(x, y, z) != b::LAVA
}

/// A* over walkable cells: steps of one block, up one or down up to three.
pub fn find_path(world: &World, from: V3, to: V3, radius: i32, budget: usize) -> Option<Vec<(i32, i32, i32)>> {
    let start = from.floor_i();
    let goal = to.floor_i();
    if (goal.0 - start.0).abs() > radius || (goal.2 - start.2).abs() > radius {
        return None;
    }
    #[derive(PartialEq, Eq)]
    struct N(i32, (i32, i32, i32));
    impl Ord for N {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            o.0.cmp(&self.0)
        }
    }
    impl PartialOrd for N {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    let h = |p: (i32, i32, i32)| ((p.0 - goal.0).abs() + (p.2 - goal.2).abs() + (p.1 - goal.1).abs()) * 10;
    let mut open = BinaryHeap::new();
    let mut came: HashMap<(i32, i32, i32), (i32, i32, i32)> = HashMap::new();
    let mut cost: HashMap<(i32, i32, i32), i32> = HashMap::new();
    open.push(N(h(start), start));
    cost.insert(start, 0);
    let mut best = (h(start), start);
    let mut expanded = 0;
    while let Some(N(_, cur)) = open.pop() {
        expanded += 1;
        if expanded > budget {
            break;
        }
        let hc = h(cur);
        if hc < best.0 {
            best = (hc, cur);
        }
        if (cur.0, cur.2) == (goal.0, goal.2) && (cur.1 - goal.1).abs() <= 1 {
            best = (0, cur);
            break;
        }
        let c0 = cost[&cur];
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [0, 1, -1, -2, -3] {
                let n = (cur.0 + dx, cur.1 + dy, cur.2 + dz);
                if dy == 1 && world.solid(cur.0, cur.1 + 2, cur.2) {
                    continue;
                }
                if !standable(world, n.0, n.1, n.2) {
                    continue;
                }
                let nc = c0 + 10 + dy.abs() * 4;
                if cost.get(&n).is_none_or(|&c| nc < c) {
                    cost.insert(n, nc);
                    came.insert(n, cur);
                    open.push(N(nc + h(n), n));
                }
                break;
            }
        }
    }
    let mut path = vec![best.1];
    let mut at = best.1;
    while let Some(&prev) = came.get(&at) {
        if prev == start {
            break;
        }
        path.push(prev);
        at = prev;
    }
    path.reverse();
    Some(path)
}
