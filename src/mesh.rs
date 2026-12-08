//! Lighting and meshing of one column, run on a worker thread from a
//! snapshot of the column and its eight neighbors.
//!
//! Light: sky light falls straight down at full strength and spreads
//! sideways one level per block; block light spreads from lamps, torches and
//! lava. Both are computed over the 48×48 area so light from the neighbors
//! reaches the center correctly.
//!
//! Mesh: faces between a block and a cell that does not hide it. Cube faces
//! with uniform light are merged greedily into larger quads (at most 15
//! blocks a side, so texture coordinates fit a byte); faces with a light
//! gradient or ambient occlusion are kept one per block so the gradient stays
//! right. Plants, torches, doors and other shapes are small boxes and planes.

use crate::art::Tile;
use crate::content::{self, b, Shape};
use crate::world::{Column, Light, H, SECTIONS};
use std::sync::{Arc, OnceLock};

/// One vertex: 12 bytes. Positions in 1/16 block, relative to the column's
/// corner; texture coordinates in 1/16 block; light 0–255.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vtx {
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub u: u8,
    pub v: u8,
    pub tile: u8,
    pub sky: u8,
    pub blk: u8,
    /// Face 0..5 (+x −x +y −y +z −z) for shading, 6 for unshaded planes; +8 waves (water).
    pub face: u8,
}

#[derive(Default, Clone)]
pub struct SecMesh {
    pub opaque: Vec<Vtx>,
    pub cutout: Vec<Vtx>,
    pub water: Vec<Vtx>,
}

impl SecMesh {
    pub fn is_empty(&self) -> bool {
        self.opaque.is_empty() && self.cutout.is_empty() && self.water.is_empty()
    }
}

pub struct Built {
    pub cx: i32,
    pub cz: i32,
    pub rev: u32,
    pub light: Arc<Light>,
    pub secs: Vec<SecMesh>,
    /// Which faces of each section see each other (cave culling), bit `a * 6 + b`.
    pub vis: [u64; SECTIONS],
}

struct Tables {
    opacity: [u8; 256],
    emit: [u8; 256],
    cull: [bool; 256],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Tables { opacity: [15; 256], emit: [0; 256], cull: [true; 256] };
        for id in 0..256usize {
            let d = content::block(id as u8);
            if id < b::COUNT {
                t.opacity[id] = if d.cull { 15 } else { d.opacity };
                t.emit[id] = d.light;
                t.cull[id] = d.cull;
            }
        }
        t
    })
}

const AW: i32 = 48;

#[inline]
fn ai(x: i32, y: i32, z: i32) -> usize {
    ((y * AW + z) * AW + x) as usize
}

/// The 3×3 columns as flat arrays, plus their light.
pub struct Area {
    ids: Vec<u8>,
    st: Vec<u8>,
    sky: Vec<u8>,
    blk: Vec<u8>,
    /// One above the highest non-air block in the area.
    top: i32,
}

impl Area {
    /// `cols` in order (dx, dz) = (-1,-1), (0,-1), (1,-1), (-1,0), … (1,1).
    pub fn new(cols: &[Column; 9]) -> Area {
        let n = (AW * AW * H) as usize;
        let mut a = Area { ids: vec![0; n], st: vec![0; n], sky: vec![0; n], blk: vec![0; n], top: 0 };
        for (k, c) in cols.iter().enumerate() {
            let (ox, oz) = ((k % 3) as i32 * 16, (k / 3) as i32 * 16);
            for (si, s) in c.sections.iter().enumerate() {
                let Some(s) = s else { continue };
                a.top = a.top.max((si as i32 + 1) * 16);
                for ly in 0..16 {
                    let y = si as i32 * 16 + ly;
                    for z in 0..16 {
                        let src = ((ly * 16 + z) * 16) as usize;
                        let dst = ai(ox, y, oz + z);
                        a.ids[dst..dst + 16].copy_from_slice(&s.blocks[src..src + 16]);
                        a.st[dst..dst + 16].copy_from_slice(&s.state[src..src + 16]);
                    }
                }
            }
        }
        a.top = (a.top + 1).min(H);
        a
    }

