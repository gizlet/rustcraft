//! The screens: title (over a slowly circling world), the world list, a new
//! world, loading and play, with the pause, settings, journal, death,
//! inventory and keyboard overlays. Everything works with a gamepad alone.

use crate::audio::{self, Audio, S};
use crate::content::{self, CHAPTERS, MILESTONES};
use crate::game::{spawn_point, Game, DAY};
use crate::hud::{self, rgb, rgba, Icons, ACCENT, BAD, DIM, GOLD, INK};
use crate::input::{Button, Controls};
use crate::invui::{self, InvUi};
use crate::math::{hash, v3};
use crate::mobs::Event;
use crate::play::{Aim, Open};
use crate::save::{self, Mode, WorldInfo};
use crate::settings::{Settings, HANDHELD};
use crate::text::{self, fill, Text};
use crate::view;
#[cfg(not(target_os = "emscripten"))]
use raylib_sys as ffi;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Worlds,
    NewWorld,
    Loading,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kb {
    NewName,
    NewSeed,
    Rename(usize),
}

enum Overlay {
    Pause { sel: usize },
    Settings { sel: usize },
    Journal { sel: usize, scroll: usize },
    Inv(InvUi),
    Dead { sel: usize },
    Keyboard { text: String, sel: usize, digits: bool, purpose: Kb },
}

pub struct NewWorld {
    pub name: String,
    pub seed: String,
    pub mode: Mode,
    pub difficulty: u8,
    pub look: u8,
    pub sel: usize,
}

const SETTINGS_ROWS: usize = 11;
const KEYS: [&str; 5] = ["ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ-_.'", "0123456789", "abcdefghij"];
const KEYS2: [&str; 2] = ["klmnopqrst", "uvwxyz !?&"];

pub struct App {
    pub painter: Painter,
    pub icons: Icons,
    pub controls: Controls,
    pub audio: Audio,
    pub settings: Settings,
    pub screen: Screen,
    overlays: Vec<Overlay>,
    pub game: Option<Game>,
    pub preview: Option<Game>,
    worlds: Vec<WorldInfo>,
    title_sel: usize,
    worlds_sel: usize,
    world_action: Option<usize>,
    /// Why the last world operation failed.
    world_error: Option<String>,
    settings_error: Option<String>,
    delete_armed: f32,
    new: NewWorld,
    pub time: f32,
    pub quit: bool,
    /// Pictures for the Store: no HUD, and the title over the world for the cover.
    pub hide_hud: bool,
    pub cover: bool,
    pub workers: usize,
    pub fps: f32,
    pub frame_ms: f32,
    step_acc: f32,
    loading_t: f32,
}

fn mode_text(m: Mode) -> Text {
    match m {
        Mode::Survival => text::SURVIVAL,
        Mode::Creative => text::CREATIVE,
    }
}

fn difficulty_text(d: u8) -> Text {
    [text::PEACEFUL, text::NORMAL, text::HARD][d.min(2) as usize]
}

impl App {
    pub fn new(painter: Painter, audio: Audio, workers: usize) -> App {
        let settings = Settings::load();
        text::set_english(settings.english.unwrap_or_else(text::system_english));
        App {
            painter,
            icons: Icons::new(),
            controls: Controls::new(),
            audio,
            settings,
            screen: Screen::Title,
            overlays: Vec::new(),
            game: None,
            preview: None,
            worlds: save::list_worlds(),
            title_sel: 0,
            worlds_sel: 0,
            world_action: None,
            world_error: None,
            settings_error: None,
            delete_armed: 0.0,
            new: NewWorld { name: String::new(), seed: String::new(), mode: Mode::Survival, difficulty: 1, look: 0, sel: 0 },
            time: 0.0,
            quit: false,
            hide_hud: false,
            cover: false,
            workers,
            fps: 60.0,
            frame_ms: 16.0,
            step_acc: 0.0,
            loading_t: 0.0,
        }
    }

    fn apply_settings(&mut self) {
        text::set_english(self.settings.english.unwrap_or_else(text::system_english));
        self.audio.music_volume = self.settings.music as f32 / 100.0;
        self.audio.sound_volume = self.settings.sound as f32 / 100.0;
        let r = self.settings.view_distance();
        if let Some(g) = &mut self.game {
            g.radius = r;
        }
        if let Some(g) = &mut self.preview {
            g.radius = r.min(5);
        }
    }

    /// The world the title screen circles over.
    fn ensure_preview(&mut self) {
        if self.preview.is_some() {
            return;
        }
        let seed = 20261209;
        let spawn = spawn_point(seed);
        let info = WorldInfo {
            dir: std::path::PathBuf::new(),
            name: String::new(),
            seed,
            gen: 1,
            mode: Mode::Creative,
            difficulty: 0,
            time: DAY * 0.2,
            spawn,
            played: 0.0,
            look: 0,
            saved_at: 0,
        };
        let mut g = Game::new(info, true, self.settings.view_distance().min(5), self.workers, true);
        g.player.body.pos = v3(spawn.0 as f32 + 0.5, spawn.1 as f32 + 14.0, spawn.2 as f32 + 0.5);
        g.player.pitch = -0.32;
        g.player.flying = true;
        self.preview = Some(g);
    }

    pub fn apply_settings_public(&mut self) {
        self.apply_settings();
    }

    /// Prepares a menu capture over the title world.
    pub fn setup_menu_capture(&mut self, scene: &str) {
        let world = |name: &str, mode: Mode, difficulty: u8, days: f64, played: f64| WorldInfo {
            dir: std::path::PathBuf::new(),
            name: name.to_string(),
            seed: 1,
            gen: 1,
            mode,
            difficulty,
            time: DAY * days,
            spawn: (0, 64, 0),
            played,
            look: 0,
            saved_at: 0,
        };
        let en = text::english();
        self.worlds = vec![
            world(if en { "Lakeside farm" } else { "湖边农场" }, Mode::Survival, 1, 12.4, 9100.0),
            world(if en { "Crystal caves" } else { "晶石洞穴" }, Mode::Survival, 2, 3.2, 2600.0),
            world(if en { "Sky castle" } else { "天空城堡" }, Mode::Creative, 0, 1.5, 780.0),
        ];
        match scene {
            "worlds" => {
                self.screen = Screen::Worlds;
                self.worlds_sel = 1;
                self.world_action = Some(3);
                self.delete_armed = 3.0;
            }
            "new" | "keyboard" => {
                self.screen = Screen::NewWorld;
                self.new = NewWorld { name: fill(text::WORLD_N.get(), &[&4]), seed: String::new(), mode: Mode::Survival, difficulty: 1, look: 2, sel: 3 };
                if scene == "keyboard" {
                    let t = self.new.name.clone();
                    self.overlays.push(Overlay::Keyboard { text: t, sel: 12, digits: false, purpose: Kb::NewName });
                }
            }
            _ => self.screen = Screen::Title,
        }
    }

