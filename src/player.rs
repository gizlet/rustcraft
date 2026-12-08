//! Moving bodies through the blocks: the player and the creatures share
//! these box collisions. Also the voxel ray cast used to aim.

use crate::content::{self, b, Shape};
use crate::math::{v3, V3};
use crate::world::World;

/// The collision boxes of a block, in block units relative to its corner.
pub fn boxes(world: &World, x: i32, y: i32, z: i32, out: &mut Vec<(V3, V3)>) {
    let id = world.get(x, y, z);
    let d = content::block(id);
    if !d.solid {
        return;
    }
    let st = world.state(x, y, z);
    let full = (v3(0.0, 0.0, 0.0), v3(1.0, 1.0, 1.0));
    match d.shape {
        Shape::Slab => {
            if st & 1 != 0 {
                out.push((v3(0.0, 0.5, 0.0), v3(1.0, 1.0, 1.0)));
            } else {
                out.push((v3(0.0, 0.0, 0.0), v3(1.0, 0.5, 1.0)));
            }
        }
        Shape::Bed => out.push((v3(0.0, 0.0, 0.0), v3(1.0, 0.5625, 1.0))),
        Shape::Fence => out.push((v3(0.25, 0.0, 0.25), v3(0.75, 1.5, 0.75))),
        Shape::Door => {
            let t = 3.0 / 16.0;
            out.push(match content::door_panel(st) {
                0 => (v3(1.0 - t, 0.0, 0.0), v3(1.0, 1.0, 1.0)),
                1 => (v3(0.0, 0.0, 0.0), v3(t, 1.0, 1.0)),
                2 => (v3(0.0, 0.0, 1.0 - t), v3(1.0, 1.0, 1.0)),
                _ => (v3(0.0, 0.0, 0.0), v3(1.0, 1.0, t)),
            });
        }
        _ if id == b::CACTUS => out.push((v3(1.0 / 16.0, 0.0, 1.0 / 16.0), v3(15.0 / 16.0, 1.0, 15.0 / 16.0))),
        _ => out.push(full),
    }
}

/// A moving box: feet at `pos`, `half` wide each way, `height` tall.
#[derive(Clone, Debug)]
pub struct Body {
    pub pos: V3,
    pub vel: V3,
    pub half: f32,
    pub height: f32,
    pub on_ground: bool,
    pub in_water: bool,
    pub head_in_water: bool,
    pub in_lava: bool,
    pub on_ladder: bool,
    /// Hit a wall horizontally during the last move.
    pub bumped: bool,
    /// The highest y since leaving the ground, for fall damage.
    pub fall_from: f32,
}

impl Body {
    pub fn new(pos: V3, half: f32, height: f32) -> Body {
        Body {
            pos,
            vel: V3::ZERO,
            half,
            height,
            on_ground: false,
            in_water: false,
            head_in_water: false,
            in_lava: false,
            on_ladder: false,
            bumped: false,
            fall_from: pos.y,
        }
    }

    pub fn lo(&self) -> V3 {
        v3(self.pos.x - self.half, self.pos.y, self.pos.z - self.half)
    }
    pub fn hi(&self) -> V3 {
        v3(self.pos.x + self.half, self.pos.y + self.height, self.pos.z + self.half)
    }