    #[inline]
    fn id(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..H).contains(&y) {
            return if y < 0 { b::BEDROCK } else { b::AIR };
        }
        if !(0..AW).contains(&x) || !(0..AW).contains(&z) {
            return b::STONE;
        }
        self.ids[ai(x, y, z)]
    }
    #[inline]
    fn state(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..H).contains(&y) || !(0..AW).contains(&x) || !(0..AW).contains(&z) {
            return 0;
        }
        self.st[ai(x, y, z)]
    }
    #[inline]
    fn light(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if y >= H {
            return (15, 0);
        }
        if y < 0 || !(0..AW).contains(&x) || !(0..AW).contains(&z) {
            return (0, 0);
        }
        let i = ai(x, y, z);
        (self.sky[i], self.blk[i])
    }
    #[inline]
    fn opaque(&self, x: i32, y: i32, z: i32) -> bool {
        tables().cull[self.id(x, y, z) as usize]
    }

    /// Computes sky and block light over the whole area.
    pub fn light_up(&mut self) {
        let t = tables();
        let n = self.ids.len();
        // Sky: straight down.
        let mut full = vec![H; (AW * AW) as usize];
        for z in 0..AW {
            for x in 0..AW {
                let mut l = 15u8;
                let mut f = H;
                for y in (0..H).rev() {
                    let i = ai(x, y, z);
                    let op = t.opacity[self.ids[i] as usize];
                    if op >= 15 {
                        l = 0;
                    } else {
                        l = l.saturating_sub(op);
                    }
                    self.sky[i] = l;
                    if l == 15 {
                        f = y;
                    }
                }
                full[(z * AW + x) as usize] = f;
            }
        }
        let mut queue: Vec<u32> = Vec::with_capacity(8192);
        for z in 0..AW {
            for x in 0..AW {
                let own = full[(z * AW + x) as usize];
                let mut reach = own;
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if (0..AW).contains(&nx) && (0..AW).contains(&nz) {
                        reach = reach.max(full[(nz * AW + nx) as usize]);
                    }
                }
                for y in 0..reach.min(H) {
                    let i = ai(x, y, z);
                    if self.sky[i] > 1 {
                        queue.push(i as u32);
                    }
                }
            }
        }
        spread(&mut self.sky, &self.ids, &t.opacity, &mut queue);
        // Block light from emitters.
        queue.clear();
        for i in 0..n {
            let e = t.emit[self.ids[i] as usize];
            if e > 0 {
                self.blk[i] = e;
                queue.push(i as u32);
            }
        }
        spread(&mut self.blk, &self.ids, &t.opacity, &mut queue);
    }

    /// The center column's light.
    pub fn center_light(&self) -> Light {
        let mut l = [0u8; 16 * 16 * 128];
        for y in 0..H {
            for z in 0..16 {
                for x in 0..16 {
                    let i = ai(16 + x, y, 16 + z);
                    l[((y * 16 + z) * 16 + x) as usize] = self.sky[i] << 4 | self.blk[i];
                }
            }
        }
        l
    }
}

fn spread(light: &mut [u8], ids: &[u8], opacity: &[u8; 256], queue: &mut Vec<u32>) {
    let mut head = 0;
    let (sx, sz, sy) = (1usize, AW as usize, (AW * AW) as usize);
    while head < queue.len() {
        let i = queue[head] as usize;
        head += 1;
        let l = light[i];
        if l <= 1 {
            continue;
        }
        let x = i % sz;
        let z = (i / sz) % sz;
        let y = i / sy;
        let mut visit = |j: usize| {
            let op = opacity[ids[j] as usize];
            if op >= 15 {
                return;
            }
            let nl = l.saturating_sub(op.max(1));
            if nl > light[j] {
                light[j] = nl;
                queue.push(j as u32);
            }
        };
        if x + 1 < AW as usize {
            visit(i + sx);
        }
        if x > 0 {
            visit(i - sx);
        }
        if z + 1 < AW as usize {
            visit(i + sz);
        }
        if z > 0 {
            visit(i - sz);
        }
        if y + 1 < H as usize {
            visit(i + sy);
        }
        if y > 0 {
            visit(i - sy);
        }
    }
}

// Faces: 0 +x, 1 −x, 2 +y, 3 −y, 4 +z, 5 −z.
const DIRS: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
/// For each face: the corner the quad starts at and its two edges (u × v = normal).
const FACE: [((i32, i32, i32), (i32, i32, i32), (i32, i32, i32)); 6] = [
    ((1, 0, 0), (0, 1, 0), (0, 0, 1)),
    ((0, 0, 0), (0, 0, 1), (0, 1, 0)),
    ((0, 1, 0), (0, 0, 1), (1, 0, 0)),
    ((0, 0, 0), (1, 0, 0), (0, 0, 1)),
    ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
    ((0, 0, 0), (0, 1, 0), (1, 0, 0)),
];
const AO_K: [f32; 4] = [0.5, 0.66, 0.82, 1.0];

