//! One open world: its columns around the player, streaming them in and out,
//! the player, creatures, block entities, liquids, the day and saving.

use crate::content::{self, b, it, Shape};
use crate::gen::{self, Biome};
use crate::inv::{Inv, Stack};
use crate::jobs::{Done, Job, Pool};
use crate::math::{hash, v3, Rng, V3};
use crate::mobs::{Entities, Event, Kind, Mob};
use crate::player::Body;
use crate::render::{Env, Renderer};
use crate::save::{self, BlockEntity, ColumnExtra, Data, Furnace, ItemSave, Mode, MobSave, WorldInfo, Writer};
use std::path::PathBuf;
use crate::world::{split, Slot, World, H, LIMIT, SEA, W};
use std::collections::{HashMap, HashSet};

/// Seconds in a day.
pub const DAY: f64 = 1200.0;
/// Simulation steps per second.
pub const TPS: f32 = 20.0;

/// Vertical offset of the seated rider above the pony's feet.
pub const RIDE_LIFT: f32 = 0.52;
pub const PLAYER_HALF: f32 = 0.3;
pub const PLAYER_HEIGHT: f32 = 1.8;
pub const RIDE_HEIGHT: f32 = 2.5;

pub struct Player {
    /// When riding, this body covers both player and pony, based at the hooves.
    pub body: Body,
    pub pony: Option<Mob>,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub hunger: f32,
    pub exhaustion: f32,
    pub oxygen: f32,
    pub regen: f32,
    pub starve: f32,
    pub burn: f32,
    pub hurt_cd: f32,
    pub hurt_flash: f32,
    pub inv: Inv,
    /// The stack picked up in the inventory screen, saved with the player.
    pub cursor: Stack,
    pub sel: usize,
    pub flying: bool,
    pub sprinting: bool,
    pub sneaking: bool,
    pub third_person: bool,
    pub breaking: Option<((i32, i32, i32), f32)>,
    pub place_cd: f32,
    pub attack_cd: f32,
    pub eat_cd: f32,
    pub bow: f32,
    pub bed: Option<(i32, i32, i32)>,
    pub milestones: u32,
    pub biomes: u8,
    pub kills: u8,
    pub crystal_tools: u8,
    pub dead: bool,
    pub a_tap: f32,
    pub fwd_tap: f32,
    pub drop_hold: f32,
    pub swing: f32,
    pub step_dist: f32,
    pub stick_full: f32,
    pub nights: u32,
    pub name_shown: f32,
}

impl Player {
    pub fn new(pos: V3) -> Player {
        Player {
            body: Body::new(pos, PLAYER_HALF, PLAYER_HEIGHT),
            pony: None,
            yaw: 0.0,
            pitch: -0.15,
            health: 20.0,
            hunger: 20.0,
            exhaustion: 0.0,
            oxygen: 10.0,
            regen: 0.0,
            starve: 0.0,
            burn: 0.0,
            hurt_cd: 0.0,
            hurt_flash: 0.0,
            inv: Inv::default(),
            cursor: Stack::EMPTY,
            sel: 0,
            flying: false,
            sprinting: false,
            sneaking: false,
            third_person: false,
            breaking: None,
            place_cd: 0.0,
            attack_cd: 0.0,
            eat_cd: 0.0,
            bow: 0.0,
            bed: None,
            milestones: 0,
            biomes: 0,
            kills: 0,
            crystal_tools: 0,
            dead: false,
            a_tap: 9.0,
            fwd_tap: 9.0,
            drop_hold: 0.0,
            swing: 0.0,
            step_dist: 0.0,
            stick_full: 0.0,
            nights: 0,
            name_shown: 0.0,
        }
    }

    /// The pony leaves the column's free-roaming animals while being ridden.
    /// One body moves both, so a wall or low ceiling stops both together.
    pub fn ride(&mut self, mut pony: Mob) {
        self.body.half = pony.body.half;
        self.body.height = RIDE_HEIGHT;
        self.flying = false;
        self.sneaking = false;
        self.sprinting = false;
        self.breaking = None;
        self.bow = 0.0;
        self.drop_hold = 0.0;
        self.a_tap = 1.0;
        pony.target = None;
        pony.flee = 0.0;
        pony.yaw = self.yaw;
        self.pony = Some(pony);
    }

    pub fn eye(&self) -> V3 {
        let height = if self.pony.is_some() { 1.62 + RIDE_LIFT } else if self.sneaking && !self.flying { 1.45 } else { 1.62 };
        self.body.pos + v3(0.0, height, 0.0)
    }

    pub fn forward(&self) -> V3 {
        v3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }

    pub fn held(&self) -> Stack {
        self.inv.slots[self.sel]
    }

    pub fn text(&self) -> String {
        let p = self.body.pos;
        let mut s = format!(
            "pos {:.3} {:.3} {:.3}\nlook {:.4} {:.4}\nhealth {:.2}\nhunger {:.2}\nexhaustion {:.2}\noxygen {:.2}\nsel {}\nflying {}\nthird {}\nmilestones {}\nbiomes {}\nkills {}\ncrystal_tools {}\nnights {}\n",
            p.x, p.y, p.z, self.yaw, self.pitch, self.health, self.hunger, self.exhaustion, self.oxygen, self.sel,
            self.flying as u8, self.third_person as u8, self.milestones, self.biomes, self.kills, self.crystal_tools, self.nights
        );
        if let Some(pony) = &self.pony {
            s.push_str(&format!("pony {} {}\n", pony.health, pony.flags));
        }
        if let Some((x, y, z)) = self.bed {
            s.push_str(&format!("bed {x} {y} {z}\n"));
        }
        for (i, st) in self.inv.slots.iter().enumerate() {
            if !st.is_empty() {
                s.push_str(&format!("slot {i} {} {} {}\n", st.id, st.n, st.dmg));
            }
        }
        for (i, st) in self.inv.armor.iter().enumerate() {
            if !st.is_empty() {
                s.push_str(&format!("armor {i} {} {} {}\n", st.id, st.n, st.dmg));
            }
        }
        if !self.cursor.is_empty() {
            let st = self.cursor;
            s.push_str(&format!("cursor {} {} {}\n", st.id, st.n, st.dmg));
        }
        if self.dead {
            s.push_str("dead 1\n");
        }
        s
    }

