//! The block world: columns of 16×16×128 blocks in eight 16³ sections, kept
//! in memory around the player. Sections are shared (`Arc`) so worker
//! threads can read a snapshot while the game edits: an edit copies a section
//! only when a worker still holds it.

use crate::content::{self, b};
use std::collections::HashMap;
use std::sync::Arc;

pub const W: i32 = 16;
pub const H: i32 = 128;
pub const SECTIONS: usize = 8;
pub const SEA: i32 = 48;
pub const LIMIT: i32 = 100_000;

#[derive(Clone)]
pub struct Section {
    pub blocks: [u8; 4096],
    pub state: [u8; 4096],
}

impl Section {
    pub fn new() -> Section {
        Section { blocks: [0; 4096], state: [0; 4096] }
    }
    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|&b| b == 0)
    }
}

#[inline]
pub fn sidx(x: i32, y: i32, z: i32) -> usize {
    ((y as usize & 15) * 16 + z as usize) * 16 + x as usize
}

/// One column's blocks. `None` sections are all air.
#[derive(Clone, Default)]
pub struct Column {
    pub sections: [Option<Arc<Section>>; SECTIONS],
}

impl Column {
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..H).contains(&y) {
            return if y < 0 { b::BEDROCK } else { b::AIR };
        }
        match &self.sections[(y >> 4) as usize] {
            Some(s) => s.blocks[sidx(x, y, z)],
            None => b::AIR,
        }
    }
    #[inline]
    pub fn state(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..H).contains(&y) {
            return 0;
        }
        match &self.sections[(y >> 4) as usize] {
            Some(s) => s.state[sidx(x, y, z)],
            None => 0,
        }
    }
    pub fn set(&mut self, x: i32, y: i32, z: i32, id: u8, state: u8) {
        if !(0..H).contains(&y) {
            return;
        }
        let slot = &mut self.sections[(y >> 4) as usize];
        if slot.is_none() {
            if id == b::AIR {
                return;
            }
            *slot = Some(Arc::new(Section::new()));
        }
        let s = Arc::make_mut(slot.as_mut().unwrap());
        let i = sidx(x, y, z);
        s.blocks[i] = id;
        s.state[i] = state;
    }
    /// The highest non-air y + 1, or 0.
    pub fn top(&self) -> i32 {
        for si in (0..SECTIONS).rev() {
            if let Some(s) = &self.sections[si] {
                for y in (0..16).rev() {
                    let row = &s.blocks[y * 256..y * 256 + 256];
                    if row.iter().any(|&b| b != 0) {
                        return (si as i32) * 16 + y as i32 + 1;
                    }
                }
            }
        }
        0
    }
    /// Drops sections that became all air.
    pub fn compact(&mut self) {
        for s in &mut self.sections {
            if s.as_ref().is_some_and(|s| s.is_empty()) {
                *s = None;
            }
        }
    }
}

/// Light of one column: `sky << 4 | block`, index `(y * 16 + z) * 16 + x`.
pub type Light = [u8; 16 * 16 * 128];

#[inline]
pub fn lidx(x: i32, y: i32, z: i32) -> usize {
    ((y as usize) * 16 + z as usize) * 16 + x as usize
}

pub struct Slot {
    pub col: Column,
    pub light: Option<Arc<Light>>,
    /// Changed since it was generated: it is saved.
    pub modified: bool,
    /// Changed since the last save.
    pub dirty: bool,
    /// Its file holds block entities, creatures or items: when they go, it is written again.
    pub things: bool,
    /// The save it last went out in (0 for none): until the writer has that
    /// one on disk, unloading keeps the column in memory.
    pub saved_in: u64,
    /// Bumped at each change; meshes built from an older revision are stale.
    pub rev: u32,
}

#[derive(Default)]
pub struct World {
    pub cols: HashMap<(i32, i32), Slot>,
}

#[inline]
pub fn split(v: i32) -> (i32, i32) {
    (v.div_euclid(W), v.rem_euclid(W))
}

