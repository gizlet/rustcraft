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

#[cfg(target_os = "emscripten")]
pub fn root() -> PathBuf {
    PathBuf::from("/save")
}

#[cfg(not(target_os = "emscripten"))]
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

#[cfg(target_os = "emscripten")]
extern "C" {
    fn rc_restore_save() -> i32;
    fn rc_submit_save(scope: *const u8, len: usize) -> i32;
    fn rc_roll_back_save(scope: *const u8, len: usize) -> i32;
    fn rc_random_id(out: *mut u8);
}

#[cfg(target_os = "emscripten")]
fn browser_result(status: i32) -> io::Result<()> {
    let message = match status {
        0 => return Ok(()),
        1 => "The browser save is damaged or from an unsupported version.",
        2 => "Browser save storage is full.",
        3 => "Browser save storage is unavailable.",
        4 => "The save changed in another tab. Reload before saving.",
        _ => "Could not restore the browser save folder. Reload before saving.",
    };
    Err(io::Error::other(message))
}

/// The shell waits for the input SDK's `ready` before Rust starts. On an error the
/// caller stops startup, keeping a damaged or unavailable save untouched.
#[cfg(target_os = "emscripten")]
pub fn restore_browser() -> io::Result<()> {
    browser_result(unsafe { rc_restore_save() })
}

/// In MEMFS each complete mutation submits one snapshot. On a known failure,
/// restore the previous snapshot before another operation can publish this tree.
/// In the hosted player submission hands the snapshot to the parent frame. The
/// SDK has no acknowledgement of the parent's write to browser storage.
fn transaction<T>(_scope: &Path, change: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    let result = change();
    #[cfg(target_os = "emscripten")]
    let result = {
        let scope = _scope.as_os_str().as_encoded_bytes();
        let result = result.and_then(|value| browser_result(unsafe { rc_submit_save(scope.as_ptr(), scope.len()) }).map(|()| value));
        if result.is_err() {
            browser_result(unsafe { rc_roll_back_save(scope.as_ptr(), scope.len()) })?;
        }
        result
    };
    result
}

pub fn write_settings(bytes: &[u8]) -> io::Result<()> {
    let path = root().join("settings.txt");
    transaction(&path, || write_atomic(&path, bytes))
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
        // On the web the guest snapshot, not fsync of MEMFS, persists the tree.
        #[cfg(not(target_os = "emscripten"))]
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
        transaction(&self.dir, || write_atomic(&self.dir.join("world.txt"), self.text().as_bytes()))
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
        // Best effort; opening the world tries again and refuses on failure.
        if let Err(e) = recover(&dir) {
            eprintln!("rustcraft: could not finish the last save of {}: {e}", dir.display());
        }
        if let Ok(text) = std::fs::read_to_string(dir.join("world.txt")) {
            if let Some(w) = WorldInfo::parse(dir, &text) {
                out.push(w);
            }
        }
    }
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(a.name.cmp(&b.name)));
    out
}

/// A browser session cannot see worlds created by other open sessions. Give
/// each new world a random 128-bit ID so concurrent creations have separate keys.
#[cfg(target_os = "emscripten")]
pub fn new_world_dir() -> PathBuf {
    let mut bytes = [0u8; 16];
    unsafe { rc_random_id(bytes.as_mut_ptr()) };
    worlds_dir().join(u128::from_le_bytes(bytes).to_string())
}

/// A new world folder named by its creation time.
#[cfg(not(target_os = "emscripten"))]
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
    transaction(dir, || std::fs::remove_dir_all(dir))
}

/// Publishes the copy and its new name together. On failure the original stays
/// in place and no partial copy appears in the world list.
pub fn copy_named_world(src: &WorldInfo, to: &Path, name: String) -> io::Result<()> {
    recover(&src.dir)?;
    transaction(to, || {
        std::fs::create_dir(to)?;
        let mut info = src.clone();
        info.dir = to.to_path_buf();
        info.name = name;
        let result = copy_world(&src.dir, to).and_then(|()| write_atomic(&to.join("world.txt"), info.text().as_bytes()));
        if result.is_err() {
            std::fs::remove_dir_all(to)?;
        }
        result
    })
}