    pub fn parse(&mut self, text: &str) {
        let mut saved_pony = None;
        for line in text.lines() {
            let mut w = line.split(' ');
            let k = w.next().unwrap_or("");
            let nums: Vec<f64> = w.filter_map(|v| v.parse().ok()).collect();
            let n = |i: usize| nums.get(i).copied().unwrap_or(0.0);
            match k {
                "pos" if nums.len() == 3 => self.body.pos = v3(n(0) as f32, n(1) as f32, n(2) as f32),
                "look" => {
                    self.yaw = n(0) as f32;
                    self.pitch = n(1) as f32;
                }
                "health" => self.health = (n(0) as f32).clamp(0.5, 20.0),
                "hunger" => self.hunger = (n(0) as f32).clamp(0.0, 20.0),
                "exhaustion" => self.exhaustion = n(0) as f32,
                "oxygen" => self.oxygen = (n(0) as f32).clamp(0.0, 10.0),
                "sel" => self.sel = (n(0) as usize).min(8),
                "flying" => self.flying = n(0) != 0.0,
                "third" => self.third_person = n(0) != 0.0,
                "milestones" => self.milestones = n(0) as u32,
                "biomes" => self.biomes = n(0) as u8,
                "kills" => self.kills = n(0) as u8,
                "crystal_tools" => self.crystal_tools = n(0) as u8,
                "nights" => self.nights = n(0) as u32,
                "dead" => self.dead = n(0) != 0.0,
                "pony" if nums.len() == 2 && n(0) > 0.0 => saved_pony = Some((n(0) as f32, n(1) as u8)),
                "bed" if nums.len() == 3 => self.bed = Some((n(0) as i32, n(1) as i32, n(2) as i32)),
                "cursor" if nums.len() == 3 => {
                    let st = Stack { id: n(0) as u16, n: n(1) as u8, dmg: n(2) as u16 };
                    if content::item(st.id).is_some() {
                        self.cursor = st;
                    }
                }
                "slot" | "armor" if nums.len() == 4 => {
                    let st = Stack { id: n(1) as u16, n: n(2) as u8, dmg: n(3) as u16 };
                    if content::item(st.id).is_none() {
                        continue;
                    }
                    let i = n(0) as usize;
                    if k == "slot" && i < self.inv.slots.len() {
                        self.inv.slots[i] = st;
                    } else if k == "armor" && i < 4 {
                        self.inv.armor[i] = st;
                    }
                }
                _ => {}
            }
        }
        // Saved on the death screen: it shows again, and respawning starts over.
        if self.dead {
            self.health = 0.0;
        } else if let Some((health, flags)) = saved_pony {
            let mut pony = Mob::new(0, Kind::Pony, self.body.pos, &mut Rng::new(0));
            pony.health = health.min(Kind::Pony.def().health);
            pony.flags = flags;
            self.ride(pony);
            self.body.fall_from = self.body.pos.y;
        }
        // Saved while the inventory screen was open: back into the inventory.
        if !self.cursor.is_empty() {
            self.cursor = self.inv.add(self.cursor);
        }
    }
}

/// An unloaded column waiting to be on disk.
struct Kept {
    col: crate::world::Column,
    extra: ColumnExtra,
    /// Its file holds block entities, creatures or items.
    things: bool,
    /// The save it went out in, once it has.
    batch: Option<u64>,
}

pub struct Toast {
    pub title: String,
    pub text: String,
    pub icon: u16,
    pub life: f32,
}

pub struct Game {
    pub info: WorldInfo,
    /// The title screen's world: nothing is saved and nobody plays.
    pub preview: bool,
    pub world: World,
    pub ents: Entities,
    pub bents: HashMap<(i32, i32, i32), BlockEntity>,
    pub player: Player,
    /// The GPU side; absent in headless tests.
    pub renderer: Option<Renderer>,
    pool: Pool,
    writer: Option<Writer>,
    loading: HashSet<(i32, i32)>,
    building: HashMap<(i32, i32), u32>,
    built: HashMap<(i32, i32), u32>,
    urgent: HashSet<(i32, i32)>,
    liquid: HashSet<(i32, i32, i32)>,
    /// Unloaded columns whose changes are not on disk yet: kept until the
    /// writer has them there, and loaded from here rather than the disk.
    kept: HashMap<(i32, i32), Kept>,
    /// No buttons: the player under the inventory and death screens.
    pub(crate) idle: Option<crate::input::Controls>,
    /// Columns whose file could not be read, with when to try again: they
    /// stay unloaded (solid) rather than be generated over their file.
    unreadable: HashMap<(i32, i32), std::time::Instant>,
    /// Why part of the world could not be read, while some of it is not.
    pub read_error: Option<String>,
    liquid_t: f32,
    lava_t: f32,
    tick_acc: f32,
    spawn_t: f32,
    save_t: f32,
    second_t: f32,
    pub rng: Rng,
    /// The view distance in columns.
    pub radius: i32,
    pub events: Vec<Event>,
    pub toasts: Vec<Toast>,
    pub sleeping: f32,
    /// Only a Select press that started in play can open the journal on release.
    pub(crate) select_hold: Option<f32>,
    pub status: Option<(String, f32)>,
    pub save_error: Option<String>,
    pub jobs_cap: usize,
}

pub fn spawn_point(seed: u64) -> (i32, i32, i32) {
    // Spiral out from the origin to the first dry, grassy, low land.
    for r in 0..200 {
        for k in 0..(r * 8).max(1) {
            let a = k as f32 / (r * 8).max(1) as f32 * std::f32::consts::TAU;
            let (x, z) = ((a.cos() * r as f32 * 16.0) as i32, (a.sin() * r as f32 * 16.0) as i32);
            let h = gen::height(seed, x, z);
            let biome = gen::biome_at(seed, x, z, h);
            if h > SEA + 1 && h < 80 && matches!(biome, Biome::Plains | Biome::Forest) {
                return (x, h + 1, z);
            }
        }
    }
    (0, gen::height(seed, 0, 0) + 1, 0)
}

impl Game {
    pub fn new(info: WorldInfo, preview: bool, radius: i32, workers: usize, gl: bool) -> Game {
        let spawn = info.spawn;
        let mut player = Player::new(v3(spawn.0 as f32 + 0.5, spawn.1 as f32 + 0.1, spawn.2 as f32 + 0.5));
        // An unreadable player file is never saved over: the game opens
        // without saving (App::start refuses such a world before this).
        let mut unreadable = None;
        if !preview {
            match save::read_player(&info.dir) {
                Ok(Some(text)) => player.parse(&text),
                Ok(None) => {}
                Err(e) => unreadable = Some(e.to_string()),
            }
        }
        if info.mode == Mode::Creative {
            player.flying = player.flying && true;
        }
        let rng = Rng::new(hash(info.seed, save::now_secs()));
        Game {
            preview,
            world: World::default(),
            ents: Entities::default(),
            bents: HashMap::new(),
            player,
            renderer: if gl { Some(Renderer::new()) } else { None },
            pool: Pool::new(workers),
            writer: if preview || unreadable.is_some() { None } else { Some(Writer::new()) },
            loading: HashSet::new(),
            building: HashMap::new(),
            built: HashMap::new(),
            urgent: HashSet::new(),
            liquid: HashSet::new(),
            kept: HashMap::new(),
            idle: Some(crate::input::Controls::idle()),
            unreadable: HashMap::new(),
            read_error: None,
            liquid_t: 0.0,
            lava_t: 0.0,
            tick_acc: 0.0,
            spawn_t: 0.0,
            save_t: 0.0,
            second_t: 0.0,
            rng,
            radius,
            events: Vec::new(),
            toasts: Vec::new(),
            sleeping: 0.0,
            select_hold: None,
            status: None,
            save_error: unreadable,
            jobs_cap: workers * 3,
            info,
        }
    }

    pub fn creative(&self) -> bool {
        self.info.mode == Mode::Creative
    }

