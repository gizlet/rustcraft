//! World generation, version 1 ("gen 1"). Every value is a pure function of
//! the seed and the position, computed from integer hashes and f32 addition,
//! subtraction, multiplication and `floor` only, so a seed makes the same
//! world on every platform. Trees reach across column borders: a column
//! places the parts of its neighbors' trees that fall inside it.

use crate::content::b;
use crate::math::{hash, hash3, Rng};
use crate::world::{Column, H, SEA, W};

pub const GEN: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    Plains,
    Forest,
    Taiga,
    Snowfield,
    Desert,
    Ocean,
}

impl Biome {
    pub const ALL: [Biome; 6] = [Biome::Plains, Biome::Forest, Biome::Taiga, Biome::Snowfield, Biome::Desert, Biome::Ocean];
    pub fn index(self) -> usize {
        Biome::ALL.iter().position(|b| *b == self).unwrap()
    }
}

#[inline]
fn lattice(seed: u64, x: i32, y: i32, z: i32) -> f32 {
    (hash3(seed, x, y, z) >> 40) as f32 * (2.0 / 16_777_216.0) - 1.0
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn value2(seed: u64, x: f32, z: f32) -> f32 {
    let (xf, zf) = (x.floor(), z.floor());
    let (xi, zi) = (xf as i32, zf as i32);
    let (u, v) = (fade(x - xf), fade(z - zf));
    let a = lattice(seed, xi, 0, zi);
    let b = lattice(seed, xi + 1, 0, zi);
    let c = lattice(seed, xi, 0, zi + 1);
    let d = lattice(seed, xi + 1, 0, zi + 1);
    mix(mix(a, b, u), mix(c, d, u), v)
}

pub fn value3(seed: u64, x: f32, y: f32, z: f32) -> f32 {
    let (xf, yf, zf) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (xf as i32, yf as i32, zf as i32);
    let (u, v, w) = (fade(x - xf), fade(y - yf), fade(z - zf));
    let l = |dx, dy, dz| lattice(seed, xi + dx, yi + dy, zi + dz);
    let x00 = mix(l(0, 0, 0), l(1, 0, 0), u);
    let x10 = mix(l(0, 1, 0), l(1, 1, 0), u);
    let x01 = mix(l(0, 0, 1), l(1, 0, 1), u);
    let x11 = mix(l(0, 1, 1), l(1, 1, 1), u);
    mix(mix(x00, x10, v), mix(x01, x11, v), w)
}

pub fn fbm2(seed: u64, x: f32, z: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..octaves {
        sum += value2(seed.wrapping_add(i as u64 * 7919), x * f, z * f) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / norm
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Terrain height at a world position: the y of the top solid block.
pub fn height(seed: u64, x: i32, z: i32) -> i32 {
    let (fx, fz) = (x as f32, z as f32);
    let cont = fbm2(hash(seed, 1), fx / 512.0, fz / 512.0, 4);
    let hills = fbm2(hash(seed, 2), fx / 96.0, fz / 96.0, 3);
    let r = fbm2(hash(seed, 3), fx / 160.0, fz / 160.0, 3);
    let ridge = 1.0 - (r * 1.6).abs().min(1.0);
    let mut h = 51.0 + cont * 30.0 + hills * 7.0;
    h += smoothstep((cont - 0.1) / 0.3) * ridge * ridge * 52.0;
    (h as i32).clamp(4, H - 8)
}

pub fn biome_at(seed: u64, x: i32, z: i32, h: i32) -> Biome {
    if h < SEA - 2 {
        return Biome::Ocean;
    }
    let (fx, fz) = (x as f32, z as f32);
    let jitter = fbm2(hash(seed, 6), fx / 20.0, fz / 20.0, 1) * 0.04;
    let temp = fbm2(hash(seed, 4), fx / 420.0, fz / 420.0, 2) + jitter;
    let humid = fbm2(hash(seed, 5), fx / 380.0, fz / 380.0, 2) - jitter;
    if temp < -0.2 {
        Biome::Snowfield
    } else if temp < -0.05 {
        Biome::Taiga
    } else if temp > 0.16 && humid < 0.02 {
        Biome::Desert
    } else if humid > 0.06 {
        Biome::Forest
    } else {
        Biome::Plains
    }
}

pub fn biome(seed: u64, x: i32, z: i32) -> Biome {
    biome_at(seed, x, z, height(seed, x, z))
}

#[derive(Clone, Copy, PartialEq)]
enum Tree {
    Oak,
    Birch,
    Pine,
}

/// The trees whose trunks stand in column (cx, cz): world x, z, kind and trunk height.
fn trees_in(seed: u64, cx: i32, cz: i32) -> Vec<(i32, i32, Tree, i32)> {
    let center = biome(seed, cx * W + 8, cz * W + 8);
    let mut rng = Rng::new(hash(hash(seed, 0x7EE5), hash((cx as u32 as u64) << 32 | cz as u32 as u64, 11)));
    let tries = match center {
        Biome::Forest => 7,
        Biome::Taiga => 5,
        Biome::Plains => {
            if rng.chance(0.45) {
                1
            } else {
                0
            }
        }
        Biome::Snowfield => {
            if rng.chance(0.5) {
                1
            } else {
                0
            }
        }
        _ => 0,
    };
    let mut out = Vec::new();
    for _ in 0..tries {
        let x = cx * W + rng.below(16) as i32;
        let z = cz * W + rng.below(16) as i32;
        let kind_roll = rng.f();
        let tall = rng.below(3) as i32;
        let here = biome(seed, x, z);
        let kind = match here {
            Biome::Taiga | Biome::Snowfield => Tree::Pine,
            Biome::Forest => {
                if kind_roll < 0.3 {
                    Tree::Birch
                } else {
                    Tree::Oak
                }
            }
            Biome::Plains => Tree::Oak,
            _ => continue,
        };
        let trunk = match kind {
            Tree::Oak => 4 + tall,
            Tree::Birch => 5 + tall,
            Tree::Pine => 6 + tall * 2,
        };
        if out.iter().any(|&(ox, oz, _, _): &(i32, i32, Tree, i32)| (ox - x).abs() < 3 && (oz - z).abs() < 3) {
            continue;
        }
        out.push((x, z, kind, trunk));
    }
    out
}

/// The cells of one tree, relative to the top of its ground: (dx, dy, dz, block).
fn tree_cells(kind: Tree, trunk: i32, salt: u64, out: &mut Vec<(i32, i32, i32, u8)>) {
    let (log, leaf) = match kind {
        Tree::Oak => (b::LOG_OAK, b::LEAVES_OAK),
        Tree::Birch => (b::LOG_BIRCH, b::LEAVES_BIRCH),
        Tree::Pine => (b::LOG_PINE, b::LEAVES_PINE),
    };
    for y in 1..=trunk {
        out.push((0, y, 0, log));
    }
    let mut corner = Rng::new(salt);
    match kind {
        Tree::Oak | Tree::Birch => {
            let r: i32 = if kind == Tree::Oak { 2 } else { 1 };
            for y in (trunk - 1)..=trunk {
                for dx in -r..=r {
                    for dz in -r..=r {
                        if dx.abs() == r && dz.abs() == r && corner.chance(0.6) {
                            continue;
                        }
                        out.push((dx, y, dz, leaf));
                    }
                }
            }
            for dx in -1..=1i32 {
                for dz in -1..=1i32 {
                    if dx.abs() + dz.abs() < 2 || corner.chance(0.4) {
                        out.push((dx, trunk + 1, dz, leaf));
                    }
                }
            }
            out.push((0, trunk + 2, 0, leaf));
        }
        Tree::Pine => {
            let mut y = trunk + 1;
            out.push((0, y, 0, leaf));
            y -= 1;
            let mut r: i32 = 1;
            while y >= 3 {
                for dx in -r..=r {
                    for dz in -r..=r {
                        if dx.abs() + dz.abs() <= r + (r > 1) as i32 {
                            out.push((dx, y, dz, leaf));
                        }
                    }
                }
                y -= 1;
                r = if r >= 2 { 1 } else { r + 1 };
            }
        }
    }
}

const ORES: [(u8, i32, i32, u32, u32); 5] = [
    (b::ORE_COAL, 20, 100, 12, 8),
    (b::ORE_COPPER, 16, 70, 8, 6),
    (b::ORE_IRON, 5, 56, 6, 5),
    (b::ORE_GOLD, 5, 28, 2, 4),
    (b::ORE_CRYSTAL, 2, 16, 1, 3),
];

/// Generates one column.
pub fn generate(seed: u64, cx: i32, cz: i32) -> Column {
    let mut col = Column::default();
    let (x0, z0) = (cx * W, cz * W);
    let mut heights = [0i32; 256];
    let mut biomes = [Biome::Plains; 256];
    let mut max_h = SEA;
    for z in 0..16 {
        for x in 0..16 {
            let h = height(seed, x0 + x, z0 + z);
            heights[(z * 16 + x) as usize] = h;
            biomes[(z * 16 + x) as usize] = biome_at(seed, x0 + x, z0 + z, h);
            max_h = max_h.max(h);
        }
    }
    // Caves from coarse 3D noise every 4 blocks, interpolated.
    const GY: usize = (H as usize) / 4 + 1;
    let mut n1 = vec![0f32; 5 * 5 * GY];
    let mut n2 = vec![0f32; 5 * 5 * GY];
    let mut n3 = vec![0f32; 5 * 5 * GY];
    let (s1, s2, s3) = (hash(seed, 21), hash(seed, 22), hash(seed, 23));
    let gy_top = ((max_h as usize) / 4 + 2).min(GY);
    for gz in 0..5 {
        for gx in 0..5 {
            for gy in 0..gy_top {
                let (wx, wy, wz) = ((x0 + gx as i32 * 4) as f32, (gy * 4) as f32, (z0 + gz as i32 * 4) as f32);
                let i = (gy * 5 + gz) * 5 + gx;
                n1[i] = value3(s1, wx / 26.0, wy / 18.0, wz / 26.0);
                n2[i] = value3(s2, wx / 26.0, wy / 18.0, wz / 26.0);
                n3[i] = value3(s3, wx / 44.0, wy / 22.0, wz / 44.0);
            }
        }
    }
    let sample = |n: &Vec<f32>, x: i32, y: i32, z: i32| -> f32 {
        let (gx, gy, gz) = ((x / 4) as usize, (y / 4) as usize, (z / 4) as usize);
        let (fx, fy, fz) = ((x % 4) as f32 / 4.0, (y % 4) as f32 / 4.0, (z % 4) as f32 / 4.0);
        let g = |dx: usize, dy: usize, dz: usize| n[((gy + dy) * 5 + gz + dz) * 5 + gx + dx];
        let a = mix(mix(g(0, 0, 0), g(1, 0, 0), fx), mix(g(0, 1, 0), g(1, 1, 0), fx), fy);
        let b = mix(mix(g(0, 0, 1), g(1, 0, 1), fx), mix(g(0, 1, 1), g(1, 1, 1), fx), fy);
        mix(a, b, fz)
    };
    let mut rng = Rng::new(hash(hash(seed, 0xC01), hash((cx as u32 as u64) << 32 | cz as u32 as u64, 3)));
    for z in 0..16 {
        for x in 0..16 {
            let i = (z * 16 + x) as usize;
            let h = heights[i];
            let biome = biomes[i];
            let wet = h <= SEA + 1;
            let floor = fbm2(hash(seed, 9), (x0 + x) as f32 / 12.0, (z0 + z) as f32 / 12.0, 1);
            for y in 0..=h {
                let depth = h - y;
                let id = if y == 0 || (y <= 2 && rng.chance(0.5 - y as f32 * 0.15)) {
                    b::BEDROCK
                } else if depth == 0 {
                    match biome {
                        _ if h >= 100 => b::SNOW,
                        _ if h >= 93 => b::STONE,
                        Biome::Ocean if floor > 0.35 => b::CLAY,
                        Biome::Ocean if floor < -0.3 => b::GRAVEL,
                        Biome::Ocean | Biome::Desert => b::SAND,
                        _ if wet => b::SAND,
                        Biome::Snowfield => b::SNOWY_GRASS,
                        _ => b::GRASS,
                    }
                } else if depth <= 3 {
                    match biome {
                        _ if h >= 93 => b::STONE,
                        Biome::Ocean | Biome::Desert => b::SAND,
                        _ if wet => b::SAND,
                        _ => b::DIRT,
                    }
                } else if depth <= 6 && biome == Biome::Desert {
                    b::SANDSTONE
                } else {
                    b::STONE
                };
                col.set(x, y, z, id, 0);
            }
            // Caves: never within six blocks of a sea floor or shore, so the sea stays put.
            let cave_top = if wet { h - 6 } else { h };
            for y in 1..=cave_top.min(H - 1) {
                let a = sample(&n1, x, y, z);
                let c = sample(&n2, x, y, z);
                let tunnel = a.abs() < 0.06 && c.abs() < 0.06;
                let cavern = y < 44 && sample(&n3, x, y, z) > 0.55;
                if (tunnel || cavern) && col.get(x, y, z) != b::BEDROCK {
                    col.set(x, y, z, if y < 10 { b::LAVA } else { b::AIR }, 0);
                }
            }
            for y in (h + 1)..=SEA {
                let id = if y == SEA && biome == Biome::Snowfield { b::ICE } else { b::WATER };
                col.set(x, y, z, id, 0);
            }
        }
    }
    // Ore veins replace stone only.
    for &(ore, lo, hi, veins, size) in &ORES {
        for _ in 0..veins {
            let (mut x, mut y, mut z) = (rng.below(16) as i32, lo + rng.below((hi - lo) as u32) as i32, rng.below(16) as i32);
            for _ in 0..size {
                if (0..16).contains(&x) && (0..16).contains(&z) && col.get(x, y, z) == b::STONE {
                    col.set(x, y, z, ore, 0);
                }
                match rng.below(3) {
                    0 => x += rng.below(3) as i32 - 1,
                    1 => y += rng.below(3) as i32 - 1,
                    _ => z += rng.below(3) as i32 - 1,
                }
            }
        }
    }
    // Plants on the surface.
    for z in 0..16 {
        for x in 0..16 {
            let i = (z * 16 + x) as usize;
            let h = heights[i];
            if h + 1 >= H || col.get(x, h + 1, z) != b::AIR {
                continue;
            }
            let top = col.get(x, h, z);
            let roll = rng.f();
            let plant = match (biomes[i], top) {
                (Biome::Desert, b::SAND) if roll < 0.012 => b::DEAD_BUSH,
                (Biome::Desert, b::SAND) if roll < 0.02 => {
                    let tall = 1 + rng.below(3) as i32;
                    for y in 1..=tall {
                        col.set(x, h + y, z, b::CACTUS, 0);
                    }
                    continue;
                }
                (Biome::Plains, b::GRASS) if roll < 0.2 => b::TALL_GRASS,
                (Biome::Plains, b::GRASS) if roll < 0.235 => [b::DAISY, b::BLUEBELL, b::EMBER][rng.below(3) as usize],
                (Biome::Forest, b::GRASS) if roll < 0.12 => b::TALL_GRASS,
                (Biome::Forest, b::GRASS) if roll < 0.14 => [b::DAISY, b::BLUEBELL][rng.below(2) as usize],
                (Biome::Taiga, b::GRASS) if roll < 0.08 => b::TALL_GRASS,
                (Biome::Snowfield, b::SNOWY_GRASS) if roll < 0.03 => b::TALL_GRASS,
                _ => continue,
            };
            col.set(x, h + 1, z, plant, 0);
        }
    }
    // Trees, including the parts of neighbors' trees that reach in.
    let mut cells = Vec::new();
    for ncx in cx - 1..=cx + 1 {
        for ncz in cz - 1..=cz + 1 {
            for (tx, tz, kind, trunk) in trees_in(seed, ncx, ncz) {
                let h = height(seed, tx, tz);
                if h <= SEA + 1 || h >= 92 {
                    continue;
                }
                cells.clear();
                tree_cells(kind, trunk, hash(seed, (tx as u32 as u64) << 32 | tz as u32 as u64), &mut cells);
                for &(dx, dy, dz, id) in &cells {
                    let (x, y, z) = (tx + dx - x0, h + dy, tz + dz - z0);
                    if !(0..16).contains(&x) || !(0..16).contains(&z) || !(0..H).contains(&y) {
                        continue;
                    }
                    let here = col.get(x, y, z);
                    let free = here == b::AIR || matches!(here, b::TALL_GRASS | b::DAISY | b::BLUEBELL | b::EMBER);
                    if free || (crate::content::is_log(id) && crate::content::is_leaves(here)) {
                        col.set(x, y, z, id, 0);
                    }
                }
            }
        }
    }
    col.compact();
    col
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let a = generate(42, 3, -7);
        let b2 = generate(42, 3, -7);
        for s in 0..8 {
            match (&a.sections[s], &b2.sections[s]) {
                (Some(x), Some(y)) => assert!(x.blocks[..] == y.blocks[..]),
                (None, None) => {}
                _ => panic!("section {s} differs"),
            }
        }
    }

    /// A fingerprint of the first columns of seed 1, checked on every platform in CI.
    #[test]
    fn known_fingerprint() {
        let mut h: u64 = 0;
        for cx in 0..8 {
            for cz in 0..8 {
                let c = generate(1, cx, cz);
                for y in 0..H {
                    for z in 0..16 {
                        for x in 0..16 {
                            h = hash(h, c.get(x, y, z) as u64);
                        }
                    }
                }
            }
        }
        // Changing this means saved worlds would grow differently: never change gen 1.
        assert_eq!(format!("{h:016x}"), "075389039e7eb7fd");
    }

    #[test]
    fn every_biome_appears_near_spawn() {
        let mut seen = [false; 6];
        for zi in -40..40 {
            for xi in -40..40 {
                seen[biome(7, xi * 48, zi * 48).index()] = true;
            }
        }
        assert!(seen.iter().all(|&s| s), "biomes seen: {seen:?}");
    }

    #[test]
    fn terrain_has_land_sea_and_peaks() {
        let (mut land, mut sea, mut high) = (0, 0, 0);
        for zi in -50..50 {
            for xi in -50..50 {
                let h = height(3, xi * 40, zi * 40);
                if h > SEA {
                    land += 1;
                } else {
                    sea += 1;
                }
                if h > 100 {
                    high += 1;
                }
            }
        }
        assert!(land > 3000 && sea > 1000 && high > 10, "land {land} sea {sea} high {high}");
    }
}
