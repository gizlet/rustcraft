//! Saves under `GIZLET_SAVE_DIR` (on a desktop without it: macOS
//! `~/Library/Application Support/io.gizlet.rustcraft`, Windows
//! `%LOCALAPPDATA%\Rustcraft\saves`, else `./save`).
//!
//! ```text
//! settings.txt
//! worlds/<created>/world.txt     name, seed, gen, mode, difficulty, time, spawn, played
//! worlds/<created>/player.txt    position, health, inventory, milestones…
//! worlds/<created>/columns/<rx>.<rz>/<cx>.<cz>.col   columns the player changed
//! ```
//!
//! Text files hold one `key value…` per line; unknown lines are skipped so
//! older and newer saves both load. Every file is written to `.tmp` and then
//! renamed over the old one, so a crash or power loss never leaves half a file.

use crate::inv::Stack;
use crate::world::{Column, Section, SECTIONS};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn root() -> PathBuf {
    if let Some(d) = std::env::var_os("GIZLET_SAVE_DIR") {
        return PathBuf::from(d);
    }
    if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/io.gizlet.rustcraft");
        }
    } else if cfg!(windows) {
        if let Some(base) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(base).join("Rustcraft").join("saves");
        }
    }
    PathBuf::from("save")
}

pub fn worlds_dir() -> PathBuf {
    root().join("worlds")
}

/// Writes `bytes` to `path` through a temporary file and a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

// ---------------------------------------------------------------- world info

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Survival,
    Creative,
}

#[derive(Clone, Debug)]
pub struct WorldInfo {
    pub dir: PathBuf,
    pub name: String,
    pub seed: u64,
    pub gen: u32,
    pub mode: Mode,
    /// 0 peaceful, 1 normal, 2 hard.
    pub difficulty: u8,
    /// Seconds since the world began (a day is 1200).
    pub time: f64,
    pub spawn: (i32, i32, i32),
    pub played: f64,
    pub look: u8,
    /// Seconds since 1970 when last saved, for sorting.
    pub saved_at: u64,
}

impl WorldInfo {
    pub fn parse(dir: PathBuf, text: &str) -> Option<WorldInfo> {
        let mut w = WorldInfo {
            dir,
            name: String::new(),
            seed: 0,
            gen: 1,
            mode: Mode::Survival,
            difficulty: 1,
            time: 0.0,
            spawn: (0, 70, 0),
            played: 0.0,
            look: 0,
            saved_at: 0,
        };
        let mut seen_seed = false;
        for line in text.lines() {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            match k {
                "name" => w.name = v.to_string(),
                "seed" => {
                    w.seed = v.parse().ok()?;
                    seen_seed = true;
                }
                "gen" => w.gen = v.parse().unwrap_or(1),
                "mode" => w.mode = if v == "creative" { Mode::Creative } else { Mode::Survival },
                "difficulty" => w.difficulty = v.parse::<u8>().unwrap_or(1).min(2),
                "time" => w.time = v.parse().unwrap_or(0.0),
                "spawn" => {
                    let p: Vec<i32> = v.split(' ').filter_map(|s| s.parse().ok()).collect();
                    if p.len() == 3 {
                        w.spawn = (p[0], p[1], p[2]);
                    }
                }
                "played" => w.played = v.parse().unwrap_or(0.0),
                "look" => w.look = v.parse().unwrap_or(0),
                "saved" => w.saved_at = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        seen_seed.then_some(w)
    }

    pub fn text(&self) -> String {
        format!(
            "name {}\nseed {}\ngen {}\nmode {}\ndifficulty {}\ntime {:.2}\nspawn {} {} {}\nplayed {:.0}\nlook {}\nsaved {}\n",
            self.name.replace('\n', " "),
            self.seed,
            self.gen,
            if self.mode == Mode::Creative { "creative" } else { "survival" },
            self.difficulty,
            self.time,
            self.spawn.0,
            self.spawn.1,
            self.spawn.2,
            self.played,
            self.look,
            now_secs(),
        )
    }

    pub fn write(&self) -> io::Result<()> {
        write_atomic(&self.dir.join("world.txt"), self.text().as_bytes())
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Every world in the save folder, most recently played first.
pub fn list_worlds() -> Vec<WorldInfo> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(worlds_dir()) else { return out };
    for e in entries.flatten() {
        let dir = e.path();
        if let Ok(text) = std::fs::read_to_string(dir.join("world.txt")) {
            if let Some(w) = WorldInfo::parse(dir, &text) {
                out.push(w);
            }
        }
    }
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.name.cmp(&b.name)));
    out
}

/// A new world folder named by its creation time.
pub fn new_world_dir() -> PathBuf {
    let base = worlds_dir();
    let stamp = now_secs();
    let mut n = 0;
    loop {
        let dir = base.join(if n == 0 { format!("{stamp}") } else { format!("{stamp}-{n}") });
        if !dir.exists() {
            return dir;
        }
        n += 1;
    }
}

pub fn delete_world(dir: &Path) -> io::Result<()> {
    std::fs::remove_dir_all(dir)
}

pub fn copy_world(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_world(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- binary helpers

#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn stack(&mut self, s: &Stack) {
        self.u16(s.id);
        self.u8(s.n);
        self.u16(s.dmg);
    }
}

pub struct In<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, p: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.take(4).map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn stack(&mut self) -> Option<Stack> {
        Some(Stack { id: self.u16()?, n: self.u8()?, dmg: self.u16()? })
    }
    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        self.take(n)
    }
}