    // ------------------------------------------------------------ the day

    pub fn phase(&self) -> f32 {
        ((self.info.time / DAY).fract()) as f32
    }

    pub fn day_number(&self) -> u32 {
        (self.info.time / DAY) as u32 + 1
    }

    /// 0.25 at night … 1 by day.
    pub fn daylight(&self) -> f32 {
        let p = self.phase();
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        if p < 0.075 {
            0.25 + 0.75 * s(p / 0.075)
        } else if p < 0.575 {
            1.0
        } else if p < 0.65 {
            1.0 - 0.75 * s((p - 0.575) / 0.075)
        } else {
            0.25
        }
    }

    pub fn is_night(&self) -> bool {
        self.phase() >= 0.62
    }

    /// The sun's angle above the eastern horizon in radians (negative below).
    pub fn sun_angle(&self) -> f32 {
        let p = self.phase();
        let day = (p - 0.0375) / 0.575;
        if (0.0..=1.0).contains(&day) {
            day * std::f32::consts::PI
        } else {
            let n = ((p - 0.6125).rem_euclid(1.0)) / 0.425;
            -n * std::f32::consts::PI
        }
    }

    pub fn env(&self, time: f32) -> Env {
        let d = self.daylight();
        let p = self.phase();
        let warm = if (0.0..0.09).contains(&p) || (0.56..0.66).contains(&p) { 1.0 - (d - 0.6).abs() * 1.6 } else { 0.0 };
        let warm = warm.clamp(0.0, 1.0);
        let day_sky = [0.56, 0.78, 0.94];
        let night_sky = [0.05, 0.07, 0.16];
        let k = ((d - 0.25) / 0.75).clamp(0.0, 1.0);
        let mut fog = [0.0; 3];
        for i in 0..3 {
            fog[i] = night_sky[i] + (day_sky[i] - night_sky[i]) * k;
        }
        fog[0] += warm * 0.35;
        fog[1] += warm * 0.08;
        fog[2] -= warm * 0.15;
        let sky = [d * (1.0 + warm * 0.12), d * (1.0 - warm * 0.05), d * (1.0 - warm * 0.2) + (1.0 - k) * 0.12];
        let mut env = Env {
            sky,
            fog,
            fog_start: (self.radius as f32 - 1.2) * 16.0,
            fog_end: (self.radius as f32 + 0.4) * 16.0,
            time,
        };
        if self.player.body.head_in_water {
            env.fog = [0.1, 0.22, 0.42];
            env.fog_start = 2.0;
            env.fog_end = 18.0;
        }
        env
    }

    // ------------------------------------------------------------ streaming

    fn center(&self) -> (i32, i32) {
        let p = self.player.body.pos;
        ((p.x.floor() as i32).div_euclid(W), (p.z.floor() as i32).div_euclid(W))
    }

    /// Columns loaded and meshed within `r` of the player, out of all there.
    pub fn progress(&self, r: i32) -> (usize, usize) {
        let (pcx, pcz) = self.center();
        let mut done = 0;
        let mut all = 0;
        for cz in pcz - r..=pcz + r {
            for cx in pcx - r..=pcx + r {
                all += 1;
                // Next to a column that cannot be read, a column cannot be
                // meshed; it does not hold up loading unless the player is in it.
                let blocked = (cx, cz) != (pcx, pcz) && (-1..=1).any(|dz| (-1..=1).any(|dx| self.unreadable.contains_key(&(cx + dx, cz + dz))));
                if self.built.contains_key(&(cx, cz)) || blocked {
                    done += 1;
                }
            }
        }
        (done, all)
    }

    /// Takes finished jobs and hands out new ones, nearest first.
    pub fn stream(&mut self) {
        let mut results = 0;
        // A web result executes one job here. Yield to the browser between pairs.
        while !cfg!(target_os = "emscripten") || results < 2 {
            let Some(done) = self.pool.try_recv() else { break };
            results += 1;
            match done {
                Done::Loaded { cx, cz, col, extra, from_disk } => {
                    self.loading.remove(&(cx, cz));
                    let (pcx, pcz) = self.center();
                    let keep = self.radius + 3;
                    let far = (cx - pcx).abs() > keep || (cz - pcz).abs() > keep;
                    // A kept column is newer than its file.
                    if far || self.world.cols.contains_key(&(cx, cz)) || self.kept.contains_key(&(cx, cz)) {
                        continue;
                    }
                    let things = extra.as_ref().is_some_and(|e| *e != ColumnExtra::default());
                    self.install(cx, cz, col, extra, from_disk, things);
                    if self.unreadable.remove(&(cx, cz)).is_some() && self.unreadable.is_empty() {
                        self.read_error = None;
                    }
                }
                Done::Unreadable { cx, cz, error } => {
                    self.loading.remove(&(cx, cz));
                    eprintln!("rustcraft: column {cx},{cz} could not be read: {error}");
                    self.unreadable.insert((cx, cz), std::time::Instant::now() + std::time::Duration::from_secs(5));
                    self.read_error = Some(error);
                }
                Done::Built(built) => {
                    let key = (built.cx, built.cz);
                    self.building.remove(&key);
                    let Some(slot) = self.world.cols.get_mut(&key) else { continue };
                    slot.light = Some(built.light);
                    self.built.insert(key, built.rev);
                    if let Some(r) = &mut self.renderer {
                        r.set_column(built.cx, built.cz, built.secs, built.vis);
                    }
                }
            }
            if results > 64 {
                break;
            }
        }
        let (pcx, pcz) = self.center();
        // Unload what is far away.
        let far = self.radius + 4;
        let gone: Vec<(i32, i32)> =
            self.world.cols.keys().filter(|(cx, cz)| (cx - pcx).abs() > far || (cz - pcz).abs() > far).copied().collect();
        for key in gone {
            self.unload(key);
        }
        // Kept columns the writer has put on disk can go.
        if let Some(w) = &self.writer {
            let done = w.done();
            self.kept.retain(|_, k| k.batch.is_none_or(|b| b > done));
        }
        // Urgent rebuilds first (the player's edits).
        let urgent: Vec<(i32, i32)> = self.urgent.drain().collect();
        for key in urgent {
            if !self.building.contains_key(&key) && self.can_build(key) {
                self.submit_build(key, true);
            } else if self.building.contains_key(&key) {
                self.urgent.insert(key);
            }
        }
        if self.pool.in_flight >= self.jobs_cap {
            return;
        }
        // Loads and builds, nearest first.
        let load_r = self.radius + 2;
        let mut want: Vec<(i32, i32, i32)> = Vec::new();
        for cz in pcz - load_r..=pcz + load_r {
            for cx in pcx - load_r..=pcx + load_r {
                if (cx * W).abs() > LIMIT || (cz * W).abs() > LIMIT {
                    continue;
                }
                let d = (cx - pcx).abs().max((cz - pcz).abs());
                let dd = (cx - pcx) * (cx - pcx) + (cz - pcz) * (cz - pcz);
                if !self.world.cols.contains_key(&(cx, cz)) {
                    let waiting = self.unreadable.get(&(cx, cz)).is_some_and(|t| *t > std::time::Instant::now());
                    if !self.loading.contains(&(cx, cz)) && !waiting {
                        want.push((dd * 2, cx, cz));
                    }
                } else if d <= self.radius + 1 {
                    let rev = self.world.cols[&(cx, cz)].rev;
                    let stale = self.built.get(&(cx, cz)) != Some(&rev);
                    if stale && !self.building.contains_key(&(cx, cz)) && self.can_build((cx, cz)) {
                        want.push((dd * 2 + 1, cx, cz));
                    }
                }
            }
        }
        want.sort_unstable();
        for (_, cx, cz) in want {
            if self.pool.in_flight >= self.jobs_cap {
                break;
            }
            if self.world.cols.contains_key(&(cx, cz)) {
                self.submit_build((cx, cz), false);
            } else if let Some(k) = self.kept.remove(&(cx, cz)) {
                self.install(cx, cz, k.col, Some(k.extra), true, k.things);
                // Not on disk yet, or not known to be: it goes in the next save.
                if let Some(slot) = self.world.cols.get_mut(&(cx, cz)) {
                    slot.dirty = true;
                }
            } else {
                self.loading.insert((cx, cz));
                let dir = if self.preview { None } else { Some(self.info.dir.clone()) };
                self.pool.push(Job::Load { cx, cz, seed: self.info.seed, dir });
            }
        }
    }