fn add(a: (i32, i32, i32), b: (i32, i32, i32)) -> (i32, i32, i32) {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}
fn scale(a: (i32, i32, i32), k: i32) -> (i32, i32, i32) {
    (a.0 * k, a.1 * k, a.2 * k)
}

/// Pushes a quad's two triangles. Corners in order p0, p0+u, p0+u+v, p0+v.
#[allow(clippy::too_many_arguments)]
fn quad(out: &mut Vec<Vtx>, p: [(i32, i32, i32); 4], uv: [(i32, i32); 4], tile: u8, light: [(u8, u8); 4], face: u8) {
    let v = |k: usize| Vtx {
        x: p[k].0 as i16,
        y: p[k].1 as i16,
        z: p[k].2 as i16,
        u: uv[k].0.clamp(0, 255) as u8,
        v: uv[k].1.clamp(0, 255) as u8,
        tile,
        sky: light[k].0,
        blk: light[k].1,
        face,
    };
    // Split along the diagonal that keeps light gradients smooth.
    let s = |k: usize| light[k].0 as u32 + light[k].1 as u32;
    if s(0) + s(2) < s(1) + s(3) {
        out.extend_from_slice(&[v(1), v(2), v(3), v(1), v(3), v(0)]);
    } else {
        out.extend_from_slice(&[v(0), v(1), v(2), v(0), v(2), v(3)]);
    }
}

/// Texture coordinates for a face's corners, in 1/16 block: horizontal
/// across, vertical from the top for side faces.
fn face_uv(face: usize, w: i32, h: i32) -> [(i32, i32); 4] {
    // Corners are p0, p0+u*w, p0+u*w+v*h, p0+v*h.
    match face {
        // ±x: u is y (up) for +x, z for −x. Map so that texture v runs down.
        0 => [(0, w * 16), (0, 0), (h * 16, 0), (h * 16, w * 16)],
        1 => [(0, h * 16), (w * 16, h * 16), (w * 16, 0), (0, 0)],
        2 | 3 => [(0, 0), (0, w * 16), (h * 16, w * 16), (h * 16, 0)],
        4 => [(0, h * 16), (w * 16, h * 16), (w * 16, 0), (0, 0)],
        _ => [(0, w * 16), (0, 0), (h * 16, 0), (h * 16, w * 16)],
    }
}

fn tile_for(id: u8, st: u8, face: usize) -> Tile {
    let d = content::block(id);
    match id {
        b::FURNACE | b::CHEST => {
            let facing = (st & 3) as usize;
            let front = [0usize, 5, 1, 4][facing];
            if face == 2 {
                return d.top;
            }
            if face == 3 {
                return d.bottom;
            }
            if face == front {
                return if id == b::FURNACE && st & 4 != 0 { Tile::FurnaceLit } else { d.front };
            }
            d.side
        }
        b::FARMLAND if face == 2 => {
            if st & 1 != 0 {
                Tile::FarmWet
            } else {
                Tile::FarmDry
            }
        }
        _ => match face {
            2 => d.top,
            3 => d.bottom,
            _ => d.side,
        },
    }
}

pub struct Mesher<'a> {
    a: &'a Area,
}