impl World {
    pub fn column(&self, cx: i32, cz: i32) -> Option<&Slot> {
        self.cols.get(&(cx, cz))
    }

    pub fn loaded(&self, x: i32, z: i32) -> bool {
        self.cols.contains_key(&(x.div_euclid(W), z.div_euclid(W)))
    }

    /// The block at a position; unloaded places read as stone (solid, safe).
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        let (cx, lx) = split(x);
        let (cz, lz) = split(z);
        match self.cols.get(&(cx, cz)) {
            Some(s) => s.col.get(lx, y, lz),
            None => {
                if y < 0 {
                    b::BEDROCK
                } else if y >= H {
                    b::AIR
                } else {
                    b::STONE
                }
            }
        }
    }

    #[inline]
    pub fn state(&self, x: i32, y: i32, z: i32) -> u8 {
        let (cx, lx) = split(x);
        let (cz, lz) = split(z);
        self.cols.get(&(cx, cz)).map_or(0, |s| s.col.state(lx, y, lz))
    }

    pub fn light(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if y >= H {
            return (15, 0);
        }
        if y < 0 {
            return (0, 0);
        }
        let (cx, lx) = split(x);
        let (cz, lz) = split(z);
        match self.cols.get(&(cx, cz)).and_then(|s| s.light.as_ref()) {
            Some(l) => {
                let v = l[lidx(lx, y, lz)];
                (v >> 4, v & 15)
            }
            None => (15, 0),
        }
    }

    /// Sets a block. Returns false where nothing is loaded.
    pub fn set(&mut self, x: i32, y: i32, z: i32, id: u8, state: u8) -> bool {
        if !(0..H).contains(&y) {
            return false;
        }
        let (cx, lx) = split(x);
        let (cz, lz) = split(z);
        let Some(s) = self.cols.get_mut(&(cx, cz)) else { return false };
        s.col.set(lx, y, lz, id, state);
        s.modified = true;
        s.dirty = true;
        s.rev = s.rev.wrapping_add(1);
        true
    }

    pub fn set_state(&mut self, x: i32, y: i32, z: i32, state: u8) -> bool {
        let id = self.get(x, y, z);
        self.set(x, y, z, id, state)
    }

    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        content::block(self.get(x, y, z)).solid
    }

    /// Bumps the revision of the columns around a position so their meshes
    /// (whose borders and light may show it) are rebuilt.
    pub fn touch_around(&mut self, x: i32, z: i32) {
        let (cx, lx) = split(x);
        let (cz, lz) = split(z);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let near = (dx == 0 || (dx < 0 && lx <= 14) || (dx > 0 && lx >= 1))
                    && (dz == 0 || (dz < 0 && lz <= 14) || (dz > 0 && lz >= 1));
                if (dx, dz) != (0, 0) && !near {
                    continue;
                }
                if let Some(s) = self.cols.get_mut(&(cx + dx, cz + dz)) {
                    s.rev = s.rev.wrapping_add(1);
                }
            }
        }
    }

    /// The y of the highest block that stops movement at (x, z), or `None`.
    pub fn ground(&self, x: i32, z: i32) -> Option<i32> {
        (0..H).rev().find(|&y| {
            let id = self.get(x, y, z);
            content::block(id).solid || content::is_liquid(id)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_set_get_and_copy_on_write() {
        let mut c = Column::default();
        c.set(3, 70, 4, b::STONE, 0);
        let snapshot = c.clone();
        c.set(3, 70, 4, b::DIRT, 0);
        assert_eq!(c.get(3, 70, 4), b::DIRT);
        assert_eq!(snapshot.get(3, 70, 4), b::STONE);
        assert_eq!(c.top(), 71);
        c.set(3, 70, 4, b::AIR, 0);
        c.compact();
        assert!(c.sections[4].is_none());
    }

    #[test]
    fn negative_coordinates_split() {
        assert_eq!(split(-1), (-1, 15));
        assert_eq!(split(16), (1, 0));
    }
}