    /// Prepares a capture scene once the world is set.
    pub fn setup_capture(&mut self, scene: &str) {
        let Some(g) = &mut self.game else { return };
        use crate::content::{b, it, tool_id, ToolKind};
        use crate::inv::Stack;
        let kit = [
            Stack::of(tool_id(3, ToolKind::Pick), 1),
            Stack::of(tool_id(1, ToolKind::Sword), 1),
            Stack::of(b::TORCH as u16, 37),
            Stack::of(b::COBBLE as u16, 64),
            Stack::of(b::PLANKS_OAK as u16, 22),
            Stack::of(it::BREAD, 6),
            Stack::of(b::WORKBENCH as u16, 1),
            Stack::of(it::BOW, 1),
            Stack::of(b::DIRT as u16, 48),
            Stack::of(it::INGOT_IRON, 7),
            Stack::of(it::STICK, 12),
            Stack::of(it::COAL, 19),
            Stack::of(it::INGOT_COPPER, 4),
            Stack::of(b::LOG_OAK as u16, 9),
            Stack::of(it::APPLE, 3),
            Stack::of(b::SAND as u16, 31),
            Stack::of(it::ARROW, 24),
            Stack::of(it::CRYSTAL, 2),
        ];
        for (i, s) in kit.iter().enumerate() {
            g.player.inv.slots[i] = *s;
        }
        g.player.inv.armor[0] = Stack::of(crate::content::armor_id(1, 0), 1);
        g.player.inv.armor[1] = Stack::of(crate::content::armor_id(1, 1), 1);
        g.player.health = 17.0;
        g.player.hunger = 14.0;
        let near = {
            let (x, y, z) = g.player.body.pos.floor_i();
            (x + 2, y, z)
        };
        match scene {
            "inventory" => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Player { bench: true }, false))),
            "creative" => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Player { bench: false }, true))),
            "chest" => {
                let mut slots = vec![Stack::EMPTY; 27];
                for (i, s) in [(0, Stack::of(b::COBBLE as u16, 64)), (1, Stack::of(b::COBBLE as u16, 41)), (4, Stack::of(it::WHEAT, 12)),
                    (9, Stack::of(it::CRYSTAL, 3)), (13, Stack::of(b::GLASS as u16, 16)), (20, Stack::of(it::FEATHER, 7))]
                {
                    slots[i] = s;
                }
                g.bents.insert(near, crate::save::BlockEntity::Chest(slots));
                self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Chest(near), false)));
            }
            "furnace" => {
                let f = crate::save::Furnace {
                    input: Stack::of(b::ORE_IRON as u16, 5),
                    fuel: Stack::of(it::COAL, 3),
                    output: Stack::of(it::INGOT_IRON, 2),
                    burn: 30.0,
                    burn_max: 64.0,
                    progress: 5.0,
                };
                g.bents.insert(near, crate::save::BlockEntity::Furnace(f));
                self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Furnace(near), false)));
            }
            "pause" => self.overlays.push(Overlay::Pause { sel: 0 }),
            "settings" => self.overlays.push(Overlay::Settings { sel: 0 }),
            "journal" => {
                g.player.milestones = 0b1_1101_1111;
                self.overlays.push(Overlay::Journal { sel: 6, scroll: 0 });
            }
            "dead" => self.overlays.push(Overlay::Dead { sel: 0 }),
            "hud" | "ride" | "saddle" => {}
            "animals" => g.player.inv.slots[0] = Stack::EMPTY,
            "inspect" => g.select_hold = Some(1.0),
            _ => {
                g.preview = true;
                self.hide_hud = true;
                self.cover = scene == "cover";
            }
        }
    }

    pub fn capture_step(&mut self, dt: f32) {
        self.time += dt;
        if matches!(self.screen, Screen::Title | Screen::Worlds | Screen::NewWorld) {
            self.ensure_preview();
            if let Some(g) = &mut self.preview {
                g.stream();
                g.frame(None, &self.settings, dt);
            }
        } else if let Some(g) = &mut self.game {
            g.stream();
        }
    }

    /// Last touches before the picture: creatures in view.
    pub fn capture_finish(&mut self, scene: &str) {
        let Some(g) = &mut self.game else { return };
        if matches!(scene, "ride" | "saddle") {
            let at = g.player.body.pos;
            g.ents.spawn(crate::mobs::Kind::Pony, at, &mut g.rng);
            g.mount(g.ents.mobs.len() - 1);
            g.player.third_person = scene == "ride";
        }
        if scene == "animals" {
            use crate::mobs::Kind;
            let p = g.player.body.pos;
            let (sin, cos) = g.player.yaw.sin_cos();
            for (kind, side, distance, turn) in [
                (Kind::Cat, -1.55, 2.8, 2.68),
                (Kind::Pony, 0.24, 2.96, 4.06),
                (Kind::Dog, 1.5, 3.1, 3.64),
            ] {
                let mut pos = p + v3(sin, 0.0, -cos) * distance + v3(cos, 0.0, sin) * side;
                let (x, _, z) = pos.floor_i();
                if let Some(y) = g.world.ground(x, z) {
                    pos.y = (y + 1) as f32;
                    g.ents.spawn(kind, pos, &mut g.rng).yaw = g.player.yaw + turn;
                }
            }
        }
        if matches!(scene, "world" | "cover" | "hud" | "night") {
            let p = g.player.body.pos;
            let f = g.player.forward();
            let kinds: &[crate::mobs::Kind] = if scene == "night" {
                &[crate::mobs::Kind::Mossling, crate::mobs::Kind::Wisp]
            } else {
                &[crate::mobs::Kind::Hornox, crate::mobs::Kind::Puffbird, crate::mobs::Kind::Fluffle]
            };
            for (i, k) in kinds.iter().enumerate() {
                let d = 5.0 + i as f32 * 2.5;
                let side = (i as f32 - 1.0) * 2.5;
                let at = p + v3(f.x, 0.0, f.z).norm() * d + v3(-f.z, 0.0, f.x).norm() * side;
                let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
                // The first ground below any tree canopy; never a cave further down.
                let floor = (1..crate::world::H - 2)
                    .rev()
                    .find(|&y| {
                        let id = g.world.get(x, y, z);
                        content::block(id).solid && !content::is_leaves(id) && !content::is_log(id)
                    })
                    .filter(|&y| crate::mobs::standable(&g.world, x, y + 1, z));
                if let Some(y) = floor {
                    let up = if *k == crate::mobs::Kind::Wisp { 3.0 } else { 1.0 };
                    let m = g.ents.spawn(*k, v3(at.x, y as f32 + up, at.z), &mut g.rng);
                    m.yaw = g.player.yaw + 2.6;
                }
            }
        }
    }

    fn click(&mut self) {
        self.audio.play(S::Click, None);
    }

    // -------------------------------------------------------------- update

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.delete_armed = (self.delete_armed - dt).max(0.0);
        let menus = matches!(self.screen, Screen::Title | Screen::Worlds | Screen::NewWorld);
        if menus {
            self.ensure_preview();
            if let Some(g) = &mut self.preview {
                g.player.yaw += dt * 0.045;
                g.stream();
                g.frame(None, &self.settings, dt);
            }
        } else if self.preview.is_some() && self.screen == Screen::Playing {
            self.preview = None;
        }
        self.audio.update(dt, self.screen == Screen::Playing || self.screen == Screen::Title);
        if !self.overlays.is_empty() {
            self.update_overlay(dt);
            // The world keeps going under the inventory and the death screen.
            let live = matches!(self.overlays.last(), Some(Overlay::Inv(_)) | Some(Overlay::Dead { .. }));
            if self.screen == Screen::Playing && live {
                self.step_game(dt, false);
            }
            return;
        }
        match self.screen {
            Screen::Title => self.update_title(),
            Screen::Worlds => self.update_worlds(),
            Screen::NewWorld => self.update_new(),
            Screen::Loading => self.update_loading(dt),
            Screen::Playing => self.step_game(dt, true),
        }
    }

    fn step_game(&mut self, dt: f32, input: bool) {
        let Some(g) = &mut self.game else { return };
        g.stream();
        let c = if input { Some(&self.controls) } else { None };
        let open = g.frame(c, &self.settings, dt);
        let ear = g.player.eye();
        let events: Vec<Event> = g.events.drain(..).collect();
        let pos = g.player.body.pos;
        let under = g.world.get(pos.x.floor() as i32, (pos.y - 0.5).floor() as i32, pos.z.floor() as i32);
        // Footsteps.
        if g.player.step_dist > 2.0 {
            g.player.step_dist -= 2.0;
            if g.player.body.on_ground && !g.player.flying {
                self.audio.play(S::Step(audio::material(under)), None);
            }
        }
        for e in events {
            match e {
                Event::Broke(id) => self.audio.play(S::Break(audio::material(id)), None),
                Event::Placed(id) => self.audio.play(S::Place(audio::material(id)), None),
                Event::Door => self.audio.play(S::Door, None),
                Event::ToolBroke => self.audio.play(S::ToolBreak, None),
                Event::Eat => self.audio.play(S::Eat, None),
                Event::Shoot => self.audio.play(S::Bow, None),
                Event::Pickup(s) if s.n > 0 => self.audio.play(S::Pop, None),
                Event::HurtPlayer { .. } => self.audio.play(S::Hurt, None),
                Event::MobHurt(_, at) => self.audio.play(S::MobHurt, Some((at, ear))),
                Event::MobSound(k, at) => self.audio.mob(k, at, ear),
                Event::Fireball(at) => self.audio.play(S::Fire, Some((at, ear))),
                _ => {}
            }
        }
        let g = self.game.as_mut().unwrap();
        if let Some((pos, p)) = g.player.breaking {
            let id = g.world.get(pos.0, pos.1, pos.2);
            if ((p * 6.0) as i32) != (((p - dt * 0.5) * 6.0) as i32) {
                self.audio.play(S::Dig(audio::material(id)), None);
            }
        }
        if g.toasts.iter().any(|t| (t.life - 4.0).abs() < 0.0001) {
            self.audio.play(S::Chime, None);
        }
        // Death closes whatever screen was open, the inventory included.
        if g.player.dead && !matches!(self.overlays.last(), Some(Overlay::Dead { .. })) {
            for o in self.overlays.drain(..) {
                if let Overlay::Inv(mut ui) = o {
                    ui.close(g);
                }
            }
            self.overlays.push(Overlay::Dead { sel: 0 });
            return;
        }
        let creative = g.creative();
        match open {
            Some(Open::Pause) => {
                self.overlays.push(Overlay::Pause { sel: 0 });
                self.audio.play(S::Click, None);
            }
            Some(Open::Journal) => self.overlays.push(Overlay::Journal { sel: 0, scroll: 0 }),
            Some(Open::Inventory) => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Player { bench: near_bench(g) }, creative))),
            Some(Open::Bench) => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Player { bench: true }, creative))),
            Some(Open::Chest(p)) => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Chest(p), creative))),
            Some(Open::Furnace(p)) => self.overlays.push(Overlay::Inv(InvUi::new(invui::Kind::Furnace(p), creative))),
            None => {}
        }
        let _ = &mut self.step_acc;
    }

    fn update_title(&mut self) {
        let c = &self.controls;
        let items = if HANDHELD || cfg!(target_os = "emscripten") { 2 } else { 3 };
        if c.nav(Button::Up) {
            self.title_sel = (self.title_sel + items - 1) % items;
            self.audio.play(S::Click, None);
        }
        if c.nav(Button::Down) {
            self.title_sel = (self.title_sel + 1) % items;
            self.audio.play(S::Click, None);
        }
        if self.controls.pressed(Button::A) {
            self.audio.play(S::Click, None);
            match self.title_sel {
                0 => {
                    self.world_error = None;
                    self.worlds = save::list_worlds();
                    self.worlds_sel = if self.worlds.is_empty() { 0 } else { 1 };
                    self.screen = Screen::Worlds;
                }
                1 => self.overlays.push(Overlay::Settings { sel: 0 }),
                _ => self.quit = true,
            }
        }
    }

    fn update_worlds(&mut self) {
        let n = self.worlds.len() + 1;
        let c = &self.controls;
        if let Some(a) = self.world_action {
            let actions = 4;
            if c.nav(Button::Left) {
                self.world_action = Some((a + actions - 1) % actions);
            }
            if c.nav(Button::Right) {
                self.world_action = Some((a + 1) % actions);
            }
            if c.pressed(Button::B) {
                self.world_action = None;
                self.delete_armed = 0.0;
                return;
            }
            if c.pressed(Button::A) {
                let wi = self.worlds_sel - 1;
                self.audio.play(S::Click, None);
                match a {
                    0 => {
                        let info = self.worlds[wi].clone();
                        self.start(info);
                    }
                    1 => {
                        let name = self.worlds[wi].name.clone();
                        self.overlays.push(Overlay::Keyboard { text: name, sel: 0, digits: false, purpose: Kb::Rename(wi) });
                    }
                    2 => {
                        let src = self.worlds[wi].clone();
                        let dir = save::new_world_dir();
                        let name = fill(text::COPY_OF.get(), &[&src.name]);
                        self.world_error = save::copy_named_world(&src, &dir, name).err().map(|e| e.to_string());
                        self.worlds = save::list_worlds();
                        self.world_action = None;
                    }
                    _ => {
                        if self.delete_armed > 0.0 {
                            self.world_error = save::delete_world(&self.worlds[wi].dir).err().map(|e| e.to_string());
                            self.worlds = save::list_worlds();
                            self.worlds_sel = self.worlds_sel.min(self.worlds.len());
                            self.world_action = None;
                            self.delete_armed = 0.0;
                        } else {
                            self.delete_armed = 3.0;
                        }
                    }
                }
            }
            return;
        }
        if c.nav(Button::Up) {
            self.worlds_sel = (self.worlds_sel + n - 1) % n;
            self.audio.play(S::Click, None);
        }
        if c.nav(Button::Down) {
            self.worlds_sel = (self.worlds_sel + 1) % n;
            self.audio.play(S::Click, None);
        }
        if c.pressed(Button::B) {
            self.screen = Screen::Title;
            self.audio.play(S::Click, None);
            return;
        }
        if c.pressed(Button::A) {
            self.audio.play(S::Click, None);
            if self.worlds_sel == 0 {
                let n = self.worlds.len() + 1;
                self.new = NewWorld {
                    name: fill(text::WORLD_N.get(), &[&n]),
                    seed: String::new(),
                    mode: Mode::Survival,
                    difficulty: 1,
                    look: (hash(save::now_secs(), 3) % 6) as u8,
                    sel: 0,
                };
                self.screen = Screen::NewWorld;
            } else {
                self.world_action = Some(0);
            }
        }
    }

    fn update_new(&mut self) {
        let c = &self.controls;
        let rows = 6;
        if c.nav(Button::Up) {
            self.new.sel = (self.new.sel + rows - 1) % rows;
            self.audio.play(S::Click, None);
        }
        if c.nav(Button::Down) {
            self.new.sel = (self.new.sel + 1) % rows;
            self.audio.play(S::Click, None);
        }
        if c.pressed(Button::B) {
            self.screen = Screen::Worlds;
            self.audio.play(S::Click, None);
            return;
        }
        let left = c.nav(Button::Left);
        let right = c.nav(Button::Right) || (c.pressed(Button::A) && (2..5).contains(&self.new.sel));
        let d: i32 = if right { 1 } else if left { -1 } else { 0 };
        match self.new.sel {
            0 if c.pressed(Button::A) => {
                let t = self.new.name.clone();
                self.overlays.push(Overlay::Keyboard { text: t, sel: 0, digits: false, purpose: Kb::NewName });
            }
            1 if c.pressed(Button::A) => {
                let t = self.new.seed.clone();
                self.overlays.push(Overlay::Keyboard { text: t, sel: 30, digits: true, purpose: Kb::NewSeed });
            }
            2 if d != 0 => self.new.mode = if self.new.mode == Mode::Survival { Mode::Creative } else { Mode::Survival },
            3 if d != 0 => self.new.difficulty = ((self.new.difficulty as i32 + d).rem_euclid(3)) as u8,
            4 if d != 0 => self.new.look = ((self.new.look as i32 + d).rem_euclid(6)) as u8,
            5 if c.pressed(Button::A) => {
                self.audio.play(S::Click, None);
                let seed = if self.new.seed.trim().is_empty() {
                    hash(save::now_secs(), 0x5EED) % 1_000_000_000_000
                } else {
                    self.new.seed.trim().parse::<u64>().unwrap_or_else(|_| self.new.seed.bytes().fold(7, |h, b| hash(h, b as u64)))
                };
                let info = WorldInfo {
                    dir: save::new_world_dir(),
                    name: if self.new.name.trim().is_empty() { fill(text::WORLD_N.get(), &[&1]) } else { self.new.name.trim().to_string() },
                    seed,
                    gen: crate::gen::GEN,
                    mode: self.new.mode,
                    difficulty: self.new.difficulty,
                    time: DAY * 0.08,
                    spawn: spawn_point(seed),
                    played: 0.0,
                    look: self.new.look,
                    saved_at: save::now_secs(),
                };
                if let Err(e) = std::fs::create_dir_all(&info.dir).and_then(|_| info.write()) {
                    self.world_error = Some(e.to_string());
                    self.screen = Screen::Worlds;
                    eprintln!("rustcraft: could not create the world: {e}");
                    return;
                }
                self.start(info);
            }
            _ => {}
        }
        if d != 0 && (2..5).contains(&self.new.sel) {
            self.audio.play(S::Click, None);
        }
    }

    /// Opens a world and shows the loading screen.
    /// A world whose last save cannot be finished stays closed: playing or
    /// saving it could lose what only its journal holds.
    pub fn start(&mut self, info: WorldInfo) {
        let refused = match save::recover(&info.dir) {
            Err(e) => Some(fill(text::RECOVER_FAILED.get(), &[&e])),
            Ok(()) => save::read_player(&info.dir).err().map(|e| fill(text::PLAYER_UNREADABLE.get(), &[&e])),
        };
        if let Some(why) = refused {
            eprintln!("rustcraft: {} stays closed: {why}", info.dir.display());
            self.world_error = Some(why);
            self.worlds = save::list_worlds();
            self.screen = Screen::Worlds;
            return;
        }
        self.world_error = None;
        self.preview = None;
        self.world_action = None;
        let radius = self.settings.view_distance();
        self.game = Some(Game::new(info, false, radius, self.workers, true));
        self.screen = Screen::Loading;
        self.loading_t = 0.0;
    }

    fn update_loading(&mut self, dt: f32) {
        self.loading_t += dt;
        let Some(g) = &mut self.game else { return };
        g.stream();
        // A world that cannot finish loading can be left (nothing is saved).
        if g.read_error.is_some() && self.controls.pressed(Button::B) {
            self.game = None;
            self.worlds = save::list_worlds();
            self.screen = Screen::Worlds;
            return;
        }
        let r = g.radius.min(2);
        let (done, all) = g.progress(r);
        if done >= all {
            // Lift the player out of anything solid at the spawn.
            let mut tries = 0;
            while g.player.body.stuck(&g.world) && tries < 64 {
                g.player.body.pos.y += 1.0;
                tries += 1;
            }
            self.screen = Screen::Playing;
        }
    }

    // -------------------------------------------------------------- overlays

    fn update_overlay(&mut self, dt: f32) {
        let Some(top) = self.overlays.last_mut() else {
            #[cfg(not(target_os = "emscripten"))]
            while unsafe { ffi::GetCharPressed() } > 0 {}
            return;
        };
        let c = &self.controls;
        let mut pop = false;
        let mut push: Option<Overlay> = None;
        let mut action: Option<&'static str> = None;
        match top {
            Overlay::Pause { sel } => {
                let n = 4;
                if c.nav(Button::Up) {
                    *sel = (*sel + n - 1) % n;
                }
                if c.nav(Button::Down) {
                    *sel = (*sel + 1) % n;
                }
                if c.pressed(Button::B) || c.pressed(Button::Start) {
                    pop = true;
                }
                if c.pressed(Button::A) {
                    match *sel {
                        0 => pop = true,
                        1 => push = Some(Overlay::Journal { sel: 0, scroll: 0 }),
                        2 => push = Some(Overlay::Settings { sel: 0 }),
                        _ => action = Some("quit"),
                    }
                }
            }
            Overlay::Settings { sel } => {
                let n = SETTINGS_ROWS;
                if c.nav(Button::Up) {
                    *sel = (*sel + n - 1) % n;
                }
                if c.nav(Button::Down) {
                    *sel = (*sel + 1) % n;
                }
                let d = if c.nav(Button::Right) || c.pressed(Button::A) { 1 } else if c.nav(Button::Left) { -1 } else { 0 };
                if d != 0 {
                    let s = &mut self.settings;
                    match *sel {
                        0 => {
                            let cur = s.view_distance();
                            s.view = (cur + d).clamp(2, Settings::max_view());
                        }
                        1 => s.fov = (s.fov + d * 5).clamp(60, 100),
                        2 => s.sensitivity = (s.sensitivity + d).clamp(1, 10),
                        3 => s.invert_y = !s.invert_y,
                        4 => s.bobbing = !s.bobbing,
                        5 => s.auto_sprint = !s.auto_sprint,
                        6 => s.music = (s.music + d * 10).clamp(0, 100),
                        7 => s.sound = (s.sound + d * 10).clamp(0, 100),
                        8 => {
                            let now = s.english.unwrap_or_else(text::system_english);
                            s.english = Some(!now);
                        }
                        9 => s.target_names = !s.target_names,
                        _ => s.perf = !s.perf,
                    }
                    action = Some("apply");
                }
                if c.pressed(Button::B) || c.pressed(Button::Start) {
                    pop = true;
                    action = Some("save-settings");
                }
            }
            Overlay::Journal { sel, scroll } => {
                let n = MILESTONES.len();
                if c.nav(Button::Up) {
                    *sel = (*sel + n - 1) % n;
                }
                if c.nav(Button::Down) {
                    *sel = (*sel + 1) % n;
                }
                if c.pressed(Button::L1) {
                    let ch = CHAPTERS.iter().position(|(_, r)| r.contains(sel)).unwrap_or(0);
                    *sel = CHAPTERS[(ch + CHAPTERS.len() - 1) % CHAPTERS.len()].1.start;
                }
                if c.pressed(Button::R1) {
                    let ch = CHAPTERS.iter().position(|(_, r)| r.contains(sel)).unwrap_or(0);
                    *sel = CHAPTERS[(ch + 1) % CHAPTERS.len()].1.start;
                }
                let rows = 11;
                if *sel < *scroll {
                    *scroll = *sel;
                }
                if *sel >= *scroll + rows {
                    *scroll = *sel + 1 - rows;
                }
                if c.pressed(Button::B) || c.pressed(Button::Select) || c.pressed(Button::Start) {
                    pop = true;
                }
            }
            Overlay::Inv(ui) => {
                if let Some(g) = &mut self.game {
                    if !ui.update(g, c, &self.painter, dt) || c.pressed(Button::X) && false {
                        pop = true;
                    }
                } else {
                    pop = true;
                }
            }
            Overlay::Dead { sel } => {
                if c.nav(Button::Up) || c.nav(Button::Down) {
                    *sel = 1 - *sel;
                }
                if c.pressed(Button::A) {
                    action = Some(if *sel == 0 { "respawn" } else { "quit" });
                }
            }
            Overlay::Keyboard { text: t, sel, digits, purpose } => {
                let rows: Vec<&str> = if *digits { vec!["0123456789"] } else { KEYS.iter().chain(KEYS2.iter()).copied().collect() };
                let cols = 10;
                let total = rows.len() * cols + 2;
                let at = *sel;
                if c.nav(Button::Right) {
                    *sel = (at + 1) % total;
                }
                if c.nav(Button::Left) {
                    *sel = (at + total - 1) % total;
                }
                if c.nav(Button::Down) {
                    *sel = if at + cols < total { at + cols } else { at % cols };
                }
                if c.nav(Button::Up) {
                    *sel = if at >= cols { at - cols } else { (rows.len() * cols + at % 2).min(total - 1) };
                }
                #[cfg(not(target_os = "emscripten"))]
                if !c.keyboard_is_gamepad() {
                    loop {
                        let ch = unsafe { ffi::GetCharPressed() };
                        if ch <= 0 {
                            break;
                        }
                        if let Some(ch) = char::from_u32(ch as u32) {
                            if (!*digits || ch.is_ascii_digit()) && t.chars().count() < 24 {
                                t.push(ch);
                            }
                        }
                    }
                } else {
                    while unsafe { ffi::GetCharPressed() } > 0 {}
                }
                if c.pressed(Button::A) {
                    let s = *sel;
                    if s < rows.len() * cols {
                        if t.chars().count() < 24 {
                            t.push(rows[s / cols].chars().nth(s % cols).unwrap_or(' '));
                        }
                    } else if s == rows.len() * cols {
                        t.pop();
                    } else {
                        action = Some("kb-done");
                    }
                }
                if c.pressed(Button::Y) || c.pressed(Button::B) && !t.is_empty() {
                    t.pop();
                } else if c.pressed(Button::B) {
                    pop = true;
                }
                if c.pressed(Button::Start) {
                    action = Some("kb-done");
                }
                let _ = purpose;
            }
        }
        if let Some(o) = push {
            self.overlays.push(o);
            self.audio.play(S::Click, None);
            return;
        }
        if pop {
            if let Some(Overlay::Inv(mut ui)) = self.overlays.pop() {
                if let Some(g) = &mut self.game {
                    ui.close(g);
                }
            }
            self.audio.play(S::Click, None);
        }
        match action {
            Some("apply") => {
                self.apply_settings();
                self.audio.play(S::Click, None);
            }
            Some("save-settings") => {
                self.settings_error = self.settings.save().err().map(|e| fill(text::SAVE_FAILED.get(), &[&e]));
            }
            Some("respawn") => {
                if let Some(g) = &mut self.game {
                    g.respawn();
                }
                self.overlays.clear();
            }
            Some("quit") => self.save_and_quit(),
            Some("kb-done") => {
                if let Some(Overlay::Keyboard { text: t, purpose, .. }) = self.overlays.pop() {
                    match purpose {
                        Kb::NewName => self.new.name = t,
                        Kb::NewSeed => self.new.seed = t,
                        Kb::Rename(i) => {
                            if let Some(w) = self.worlds.get_mut(i) {
                                if !t.trim().is_empty() {
                                    w.name = t.trim().to_string();
                                    self.world_error = w.write().err().map(|e| e.to_string());
                                }
                            }
                            self.worlds = save::list_worlds();
                            self.world_action = None;
                        }
                    }
                }
                self.audio.play(S::Click, None);
            }
            _ => {}
        }
    }

    /// Saves and goes back to the world list.
    /// If the save fails, the game goes on with the error showing, and the
    /// save waits to be tried again.
    pub fn save_and_quit(&mut self) {
        if let Some(mut g) = self.game.take() {
            g.mark_all_things();
            if let Err(e) = g.save(true) {
                eprintln!("rustcraft: saving failed: {e}");
                g.save_error = Some(e);
                self.game = Some(g);
                self.overlays.clear();
                return;
            }
        }
        self.overlays.clear();
        self.worlds = save::list_worlds();
        self.worlds_sel = if self.worlds.is_empty() { 0 } else { 1 };
        self.screen = Screen::Worlds;
    }

    /// Saves without leaving (for SIGTERM and closing the window).
    pub fn save_now(&mut self) {
        if let Some(g) = &mut self.game {
            g.mark_all_things();
            if let Err(e) = g.save(true) {
                eprintln!("rustcraft: saving failed: {e}");
                g.save_error = Some(e);
            }
        }
    }

    /// The game whose world is on screen.
    pub fn world_on_screen(&mut self) -> Option<&mut Game> {
        match self.screen {
            Screen::Playing => self.game.as_mut(),
            Screen::Title | Screen::Worlds | Screen::NewWorld => self.preview.as_mut(),
            Screen::Loading => None,
        }
    }

    // -------------------------------------------------------------- drawing

    pub fn draw_ui(&mut self, aim: Aim) {
        let menus = matches!(self.screen, Screen::Title | Screen::Worlds | Screen::NewWorld);
        if menus {
            let p = &mut self.painter;
            p.gradient_v(0.0, 0.0, p.w, p.h, rgba(0x0A0814, 60), rgba(0x0A0814, 170));
        }
        match self.screen {
            Screen::Title => self.draw_title(),
            Screen::Worlds => self.draw_worlds(),
            Screen::NewWorld => self.draw_new(),
            Screen::Loading => self.draw_loading(),
            Screen::Playing if self.cover => {
                let (w, h) = (self.painter.w, self.painter.h);
                self.painter.gradient_v(0.0, h * 0.55, w, h * 0.45, rgba(0x0A0814, 0), rgba(0x0A0814, 120));
                self.logo(w / 2.0, h * 0.78, 150.0);
            }
            Screen::Playing if self.hide_hud => {}
            Screen::Playing => {
                if let Some(g) = &self.game {
                    // Under a menu or the inventory the HUD would show through: leave it out.
                    if self.overlays.is_empty() {
                        hud::hud(&mut self.painter, &self.icons, g, aim, self.fps, self.frame_ms, &self.settings, &self.controls);
                    }
                }
            }
        }
        // Overlays, bottom up.
        for i in 0..self.overlays.len() {
            self.draw_overlay(i);
        }
        if let Some(err) = &self.settings_error {
            let p = &mut self.painter;
            let msg = p.fit(err, p.w - 32.0, 20.0, Weight::Bold);
            p.text_center(&msg, p.w * 0.5, 20.0, 20.0, Weight::Bold, BAD);
        }
    }

    fn logo(&mut self, cx: f32, cy: f32, size: f32) {
        let p = &mut self.painter;
        let t = "Rustcraft";
        for (dy, c) in [(size * 0.14, 0x5A3A22u32), (size * 0.09, 0x8B5E3C), (size * 0.045, 0x5C9A3A)] {
            p.text_center(t, cx, cy + dy, size, Weight::Display, rgb(c));
        }
        p.text_center(t, cx, cy, size, Weight::Display, rgb(0xF4F1FA));
    }

    fn menu(&mut self, items: &[&str], sel: usize, cx: f32, y0: f32, w: f32) {
        let p = &mut self.painter;
        for (i, item) in items.iter().enumerate() {
            let y = y0 + i as f32 * 64.0;
            let on = i == sel;
            p.rect(cx - w / 2.0, y, w, 52.0, 14.0, if on { rgba(0xF4F1FA, 240) } else { rgba(0x1C1A26, 200) });
            p.text_center(item, cx, y + 26.0, 24.0, Weight::Bold, if on { rgb(0x1C1A26) } else { INK });
        }
    }

    fn draw_title(&mut self) {
        let (w, h) = (self.painter.w, self.painter.h);
        self.logo(w / 2.0, h * 0.28, 112.0);
        self.painter.text_center(text::TITLE_SUB.get(), w / 2.0, h * 0.28 + 92.0, 26.0, Weight::Regular, INK);
        let mut items = vec![text::PLAY.get(), text::SETTINGS.get()];
        if !HANDHELD && !cfg!(target_os = "emscripten") {
            items.push(if text::english() { "Quit" } else { "退出" });
        }
        let sel = self.title_sel;
        self.menu(&items, sel, w / 2.0, h * 0.56, 340.0);
        let a = self.controls.label(Button::A);
        hud::hints(&mut self.painter, &[(a, text::CHOOSE.get())]);
        let version = option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        self.painter.text_right(version, w - 18.0, h - 70.0, 15.0, Weight::Regular, DIM);
    }

    fn draw_worlds(&mut self) {
        let (w, h) = (self.painter.w, self.painter.h);
        let pw = 620.0;
        let x = (w - pw) / 2.0;
        hud::panel(&mut self.painter, x, 40.0, pw, h - 130.0);
        let p = &mut self.painter;
        p.text_mid(text::WORLDS.get(), x + 30.0, 80.0, 30.0, Weight::Bold, INK);
        // Six rows leave room below for the world's actions.
        let rows = 6usize;
        let first = self.worlds_sel.saturating_sub(rows - 1);
        for i in first..(self.worlds.len() + 1).min(first + rows) {
            let y = 120.0 + (i - first) as f32 * 72.0;
            let on = i == self.worlds_sel;
            p.rect(x + 24.0, y, pw - 48.0, 62.0, 12.0, if on { rgba(0x3E3A50, 255) } else { rgba(0x2C2938, 255) });
            if on {
                p.outline(x + 23.0, y - 1.0, pw - 46.0, 64.0, 13.0, 3.0, INK);
            }
            if i == 0 {
                p.text_mid("+", x + 50.0, y + 31.0, 32.0, Weight::Bold, ACCENT);
                p.text_mid(text::NEW_WORLD.get(), x + 84.0, y + 31.0, 24.0, Weight::Bold, INK);
                continue;
            }
            let wi = &self.worlds[i - 1];
            let name = p.fit(&wi.name, pw - 260.0, 22.0, Weight::Bold);
            p.text_mid(&name, x + 44.0, y + 22.0, 22.0, Weight::Bold, INK);
            let day = (wi.time / DAY) as u32 + 1;
            let meta = format!("{}  {}  {}", mode_text(wi.mode).get(), difficulty_text(wi.difficulty).get(), fill(text::DAY_N.get(), &[&day]));
            p.text_mid(&meta, x + 44.0, y + 45.0, 17.0, Weight::Regular, DIM);
            let mins = (wi.played / 60.0) as u32;
            p.text_right(&format!("{}:{:02}", mins / 60, mins % 60), x + pw - 44.0, y + 31.0, 17.0, Weight::Regular, DIM);
        }
        if self.worlds.is_empty() {
            p.text_center(text::NO_WORLDS.get(), w / 2.0, 260.0, 20.0, Weight::Regular, DIM);
        }
        if let Some(e) = &self.world_error {
            let e = p.fit(e, pw - 48.0, 18.0, Weight::Regular);
            p.text_center(&e, w / 2.0, h - 70.0, 18.0, Weight::Regular, BAD);
        }
        let a = self.controls.label(Button::A);
        let b = self.controls.label(Button::B);
        if let Some(act) = self.world_action {
            let labels = [text::CONTINUE.get(), text::RENAME.get(), text::COPY.get(), text::DELETE.get()];
            let bw = 128.0;
            let total = bw * 4.0 + 12.0 * 3.0;
            let bx = (w - total) / 2.0;
            let by = h - 160.0;
            hud::panel(p, bx - 16.0, by - 16.0, total + 32.0, 84.0);
            let armed = self.delete_armed > 0.0;
            for (i, l) in labels.iter().enumerate() {
                let l = if i == 3 && armed { text::CONFIRM_DELETE.get() } else { l };
                let on = i == act;
                let xx = bx + i as f32 * (bw + 12.0);
                let danger = i == 3;
                p.rect(xx, by, bw, 52.0, 12.0, if on { if danger { BAD } else { INK } } else { rgba(0x2C2938, 255) });
                p.text_center(l, xx + bw / 2.0, by + 26.0, 20.0, Weight::Bold, if on { rgb(0x1C1A26) } else { INK });
            }
            hud::hints(p, &[("← →", text::CHOOSE.get()), (a, text::CONFIRM.get()), (b, text::BACK.get())]);
        } else {
            hud::hints(p, &[(a, text::CHOOSE.get()), (b, text::BACK.get())]);
        }
    }

    fn draw_new(&mut self) {
        let (w, h) = (self.painter.w, self.painter.h);
        let pw = 640.0;
        let x = (w - pw) / 2.0;
        hud::panel(&mut self.painter, x, 40.0, pw, h - 130.0);
        let p = &mut self.painter;
        p.text_mid(text::NEW_WORLD.get(), x + 30.0, 80.0, 30.0, Weight::Bold, INK);
        let seed_text = if self.new.seed.is_empty() { text::SEED_RANDOM.get().to_string() } else { self.new.seed.clone() };
        let rows: [(Text, String); 5] = [
            (text::NAME, self.new.name.clone()),
            (text::SEED, seed_text),
            (text::MODE, mode_text(self.new.mode).get().to_string()),
            (text::DIFFICULTY, difficulty_text(self.new.difficulty).get().to_string()),
            (text::LOOK, String::new()),
        ];
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 120.0 + i as f32 * 70.0;
            let on = self.new.sel == i;
            p.rect(x + 24.0, y, pw - 48.0, 58.0, 12.0, if on { rgba(0x3E3A50, 255) } else { rgba(0x2C2938, 255) });
            if on {
                p.outline(x + 23.0, y - 1.0, pw - 46.0, 60.0, 13.0, 3.0, INK);
            }
            p.text_mid(label.get(), x + 44.0, y + 29.0, 20.0, Weight::Regular, DIM);
            if i == 4 {
                let look = view::LOOKS[self.new.look as usize];
                let bx = x + pw - 230.0;
                for (k, c) in look.iter().enumerate() {
                    p.rect(bx + k as f32 * 44.0, y + 12.0, 36.0, 34.0, 8.0, rgb(*c));
                }
            } else {
                let v = p.fit(value, 300.0, 22.0, Weight::Bold);
                let arrows = (2..4).contains(&i);
                p.text_right(&v, x + pw - 54.0 - if arrows { 24.0 } else { 0.0 }, y + 29.0, 22.0, Weight::Bold, INK);
                if arrows && on {
                    p.triangle((x + pw - 66.0, y + 21.0), (x + pw - 66.0, y + 37.0), (x + pw - 54.0, y + 29.0), INK);
                }
            }
        }
        let y = 120.0 + 5.0 * 70.0 + 10.0;
        let on = self.new.sel == 5;
        p.rect(x + pw / 2.0 - 150.0, y, 300.0, 58.0, 14.0, if on { ACCENT } else { rgba(0x2C2938, 255) });
        p.text_center(text::CREATE.get(), x + pw / 2.0, y + 29.0, 24.0, Weight::Bold, INK);
        let a = self.controls.label(Button::A);
        let b = self.controls.label(Button::B);
        hud::hints(p, &[(a, text::CHOOSE.get()), ("← →", text::CHANGE.get()), (b, text::BACK.get())]);
    }

    fn draw_loading(&mut self) {
        let p = &mut self.painter;
        let (w, h) = (p.w, p.h);
        p.gradient_v(0.0, 0.0, w, h, rgb(0x241F3C), rgb(0x0E0C18));
        let (done, all) = self.game.as_ref().map_or((0, 1), |g| g.progress(g.radius.min(2)));
        let k = done as f32 / all.max(1) as f32;
        let label = if self.game.as_ref().is_some_and(|g| g.info.played > 0.0) { text::LOADING } else { text::GENERATING };
        p.text_center(label.get(), w / 2.0, h * 0.45, 28.0, Weight::Bold, INK);
        p.rect(w / 2.0 - 220.0, h * 0.53, 440.0, 14.0, 7.0, rgba(0xFFFFFF, 40));
        p.rect(w / 2.0 - 220.0, h * 0.53, 440.0 * k, 14.0, 7.0, ACCENT);
        // Little blocks hop while it loads.
        for i in 0..5 {
            let t = self.loading_t * 3.0 - i as f32 * 0.4;
            let hop = (t.sin().max(0.0)) * 18.0;
            let colors = [0x5C9A3A, 0x8B5E3C, 0x8E9297, 0xB57BFF, 0xE8B83A];
            p.rect(w / 2.0 - 110.0 + i as f32 * 48.0, h * 0.64 - hop, 28.0, 28.0, 4.0, rgb(colors[i]));
        }
        if let Some(e) = self.game.as_ref().and_then(|g| g.read_error.as_ref()) {
            let msg = p.fit(&fill(text::READ_FAILED.get(), &[e]), w - 80.0, 18.0, Weight::Bold);
            p.text_center(&msg, w / 2.0, h * 0.76, 18.0, Weight::Bold, BAD);
            let b = self.controls.label(Button::B);
            hud::hints(p, &[(b, text::BACK.get())]);
        }
    }

    fn draw_overlay(&mut self, i: usize) {
        let a = self.controls.label(Button::A);
        let b = self.controls.label(Button::B);
        let (w, h) = (self.painter.w, self.painter.h);
        match &self.overlays[i] {
            Overlay::Pause { sel } => {
                let sel = *sel;
                self.painter.rect(0.0, 0.0, w, h, 0.0, rgba(0x0A0910, 150));
                self.painter.text_center(text::PAUSED.get(), w / 2.0, h * 0.24, 40.0, Weight::Bold, INK);
                if let Some(g) = &self.game {
                    let day = fill(text::DAY_N.get(), &[&g.day_number()]);
                    self.painter.text_center(&day, w / 2.0, h * 0.24 + 44.0, 20.0, Weight::Regular, DIM);
                }
                let items = [text::RESUME.get(), text::JOURNAL.get(), text::SETTINGS.get(), text::SAVE_QUIT.get()];
                self.menu(&items, sel, w / 2.0, h * 0.4, 360.0);
                if HANDHELD {
                    self.painter.text_center(text::QUIT_HINT.get(), w / 2.0, h - 80.0, 17.0, Weight::Regular, DIM);
                }
                hud::hints(&mut self.painter, &[(a, text::CHOOSE.get()), (b, text::BACK.get())]);
            }
            Overlay::Settings { sel } => {
                let sel = *sel;
                self.painter.rect(0.0, 0.0, w, h, 0.0, rgba(0x0A0910, 170));
                let pw = 640.0;
                let x = (w - pw) / 2.0;
                hud::panel(&mut self.painter, x, 30.0, pw, h - 110.0);
                let s = &self.settings;
                let on_off = |v: bool| if v { text::ON.get() } else { text::OFF.get() };
                let rows: [(Text, String); SETTINGS_ROWS] = [
                    (text::VIEW_DISTANCE, fill(text::CHUNKS.get(), &[&s.view_distance()])),
                    (text::FOV, format!("{}°", s.fov)),
                    (text::SENSITIVITY, s.sensitivity.to_string()),
                    (text::INVERT_Y, on_off(s.invert_y).to_string()),
                    (text::BOBBING, on_off(s.bobbing).to_string()),
                    (text::AUTO_SPRINT, on_off(s.auto_sprint).to_string()),
                    (text::MUSIC, format!("{}%", s.music)),
                    (text::SOUND, format!("{}%", s.sound)),
                    (text::LANGUAGE, text::LANG_NAME.get().to_string()),
                    (text::TARGET_NAMES, on_off(s.target_names).to_string()),
                    (text::PERF, on_off(s.perf).to_string()),
                ];
                let p = &mut self.painter;
                p.text_mid(text::SETTINGS.get(), x + 30.0, 66.0, 28.0, Weight::Bold, INK);
                let row_h = ((h - 220.0) / rows.len() as f32).min(56.0);
                for (k, (label, value)) in rows.iter().enumerate() {
                    let y = 96.0 + k as f32 * row_h;
                    let on = k == sel;
                    p.rect(x + 24.0, y, pw - 48.0, row_h - 6.0, 10.0, if on { rgba(0x3E3A50, 255) } else { rgba(0x2C2938, 255) });
                    if on {
                        p.outline(x + 23.0, y - 1.0, pw - 46.0, row_h - 4.0, 11.0, 3.0, INK);
                    }
                    p.text_mid(label.get(), x + 44.0, y + (row_h - 6.0) / 2.0, 20.0, Weight::Regular, INK);
                    p.text_right(value, x + pw - 44.0, y + (row_h - 6.0) / 2.0, 20.0, Weight::Bold, if on { GOLD } else { INK });
                }
                hud::hints(p, &[("← →", text::CHANGE.get()), (b, text::BACK.get())]);
            }
            Overlay::Journal { sel, scroll } => {
                let (sel, scroll) = (*sel, *scroll);
                self.painter.rect(0.0, 0.0, w, h, 0.0, rgba(0x0A0910, 170));
                let done = self.game.as_ref().map_or(0, |g| g.player.milestones);
                let pw = 900.0f32.min(w - 40.0);
                let x = (w - pw) / 2.0;
                hud::panel(&mut self.painter, x, 24.0, pw, h - 100.0);
                let count = done.count_ones();
                let p = &mut self.painter;
                p.text_mid(text::JOURNAL.get(), x + 30.0, 60.0, 30.0, Weight::Bold, INK);
                p.text_right(&fill(text::DONE_OF.get(), &[&count, &MILESTONES.len()]), x + pw - 30.0, 60.0, 18.0, Weight::Regular, DIM);
                let rows = 11;
                let list_w = pw * 0.52;
                for k in scroll..(scroll + rows).min(MILESTONES.len()) {
                    let y = 94.0 + (k - scroll) as f32 * 46.0;
                    let on = k == sel;
                    let ch = CHAPTERS.iter().position(|(_, r)| r.start == k);
                    if let Some(ci) = ch {
                        let _ = ci;
                    }
                    p.rect(x + 20.0, y, list_w, 40.0, 8.0, if on { rgba(0x3E3A50, 255) } else { rgba(0x2C2938, 200) });
                    if on {
                        p.outline(x + 19.0, y - 1.0, list_w + 2.0, 42.0, 9.0, 2.0, INK);
                    }
                    let ok = done & (1 << k) != 0;
                    p.rect(x + 32.0, y + 10.0, 20.0, 20.0, 4.0, if ok { GOLD } else { rgba(0xFFFFFF, 40) });
                    if ok {
                        p.line(x + 36.0, y + 20.0, x + 41.0, y + 25.0, 3.0, rgb(0x1C1A26));
                        p.line(x + 41.0, y + 25.0, x + 49.0, y + 14.0, 3.0, rgb(0x1C1A26));
                    }
                    let name = p.fit(MILESTONES[k].name.get(), list_w - 60.0, 19.0, Weight::Regular);
                    p.text_mid(&name, x + 64.0, y + 20.0, 19.0, Weight::Regular, if ok { DIM } else { INK });
                }
                // The selected milestone.
                let rx = x + 40.0 + list_w;
                let rw = pw - list_w - 60.0;
                let ch = CHAPTERS.iter().position(|(_, r)| r.contains(&sel)).unwrap_or(0);
                p.text_mid(&fill(text::CHAPTER.get(), &[&(ch + 1)]), rx, 110.0, 18.0, Weight::Regular, ACCENT);
                p.text_mid(CHAPTERS[ch].0.get(), rx, 140.0, 26.0, Weight::Bold, INK);
                let icon = crate::play::milestone_icon(sel);
                self.icons.draw(p, icon, rx, 176.0, 72.0, 1.0);
                let name = p.wrap(MILESTONES[sel].name.get(), rw, 22.0, Weight::Bold);
                let mut yy = 280.0;
                for l in name {
                    p.text_mid(&l, rx, yy, 22.0, Weight::Bold, INK);
                    yy += 30.0;
                }
                for l in p.wrap(MILESTONES[sel].hint.get(), rw, 19.0, Weight::Regular) {
                    p.text_mid(&l, rx, yy + 8.0, 19.0, Weight::Regular, DIM);
                    yy += 28.0;
                }
                hud::hints(p, &[("L1 R1", text::SWITCH_CHAPTER.get()), (b, text::CLOSE.get())]);
            }
            Overlay::Inv(ui) => {
                if let Some(g) = &self.game {
                    ui.draw(&mut self.painter, &self.icons, g, &self.controls);
                }
            }
            Overlay::Dead { sel } => {
                let sel = *sel;
                self.painter.rect(0.0, 0.0, w, h, 0.0, rgba(0x6A1010, 150));
                self.painter.text_center(text::YOU_DIED.get(), w / 2.0, h * 0.3, 52.0, Weight::Bold, INK);
                self.painter.text_center(text::DIED_ITEMS.get(), w / 2.0, h * 0.3 + 56.0, 20.0, Weight::Regular, INK);
                self.menu(&[text::RESPAWN.get(), text::TO_TITLE.get()], sel, w / 2.0, h * 0.5, 340.0);
                hud::hints(&mut self.painter, &[(a, text::CHOOSE.get())]);
            }
            Overlay::Keyboard { text: t, sel, digits, .. } => {
                let (sel, digits) = (*sel, *digits);
                let t = t.clone();
                self.painter.rect(0.0, 0.0, w, h, 0.0, rgba(0x0A0910, 235));
                let rows: Vec<&str> = if digits { vec!["0123456789"] } else { KEYS.iter().chain(KEYS2.iter()).copied().collect() };
                let kw = 62.0;
                let total_w = kw * 10.0 + 6.0 * 9.0;
                let x0 = (w - total_w) / 2.0;
                let y0 = 190.0;
                let p = &mut self.painter;
                p.rect(x0, 90.0, total_w, 64.0, 12.0, rgba(0x2C2938, 255));
                let shown = format!("{t}_");
                p.text_mid(&shown, x0 + 20.0, 122.0, 28.0, Weight::Bold, INK);
                for (r, row) in rows.iter().enumerate() {
                    for (k, ch) in row.chars().enumerate() {
                        let i = r * 10 + k;
                        let (x, y) = (x0 + k as f32 * (kw + 6.0), y0 + r as f32 * 58.0);
                        let on = i == sel;
                        p.rect(x, y, kw, 50.0, 8.0, if on { INK } else { rgba(0x2C2938, 255) });
                        let label = if ch == ' ' { (if text::english() { "Space" } else { "空格" }).to_string() } else { ch.to_string() };
                        p.text_center(&label, x + kw / 2.0, y + 25.0, 22.0, Weight::Bold, if on { rgb(0x1C1A26) } else { INK });
                    }
                }
                let base = rows.len() * 10;
                let y = y0 + rows.len() as f32 * 58.0 + 8.0;
                for (k, label) in [(0, if text::english() { "Delete" } else { "删除" }), (1, text::CONFIRM.get())] {
                    let on = sel == base + k;
                    let bw = total_w / 2.0 - 6.0;
                    let x = x0 + k as f32 * (bw + 12.0);
                    p.rect(x, y, bw, 52.0, 10.0, if on { if k == 1 { ACCENT } else { INK } } else { rgba(0x2C2938, 255) });
                    p.text_center(label, x + bw / 2.0, y + 26.0, 22.0, Weight::Bold, if on && k == 0 { rgb(0x1C1A26) } else { INK });
                }
                let y_label = self.controls.label(Button::Y);
                hud::hints(p, &[(a, if text::english() { "Type" } else { "输入" }), (y_label, if text::english() { "Delete" } else { "删除" }), ("Start", text::CONFIRM.get())]);
            }
        }
    }
}

fn near_bench(g: &Game) -> bool {
    let p = g.player.body.pos;
    let (x, y, z) = p.floor_i();
    for dy in -2..=3 {
        for dz in -4..=4 {
            for dx in -4..=4 {
                if g.world.get(x + dx, y + dy, z + dz) == content::b::WORKBENCH {
                    return true;
                }
            }
        }
    }
    false
}