impl Mesher<'_> {
    /// The smooth light and occlusion at the four corners of face `f` of the block at (x, y, z).
    fn corners(&self, x: i32, y: i32, z: i32, f: usize) -> [(u8, u8); 4] {
        let a = self.a;
        let d = DIRS[f];
        let (o, u, v) = FACE[f];
        let n = (x + d.0, y + d.1, z + d.2);
        let base = a.light(n.0, n.1, n.2);
        let mut out = [(0u8, 0u8); 4];
        // Corner k sits at o + cu*u + cv*v; its neighbors lie toward ±u, ±v.
        for (k, (cu, cv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
            let su = if cu == 1 { u } else { scale(u, -1) };
            let sv = if cv == 1 { v } else { scale(v, -1) };
            let _ = o;
            let p1 = add(n, su);
            let p2 = add(n, sv);
            let p3 = add(add(n, su), sv);
            let o1 = a.opaque(p1.0, p1.1, p1.2);
            let o2 = a.opaque(p2.0, p2.1, p2.2);
            let o3 = a.opaque(p3.0, p3.1, p3.2);
            let ao = if o1 && o2 { 0 } else { 3 - (o1 as usize + o2 as usize + o3 as usize) };
            let (mut s, mut bl, mut c) = (base.0 as u32, base.1 as u32, 1u32);
            for (p, op) in [(p1, o1), (p2, o2), (p3, o3 || (o1 && o2))] {
                if !op {
                    let l = a.light(p.0, p.1, p.2);
                    s += l.0 as u32;
                    bl += l.1 as u32;
                    c += 1;
                }
            }
            let k_ao = AO_K[ao];
            out[k] = (((s * 17) as f32 / c as f32 * k_ao) as u8, ((bl * 17) as f32 / c as f32 * k_ao) as u8);
        }
        out
    }

    /// Whether face `f` of block `id` is drawn against its neighbor.
    fn face_visible(&self, id: u8, x: i32, y: i32, z: i32, f: usize) -> bool {
        let d = DIRS[f];
        let n = self.a.id(x + d.0, y + d.1, z + d.2);
        if tables().cull[n as usize] {
            return false;
        }
        if n == id && !content::block(id).cull {
            return false; // glass next to glass, leaves next to leaves
        }
        if content::is_leaves(id) && content::is_leaves(n) {
            return false;
        }
        true
    }

    fn section(&self, si: usize) -> SecMesh {
        let a = self.a;
        let mut m = SecMesh::default();
        let y0 = si as i32 * 16;
        // Greedy pass for cube faces with uniform light: a mask per face direction and slice.
        for f in 0..6 {
            let (_, u, v) = FACE[f];
            let d = DIRS[f];
            // Axis along the normal, and the two in-plane axes (as unit index).
            let axis = if d.0 != 0 { 0 } else if d.1 != 0 { 1 } else { 2 };
            let ua = if u.0 != 0 { 0 } else if u.1 != 0 { 1 } else { 2 };
            let va = if v.0 != 0 { 0 } else if v.1 != 0 { 1 } else { 2 };
            for slice in 0..16 {
                let mut mask = [0u32; 256];
                for j in 0..16 {
                    for i in 0..16 {
                        let mut p = [0i32; 3];
                        p[axis] = slice;
                        p[ua] = i;
                        p[va] = j;
                        let (x, y, z) = (16 + p[0], y0 + p[1], 16 + p[2]);
                        let id = a.id(x, y, z);
                        let def = content::block(id);
                        if def.shape != Shape::Cube || id == b::AIR {
                            continue;
                        }
                        if id == b::GLASS || id == b::CACTUS {
                            continue;
                        }
                        if !self.face_visible(id, x, y, z, f) {
                            continue;
                        }
                        let tile = tile_for(id, a.state(x, y, z), f) as u8;
                        let c = self.corners(x, y, z, f);
                        if c.iter().all(|&l| l == c[0]) {
                            mask[(j * 16 + i) as usize] = 1 | (tile as u32) << 1 | (c[0].0 as u32) << 9 | ((c[0].1 as u32) >> 1) << 17;
                            // (block light halved to fit; merging only needs equality)
                            mask[(j * 16 + i) as usize] |= ((c[0].1 & 1) as u32) << 24;
                        } else {
                            let origin = add((p[0], y0 + p[1], p[2]), FACE[f].0);
                            let pts = [
                                scale(origin, 16),
                                scale(add(origin, u), 16),
                                scale(add(add(origin, u), v), 16),
                                scale(add(origin, v), 16),
                            ];
                            quad(&mut m.opaque, pts, face_uv(f, 1, 1), tile, c, f as u8);
                        }
                    }
                }
                // Merge equal neighbors: along i first, then j.
                let mut j = 0;
                while j < 16 {
                    let mut i = 0;
                    while i < 16 {
                        let key = mask[(j * 16 + i) as usize];
                        if key == 0 {
                            i += 1;
                            continue;
                        }
                        let mut w = 1;
                        while i + w < 16 && w < 15 && mask[(j * 16 + i + w) as usize] == key {
                            w += 1;
                        }
                        let mut h = 1;
                        'grow: while j + h < 16 && h < 15 {
                            for k in 0..w {
                                if mask[((j + h) * 16 + i + k) as usize] != key {
                                    break 'grow;
                                }
                            }
                            h += 1;
                        }
                        for jj in 0..h {
                            for ii in 0..w {
                                mask[((j + jj) * 16 + i + ii) as usize] = 0;
                            }
                        }
                        let mut p = [0i32; 3];
                        p[axis] = slice;
                        p[ua] = i;
                        p[va] = j;
                        let origin = add((p[0], y0 + p[1], p[2]), FACE[f].0);
                        let pts = [
                            scale(origin, 16),
                            scale(add(origin, scale(u, w)), 16),
                            scale(add(add(origin, scale(u, w)), scale(v, h)), 16),
                            scale(add(origin, scale(v, h)), 16),
                        ];
                        let tile = (key >> 1 & 255) as u8;
                        let sky = (key >> 9 & 255) as u8;
                        let blk = ((key >> 17 & 127) << 1 | (key >> 24 & 1)) as u8;
                        quad(&mut m.opaque, pts, face_uv(f, w, h), tile, [(sky, blk); 4], f as u8);
                        i += w;
                    }
                    j += 1;
                }
            }
        }
        // Everything that is not a plain cube.
        for ly in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let (ax, ay, az) = (16 + x, y0 + ly, 16 + z);
                    let id = a.id(ax, ay, az);
                    if id == b::AIR {
                        continue;
                    }
                    let def = content::block(id);
                    if def.shape == Shape::Cube && id != b::GLASS && id != b::CACTUS {
                        continue;
                    }
                    self.special(&mut m, id, (x, ay, z), (ax, ay, az));
                }
            }
        }
        m
    }

    fn special(&self, m: &mut SecMesh, id: u8, (x, y, z): (i32, i32, i32), (ax, ay, az): (i32, i32, i32)) {
        let a = self.a;
        let st = a.state(ax, ay, az);
        let def = content::block(id);
        // Blocks that are not full cubes take the brightest light around them.
        let (mut s, mut bl) = a.light(ax, ay, az);
        for d in DIRS {
            let (ns, nb) = a.light(ax + d.0, ay + d.1, az + d.2);
            if !tables().cull[a.id(ax + d.0, ay + d.1, az + d.2) as usize] {
                s = s.max(ns.saturating_sub(1));
                bl = bl.max(nb.saturating_sub(1));
            }
        }
        let own = ((s as u32 * 17).min(255) as u8, (bl as u32 * 17).min(255) as u8);
        let px = (x * 16, y * 16, z * 16);
        match def.shape {
            Shape::Cube => {
                // Glass and cactus: whole faces, drawn in the cut-out pass.
                let inset = if id == b::CACTUS { 1 } else { 0 };
                for f in 0..6 {
                    let vertical = f == 2 || f == 3;
                    if (id == b::GLASS || vertical) && !self.face_visible(id, ax, ay, az, f) {
                        continue;
                    }
                    let c = if id == b::GLASS { self.corners(ax, ay, az, f) } else { [own; 4] };
                    box_face(&mut m.cutout, px, [inset, 0, inset], [16 - inset, 16, 16 - inset], f, tile_for(id, st, f) as u8, c);
                }
            }
            Shape::Liquid => {
                let level = (st & 7) as i32;
                let height = if a.id(ax, ay + 1, az) == id { 16 } else { (14 - level * 2).max(2) };
                let tile = if id == b::WATER { Tile::Water } else { Tile::Lava } as u8;
                let out = if id == b::WATER { &mut m.water } else { &mut m.opaque };
                for f in 0..6 {
                    let d = DIRS[f];
                    let n = a.id(ax + d.0, ay + d.1, az + d.2);
                    if n == id || tables().cull[n as usize] {
                        continue;
                    }
                    let (ns, nb) = a.light(ax + d.0, ay + d.1, az + d.2);
                    let l = ((ns.max(s) as u32 * 17).min(255) as u8, (nb.max(bl) as u32 * 17).min(255) as u8);
                    let start = out.len();
                    box_face(out, px, [0, 0, 0], [16, height, 16], f, tile, [l; 4]);
                    if f == 2 && id == b::WATER {
                        for v in &mut out[start..] {
                            v.face |= 8;
                        }
                    }
                }
            }
            Shape::Cross => cross(&mut m.cutout, px, def.side as u8, own, 0),
            Shape::Torch => {
                let tile = Tile::Torch as u8;
                let (ox, oz) = match st & 7 {
                    1 => (-5, 0),
                    2 => (5, 0),
                    3 => (0, -5),
                    4 => (0, 5),
                    _ => (0, 0),
                };
                let lift = if st & 7 != 0 { 3 } else { 0 };
                cross(&mut m.cutout, (px.0 + ox, px.1 + lift, px.2 + oz), tile, own, 3);
            }
            Shape::Crop => {
                let tile = [Tile::Wheat0, Tile::Wheat1, Tile::Wheat2, Tile::Wheat3][(st & 3) as usize] as u8;
                for off in [4, 12] {
                    for f in [0usize, 1] {
                        plane_x(&mut m.cutout, px, off, tile, own, f);
                    }
                    for f in [4usize, 5] {
                        plane_z(&mut m.cutout, px, off, tile, own, f);
                    }
                }
            }
            Shape::Ladder => {
                let tile = Tile::Ladder as u8;
                match st & 3 {
                    0 => {
                        plane_x(&mut m.cutout, px, 15, tile, own, 0);
                        plane_x(&mut m.cutout, px, 15, tile, own, 1);
                    }
                    1 => {
                        plane_x(&mut m.cutout, px, 1, tile, own, 0);
                        plane_x(&mut m.cutout, px, 1, tile, own, 1);
                    }
                    2 => {
                        plane_z(&mut m.cutout, px, 15, tile, own, 4);
                        plane_z(&mut m.cutout, px, 15, tile, own, 5);
                    }
                    _ => {
                        plane_z(&mut m.cutout, px, 1, tile, own, 4);
                        plane_z(&mut m.cutout, px, 1, tile, own, 5);
                    }
                }
            }
            Shape::Door => {
                let upper = st & 8 != 0;
                let open = st & 4 != 0;
                let mut facing = st & 3;
                if open {
                    facing = (facing + 1) & 3;
                }
                let tile = if upper { Tile::DoorHigh } else { Tile::DoorLow } as u8;
                let (lo, hi) = match facing {
                    0 => ([13, 0, 0], [16, 16, 16]),
                    1 => ([0, 0, 0], [3, 16, 16]),
                    2 => ([0, 0, 13], [16, 16, 16]),
                    _ => ([0, 0, 0], [16, 16, 3]),
                };
                for f in 0..6 {
                    box_face(&mut m.cutout, px, lo, hi, f, tile, [own; 4]);
                }
            }
            Shape::Fence => {
                let tile = Tile::Fence as u8;
                for f in 0..6 {
                    box_face(&mut m.cutout, px, [6, 0, 6], [10, 16, 10], f, tile, [own; 4]);
                }
                for (dx, dz, lo, hi) in [
                    (1, 0, [10, 0, 7], [16, 0, 9]),
                    (-1, 0, [0, 0, 7], [6, 0, 9]),
                    (0, 1, [7, 0, 10], [9, 0, 16]),
                    (0, -1, [7, 0, 0], [9, 0, 6]),
                ] {
                    let n = a.id(ax + dx, ay, az + dz);
                    if n == b::FENCE || tables().cull[n as usize] {
                        for (y0, y1) in [(6, 9), (12, 15)] {
                            for f in 0..6 {
                                box_face(&mut m.cutout, px, [lo[0], y0, lo[2]], [hi[0], y1, hi[2]], f, tile, [own; 4]);
                            }
                        }
                    }
                }
            }
            Shape::Bed => {
                let head = st & 8 != 0;
                let top = if head { Tile::BedTop } else { Tile::BedFoot } as u8;
                for f in 0..6 {
                    let tile = match f {
                        2 => top,
                        3 => Tile::PlanksOak as u8,
                        _ => Tile::BedSide as u8,
                    };
                    box_face(&mut m.cutout, px, [0, 0, 0], [16, 9, 16], f, tile, [own; 4]);
                }
            }
            Shape::Slab => {
                let (y0, y1) = if st & 1 != 0 { (8, 16) } else { (0, 8) };
                let tile = def.side as u8;
                for f in 0..6 {
                    let d = DIRS[f];
                    let hide = (f == 3 && y0 == 0 || f == 2 && y1 == 16) && a.opaque(ax + d.0, ay + d.1, az + d.2);
                    if hide {
                        continue;
                    }
                    let (ns, nb) = a.light(ax + d.0, ay + d.1, az + d.2);
                    let l = (((ns.max(s)) as u32 * 17).min(255) as u8, ((nb.max(bl)) as u32 * 17).min(255) as u8);
                    box_face(&mut m.opaque, px, [0, y0, 0], [16, y1, 16], f, tile, [l; 4]);
                }
            }
            Shape::Air => {}
        }
    }
}