fn copy_world(from: &Path, to: &Path) -> io::Result<()> {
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
        let end = self.p.checked_add(n)?;
        let s = self.b.get(self.p..end)?;
        self.p = end;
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
            let packed = i.bytes(n)?;
            // Check the uncompressed size before letting a corrupt file allocate
            // arbitrary amounts of memory, especially on wasm32.
            if packed.get(..4)? != 8192u32.to_le_bytes() {
                return None;
            }
            let raw = lz4_flex::decompress_size_prepended(packed).ok()?;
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

/// Why a column file that exists could not be loaded.
#[derive(Debug)]
pub enum ReadError {
    /// Reading it failed; it may work later.
    Io(io::Error),
    /// A later version of the game wrote it.
    Newer,
    /// It is damaged.
    Damaged,
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ReadError::Io(e) => write!(f, "{e}"),
            ReadError::Newer => write!(f, "written by a newer version"),
            ReadError::Damaged => write!(f, "damaged"),
        }
    }
}

/// A saved column: `None` when it has no file (it is generated), an error
/// when it has one that cannot be loaded (it must never be generated over).
pub fn read_column(dir: &Path, cx: i32, cz: i32) -> Result<Option<(Column, ColumnExtra)>, ReadError> {
    let bytes = match std::fs::read(column_path(dir, cx, cz)) {
        Ok(b) => b,
        // No such file: missing, or a folder on its way is not one.
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => return Ok(None),
        Err(e) => return Err(ReadError::Io(e)),
    };
    if bytes.len() >= 5 && &bytes[..4] == MAGIC && bytes[4] > 1 {
        return Err(ReadError::Newer);
    }
    decode_column(&bytes).map(Some).ok_or(ReadError::Damaged)
}