    fn collide(&self, world: &World, lo: V3, hi: V3, buf: &mut Vec<(V3, V3)>) -> bool {
        let (x0, y0, z0) = (lo.x.floor() as i32, lo.y.floor() as i32 - 1, lo.z.floor() as i32);
        let (x1, y1, z1) = (hi.x.floor() as i32, hi.y.floor() as i32, hi.z.floor() as i32);
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    buf.clear();
                    boxes(world, x, y, z, buf);
                    for (a, b2) in buf.iter() {
                        let (bl, bh) = (v3(x as f32, y as f32, z as f32) + *a, v3(x as f32, y as f32, z as f32) + *b2);
                        if lo.x < bh.x && hi.x > bl.x && lo.y < bh.y && hi.y > bl.y && lo.z < bh.z && hi.z > bl.z {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Whether the body overlaps any solid block now.
    pub fn stuck(&self, world: &World) -> bool {
        let mut buf = Vec::new();
        let e = 0.001;
        self.collide(world, self.lo() + v3(e, e, e), self.hi() - v3(e, e, e), &mut buf)
    }

    /// Moves by `vel * dt` one axis at a time, stopping at blocks. With
    /// `careful`, it will not step off an edge it stands on (sneaking).
    /// Moves by the velocity for `dt`, in steps of at most 0.4 blocks so
    /// that nothing passes through a block in a slow frame.
    pub fn step(&mut self, world: &World, dt: f32, careful: bool) {
        let fastest = self.vel.x.abs().max(self.vel.y.abs()).max(self.vel.z.abs()) * dt;
        let n = ((fastest / 0.4).ceil() as usize).clamp(1, 64);
        let (mut bumped, mut landed) = (false, false);
        for _ in 0..n {
            self.step_once(world, dt / n as f32, careful);
            bumped |= self.bumped;
            landed |= self.on_ground;
        }
        self.bumped = bumped;
        // Landing in one step counts for the frame: the later steps, with no
        // fall left, do not touch the floor.
        self.on_ground = landed;
    }

    fn step_once(&mut self, world: &World, dt: f32, careful: bool) {
        let mut buf = Vec::with_capacity(4);
        let e = 0.001;
        let was_on_ground = self.on_ground;
        self.bumped = false;
        // Vertical.
        let dy = self.vel.y * dt;
        let mut ny = self.pos.y + dy;
        let lo = v3(self.pos.x - self.half + e, ny, self.pos.z - self.half + e);
        let hi = v3(self.pos.x + self.half - e, ny + self.height, self.pos.z + self.half - e);
        self.on_ground = false;
        if self.collide(world, lo, hi, &mut buf) {
            if dy < 0.0 {
                // Land on the highest surface below: search down in small steps.
                let mut y = self.pos.y;
                let target = ny;
                let stepv = 1.0 / 32.0;
                while y - stepv > target {
                    let l2 = v3(lo.x, y - stepv, lo.z);
                    let h2 = v3(hi.x, y - stepv + self.height, hi.z);
                    if self.collide(world, l2, h2, &mut buf) {
                        break;
                    }
                    y -= stepv;
                }
                ny = y;
                self.on_ground = true;
            } else {
                ny = self.pos.y;
            }
            self.vel.y = 0.0;
        }
        self.pos.y = ny;
        // Horizontal, x then z.
        for axis in 0..2 {
            let d = if axis == 0 { self.vel.x * dt } else { self.vel.z * dt };
            if d == 0.0 {
                continue;
            }
            let mut p = self.pos;
            if axis == 0 {
                p.x += d;
            } else {
                p.z += d;
            }
            let lo = v3(p.x - self.half + e, p.y + e, p.z - self.half + e);
            let hi = v3(p.x + self.half - e, p.y + self.height - e, p.z + self.half - e);
            if self.collide(world, lo, hi, &mut buf) {
                self.bumped = true;
                if axis == 0 {
                    self.vel.x = 0.0;
                } else {
                    self.vel.z = 0.0;
                }
                continue;
            }
            if careful && (was_on_ground || self.on_ground) {
                // Keep some floor under the feet.
                let below_lo = v3(lo.x, p.y - 0.6, lo.z);
                let below_hi = v3(hi.x, p.y - e, hi.z);
                if !self.collide(world, below_lo, below_hi, &mut buf) {
                    if axis == 0 {
                        self.vel.x = 0.0;
                    } else {
                        self.vel.z = 0.0;
                    }
                    continue;
                }
            }
            self.pos = p;
        }
        // What the body is in.
        let (fx, fz) = (self.pos.x.floor() as i32, self.pos.z.floor() as i32);
        let feet = world.get(fx, self.pos.y.floor() as i32, fz);
        let waist = world.get(fx, (self.pos.y + 0.8).floor() as i32, fz);
        let head = world.get(fx, (self.pos.y + self.height * 0.9).floor() as i32, fz);
        self.in_water = feet == b::WATER || waist == b::WATER;
        self.head_in_water = head == b::WATER;
        self.in_lava = feet == b::LAVA || waist == b::LAVA;
        self.on_ladder = feet == b::LADDER || waist == b::LADDER;
    }
}

/// What the aim ray hits: the block, the face's normal and the distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub pos: (i32, i32, i32),
    pub normal: (i32, i32, i32),
    pub dist: f32,
}

/// Walks the grid from `from` along `dir` up to `reach` blocks and returns
/// the first block that can be aimed at. Liquids count only with `liquids`.
pub fn ray(world: &World, from: V3, dir: V3, reach: f32, liquids: bool) -> Option<Hit> {
    let dir = dir.norm();
    let (mut x, mut y, mut z) = from.floor_i();
    let step = |d: f32| if d > 0.0 { 1 } else { -1 };
    let (sx, sy, sz) = (step(dir.x), step(dir.y), step(dir.z));
    let next = |p: f32, d: f32| {
        if d > 0.0 {
            (p.floor() + 1.0 - p) / d
        } else if d < 0.0 {
            (p - p.floor()) / -d
        } else {
            f32::INFINITY
        }
    };
    let (mut tx, mut ty, mut tz) = (next(from.x, dir.x), next(from.y, dir.y), next(from.z, dir.z));
    let (dx, dy, dz) = (
        if dir.x != 0.0 { 1.0 / dir.x.abs() } else { f32::INFINITY },
        if dir.y != 0.0 { 1.0 / dir.y.abs() } else { f32::INFINITY },
        if dir.z != 0.0 { 1.0 / dir.z.abs() } else { f32::INFINITY },
    );
    let mut normal = (0, 0, 0);
    let mut t = 0.0;
    while t <= reach {
        let id = world.get(x, y, z);
        let aimable = id != b::AIR && (liquids || !content::is_liquid(id));
        if aimable {
            if liquids && content::is_liquid(id) && world.state(x, y, z) & 7 != 0 {
                // Only still liquid can be scooped.
            } else {
                return Some(Hit { pos: (x, y, z), normal, dist: t });
            }
        }
        if tx < ty && tx < tz {
            x += sx;
            t = tx;
            tx += dx;
            normal = (-sx, 0, 0);
        } else if ty < tz {
            y += sy;
            t = ty;
            ty += dy;
            normal = (0, -sy, 0);
        } else {
            z += sz;
            t = tz;
            tz += dz;
            normal = (0, 0, -sz);
        }
    }
    None
}

/// Distance along a ray to a box, if it hits.
pub fn ray_box(from: V3, dir: V3, lo: V3, hi: V3) -> Option<f32> {
    let mut tmin: f32 = 0.0;
    let mut tmax = f32::INFINITY;
    for (o, d, l, h) in [(from.x, dir.x, lo.x, hi.x), (from.y, dir.y, lo.y, hi.y), (from.z, dir.z, lo.z, hi.z)] {
        if d.abs() < 1e-8 {
            if o < l || o > h {
                return None;
            }
        } else {
            let (mut a, mut b2) = ((l - o) / d, (h - o) / d);
            if a > b2 {
                std::mem::swap(&mut a, &mut b2);
            }
            tmin = tmin.max(a);
            tmax = tmax.min(b2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some(tmin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Column, Slot};

    fn flat() -> World {
        let mut w = World::default();
        for cx in -1..=1 {
            for cz in -1..=1 {
                let mut c = Column::default();
                for z in 0..16 {
                    for x in 0..16 {
                        c.set(x, 63, z, b::STONE, 0);
                    }
                }
                w.cols.insert((cx, cz), Slot { col: c, light: None, modified: false, dirty: false, things: false, saved_in: 0, rev: 0 });
            }
        }
        w
    }

    #[test]
    fn falling_body_lands_on_the_floor() {
        let w = flat();
        let mut body = Body::new(v3(0.5, 70.0, 0.5), 0.3, 1.8);
        for _ in 0..200 {
            body.vel.y -= 28.0 / 60.0;
            body.step(&w, 1.0 / 60.0, false);
        }
        assert!(body.on_ground);
        assert!((body.pos.y - 64.0).abs() < 0.05, "y {}", body.pos.y);
    }

    #[test]
    fn slow_frames_do_not_fall_through_a_thin_floor() {
        let w = flat();
        for dt in [0.05, 0.1] {
            // Feet at y 66, falling at the terminal −60 blocks a second: one
            // frame would carry them past the floor at y 63.
            let mut body = Body::new(v3(0.5, 66.0, 0.5), 0.3, 1.8);
            body.vel.y = -60.0;
            body.step(&w, dt, false);
            assert!(body.on_ground, "dt {dt}");
            assert!((body.pos.y - 64.0).abs() < 0.05, "dt {dt}: y {}", body.pos.y);
        }
    }

    #[test]
    fn open_doors_turn_a_quarter_and_clear_the_doorway() {
        let mut w = flat();
        let mut out = Vec::new();
        for facing in 0..4u8 {
            w.set(2, 64, 2, b::DOOR, facing);
            out.clear();
            boxes(&w, 2, 64, 2, &mut out);
            let (lo, hi) = out[0];
            let closed_x = hi.x - lo.x < 0.5;
            w.set(2, 64, 2, b::DOOR, facing | 4);
            out.clear();
            boxes(&w, 2, 64, 2, &mut out);
            let (lo, hi) = out[0];
            let open_x = hi.x - lo.x < 0.5;
            assert_ne!(closed_x, open_x, "facing {facing}: an open door stays in the same plane");
            // Open, it leaves a one-block corridor through the doorway free.
            let thin = if open_x { hi.x - lo.x } else { hi.z - lo.z };
            assert!(thin < 0.2, "facing {facing}");
        }
    }

    #[test]
    fn ray_finds_the_floor_and_its_face() {
        let w = flat();
        let hit = ray(&w, v3(0.5, 65.6, 0.5), v3(0.0, -1.0, 0.2), 5.0, false).unwrap();
        assert_eq!(hit.pos.1, 63);
        assert_eq!(hit.normal, (0, 1, 0));
    }

    #[test]
    fn sneaking_stops_at_the_edge() {
        let mut w = flat();
        for z in -16..32 {
            for x in 1..32 {
                w.set(x, 63, z, b::AIR, 0);
            }
        }
        let mut body = Body::new(v3(0.5, 64.0, 0.5), 0.3, 1.8);
        body.on_ground = true;
        for _ in 0..60 {
            body.vel = v3(2.0, -1.0, 0.0);
            body.step(&w, 1.0 / 60.0, true);
        }
        assert!(body.pos.x < 1.31, "walked off to {}", body.pos.x);
    }
}