/// One face of a box from `lo` to `hi` (pixels within the block at `px`).
fn box_face(out: &mut Vec<Vtx>, px: (i32, i32, i32), lo: [i32; 3], hi: [i32; 3], f: usize, tile: u8, light: [(u8, u8); 4]) {
    let (x0, y0, z0) = (px.0 + lo[0], px.1 + lo[1], px.2 + lo[2]);
    let (x1, y1, z1) = (px.0 + hi[0], px.1 + hi[1], px.2 + hi[2]);
    // Texture: the box's own extent within the block, vertical from the top.
    let (u0, u1) = match f {
        0 | 1 => (lo[2], hi[2]),
        _ => (lo[0], hi[0]),
    };
    let (v0, v1) = match f {
        2 | 3 => (lo[2], hi[2]),
        _ => (16 - hi[1], 16 - lo[1]),
    };
    let (p, uv) = match f {
        0 => ([(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)], [(u0, v1), (u0, v0), (u1, v0), (u1, v1)]),
        1 => ([(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)], [(u0, v1), (u1, v1), (u1, v0), (u0, v0)]),
        2 => ([(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)], [(u0, v0), (u0, v1), (u1, v1), (u1, v0)]),
        3 => ([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]),
        4 => ([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], [(u0, v1), (u1, v1), (u1, v0), (u0, v0)]),
        _ => ([(x0, y0, z0), (x0, y1, z0), (x1, y1, z0), (x1, y0, z0)], [(u0, v1), (u0, v0), (u1, v0), (u1, v1)]),
    };
    quad(out, p, uv, tile, light, f as u8);
}