    /// Puts a loaded column in the world. `things`: its file holds block
    /// entities, creatures or items.
    fn install(&mut self, cx: i32, cz: i32, col: crate::world::Column, extra: Option<ColumnExtra>, from_disk: bool, things: bool) {
        if from_disk {
            // Liquid that was still flowing when it was saved flows on.
            for y in 0..H {
                for z in 0..W {
                    for x in 0..W {
                        if content::is_liquid(col.get(x, y, z)) && col.state(x, y, z) != 0 {
                            self.liquid.insert((cx * W + x, y, cz * W + z));
                        }
                    }
                }
            }
        }
        self.world.cols.insert((cx, cz), Slot { col, light: None, modified: from_disk, dirty: false, things, saved_in: 0, rev: 1 });
        if let Some(extra) = extra {
            self.take_extra(cx, cz, extra);
        }
        if !from_disk && !self.preview {
            let before = self.ents.mobs.len();
            self.populate(cx, cz);
            if self.ents.mobs.len() > before {
                // Remember an emptied pasture too, even if the animals cross a
                // column boundary before the first autosave.
                self.world.cols.get_mut(&(cx, cz)).unwrap().things = true;
            }
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(s) = self.world.cols.get_mut(&(cx + dx, cz + dz)) {
                    if (dx, dz) != (0, 0) {
                        s.rev = s.rev.wrapping_add(1);
                    }
                }
            }
        }
    }

    fn can_build(&self, (cx, cz): (i32, i32)) -> bool {
        (-1..=1).all(|dz| (-1..=1).all(|dx| self.world.cols.contains_key(&(cx + dx, cz + dz))))
    }

    fn submit_build(&mut self, (cx, cz): (i32, i32), front: bool) {
        let cols = Box::new(std::array::from_fn(|k| {
            let (dx, dz) = ((k % 3) as i32 - 1, (k / 3) as i32 - 1);
            self.world.cols[&(cx + dx, cz + dz)].col.clone()
        }));
        let rev = self.world.cols[&(cx, cz)].rev;
        self.building.insert((cx, cz), rev);
        let job = Job::Build { cx, cz, rev, cols };
        if front {
            self.pool.push_front(job);
        } else {
            self.pool.push(job);
        }
    }

    /// Drops a column. One with unsaved changes, or with things that may
    /// have moved, is kept for the next save: saving it now, alone with the
    /// player, could put a chest and the inventory out of step.
    fn unload(&mut self, key: (i32, i32)) {
        let extra = self.take_column_things(key);
        let done = self.writer.as_ref().map_or(0, |w| w.done());
        if let Some(slot) = self.world.cols.get(&key) {
            let has = extra != ColumnExtra::default();
            let things = slot.things || has;
            if self.preview {
            } else if slot.dirty || things {
                self.kept.insert(key, Kept { col: slot.col.clone(), extra, things, batch: None });
            } else if slot.saved_in > done {
                // Its last save is not on disk yet (it may have failed and wait to be tried again).
                self.kept.insert(key, Kept { col: slot.col.clone(), extra, things, batch: Some(slot.saved_in) });
            }
        }
        self.world.cols.remove(&key);
        self.built.remove(&key);
        if let Some(r) = &mut self.renderer {
            r.drop_column(key.0, key.1);
        }
    }

    /// Removes and returns the block entities, passive creatures and items of a column.
    fn take_column_things(&mut self, (cx, cz): (i32, i32)) -> ColumnExtra {
        let inside = |x: i32, z: i32| x.div_euclid(W) == cx && z.div_euclid(W) == cz;
        let mut extra = ColumnExtra::default();
        let keys: Vec<_> = self.bents.keys().filter(|(x, _, z)| inside(*x, *z)).copied().collect();
        for k in keys {
            let be = self.bents.remove(&k).unwrap();
            extra.blocks.push(((k.0.rem_euclid(W) as u8, k.1 as u8, k.2.rem_euclid(W) as u8), be));
        }
        let mut i = 0;
        while i < self.ents.mobs.len() {
            let m = &self.ents.mobs[i];
            if inside(m.body.pos.x.floor() as i32, m.body.pos.z.floor() as i32) {
                let m = self.ents.mobs.swap_remove(i);
                if !m.kind.hostile() {
                    extra.mobs.push(MobSave {
                        kind: m.kind as u8,
                        pos: (m.body.pos.x, m.body.pos.y, m.body.pos.z),
                        yaw: m.yaw,
                        health: m.health,
                        flags: m.flags,
                        age: m.age,
                    });
                }
            } else {
                i += 1;
            }
        }
        let mut i = 0;
        while i < self.ents.items.len() {
            let it = &self.ents.items[i];
            if inside(it.body.pos.x.floor() as i32, it.body.pos.z.floor() as i32) {
                let it = self.ents.items.swap_remove(i);
                extra.items.push(ItemSave { stack: it.stack, pos: (it.body.pos.x, it.body.pos.y, it.body.pos.z), age: it.age });
            } else {
                i += 1;
            }
        }
        extra
    }

    /// A copy of a column's things, leaving them in place (for saving).
    fn column_things(&self, (cx, cz): (i32, i32)) -> ColumnExtra {
        let inside = |x: i32, z: i32| x.div_euclid(W) == cx && z.div_euclid(W) == cz;
        let mut extra = ColumnExtra::default();
        for (k, be) in &self.bents {
            if inside(k.0, k.2) {
                extra.blocks.push(((k.0.rem_euclid(W) as u8, k.1 as u8, k.2.rem_euclid(W) as u8), be.clone()));
            }
        }
        for m in &self.ents.mobs {
            if !m.kind.hostile() && inside(m.body.pos.x.floor() as i32, m.body.pos.z.floor() as i32) {
                extra.mobs.push(MobSave { kind: m.kind as u8, pos: (m.body.pos.x, m.body.pos.y, m.body.pos.z), yaw: m.yaw, health: m.health, flags: m.flags, age: m.age });
            }
        }
        for it in &self.ents.items {
            if inside(it.body.pos.x.floor() as i32, it.body.pos.z.floor() as i32) {
                extra.items.push(ItemSave { stack: it.stack, pos: (it.body.pos.x, it.body.pos.y, it.body.pos.z), age: it.age });
            }
        }
        extra
    }

    fn take_extra(&mut self, cx: i32, cz: i32, extra: ColumnExtra) {
        for ((x, y, z), be) in extra.blocks {
            self.bents.insert((cx * W + x as i32, y as i32, cz * W + z as i32), be);
        }
        for m in extra.mobs {
            if let Some(kind) = Kind::from(m.kind) {
                let mob = self.ents.spawn(kind, v3(m.pos.0, m.pos.1, m.pos.2), &mut self.rng);
                mob.yaw = m.yaw;
                mob.health = m.health;
                mob.flags = m.flags;
                mob.age = m.age;
            }
        }
        for i in extra.items {
            self.ents.drop_item(i.stack, v3(i.pos.0, i.pos.1, i.pos.2), V3::ZERO);
            if let Some(last) = self.ents.items.last_mut() {
                last.age = i.age;
            }
        }
    }

    /// Animals for a freshly generated column.
    fn populate(&mut self, cx: i32, cz: i32) {
        let mut rng = Rng::new(hash(self.info.seed ^ 0xA11A, ((cx as u32 as u64) << 32) | cz as u32 as u64));
        // Look for a clearing just ahead of the initial spawn. Like any other
        // herd, it is generated only once, never on top of a saved column.
        let (sx, sy, sz) = self.info.spawn;
        if (cx, cz) == (sx.div_euclid(W), (sz - 7).div_euclid(W)) {
            let mut spots = Vec::new();
            for kind in [Kind::Pony, Kind::Cat, Kind::Dog] {
                for _ in 0..48 {
                    let x = cx * W + rng.below(W as u32) as i32;
                    let z = cz * W + rng.below(W as u32) as i32;
                    if !(4..=12).contains(&(sz - z)) || (x - sx).abs() > 8 {
                        continue;
                    }
                    let Some(y) = self.world.ground(x, z) else { continue };
                    let at = v3(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5);
                    if self.world.get(x, y, z) == b::GRASS && (y + 1 - sy).abs() <= 3
                        && spots.iter().all(|&other: &V3| (other - at).len() >= 2.0)
                    {
                        self.ents.spawn(kind, at, &mut rng);
                        spots.push(at);
                        break;
                    }
                }
            }
            return;
        }
        if !rng.chance(0.12) {
            return;
        }
        let biome = gen::biome(self.info.seed, cx * W + 8, cz * W + 8);
        use Kind::*;
        let animals: &[Kind] = match biome {
            Biome::Plains => &[Puffbird, Hornox, Fluffle, Cat, Dog, Pony, Pony],
            Biome::Forest => &[Puffbird, Cat, Dog],
            Biome::Taiga => &[Hornox, Dog],
            Biome::Snowfield => &[Hornox, Fluffle],
            _ => return,
        };
        let kind = animals[rng.below(animals.len() as u32) as usize];
        let n = if kind.likes_wheat() { 2 + rng.below(3) } else { 1 + rng.below(2) };
        for _ in 0..n {
            let (x, z) = (cx * W + rng.below(16) as i32, cz * W + rng.below(16) as i32);
            let Some(slot) = self.world.cols.get(&(cx, cz)) else { return };
            let (lx, lz) = (x.rem_euclid(W), z.rem_euclid(W));
            let mut y = slot.col.top().min(H - 2);
            while y > 1 && !content::block(slot.col.get(lx, y, lz)).solid {
                y -= 1;
            }
            let top = slot.col.get(lx, y, lz);
            if matches!(top, b::GRASS | b::SNOWY_GRASS) && slot.col.get(lx, y + 1, lz) == b::AIR {
                self.ents.spawn(kind, v3(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5), &mut rng);
            }
        }
    }

    // ------------------------------------------------------------ editing

    /// Sets a block, schedules light and mesh updates, wakes liquids nearby
    /// and drops what a removed block entity held.
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, state: u8) {
        let old = self.world.get(x, y, z);
        if !self.world.set(x, y, z, id, state) {
            return;
        }
        self.world.touch_around(x, z);
        let (cx, _) = split(x);
        let (cz, _) = split(z);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if self.world.cols.contains_key(&(cx + dx, cz + dz)) {
                    let k = (cx + dx, cz + dz);
                    if self.world.cols[&k].rev != *self.built.get(&k).unwrap_or(&0) {
                        self.urgent.insert(k);
                    }
                }
            }
        }
        if old != id {
            if let Some(be) = self.bents.remove(&(x, y, z)) {
                let at = v3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                let stacks: Vec<Stack> = match be {
                    BlockEntity::Chest(slots) => slots,
                    BlockEntity::Furnace(f) => vec![f.input, f.fuel, f.output],
                };
                for s in stacks {
                    self.ents.drop_item(s, at, v3(self.rng.range(-1.0, 1.0), 2.0, self.rng.range(-1.0, 1.0)));
                }
            }
            match id {
                b::CHEST => {
                    self.bents.insert((x, y, z), BlockEntity::Chest(vec![Stack::EMPTY; 27]));
                }
                b::FURNACE => {
                    self.bents.insert((x, y, z), BlockEntity::Furnace(Furnace::default()));
                }
                _ => {}
            }
        }
        for (dx, dy, dz) in [(0, 0, 0), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if content::is_liquid(self.world.get(nx, ny, nz)) {
                self.liquid.insert((nx, ny, nz));
            }
        }
        // Things that need support fall off.
        let above = self.world.get(x, y + 1, z);
        if !content::block(id).solid && content::needs_floor(above) && above != b::DOOR {
            self.break_block(x, y + 1, z, true);
        }
    }

    /// Removes a block, dropping what it gives when `drops`.
    pub fn break_block(&mut self, x: i32, y: i32, z: i32, drops: bool) {
        let id = self.world.get(x, y, z);
        let st = self.world.state(x, y, z);
        // An unloaded place only reads as stone; there is nothing to break.
        if id == b::AIR || !self.world.loaded(x, z) {
            return;
        }
        let at = v3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
        let d = content::block(id);
        self.ents.burst(at, Some(d.side as u8), 0xFFFFFF, 6, &mut self.rng);
        // Doors and beds are two blocks.
        match id {
            b::DOOR => {
                let other = if st & 8 != 0 { y - 1 } else { y + 1 };
                if self.world.get(x, other, z) == b::DOOR {
                    self.world.set(x, other, z, b::AIR, 0);
                    self.world.touch_around(x, z);
                }
            }
            b::BED => {
                let (dx, dz) = facing_dir(st & 3);
                let (ox, oz) = if st & 8 != 0 { (x - dx, z - dz) } else { (x + dx, z + dz) };
                if self.world.get(ox, y, oz) == b::BED {
                    self.set_block(ox, y, oz, b::AIR, 0);
                }
            }
            _ => {}
        }
        let new = if id == b::ICE && !self.creative() { b::WATER } else { b::AIR };
        self.set_block(x, y, z, new, 0);
        if drops && !self.creative() {
            for s in self.drops_of(id, st) {
                self.ents.drop_item(s, at, v3(self.rng.range(-1.5, 1.5), 2.5, self.rng.range(-1.5, 1.5)));
            }
        }
    }

    fn drops_of(&mut self, id: u8, st: u8) -> Vec<Stack> {
        let d = content::block(id);
        let mut out = Vec::new();
        match id {
            b::TALL_GRASS => {
                if self.rng.chance(0.125) {
                    out.push(Stack::of(it::SEEDS, 1));
                }
            }
            b::LEAVES_OAK | b::LEAVES_BIRCH | b::LEAVES_PINE => {
                let sap = match id {
                    b::LEAVES_OAK => b::SAP_OAK,
                    b::LEAVES_BIRCH => b::SAP_BIRCH,
                    _ => b::SAP_PINE,
                };
                if self.rng.chance(0.05) {
                    out.push(Stack::of(sap as u16, 1));
                }
                if id == b::LEAVES_OAK && self.rng.chance(0.03) {
                    out.push(Stack::of(it::APPLE, 1));
                }
            }
            b::GRAVEL => {
                out.push(Stack::of(if self.rng.chance(0.1) { it::FLINT } else { b::GRAVEL as u16 }, 1));
            }
            b::WHEAT => {
                if st & 3 == 3 {
                    out.push(Stack::of(it::WHEAT, 1));
                    out.push(Stack::of(it::SEEDS, 1 + self.rng.below(3) as u8));
                } else {
                    out.push(Stack::of(it::SEEDS, 1));
                }
            }
            b::CLAY => out.push(Stack::of(it::CLAY_BALL, 4)),
            b::SLAB_STONE | b::SLAB_WOOD => out.push(Stack::of(id as u16, 1)),
            _ => match d.drop {
                content::NONE => {}
                content::SELF => out.push(Stack::of(id as u16, 1)),
                other => out.push(Stack::of(other, 1)),
            },
        }
        out
    }

    // ------------------------------------------------------------ the clock

    /// The fixed-rate simulation: random ticks, liquids, furnaces, spawning.
    pub fn tick(&mut self, dt: f32) {
        self.tick_acc += dt;
        let step = 1.0 / TPS;
        let mut n = 0;
        while self.tick_acc >= step && n < 4 {
            self.tick_acc -= step;
            n += 1;
            self.random_ticks();
        }
        if n == 4 {
            self.tick_acc = 0.0;
        }
        self.liquid_t += dt;
        if self.liquid_t >= 0.25 {
            self.liquid_t = 0.0;
            self.lava_t += 0.25;
            let lava = self.lava_t >= 1.0;
            if lava {
                self.lava_t = 0.0;
            }
            self.flow(lava);
        }
        self.furnaces(dt);
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 && !self.preview {
            self.spawn_t = 1.0;
            self.spawn_creatures();
        }
    }

    fn random_ticks(&mut self) {
        let (pcx, pcz) = self.center();
        let keys: Vec<(i32, i32)> =
            self.world.cols.keys().filter(|(cx, cz)| (cx - pcx).abs() <= 3 && (cz - pcz).abs() <= 3).copied().collect();
        for (cx, cz) in keys {
            for si in 0..8 {
                let has = self.world.cols.get(&(cx, cz)).is_some_and(|s| s.col.sections[si].is_some());
                if !has {
                    continue;
                }
                for _ in 0..3 {
                    let r = self.rng.next();
                    let (lx, ly, lz) = ((r & 15) as i32, ((r >> 4) & 15) as i32, ((r >> 8) & 15) as i32);
                    let (x, y, z) = (cx * W + lx, si as i32 * 16 + ly, cz * W + lz);
                    self.random_tick(x, y, z);
                }
            }
        }
    }

    fn random_tick(&mut self, x: i32, y: i32, z: i32) {
        let id = self.world.get(x, y, z);
        match id {
            b::GRASS | b::SNOWY_GRASS => {
                if content::block(self.world.get(x, y + 1, z)).cull {
                    self.set_block(x, y, z, b::DIRT, 0);
                }
            }
            b::DIRT => {
                let above = self.world.get(x, y + 1, z);
                if content::block(above).opacity >= 15 || content::is_liquid(above) {
                    return;
                }
                let (sky, _) = self.world.light(x, y + 1, z);
                if sky < 9 {
                    return;
                }
                let r = self.rng.below(9) as i32;
                let (dx, dz) = (r % 3 - 1, r / 3 - 1);
                for dy in -1..=1 {
                    if self.world.get(x + dx, y + dy, z + dz) == b::GRASS {
                        self.set_block(x, y, z, b::GRASS, 0);
                        return;
                    }
                }
            }
            b::WHEAT => {
                let st = self.world.state(x, y, z);
                if st & 3 == 3 {
                    return;
                }
                let (sky, blk) = self.world.light(x, y, z);
                if sky.max(blk) < 9 {
                    return;
                }
                let wet = self.world.get(x, y - 1, z) == b::FARMLAND && self.world.state(x, y - 1, z) & 1 != 0;
                if self.rng.chance(if wet { 0.66 } else { 0.33 }) {
                    self.set_block(x, y, z, b::WHEAT, st + 1);
                }
            }
            b::FARMLAND => {
                let wet = (-4..=4).any(|dx| (-4..=4).any(|dz| (0..=1).any(|dy| self.world.get(x + dx, y + dy, z + dz) == b::WATER)));
                let st = self.world.state(x, y, z);
                if wet && st & 1 == 0 {
                    self.set_block(x, y, z, b::FARMLAND, 1);
                } else if !wet && st & 1 != 0 {
                    self.set_block(x, y, z, b::FARMLAND, 0);
                } else if !wet && self.world.get(x, y + 1, z) != b::WHEAT && self.rng.chance(0.2) {
                    self.set_block(x, y, z, b::DIRT, 0);
                }
            }
            b::SAP_OAK | b::SAP_BIRCH | b::SAP_PINE => {
                let (sky, _) = self.world.light(x, y, z);
                if sky >= 9 && self.rng.chance(0.12) {
                    self.grow_tree(x, y, z, id);
                }
            }
            b::LEAVES_OAK | b::LEAVES_BIRCH | b::LEAVES_PINE => {
                if self.world.state(x, y, z) & 1 != 0 {
                    return; // placed by the player
                }
                if !self.near_log(x, y, z) {
                    self.break_block(x, y, z, true);
                }
            }
            _ => {}
        }
    }

    fn near_log(&self, x: i32, y: i32, z: i32) -> bool {
        let mut seen = HashSet::new();
        let mut q = vec![(x, y, z, 0)];
        seen.insert((x, y, z));
        while let Some((cx, cy, cz, d)) = q.pop() {
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let n = (cx + dx, cy + dy, cz + dz);
                if seen.contains(&n) || d >= 4 {
                    continue;
                }
                seen.insert(n);
                let id = self.world.get(n.0, n.1, n.2);
                if content::is_log(id) {
                    return true;
                }
                if content::is_leaves(id) {
                    q.push((n.0, n.1, n.2, d + 1));
                }
            }
        }
        false
    }

    fn grow_tree(&mut self, x: i32, y: i32, z: i32, sapling: u8) {
        let (log, leaf, trunk) = match sapling {
            b::SAP_OAK => (b::LOG_OAK, b::LEAVES_OAK, 4 + self.rng.below(2) as i32),
            b::SAP_BIRCH => (b::LOG_BIRCH, b::LEAVES_BIRCH, 5 + self.rng.below(2) as i32),
            _ => (b::LOG_PINE, b::LEAVES_PINE, 6 + self.rng.below(3) as i32),
        };
        for dy in 1..=trunk + 1 {
            if self.world.get(x, y + dy, z) != b::AIR {
                return;
            }
        }
        for dy in 0..trunk {
            self.set_block(x, y + dy, z, log, 0);
        }
        let top = y + trunk - 1;
        let r = if sapling == b::SAP_OAK { 2 } else { 1 };
        for dy in -1..=1 {
            let rr = if dy == 1 { 1 } else { r };
            for dx in -rr..=rr {
                for dz in -rr..=rr {
                    if (dx as i32).abs() == rr && (dz as i32).abs() == rr && rr > 1 {
                        continue;
                    }
                    let (lx, ly, lz) = (x + dx, top + dy, z + dz);
                    if self.world.get(lx, ly, lz) == b::AIR {
                        self.set_block(lx, ly, lz, leaf, 0);
                    }
                }
            }
        }
        if self.world.get(x, top + 2, z) == b::AIR {
            self.set_block(x, top + 2, z, leaf, 0);
        }
    }

    /// Moves water (each call) and lava (when `lava`) one step.
    fn flow(&mut self, lava: bool) {
        let cells: Vec<(i32, i32, i32)> = self.liquid.iter().copied().collect();
        self.liquid.clear();
        let mut budget = 256;
        for (x, y, z) in cells {
            let id = self.world.get(x, y, z);
            if !content::is_liquid(id) {
                continue;
            }
            if id == b::LAVA && !lava {
                self.liquid.insert((x, y, z));
                continue;
            }
            if budget == 0 {
                self.liquid.insert((x, y, z));
                continue;
            }
            budget -= 1;
            let level = self.world.state(x, y, z) & 7;
            let max = if id == b::WATER { 6 } else { 3 };
            // A flowing cell needs a feeder: the same liquid above, or a neighbor one level up.
            if level > 0 {
                let fed = self.world.get(x, y + 1, z) == id
                    || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                        self.world.get(x + dx, y, z + dz) == id && (self.world.state(x + dx, y, z + dz) & 7) < level
                    });
                if !fed {
                    self.set_block(x, y, z, b::AIR, 0);
                    continue;
                }
            }
            // Meeting the other liquid hardens it.
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0), (0, 1, 0)] {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                let n = self.world.get(nx, ny, nz);
                if id == b::WATER && n == b::LAVA {
                    let hard = if self.world.state(nx, ny, nz) & 7 == 0 { b::BASALT } else { b::COBBLE };
                    self.set_block(nx, ny, nz, hard, 0);
                }
            }
            let below = self.world.get(x, y - 1, z);
            if y > 0 && (below == b::AIR || (content::block(below).replaceable && !content::is_liquid(below))) {
                if below != b::AIR {
                    self.break_block(x, y - 1, z, true);
                }
                self.set_block(x, y - 1, z, id, 1);
                continue;
            }
            if below == id {
                continue;
            }
            if level >= max {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if !self.world.loaded(nx, nz) {
                    continue;
                }
                let n = self.world.get(nx, y, nz);
                let nl = level + 1;
                if n == b::AIR || (content::block(n).replaceable && !content::is_liquid(n)) {
                    if n != b::AIR {
                        self.break_block(nx, y, nz, true);
                    }
                    self.set_block(nx, y, nz, id, nl);
                } else if n == id && (self.world.state(nx, y, nz) & 7) > nl {
                    self.set_block(nx, y, nz, id, nl);
                } else if id == b::LAVA && n == b::WATER {
                    self.set_block(nx, y, nz, b::COBBLE, 0);
                }
            }
        }
    }

    fn furnaces(&mut self, dt: f32) {
        let mut light_changes = Vec::new();
        for (pos, be) in self.bents.iter_mut() {
            let BlockEntity::Furnace(f) = be else { continue };
            let result = f.input.id;
            let out = content::smelt(result).filter(|_| !f.input.is_empty());
            let room = |f: &Furnace, o: u16| f.output.is_empty() || (f.output.id == o && f.output.n < f.output.max());
            let can = out.is_some_and(|o| room(f, o));
            if f.burn <= 0.0 && can && !f.fuel.is_empty() && content::fuel(f.fuel.id) > 0.0 {
                f.burn = content::fuel(f.fuel.id) * content::SMELT_SECONDS;
                f.burn_max = f.burn;
                if f.fuel.id == it::LAVA_BUCKET {
                    f.fuel = Stack::of(it::BUCKET, 1);
                } else {
                    f.fuel.n -= 1;
                    if f.fuel.n == 0 {
                        f.fuel = Stack::EMPTY;
                    }
                }
            }
            let was = f.burn > 0.0;
            if f.burn > 0.0 {
                f.burn -= dt;
                if can {
                    f.progress += dt;
                    if f.progress >= content::SMELT_SECONDS {
                        f.progress = 0.0;
                        let o = out.unwrap();
                        if f.output.is_empty() {
                            f.output = Stack::of(o, 1);
                        } else {
                            f.output.n += 1;
                        }
                        f.input.n -= 1;
                        if f.input.n == 0 {
                            f.input = Stack::EMPTY;
                        }
                    }
                } else {
                    f.progress = 0.0;
                }
            } else {
                f.progress = (f.progress - dt * 2.0).max(0.0);
            }
            if was != (f.burn > 0.0) || (f.burn > 0.0) != (self.world.state(pos.0, pos.1, pos.2) & 4 != 0) {
                light_changes.push((*pos, f.burn > 0.0));
            }
        }
        for ((x, y, z), lit) in light_changes {
            if self.world.get(x, y, z) == b::FURNACE {
                let st = self.world.state(x, y, z);
                let new = if lit { st | 4 } else { st & !4 };
                if new != st {
                    self.world.set(x, y, z, b::FURNACE, new);
                    self.world.touch_around(x, z);
                }
            }
        }
    }

    fn spawn_creatures(&mut self) {
        let p = self.player.body.pos;
        // Hostiles far away and long out of sight go.
        let daylight = self.daylight();
        self.ents.mobs.retain(|m| !(m.kind.hostile() && (m.body.pos - p).len() > 56.0));
        if self.info.difficulty == 0 {
            self.ents.mobs.retain(|m| !m.kind.hostile());
        }
        let cap = match self.info.difficulty {
            0 => 0,
            1 => 12,
            _ => 18,
        };
        let hostile = self.ents.hostile_count();
        for _ in 0..3 {
            if hostile >= cap || self.player.dead {
                break;
            }
            let a = self.rng.f() * std::f32::consts::TAU;
            let r = self.rng.range(24.0, 44.0);
            let (x, z) = ((p.x + a.cos() * r).floor() as i32, (p.z + a.sin() * r).floor() as i32);
            if !self.world.loaded(x, z) {
                continue;
            }
            // Try a cave level or the surface.
            let y = if self.rng.chance(0.5) {
                self.world.ground(x, z).map_or(-1, |g| g + 1)
            } else {
                self.rng.range(6.0, (p.y + 8.0).min(60.0)) as i32
            };
            if y <= 1 || y >= H - 2 || !crate::mobs::standable(&self.world, x, y, z) {
                continue;
            }
            let (sky, blk) = self.world.light(x, y, z);
            if blk > 7 || (sky as f32 * daylight) > 7.0 {
                continue;
            }
            let underground = sky == 0 && y < 40;
            let kind = if underground && y < 24 && self.rng.chance(0.6) {
                Kind::Shardmite
            } else if !underground && self.is_night() && self.rng.chance(0.3) {
                Kind::Wisp
            } else {
                Kind::Mossling
            };
            let pos = v3(x as f32 + 0.5, y as f32 + if kind == Kind::Wisp { 3.0 } else { 0.0 }, z as f32 + 0.5);
            self.ents.spawn(kind, pos, &mut self.rng);
        }
        // Daytime animals come back slowly where there are few.
        if self.ents.passive_count() < 8 && self.rng.chance(0.05) && daylight > 0.8 {
            let a = self.rng.f() * std::f32::consts::TAU;
            let r = self.rng.range(26.0, 40.0);
            let (x, z) = ((p.x + a.cos() * r).floor() as i32, (p.z + a.sin() * r).floor() as i32);
            if let Some(g) = self.world.ground(x, z) {
                if self.world.get(x, g, z) == b::GRASS && crate::mobs::standable(&self.world, x, g + 1, z) {
                    use Kind::*;
                    let animals = [Puffbird, Hornox, Fluffle, Cat, Dog, Pony];
                    let kind = animals[self.rng.below(animals.len() as u32) as usize];
                    for k in 0..2 {
                        self.ents.spawn(kind, v3(x as f32 + 0.5 + k as f32 * 0.8, g as f32 + 1.0, z as f32 + 0.5), &mut self.rng);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ saving

    /// Saves changed columns with the world and the player, as one batch
    /// (see `save::commit`). With `wait`, blocks until it is on disk and
    /// reports the error if it is not.
    pub fn save(&mut self, wait: bool) -> Result<(), String> {
        if self.preview || self.writer.is_none() {
            return Ok(());
        }
        let keys: Vec<(i32, i32)> = self.world.cols.iter().filter(|(_, s)| s.dirty).map(|(k, _)| *k).collect();
        let mut files = Vec::new();
        for &k in &keys {
            let extra = self.column_things(k);
            let slot = self.world.cols.get_mut(&k).unwrap();
            slot.dirty = false;
            slot.modified = true;
            slot.things = extra != ColumnExtra::default();
            files.push((save::column_path(&self.info.dir, k.0, k.1), Data::Column(slot.col.clone(), extra)));
        }
        let mut sent = Vec::new();
        for (k, kept) in self.kept.iter() {
            if kept.batch.is_none() {
                files.push((save::column_path(&self.info.dir, k.0, k.1), Data::Column(kept.col.clone(), kept.extra.clone())));
                sent.push(*k);
            }
        }
        let id = self.save_files(files);
        for k in keys {
            if let Some(slot) = self.world.cols.get_mut(&k) {
                slot.saved_in = id.unwrap_or(0);
            }
        }
        for k in sent {
            if let Some(kept) = self.kept.get_mut(&k) {
                kept.batch = id;
            }
        }
        let writer = self.writer.as_ref().unwrap();
        if wait {
            writer.flush().map_err(|e| e.to_string())?;
        }
        self.save_error = writer.error();
        Ok(())
    }

    /// Queues `files` with the world and the player as one save; its number.
    fn save_files(&mut self, mut files: Vec<(PathBuf, Data)>) -> Option<u64> {
        let writer = self.writer.as_ref()?;
        files.push((self.info.dir.join("world.txt"), Data::Bytes(self.info.text().into_bytes())));
        files.push((self.info.dir.join("player.txt"), Data::Bytes(self.player.text().into_bytes())));
        Some(writer.save(self.info.dir.clone(), files))
    }

    /// Autosave every minute; a failed save shows until it is written.
    pub fn autosave(&mut self, dt: f32) {
        self.save_t += dt;
        if self.save_t >= 60.0 {
            self.save_t = 0.0;
            self.mark_all_things();
            if let Err(e) = self.save(false) {
                self.save_error = Some(e);
            }
        } else if let Some(w) = &self.writer {
            // A save that fails after it was handed over shows at once.
            self.save_error = w.error();
        }
    }

    /// Marks for saving every column whose creatures, items or block
    /// entities may have changed: those that hold some now, and those whose
    /// file held some.
    pub fn mark_all_things(&mut self) {
        let mut keys = HashSet::new();
        for m in &self.ents.mobs {
            if !m.kind.hostile() {
                keys.insert(split_pos(m.body.pos));
            }
        }
        for i in &self.ents.items {
            keys.insert(split_pos(i.body.pos));
        }
        for k in self.bents.keys() {
            keys.insert((k.0.div_euclid(W), k.2.div_euclid(W)));
        }
        for (k, s) in self.world.cols.iter_mut() {
            if s.things || keys.contains(k) {
                s.dirty = true;
            }
        }
    }

    pub fn second(&mut self, dt: f32) -> bool {
        self.second_t += dt;
        if self.second_t >= 1.0 {
            self.second_t -= 1.0;
            true
        } else {
            false
        }
    }

}

fn split_pos(p: V3) -> (i32, i32) {
    ((p.x.floor() as i32).div_euclid(W), (p.z.floor() as i32).div_euclid(W))
}

/// The direction a facing value points: 0 +x, 1 −x, 2 +z, 3 −z.
pub fn facing_dir(f: u8) -> (i32, i32) {
    match f & 3 {
        0 => (1, 0),
        1 => (-1, 0),
        2 => (0, 1),
        _ => (0, -1),
    }
}

/// The facing (0 +x, 1 −x, 2 +z, 3 −z) closest to a yaw.
pub fn yaw_facing(yaw: f32) -> u8 {
    let (sx, sz) = (yaw.sin(), -yaw.cos());
    if sx.abs() > sz.abs() {
        if sx > 0.0 {
            0
        } else {
            1
        }
    } else if sz > 0.0 {
        2
    } else {
        3
    }
}

pub fn is_shape(id: u8, shape: Shape) -> bool {
    content::block(id).shape == shape
}