/// The player's file: `None` when there is none yet (a new player), an
/// error when it exists but cannot be read (it must not be saved over).
pub fn read_player(dir: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(dir.join("player.txt")) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Moves a damaged column file aside, keeping its bytes, so the column can
/// be generated again without writing over it.
pub fn set_aside(dir: &Path, cx: i32, cz: i32) -> io::Result<PathBuf> {
    let path = column_path(dir, cx, cz);
    let aside = path.with_extension(format!("col.damaged-{}", now_secs()));
    transaction(dir, || {
        std::fs::rename(&path, &aside)?;
        if let Some(d) = path.parent() {
            sync_dir(d)?;
        }
        Ok(aside)
    })
}

// ---------------------------------------------------------------- the IO thread

/// What one file of a save holds: bytes, or a column the IO thread encodes.
pub enum Data {
    Bytes(Vec<u8>),
    Column(Column, ColumnExtra),
}

impl Data {
    fn bytes(self) -> Vec<u8> {
        match self {
            Data::Bytes(b) => b,
            Data::Column(c, e) => encode_column(&c, &e),
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
pub enum Write {
    /// Save number `id` of a world folder, written all or none: see `commit`.
    Batch(u64, PathBuf, Vec<(PathBuf, Data)>),
    /// Retries what failed and replies once everything before it is written.
    Flush(std::sync::mpsc::Sender<io::Result<()>>),
}

/// The file in a world folder that holds a save until each of its files is in place.
pub const JOURNAL: &str = "journal.bin";
const JOURNAL_MAGIC: &[u8; 4] = b"GZJ1";

#[cfg(any(not(target_os = "emscripten"), test))]
fn encode_journal(dir: &Path, files: &[(PathBuf, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut out = JOURNAL_MAGIC.to_vec();
    out.extend((files.len() as u32).to_le_bytes());
    for (path, bytes) in files {
        let rel = path.strip_prefix(dir).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a saved file outside its world"))?;
        let rel = rel.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "a file name that is not UTF-8"))?.replace('\\', "/");
        out.extend((rel.len() as u16).to_le_bytes());
        out.extend(rel.as_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    Ok(out)
}

/// Whether a journal path is plain names under the world folder, on every
/// system: `/` between parts, no `.`, `..`, roots, drive letters or `\\`.
fn inside_world(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.contains(['\\', ':'])
        && rel.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
        && Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn decode_journal(b: &[u8]) -> Option<Vec<(String, &[u8])>> {
    let take = |at: &mut usize, n: usize| -> Option<&[u8]> {
        let end = at.checked_add(n)?;
        let s = b.get(*at..end)?;
        *at = end;
        Some(s)
    };
    let mut at = 0;
    if take(&mut at, 4)? != JOURNAL_MAGIC {
        return None;
    }
    let count = u32::from_le_bytes(take(&mut at, 4)?.try_into().ok()?);
    let mut files = Vec::new();
    for _ in 0..count {
        let n = u16::from_le_bytes(take(&mut at, 2)?.try_into().ok()?) as usize;
        let rel = std::str::from_utf8(take(&mut at, n)?).ok()?.to_string();
        if !inside_world(&rel) {
            return None;
        }
        let n = u32::from_le_bytes(take(&mut at, 4)?.try_into().ok()?) as usize;
        files.push((rel, take(&mut at, n)?));
    }
    (at == b.len()).then_some(files)
}

/// Makes a folder's entries (renames, new files, removals) durable. Only
/// Unix needs it; elsewhere the rename itself is.
fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(all(unix, not(target_os = "emscripten")))]
    std::fs::File::open(dir)?.sync_all()?;
    #[cfg(any(not(unix), target_os = "emscripten"))]
    let _ = dir;
    Ok(())
}

/// Puts each file in place, then syncs every folder from each file's up to
/// `dir` (new folders included), so all of them are on the card before the
/// journal goes.
fn install<'a>(dir: &Path, files: impl Iterator<Item = (PathBuf, &'a [u8])>) -> io::Result<()> {
    let mut dirs = std::collections::BTreeSet::new();
    for (path, bytes) in files {
        write_atomic(&path, bytes)?;
        let mut d = path.parent();
        while let Some(p) = d {
            if !p.starts_with(dir) {
                break;
            }
            dirs.insert(p.to_path_buf());
            d = p.parent();
        }
    }
    for d in dirs.iter().rev() {
        sync_dir(d)?;
    }
    Ok(())
}

fn drop_journal(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(dir.join(JOURNAL)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    sync_dir(dir)
}

/// Writes the files of one save so that a crash or power loss at any point
/// leaves either the old save or the new one: the journal goes in place first
/// (one atomic rename, its folder synced), then each file (their folders
/// synced), then the journal goes. `recover` finishes a save the journal
/// outlived.
pub fn commit(dir: &Path, files: &[(PathBuf, Vec<u8>)]) -> io::Result<()> {
    transaction(dir, || {
        std::fs::create_dir_all(dir)?;
        // The browser publishes the world atomically after this closure. A
        // journal in MEMFS would only duplicate the batch until this call returns.
        #[cfg(not(target_os = "emscripten"))]
        {
            write_atomic(&dir.join(JOURNAL), &encode_journal(dir, files)?)?;
            sync_dir(dir)?;
        }
        install(dir, files.iter().map(|(p, b)| (p.clone(), b.as_slice())))?;
        #[cfg(not(target_os = "emscripten"))]
        drop_journal(dir)?;
        Ok(())
    })
}

/// Finishes the save a journal in `dir` holds, if any. A world must not be
/// played or saved while this fails: its files may be half old, half new,
/// and only the journal knows the rest.
pub fn recover(dir: &Path) -> io::Result<()> {
    let bytes = match std::fs::read(dir.join(JOURNAL)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    match decode_journal(&bytes) {
        Some(files) => {
            let files: Vec<(PathBuf, &[u8])> = files.into_iter().map(|(rel, data)| (dir.join(rel), data)).collect();
            if files.iter().any(|(p, _)| !p.starts_with(dir)) {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "a journal names a file outside its world"));
            }
            install(dir, files.into_iter())?
        }
        // It went in place by a rename, so it is whole; one that is not is no save.
        None => eprintln!("rustcraft: {} is unreadable; it is removed", dir.join(JOURNAL).display()),
    }
    drop_journal(dir)
}

/// Saves that could not be written yet, by world folder.
type Pending = Vec<(PathBuf, Vec<(PathBuf, Vec<u8>)>)>;

/// Writes saves on its own thread. A save that fails stays queued, joined by
/// later saves of the same world, and is tried again with the next one and
/// at each flush; `error` says why while one waits.
#[cfg(not(target_os = "emscripten"))]
pub struct Writer {
    tx: Option<std::sync::mpsc::Sender<Write>>,
    thread: Option<std::thread::JoinHandle<()>>,
    error: Arc<std::sync::Mutex<Option<String>>>,
    /// The number of the last save handed over, and of the last one on disk
    /// with everything before it.
    next: std::sync::atomic::AtomicU64,
    done: Arc<std::sync::atomic::AtomicU64>,
}

fn try_commit(pending: &mut Pending, dir: PathBuf, files: Vec<(PathBuf, Vec<u8>)>) -> io::Result<()> {
    let result = commit(&dir, &files);
    if let Err(e) = &result {
        eprintln!("rustcraft: could not save {}: {e}", dir.display());
        pending.push((dir, files));
    }
    result
}

/// Newer bytes supersede older bytes at the same path. A column included only
/// in a failed batch must still go out with the latest player and world state.
fn save_batch(pending: &mut Pending, dir: PathBuf, files: Vec<(PathBuf, Data)>) -> io::Result<()> {
    let mut files: Vec<_> = files.into_iter().map(|(p, d)| (p, d.bytes())).collect();
    if let Some(i) = pending.iter().position(|(d, _)| *d == dir) {
        let (_, old) = pending.remove(i);
        let mut merged: Vec<_> = old.into_iter().filter(|(p, _)| !files.iter().any(|(q, _)| q == p)).collect();
        merged.append(&mut files);
        files = merged;
    }
    try_commit(pending, dir, files)
}

fn retry_pending(pending: &mut Pending) -> io::Result<()> {
    let mut result = Ok(());
    for (dir, files) in std::mem::take(pending) {
        if let Err(e) = try_commit(pending, dir, files) {
            result = Err(e);
        }
    }
    result
}

#[cfg(not(target_os = "emscripten"))]
impl Writer {
    pub fn new() -> Writer {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        let error = Arc::new(std::sync::Mutex::new(None::<String>));
        let status = error.clone();
        let done = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let written = done.clone();
        let thread = std::thread::Builder::new()
            .name("rustcraft-io".into())
            .spawn(move || {
                let mut pending: Pending = Vec::new();
                let mut last = 0;
                let report = |pending: &Pending, result: &io::Result<()>, last: u64| {
                    let mut status = status.lock().unwrap();
                    if pending.is_empty() {
                        *status = None;
                        // Every save so far is on disk: failed ones went out with later ones.
                        written.store(last, std::sync::atomic::Ordering::Release);
                    } else if let Err(e) = result {
                        *status = Some(e.to_string());
                    }
                };
                for w in rx {
                    match w {
                        Write::Batch(id, dir, files) => {
                            last = id;
                            let result = save_batch(&mut pending, dir, files);
                            report(&pending, &result, last);
                        }
                        Write::Flush(reply) => {
                            let result = retry_pending(&mut pending);
                            report(&pending, &result, last);
                            let _ = reply.send(result);
                        }
                    }
                }
            })
            .expect("io thread");
        Writer { tx: Some(tx), thread: Some(thread), error, next: std::sync::atomic::AtomicU64::new(0), done }
    }

    /// Queues the files of one save of the world in `dir`; returns its number.
    pub fn save(&self, dir: PathBuf, files: Vec<(PathBuf, Data)>) -> u64 {
        let id = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if let Some(tx) = &self.tx {
            let _ = tx.send(Write::Batch(id, dir, files));
        }
        id
    }

    /// The number of the last save that is on disk with every one before it.
    pub fn done(&self) -> u64 {
        self.done.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Waits until every queued save is written, trying failed ones again; the
    /// error of one that still fails.
    pub fn flush(&self) -> io::Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(q) = &self.tx {
            let _ = q.send(Write::Flush(tx));
        }
        rx.recv().unwrap_or(Ok(()))
    }

    /// Why a save is waiting to be written again, if one is.
    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }
}

#[cfg(target_os = "emscripten")]
#[derive(Default)]
pub struct Writer {
    pending: std::cell::RefCell<Pending>,
    error: std::cell::RefCell<Option<String>>,
    next: std::cell::Cell<u64>,
    done: std::cell::Cell<u64>,
}

#[cfg(target_os = "emscripten")]
impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    fn report(&self, result: &io::Result<()>) {
        if self.pending.borrow().is_empty() {
            self.done.set(self.next.get());
            *self.error.borrow_mut() = None;
        } else if let Err(e) = result {
            *self.error.borrow_mut() = Some(e.to_string());
        }
    }

    pub fn save(&self, dir: PathBuf, files: Vec<(PathBuf, Data)>) -> u64 {
        self.next.set(self.next.get() + 1);
        let result = save_batch(&mut self.pending.borrow_mut(), dir, files);
        self.report(&result);
        self.next.get()
    }

    /// Latest complete batch submitted to guest storage. A hosted player does
    /// not expose the outcome of its subsequent localStorage write.
    pub fn done(&self) -> u64 {
        self.done.get()
    }

    pub fn flush(&self) -> io::Result<()> {
        let result = retry_pending(&mut self.pending.borrow_mut());
        self.report(&result);
        result
    }

    pub fn error(&self) -> Option<String> {
        self.error.borrow().clone()
    }
}

#[cfg(not(target_os = "emscripten"))]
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

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustcraft-save-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn copying_preserves_the_player_and_columns_and_only_renames_the_copy() {
        let d = scratch("copy");
        let from = d.join("1");
        let to = d.join("1-1");
        let w = WorldInfo::parse(from.clone(), "name Original\nseed 42\n").unwrap();
        w.write().unwrap();
        write_atomic(&from.join("player.txt"), b"player").unwrap();
        write_atomic(&column_path(&from, -2, 3), b"column").unwrap();
        copy_named_world(&w, &to, "Copy".into()).unwrap();
        assert!(std::fs::read_to_string(to.join("world.txt")).unwrap().contains("name Copy\n"));
        assert_eq!(std::fs::read(to.join("player.txt")).unwrap(), b"player");
        assert_eq!(std::fs::read(column_path(&to, -2, 3)).unwrap(), b"column");
        assert!(copy_named_world(&w, &to, "Again".into()).is_err());
        delete_world(&to).unwrap();
        assert!(!to.exists());
        assert!(std::fs::read_to_string(from.join("world.txt")).unwrap().contains("name Original\n"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_save_cut_off_after_its_journal_is_finished_on_load() {
        let d = scratch("journal");
        std::fs::write(d.join("player.txt"), b"old player").unwrap();
        let files = vec![(d.join("player.txt"), b"new player".to_vec()), (d.join("columns/0.0/3.4.col"), b"new column".to_vec())];
        // The power went after the journal was in place, before any file.
        write_atomic(&d.join(JOURNAL), &encode_journal(&d, &files).unwrap()).unwrap();
        recover(&d).unwrap();
        assert_eq!(std::fs::read(d.join("player.txt")).unwrap(), b"new player");
        assert_eq!(std::fs::read(d.join("columns/0.0/3.4.col")).unwrap(), b"new column");
        assert!(!d.join(JOURNAL).exists());
        // Nothing to finish: nothing changes.
        recover(&d).unwrap();
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_journal_cannot_write_outside_its_world() {
        let mut b = JOURNAL_MAGIC.to_vec();
        b.extend(1u32.to_le_bytes());
        let rel = "../evil.txt";
        b.extend((rel.len() as u16).to_le_bytes());
        b.extend(rel.as_bytes());
        b.extend(1u32.to_le_bytes());
        b.push(b'x');
        assert!(decode_journal(&b).is_none());
    }

    #[test]
    fn a_failed_save_is_written_once_it_can_be() {
        let d = scratch("retry");
        // A file where the columns folder should be: the column cannot be written.
        std::fs::write(d.join("columns"), b"in the way").unwrap();
        let w = Writer::new();
        let col = d.join("columns/0.0/1.1.col");
        w.save(d.clone(), vec![(col.clone(), Data::Bytes(b"column".to_vec())), (d.join("player.txt"), Data::Bytes(b"player 1".to_vec()))]);
        assert!(w.flush().is_err());
        assert!(w.error().is_some());
        // A later save of the same world carries the failed one's files along.
        w.save(d.clone(), vec![(d.join("player.txt"), Data::Bytes(b"player 2".to_vec()))]);
        assert!(w.flush().is_err());
        std::fs::remove_file(d.join("columns")).unwrap();
        w.flush().unwrap();
        assert_eq!(w.error(), None);
        assert_eq!(std::fs::read(&col).unwrap(), b"column");
        assert_eq!(std::fs::read(d.join("player.txt")).unwrap(), b"player 2");
        assert!(!d.join(JOURNAL).exists());
        drop(w);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_journal_that_cannot_be_finished_stays() {
        let d = scratch("stays");
        let files = vec![(d.join("player.txt"), b"new".to_vec()), (d.join("columns/0.0/1.1.col"), b"col".to_vec())];
        write_atomic(&d.join(JOURNAL), &encode_journal(&d, &files).unwrap()).unwrap();
        std::fs::write(d.join("columns"), b"in the way").unwrap();
        assert!(recover(&d).is_err());
        assert!(d.join(JOURNAL).exists(), "the journal went with the save unfinished");
        std::fs::remove_file(d.join("columns")).unwrap();
        recover(&d).unwrap();
        assert_eq!(std::fs::read(d.join("columns/0.0/1.1.col")).unwrap(), b"col");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn column_files_are_missing_unreadable_newer_or_damaged() {
        let d = scratch("read");
        assert!(matches!(read_column(&d, 0, 0), Ok(None)));
        let path = column_path(&d, 0, 0);
        std::fs::create_dir_all(&path).unwrap();
        assert!(matches!(read_column(&d, 0, 0), Err(ReadError::Io(_))), "a folder in its place is a read error");
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, b"GZC1\x02later").unwrap();
        assert!(matches!(read_column(&d, 0, 0), Err(ReadError::Newer)));
        std::fs::write(&path, b"GZC1\x01garbage").unwrap();
        assert!(matches!(read_column(&d, 0, 0), Err(ReadError::Damaged)));
        let aside = set_aside(&d, 0, 0).unwrap();
        assert!(!path.exists());
        assert_eq!(std::fs::read(aside).unwrap(), b"GZC1\x01garbage");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn journal_paths_stay_inside_the_world_on_every_system() {
        for ok in ["player.txt", "columns/0.0/3.4.col"] {
            assert!(inside_world(ok), "{ok}");
        }
        for bad in ["", "/etc/x", "../x", "a/../x", "a//b", "./x", "..\\x", "a\\b", "C:/x", "C:x", "\\\\server\\x"] {
            assert!(!inside_world(bad), "{bad}");
        }
    }
}