/// Two crossed planes through the block, seen from both sides; `inset` narrows them.
fn cross(out: &mut Vec<Vtx>, px: (i32, i32, i32), tile: u8, light: (u8, u8), inset: i32) {
    let (x0, z0, x1, z1) = (px.0 + 2 + inset, px.2 + 2 + inset, px.0 + 14 - inset, px.2 + 14 - inset);
    let (y0, y1) = (px.1, px.1 + 16);
    let l = [light; 4];
    let uv = [(0, 16), (16, 16), (16, 0), (0, 0)];
    for (a, b2) in [((x0, z0), (x1, z1)), ((x0, z1), (x1, z0))] {
        quad(out, [(a.0, y0, a.1), (b2.0, y0, b2.1), (b2.0, y1, b2.1), (a.0, y1, a.1)], uv, tile, l, 6);
        quad(out, [(b2.0, y0, b2.1), (a.0, y0, a.1), (a.0, y1, a.1), (b2.0, y1, b2.1)], uv, tile, l, 6);
    }
}

fn plane_x(out: &mut Vec<Vtx>, px: (i32, i32, i32), off: i32, tile: u8, light: (u8, u8), f: usize) {
    let x = px.0 + off;
    let (y0, y1, z0, z1) = (px.1, px.1 + 16, px.2, px.2 + 16);
    let l = [light; 4];
    if f == 0 {
        quad(out, [(x, y0, z0), (x, y1, z0), (x, y1, z1), (x, y0, z1)], [(0, 16), (0, 0), (16, 0), (16, 16)], tile, l, 6);
    } else {
        quad(out, [(x, y0, z0), (x, y0, z1), (x, y1, z1), (x, y1, z0)], [(0, 16), (16, 16), (16, 0), (0, 0)], tile, l, 6);
    }
}