// ---------------------------------------------------------------- columns

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Furnace {
    pub input: Stack,
    pub fuel: Stack,
    pub output: Stack,
    /// Seconds of burning left from the current fuel, and its total.
    pub burn: f32,
    pub burn_max: f32,
    /// Seconds spent on the current item.
    pub progress: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockEntity {
    Chest(Vec<Stack>),
    Furnace(Furnace),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MobSave {
    pub kind: u8,
    pub pos: (f32, f32, f32),
    pub yaw: f32,
    pub health: f32,
    pub flags: u8,
    pub age: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemSave {
    pub stack: Stack,
    pub pos: (f32, f32, f32),
    pub age: f32,
}

/// What a column holds besides blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnExtra {
    /// Block entities by column-local position.
    pub blocks: Vec<((u8, u8, u8), BlockEntity)>,
    pub mobs: Vec<MobSave>,
    pub items: Vec<ItemSave>,
}

const MAGIC: &[u8; 4] = b"GZC1";

pub fn column_path(dir: &Path, cx: i32, cz: i32) -> PathBuf {
    dir.join("columns").join(format!("{}.{}", cx.div_euclid(32), cz.div_euclid(32))).join(format!("{cx}.{cz}.col"))
}

pub fn encode_column(col: &Column, extra: &ColumnExtra) -> Vec<u8> {
    let mut o = Out::default();
    o.0.extend_from_slice(MAGIC);
    o.u8(1);
    for s in &col.sections {
        match s {
            None => o.u8(0),
            Some(s) => {
                o.u8(1);
                let mut raw = Vec::with_capacity(8192);
                raw.extend_from_slice(&s.blocks);
                raw.extend_from_slice(&s.state);
                let packed = lz4_flex::compress_prepend_size(&raw);
                o.u32(packed.len() as u32);
                o.0.extend_from_slice(&packed);
            }
        }
    }
    o.u32(extra.blocks.len() as u32);
    for ((x, y, z), be) in &extra.blocks {
        o.u8(*x);
        o.u8(*y);
        o.u8(*z);
        match be {
            BlockEntity::Chest(slots) => {
                o.u8(0);
                o.u8(slots.len() as u8);
                for s in slots {
                    o.stack(s);
                }
            }
            BlockEntity::Furnace(f) => {
                o.u8(1);
                o.stack(&f.input);
                o.stack(&f.fuel);
                o.stack(&f.output);
                o.f32(f.burn);
                o.f32(f.burn_max);
                o.f32(f.progress);
            }
        }
    }
    o.u32(extra.mobs.len() as u32);
    for m in &extra.mobs {
        o.u8(m.kind);
        o.f32(m.pos.0);
        o.f32(m.pos.1);
        o.f32(m.pos.2);
        o.f32(m.yaw);
        o.f32(m.health);
        o.u8(m.flags);
        o.f32(m.age);
    }
    o.u32(extra.items.len() as u32);
    for it in &extra.items {
        o.stack(&it.stack);
        o.f32(it.pos.0);
        o.f32(it.pos.1);
        o.f32(it.pos.2);
        o.f32(it.age);
    }
    o.0
}

pub fn decode_column(bytes: &[u8]) -> Option<(Column, ColumnExtra)> {
    let mut i = In::new(bytes);
    if i.bytes(4)? != MAGIC || i.u8()? != 1 {
        return None;
    }
    let mut col = Column::default();
    for si in 0..SECTIONS {
        if i.u8()? == 1 {
            let n = i.u32()? as usize;
            let raw = lz4_flex::decompress_size_prepended(i.bytes(n)?).ok()?;
            if raw.len() != 8192 {
                return None;
            }
            let mut s = Section::new();
            s.blocks.copy_from_slice(&raw[..4096]);
            s.state.copy_from_slice(&raw[4096..]);
            col.sections[si] = Some(Arc::new(s));
        }
    }
    let mut extra = ColumnExtra::default();
    for _ in 0..i.u32()? {
        let pos = (i.u8()?, i.u8()?, i.u8()?);
        let be = match i.u8()? {
            0 => {
                let n = i.u8()? as usize;
                let mut slots = Vec::with_capacity(n);
                for _ in 0..n {
                    slots.push(i.stack()?);
                }
                BlockEntity::Chest(slots)
            }
            _ => BlockEntity::Furnace(Furnace {
                input: i.stack()?,
                fuel: i.stack()?,
                output: i.stack()?,
                burn: i.f32()?,
                burn_max: i.f32()?,
                progress: i.f32()?,
            }),
        };
        extra.blocks.push((pos, be));
    }
    for _ in 0..i.u32()? {
        extra.mobs.push(MobSave {
            kind: i.u8()?,
            pos: (i.f32()?, i.f32()?, i.f32()?),
            yaw: i.f32()?,
            health: i.f32()?,
            flags: i.u8()?,
            age: i.f32()?,
        });
    }
    for _ in 0..i.u32()? {
        extra.items.push(ItemSave { stack: i.stack()?, pos: (i.f32()?, i.f32()?, i.f32()?), age: i.f32()? });
    }
    Some((col, extra))
}

pub fn read_column(dir: &Path, cx: i32, cz: i32) -> Option<(Column, ColumnExtra)> {
    let bytes = std::fs::read(column_path(dir, cx, cz)).ok()?;
    match decode_column(&bytes) {
        Some(c) => Some(c),
        None => {
            eprintln!("rustcraft: column {cx},{cz} is unreadable and will be generated again");
            None
        }
    }
}

// ---------------------------------------------------------------- the IO thread

pub enum Write {
    File(PathBuf, Vec<u8>),
    /// Reply once everything before it is written.
    Flush(std::sync::mpsc::Sender<io::Result<()>>),
}

/// A thread that writes files in order, so saving never blocks a frame.
pub struct Writer {
    tx: Option<std::sync::mpsc::Sender<Write>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Writer {
    pub fn new() -> Writer {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        let thread = std::thread::Builder::new()
            .name("rustcraft-io".into())
            .spawn(move || {
                let mut last: io::Result<()> = Ok(());
                for w in rx {
                    match w {
                        Write::File(path, bytes) => {
                            if let Err(e) = write_atomic(&path, &bytes) {
                                eprintln!("rustcraft: could not write {}: {e}", path.display());
                                last = Err(e);
                            }
                        }
                        Write::Flush(reply) => {
                            let _ = reply.send(std::mem::replace(&mut last, Ok(())));
                        }
                    }
                }
            })
            .expect("io thread");
        Writer { tx: Some(tx), thread: Some(thread) }
    }

    pub fn write(&self, path: PathBuf, bytes: Vec<u8>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Write::File(path, bytes));
        }
    }

    /// Waits until every queued file is written; the first error since the last flush.
    pub fn flush(&self) -> io::Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(q) = &self.tx {
            let _ = q.send(Write::Flush(tx));
        }
        rx.recv().unwrap_or(Ok(()))
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::b;

    #[test]
    fn columns_round_trip() {
        let mut col = crate::gen::generate(9, 2, 2);
        col.set(3, 90, 3, b::CHEST, 2);
        let extra = ColumnExtra {
            blocks: vec![((3, 90, 3), BlockEntity::Chest(vec![Stack::of(b::DIRT as u16, 5); 27]))],
            mobs: vec![MobSave { kind: 1, pos: (1.0, 2.0, 3.0), yaw: 0.5, health: 7.0, flags: 2, age: 9.0 }],
            items: vec![ItemSave { stack: Stack::of(b::SAND as u16, 3), pos: (4.0, 5.0, 6.0), age: 1.0 }],
        };
        let bytes = encode_column(&col, &extra);
        let (back, e2) = decode_column(&bytes).unwrap();
        assert_eq!(e2, extra);
        for y in 0..128 {
            for z in 0..16 {
                for x in 0..16 {
                    assert_eq!(col.get(x, y, z), back.get(x, y, z));
                    assert_eq!(col.state(x, y, z), back.state(x, y, z));
                }
            }
        }
        assert!(decode_column(&bytes[..bytes.len() - 3]).is_none());
    }

    #[test]
    fn world_info_round_trips_and_skips_unknown_lines() {
        let w = WorldInfo::parse(PathBuf::from("x"), "name My world\nseed 12345\nfuture thing\nmode creative\nspawn 1 2 3\n").unwrap();
        assert_eq!(w.name, "My world");
        assert_eq!(w.mode, Mode::Creative);
        let again = WorldInfo::parse(PathBuf::from("x"), &w.text()).unwrap();
        assert_eq!(again.seed, 12345);
        assert_eq!(again.spawn, (1, 2, 3));
    }
}