fn plane_z(out: &mut Vec<Vtx>, px: (i32, i32, i32), off: i32, tile: u8, light: (u8, u8), f: usize) {
    let z = px.2 + off;
    let (y0, y1, x0, x1) = (px.1, px.1 + 16, px.0, px.0 + 16);
    let l = [light; 4];
    if f == 4 {
        quad(out, [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(0, 16), (16, 16), (16, 0), (0, 0)], tile, l, 6);
    } else {
        quad(out, [(x0, y0, z), (x0, y1, z), (x1, y1, z), (x1, y0, z)], [(0, 16), (0, 0), (16, 0), (16, 16)], tile, l, 6);
    }
}

/// Which pairs of a section's faces are joined by see-through cells.
fn visibility(a: &Area, si: usize) -> u64 {
    let y0 = si as i32 * 16;
    let mut seen = vec![false; 4096];
    let mut all = 0u64;
    let mut stack = Vec::with_capacity(512);
    for start in 0..4096usize {
        if seen[start] {
            continue;
        }
        let (x, y, z) = ((start % 16) as i32, (start / 256) as i32, ((start / 16) % 16) as i32);
        if a.opaque(16 + x, y0 + y, 16 + z) {
            seen[start] = true;
            continue;
        }
        let mut faces = 0u8;
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y, z) = ((i % 16) as i32, (i / 256) as i32, ((i / 16) % 16) as i32);
            for (f, d) in DIRS.iter().enumerate() {
                let (nx, ny, nz) = (x + d.0, y + d.1, z + d.2);
                if !(0..16).contains(&nx) || !(0..16).contains(&ny) || !(0..16).contains(&nz) {
                    faces |= 1 << f;
                    continue;
                }
                let j = (ny * 256 + nz * 16 + nx) as usize;
                if !seen[j] {
                    seen[j] = true;
                    if !a.opaque(16 + nx, y0 + ny, 16 + nz) {
                        stack.push(j);
                    }
                }
            }
        }
        for f1 in 0..6 {
            for f2 in 0..6 {
                if faces & (1 << f1) != 0 && faces & (1 << f2) != 0 {
                    all |= 1 << (f1 * 6 + f2);
                }
            }
        }
    }
    all
}

/// Lights and meshes the center of a 3×3 snapshot.
pub fn build(cx: i32, cz: i32, rev: u32, cols: &[Column; 9]) -> Built {
    let mut area = Area::new(cols);
    area.light_up();
    let light = Arc::new(area.center_light());
    let mesher = Mesher { a: &area };
    let mut secs = Vec::with_capacity(SECTIONS);
    let mut vis = [u64::MAX; SECTIONS];
    for si in 0..SECTIONS {
        if cols[4].sections[si].is_none() {
            secs.push(SecMesh::default());
            continue;
        }
        secs.push(mesher.section(si));
        vis[si] = visibility(&area, si);
    }
    Built { cx, cz, rev, light, secs, vis }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen;

    fn neighborhood(seed: u64, cx: i32, cz: i32) -> [Column; 9] {
        std::array::from_fn(|k| gen::generate(seed, cx + (k % 3) as i32 - 1, cz + (k / 3) as i32 - 1))
    }

    #[test]
    fn a_flat_floor_merges_into_few_quads() {
        let mut cols: [Column; 9] = Default::default();
        for c in cols.iter_mut() {
            for z in 0..16 {
                for x in 0..16 {
                    c.set(x, 10, z, b::STONE, 0);
                }
            }
        }
        let built = build(0, 0, 0, &cols);
        let top_quads = built.secs[0].opaque.chunks(6).filter(|q| q[0].face == 2).count();
        assert!(top_quads <= 4, "{top_quads} top quads for one flat column");
        assert_eq!(built.light[crate::world::lidx(3, 11, 3)] >> 4, 15);
        assert_eq!(built.light[crate::world::lidx(3, 9, 3)] >> 4, 0);
    }

    #[test]
    fn real_terrain_meshes_and_is_lit() {
        let cols = neighborhood(5, 0, 0);
        let t = std::time::Instant::now();
        let built = build(0, 0, 0, &cols);
        let quads: usize = built.secs.iter().map(|s| (s.opaque.len() + s.cutout.len() + s.water.len()) / 6).sum();
        eprintln!("column built in {:?}: {quads} quads", t.elapsed());
        assert!(quads > 50);
    }

    #[test]
    fn a_torch_lights_a_closed_room() {
        let mut cols: [Column; 9] = Default::default();
        for c in cols.iter_mut() {
            for y in 0..40 {
                for z in 0..16 {
                    for x in 0..16 {
                        c.set(x, y, z, b::STONE, 0);
                    }
                }
            }
        }
        for y in 20..23 {
            for z in 5..10 {
                for x in 5..10 {
                    cols[4].set(x, y, z, b::AIR, 0);
                }
            }
        }
        cols[4].set(7, 20, 7, b::TORCH, 0);
        let built = build(0, 0, 0, &cols);
        assert_eq!(built.light[crate::world::lidx(7, 20, 7)] & 15, 14);
        assert_eq!(built.light[crate::world::lidx(5, 20, 5)] & 15, 10);
        assert_eq!(built.light[crate::world::lidx(7, 21, 7)] >> 4, 0);
    }
}
