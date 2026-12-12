//! What the player does each frame: looking, moving, mining, placing,
//! fighting, eating, and the survival meters.

use crate::content::{self, b, it, ItemKind, Shape, ToolKind};
use crate::game::{facing_dir, yaw_facing, Game, Toast, PLAYER_HALF, PLAYER_HEIGHT, RIDE_HEIGHT};
use crate::gen;
use crate::input::{Button, Controls};
use crate::inv::Stack;
use crate::math::{v3, V3};
use crate::mobs::{Event, Kind, Shot};
use crate::player::{ray, ray_box, Body, Hit};
use crate::save::Mode;
use crate::settings::Settings;
use crate::text;
use crate::world::{H, SEA, W};

/// What the player is looking at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Nothing,
    Block(Hit),
    Mob(usize, f32),
}

impl Aim {
    /// Use the world block's own name, even if it drops a different item.
    pub fn name(self, game: &Game) -> Option<text::Text> {
        match self {
            Aim::Nothing => None,
            Aim::Block(hit) => {
                let (x, y, z) = hit.pos;
                Some(content::block(game.world.get(x, y, z)).name)
            }
            Aim::Mob(i, _) => Some(game.ents.mobs[i].kind.def().name),
        }
    }
}

/// A screen the player's action opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    Inventory,
    Bench,
    Chest((i32, i32, i32)),
    Furnace((i32, i32, i32)),
    Pause,
    Journal,
}

const INSPECT_DELAY: f32 = 0.32;
const WALK: f32 = 4.3;
const SPRINT: f32 = 5.7;
const SNEAK: f32 = 1.4;
const FLY: f32 = 10.0;
const GRAVITY: f32 = 28.0;
const JUMP: f32 = 8.5;

impl Game {
    pub fn inspecting(&self) -> bool {
        self.select_hold.is_some_and(|held| held >= INSPECT_DELAY)
    }

    pub fn reach(&self) -> f32 {
        if self.creative() {
            6.0
        } else {
            4.5
        }
    }

    /// The block or creature in the crosshair.
    pub fn aim(&self) -> Aim {
        let p = &self.player;
        if p.dead {
            return Aim::Nothing;
        }
        let eye = p.eye();
        let dir = p.forward();
        // Unloaded places read as solid stone, but cannot be aimed at.
        let block = ray(&self.world, eye, dir, self.reach(), false).filter(|h| self.world.loaded(h.pos.0, h.pos.2));
        let mut best: Option<(usize, f32)> = None;
        for (i, m) in self.ents.mobs.iter().enumerate() {
            let (lo, hi) = m.aabb();
            if let Some(d) = ray_box(eye, dir, lo, hi) {
                if d <= self.reach() && best.is_none_or(|b2| d < b2.1) {
                    best = Some((i, d));
                }
            }
        }
        match (block, best) {
            (Some(h), Some((i, d))) if d < h.dist => Aim::Mob(i, d),
            (None, Some((i, d))) => Aim::Mob(i, d),
            (Some(h), _) => Aim::Block(h),
            _ => Aim::Nothing,
        }
    }

    /// Only mount within a short, clear step of a pony. In particular, looking
    /// over a fence must not let the player pass through it.
    pub(crate) fn mount(&mut self, i: usize) {
        let pony = &self.ents.mobs[i];
        let p = &mut self.player;
        if pony.kind != Kind::Pony || pony.health <= 0.0 || p.pony.is_some() {
            return;
        }
        let at = pony.body.pos;
        let delta = at - p.body.pos;
        if delta.len() > 3.0 || delta.y.abs() > 1.25 {
            self.status = Some((text::CLOSER.get().into(), 1.5));
            return;
        }
        let mut path = p.body.clone();
        let steps = (delta.len() / 0.2).ceil().max(1.0) as i32;
        for step in 1..=steps {
            path.pos = p.body.pos + delta * (step as f32 / steps as f32);
            path.pos.y = p.body.pos.y.max(at.y);
            if path.stuck(&self.world) {
                self.status = Some((text::NO_ROOM.get().into(), 1.5));
                return;
            }
        }
        let mut body = pony.body.clone();
        body.height = RIDE_HEIGHT;
        if body.stuck(&self.world) {
            self.status = Some((text::NO_ROOM.get().into(), 1.5));
            return;
        }
        let (x, _, z) = at.floor_i();
        if let Some(slot) = self.world.cols.get_mut(&(x.div_euclid(W), z.div_euclid(W))) {
            slot.dirty = true;
        }
        body.vel = V3::ZERO;
        body.fall_from = at.y;
        p.body = body;
        p.ride(self.ents.mobs.swap_remove(i));
    }

    /// Try both sides and then the front and back. Never put the rider through
    /// a wall, over a drop or in lava. On death the pony stays at the spot.
    fn dismount(&mut self, death: bool) {
        let p = &mut self.player;
        if p.pony.is_none() {
            return;
        }
        let at = p.body.pos;
        let (sin, cos) = p.yaw.sin_cos();
        let side = v3(cos, 0.0, sin);
        let front = v3(sin, 0.0, -cos);
        let mut body = Body::new(at, PLAYER_HALF, PLAYER_HEIGHT);
        if !death {
            let safe = [side, -side, -front, front].into_iter().any(|dir| {
                body.pos = at + dir * 0.52;
                if body.stuck(&self.world) {
                    return false;
                }
                let dest = at + dir * 1.05;
                body.pos = dest;
                let (x, y, z) = dest.floor_i();
                if !self.world.loaded(x, z) || body.stuck(&self.world) || self.world.get(x, y, z) == b::LAVA {
                    return false;
                }
                body.pos.y -= 0.15;
                let supported = body.stuck(&self.world) || self.world.get(x, y, z) == b::WATER;
                body.pos = dest;
                supported
            });
            if !safe {
                // The rider can still get off in a one-block pit and dig out.
                // Keep vertical speed and fall distance if there is no floor.
                body.pos = at;
                body.vel.y = p.body.vel.y;
                body.fall_from = p.body.fall_from;
            }
        }
        let mut pony = p.pony.take().unwrap();
        pony.body = p.body.clone();
        pony.body.height = Kind::Pony.def().height;
        pony.body.vel = V3::ZERO;
        pony.yaw = p.yaw;
        pony.think = 3.0;
        self.ents.mobs.push(pony);
        p.body = body;
        p.sprinting = false;
        p.stick_full = 0.0;
    }

    pub fn achieve(&mut self, i: usize) {
        if self.preview || self.player.milestones & (1 << i) != 0 {
            return;
        }
        self.player.milestones |= 1 << i;
        let m = &content::MILESTONES[i];
        self.toasts.push(Toast { title: text::MILESTONE.get().to_string(), text: m.name.get().to_string(), icon: milestone_icon(i), life: 4.0 });
    }

    /// Damages the player (armor and difficulty applied). `from` pushes back.
    pub fn hurt(&mut self, amount: f32, from: Option<V3>) {
        let p = &mut self.player;
        if p.dead || self.info.mode == Mode::Creative || p.hurt_cd > 0.0 || amount <= 0.0 {
            return;
        }
        let mut dmg = amount * if self.info.difficulty >= 2 { 1.5 } else { 1.0 };
        if from.is_some() {
            let armor = p.inv.armor_points().min(20) as f32;
            dmg *= 1.0 - armor * 0.04;
            for s in p.inv.armor.iter_mut() {
                if !s.is_empty() {
                    s.dmg += 1;
                    if s.dmg >= content::max_durability(s.id) {
                        *s = Stack::EMPTY;
                    }
                }
            }
        }
        p.health -= dmg;
        p.hurt_cd = 0.5;
        p.hurt_flash = 0.4;
        p.exhaustion += 0.1;
        if let Some(f) = from {
            let away = v3(p.body.pos.x - f.x, 0.0, p.body.pos.z - f.z).norm();
            p.body.vel = p.body.vel + away * 6.0 + v3(0.0, 4.5, 0.0);
        }
        self.events.push(Event::HurtPlayer { damage: dmg, from: from.unwrap_or(p.body.pos), burn: 0.0 });
        if p.health <= 0.0 {
            self.die();
        }
    }

    fn die(&mut self) {
        self.dismount(true);
        let p = &mut self.player;
        p.health = 0.0;
        p.dead = true;
        p.breaking = None;
        p.bow = 0.0;
        let at = p.body.pos + v3(0.0, 1.0, 0.0);
        let mut stacks: Vec<Stack> = p.inv.slots.iter_mut().chain(p.inv.armor.iter_mut()).map(|s| std::mem::replace(s, Stack::EMPTY)).collect();
        stacks.push(std::mem::replace(&mut p.cursor, Stack::EMPTY));
        stacks.retain(|s| !s.is_empty());
        for s in stacks {
            let v = v3(self.rng.range(-2.0, 2.0), 3.0, self.rng.range(-2.0, 2.0));
            self.ents.drop_item(s, at, v);
        }
    }

    pub fn respawn(&mut self) {
        let mut at = self.info.spawn;
        if let Some((x, y, z)) = self.player.bed {
            if self.world.get(x, y, z) == b::BED || !self.world.loaded(x, z) {
                at = (x, y + 1, z);
            } else {
                self.player.bed = None;
            }
        }
        let p = &mut self.player;
        p.body.pos = v3(at.0 as f32 + 0.5, at.1 as f32 + 0.2, at.2 as f32 + 0.5);
        p.body.vel = V3::ZERO;
        p.body.fall_from = p.body.pos.y;
        p.health = 20.0;
        p.hunger = 20.0;
        p.oxygen = 10.0;
        p.exhaustion = 0.0;
        p.burn = 0.0;
        p.dead = false;
        p.flying = false;
    }

    /// One frame of play: the player (given controls), creatures, the clock,
    /// toasts and autosave. Returns a screen the player asked for.
    pub fn frame(&mut self, c: Option<&Controls>, s: &Settings, dt: f32) -> Option<Open> {
        let mut open = None;
        if let Some(c) = c {
            open = self.control(c, s, dt);
        } else if !self.preview {
            // Under the inventory the player still falls, breathes, burns
            // and recovers from a hit; nothing they press reaches them.
            let idle = self.idle.take();
            if let Some(i) = &idle {
                self.control(i, s, dt);
            }
            self.idle = idle;
        }
        if open.is_some() || c.is_none() || self.sleeping > 0.0 || self.player.dead {
            self.select_hold = None;
        }
        let holds_wheat = self.player.held().id == it::WHEAT;
        let ctx = crate::mobs::Ctx {
            world: &self.world,
            player: self.player.body.pos,
            player_alive: !self.player.dead && !self.preview,
            player_holds_wheat: holds_wheat,
            daylight: self.daylight(),
            difficulty: if self.preview { 0 } else { self.info.difficulty },
        };
        let mut events = Vec::new();
        self.ents.update(&ctx, dt, &mut self.rng, &mut events);
        self.handle_events(events);
        self.tick(dt);
        let before = self.day_number();
        self.info.time += dt as f64;
        if !self.preview {
            self.info.played += dt as f64;
            if self.day_number() > before && !self.player.dead && self.info.mode == Mode::Survival {
                self.player.nights += 1;
                self.achieve(5);
            }
        }
        for t in self.toasts.iter_mut() {
            t.life -= dt;
        }
        self.toasts.retain(|t| t.life > 0.0);
        if let Some((_, life)) = &mut self.status {
            *life -= dt;
            if *life <= 0.0 {
                self.status = None;
            }
        }
        if self.second(dt) {
            self.every_second();
        }
        if !self.preview {
            self.autosave(dt);
        }
        open
    }

    /// One frame of the player. Returns a screen to open, if any.
    pub fn control(&mut self, c: &Controls, s: &Settings, dt: f32) -> Option<Open> {
        let creative = self.creative();
        if self.player.dead {
            return None;
        }
        if self.sleeping > 0.0 {
            self.sleeping -= dt;
            if self.sleeping <= 0.0 {
                let day = (self.info.time / crate::game::DAY).floor() + 1.0;
                self.info.time = day * crate::game::DAY + 0.06 * crate::game::DAY;
                self.player.nights += 1;
                self.achieve(5);
            }
            return None;
        }
        if c.pressed(Button::Start) {
            return Some(Open::Pause);
        }
        // A short press opens the journal on release. A quick tap can also
        // arrive as a press with the button already up in the same frame.
        if c.pressed(Button::Select) || self.select_hold.is_some() {
            if c.down(Button::Select) {
                self.select_hold = Some(c.held_for(Button::Select));
            } else if self.select_hold.take().unwrap_or_default() < INSPECT_DELAY {
                return Some(Open::Journal);
            }
        }
        if c.pressed(Button::X) {
            return Some(Open::Inventory);
        }
        if self.player.pony.is_some() && c.pressed(Button::B) {
            self.dismount(false);
        }
        let riding = self.player.pony.is_some();
        // Look.
        let sens = s.sensitivity as f32 / 5.0;
        let (rx, ry) = c.right;
        let inv = if s.invert_y { -1.0 } else { 1.0 };
        let curve = |v: f32| v.signum() * v.abs().powf(1.6);
        let p = &mut self.player;
        // The D-pad turns: slowly at first for aiming, then at full speed.
        let ramp = (0.4 + c.turn_held() * 2.0).min(1.0);
        p.yaw += (curve(rx) * 2.6 + c.turn() * 2.2 * ramp) * sens * dt;
        p.pitch -= curve(ry) * 2.0 * sens * dt * inv;
        p.pitch = p.pitch.clamp(-1.54, 1.54);
        // Hotbar.
        if c.pressed(Button::L1) {
            p.sel = (p.sel + 8) % 9;
            p.name_shown = 2.0;
            p.breaking = None;
        }
        if c.pressed(Button::R1) {
            p.sel = (p.sel + 1) % 9;
            p.name_shown = 2.0;
            p.breaking = None;
        }
        if c.pressed(Button::R3) {
            p.third_person = !p.third_person;
        }
        p.name_shown = (p.name_shown - dt).max(0.0);
        // Move.
        let (mx, my) = c.movement();
        let mag = mx.hypot(my).min(1.0);
        if c.pressed(Button::L3) {
            p.sprinting = !p.sprinting;
        }
        // Double-tapping forward on the D-pad sprints.
        p.fwd_tap += dt;
        if c.left == (0.0, 0.0) && c.pressed(Button::Up) {
            if p.fwd_tap < 0.3 {
                p.sprinting = true;
                p.fwd_tap = 9.0;
            } else {
                p.fwd_tap = 0.0;
            }
        }
        if mag > 0.92 && c.left != (0.0, 0.0) && my < -0.5 {
            p.stick_full += dt;
            if s.auto_sprint && p.stick_full > 1.0 {
                p.sprinting = true;
            }
        } else {
            p.stick_full = 0.0;
        }
        if mag < 0.2 || my > 0.3 || p.hunger <= 6.0 && !creative {
            p.sprinting = false;
        }
        p.sneaking = c.down(Button::B) && !p.flying && !riding;
        if p.sneaking {
            p.sprinting = false;
        }
        p.a_tap += dt;
        if !riding && c.pressed(Button::A) {
            if creative && p.a_tap < 0.3 {
                p.flying = !p.flying;
                p.body.vel.y = 0.0;
                p.a_tap = 9.0;
            } else {
                p.a_tap = 0.0;
            }
        }
        if !creative {
            p.flying = false;
        }
        let speed = if riding {
            if p.sprinting { 10.0 } else { 7.5 }
        } else if p.flying {
            if p.sprinting {
                FLY * 1.6
            } else {
                FLY
            }
        } else if p.sneaking {
            SNEAK
        } else if p.sprinting {
            SPRINT
        } else {
            WALK
        } * if p.body.in_water && !p.flying { 0.55 } else { 1.0 };
        let (sy, cy) = p.yaw.sin_cos();
        let fwd = v3(sy, 0.0, -cy);
        let right = v3(cy, 0.0, sy);
        let wish = (fwd * -my + right * mx) * speed;
        let accel = if p.body.on_ground || p.flying || p.body.in_water { 14.0 } else { 4.0 };
        let k = (accel * dt).min(1.0);
        p.body.vel.x += (wish.x - p.body.vel.x) * k;
        p.body.vel.z += (wish.z - p.body.vel.z) * k;
        if p.flying {
            let up = if c.down(Button::A) { 7.0 } else if c.down(Button::B) { -7.0 } else { 0.0 };
            p.body.vel.y += (up - p.body.vel.y) * (10.0 * dt).min(1.0);
        } else if p.body.in_water {
            if c.down(Button::A) {
                p.body.vel.y = (p.body.vel.y + 18.0 * dt).min(3.4);
            } else {
                p.body.vel.y = (p.body.vel.y - 8.0 * dt).max(-2.0);
            }
            p.body.fall_from = p.body.pos.y;
        } else if p.body.on_ladder && !riding {
            p.body.vel.y = if (mag > 0.3 && my < 0.0 && p.body.bumped) || c.down(Button::A) {
                2.6
            } else if p.sneaking {
                0.0
            } else {
                (p.body.vel.y - GRAVITY * dt).max(-1.8)
            };
            p.body.fall_from = p.body.pos.y;
        } else {
            p.body.vel.y -= GRAVITY * dt;
            if c.down(Button::A) && p.body.on_ground {
                p.body.vel.y = if riding { 9.8 } else { JUMP };
                if !riding {
                    p.exhaustion += if p.sprinting { 0.2 } else { 0.05 };
                }
                if p.sprinting {
                    p.body.vel = p.body.vel + fwd * 1.2;
                }
            }
        }
        p.body.vel.y = p.body.vel.y.max(-60.0);
        let before = p.body.pos;
        let was_ground = p.body.on_ground;
        p.body.step(&self.world, dt, p.sneaking);
        if p.body.stuck(&self.world) {
            p.body.pos.y += 3.0 * dt;
        }
        let moved = v3(p.body.pos.x - before.x, 0.0, p.body.pos.z - before.z).len();
        p.step_dist += moved;
        if let Some(pony) = &mut p.pony {
            pony.body.pos = p.body.pos;
            pony.body.vel = p.body.vel;
            pony.yaw = p.yaw;
            pony.walk += moved * 0.45;
            pony.hurt = (pony.hurt - dt).max(0.0);
        } else if p.sprinting {
            p.exhaustion += moved * 0.1;
        }
        // Falls.
        if !p.body.on_ground && was_ground {
            p.body.fall_from = p.body.pos.y;
        }
        if !p.body.on_ground {
            p.body.fall_from = p.body.fall_from.max(p.body.pos.y);
        }
        if p.flying {
            p.body.fall_from = p.body.pos.y;
        }
        let mut fall_damage = 0.0;
        if p.body.on_ground && !was_ground {
            let fell = p.body.fall_from - p.body.pos.y;
            if fell > 3.5 && !p.body.in_water && !creative {
                fall_damage = (fell - 3.0).floor();
            }
            p.body.fall_from = p.body.pos.y;
        }
        if fall_damage > 0.0 {
            self.hurt(fall_damage, None);
        }
        let p = &mut self.player;
        if p.body.pos.y < -30.0 {
            p.body.pos.y = -30.0;
            self.hurt(4.0, None);
        }
        self.player.attack_cd -= dt;
        self.player.place_cd -= dt;
        self.player.eat_cd -= dt;
        self.player.swing = (self.player.swing - dt * 4.0).max(0.0);
        if self.player.dead {
            return None;
        }
        if riding {
            self.pick_up();
            self.meters(dt);
            return None;
        }
        let aim = self.aim();
        if let Aim::Mob(i, _) = aim {
            if c.use_pressed() && self.ents.mobs[i].kind == Kind::Pony {
                self.mount(i);
                self.meters(dt);
                return None;
            }
        }
        // Mining and fighting.
        if c.mine() {
            match aim {
                Aim::Mob(i, _) => {
                    self.player.breaking = None;
                    if self.player.attack_cd <= 0.0 {
                        self.attack(i);
                    }
                }
                Aim::Block(h) => self.dig(h, dt),
                Aim::Nothing => self.player.breaking = None,
            }
        } else {
            self.player.breaking = None;
        }
        // Using.
        let held = self.player.held();
        let kind = content::item(held.id).map(|d| d.kind);
        if kind == Some(ItemKind::Bow) {
            let has_arrow = creative || self.player.inv.count_id(it::ARROW) > 0;
            if c.use_down() && has_arrow {
                self.player.bow += dt;
            } else if self.player.bow > 0.0 {
                if self.player.bow > 0.2 && has_arrow {
                    self.shoot();
                }
                self.player.bow = 0.0;
            }
        } else {
            self.player.bow = 0.0;
            let pressed = c.use_pressed();
            if pressed || (c.use_down() && self.player.place_cd <= 0.0) {
                if let Some(open) = self.use_item(aim, pressed) {
                    return Some(open);
                }
            }
        }
        // Dropping.
        if c.down(Button::Y) {
            self.player.drop_hold += dt;
            if self.player.drop_hold > 0.5 {
                self.drop_held(true);
                self.player.drop_hold = -10.0;
            }
        } else {
            if self.player.drop_hold > 0.0 && self.player.drop_hold <= 0.5 {
                self.drop_held(false);
            }
            self.player.drop_hold = 0.0;
        }
        self.pick_up();
        self.meters(dt);
        None
    }

    fn held_tool(&self) -> Option<(ToolKind, u8, f32, f32)> {
        match content::item(self.player.held().id).map(|d| d.kind) {
            Some(ItemKind::Tool { kind, tier, speed, damage, .. }) => Some((kind, tier, speed, damage)),
            _ => None,
        }
    }

    fn wear_held(&mut self, n: u16) {
        if self.creative() {
            return;
        }
        let s = &mut self.player.inv.slots[self.player.sel];
        let max = content::max_durability(s.id);
        if max > 0 {
            s.dmg += n;
            if s.dmg >= max {
                *s = Stack::EMPTY;
                self.events.push(Event::ToolBroke);
            }
        }
    }

    /// Seconds to break a block with what is held, and whether it drops.
    pub fn break_time(&self, id: u8) -> (f32, bool) {
        let d = content::block(id);
        if d.hardness < 0.0 {
            return (f32::INFINITY, false);
        }
        let tool = self.held_tool();
        let right = tool.is_some_and(|(k, _, _, _)| k == d.tool && d.tool != ToolKind::None);
        let speed = if right { tool.unwrap().2 } else { 1.0 };
        let mut ok = true;
        let mut time = d.hardness / speed;
        if d.tier > 0 {
            let tier = tool.filter(|(k, _, _, _)| *k == ToolKind::Pick).map_or(0, |t| t.1);
            if tier < d.tier {
                ok = false;
                time = d.hardness * 3.0 / speed;
            }
        }
        if content::is_leaves(id) && tool.is_some_and(|t| t.0 == ToolKind::Axe) {
            time *= 0.3;
        }
        (time, ok)
    }

    fn dig(&mut self, h: Hit, dt: f32) {
        let (x, y, z) = h.pos;
        let id = self.world.get(x, y, z);
        if self.creative() {
            if self.player.place_cd <= 0.0 && content::block(id).hardness >= 0.0 {
                self.break_block(x, y, z, false);
                self.player.place_cd = 0.22;
                self.player.swing = 1.0;
            }
            return;
        }
        let (time, ok) = self.break_time(id);
        let progress = match self.player.breaking {
            Some((pos, p)) if pos == h.pos => p,
            _ => 0.0,
        };
        let progress = if time <= 0.0 { 1.0 } else { progress + dt / time };
        self.player.swing = 1.0;
        if progress >= 1.0 {
            self.player.breaking = None;
            let st = self.world.state(x, y, z);
            if id == b::WHEAT && st & 3 == 3 {
                self.achieve(14);
            }
            self.break_block(x, y, z, ok);
            self.events.push(Event::Broke(id));
            if content::block(id).hardness > 0.0 {
                self.wear_held(1);
                self.player.exhaustion += 0.005;
            }
        } else {
            self.player.breaking = Some((h.pos, progress));
        }
    }

    fn attack(&mut self, i: usize) {
        let dmg = self.held_tool().map_or(1.0, |t| t.3);
        let from = self.player.body.pos;
        let kind = self.ents.mobs[i].kind;
        self.ents.hurt_mob(i, dmg, from, true, &mut self.rng, &mut self.events);
        self.player.attack_cd = 0.45;
        self.player.swing = 1.0;
        self.player.exhaustion += 0.1;
        if self.held_tool().is_some() {
            self.wear_held(if matches!(self.held_tool().unwrap().0, ToolKind::Sword) { 1 } else { 2 });
        }
        let _ = kind;
    }

    fn shoot(&mut self) {
        let draw = self.player.bow.min(1.0);
        let dir = self.player.forward();
        let from = self.player.eye() + dir * 0.4;
        self.ents.shots.push(Shot { pos: from, vel: dir * (10.0 + 22.0 * draw), age: 0.0, arrow: true, damage: 2.0 + 6.0 * draw, stuck: false });
        if !self.creative() {
            self.player.inv.take(it::ARROW, 1);
        }
        self.wear_held(1);
        self.player.swing = 1.0;
        self.events.push(Event::Shoot);
    }

    fn drop_held(&mut self, all: bool) {
        let p = &mut self.player;
        let s = &mut p.inv.slots[p.sel];
        if s.is_empty() {
            return;
        }
        let n = if all { s.n } else { 1 };
        let out = Stack { n, ..*s };
        s.n -= n;
        if s.n == 0 {
            *s = Stack::EMPTY;
        }
        let dir = p.forward();
        let at = p.eye() - v3(0.0, 0.3, 0.0) + dir * 0.4;
        self.ents.drop_item(out, at, dir * 5.0 + v3(0.0, 1.5, 0.0));
        if let Some(last) = self.ents.items.last_mut() {
            last.age = -1.5;
        }
    }

    fn pick_up(&mut self) {
        let center = self.player.body.pos + v3(0.0, 0.8, 0.0);
        let mut i = 0;
        while i < self.ents.items.len() {
            let item = &self.ents.items[i];
            if item.age > 0.5 && (item.body.pos - center).len() < 1.6 {
                let stack = item.stack;
                let left = self.player.inv.add(stack);
                let taken = Stack { n: stack.n - left.n, ..stack };
                if taken.n > 0 {
                    self.got(taken);
                }
                if left.is_empty() {
                    self.ents.items.swap_remove(i);
                    continue;
                }
                self.ents.items[i].stack = left;
            }
            i += 1;
        }
        // Arrows stuck in the ground come back.
        let mut back = 0;
        self.ents.shots.retain(|s| {
            if s.arrow && s.stuck && (s.pos - center).len() < 1.6 {
                back += 1;
                false
            } else {
                true
            }
        });
        if back > 0 && !self.creative() {
            self.player.inv.add(Stack::of(it::ARROW, back));
            self.got(Stack::of(it::ARROW, back));
        }
    }

    /// Something entered the inventory: milestones that count it.
    pub fn got(&mut self, s: Stack) {
        self.events.push(Event::Pickup(s));
        match s.id {
            x if x < 256 && content::is_log(x as u8) => self.achieve(0),
            x if x == b::COBBLE as u16 => self.achieve(3),
            it::COAL => self.achieve(6),
            it::INGOT_COPPER => self.achieve(7),
            it::INGOT_IRON => self.achieve(8),
            it::CRYSTAL => self.achieve(10),
            _ => {}
        }
    }

    /// Something was crafted: milestones that count it.
    pub fn crafted(&mut self, id: u16) {
        match id {
            x if x == b::WORKBENCH as u16 => self.achieve(1),
            x if x == content::tool_id(0, ToolKind::Pick) => self.achieve(2),
            it::BREAD => self.achieve(15),
            x if x == b::LAMP as u16 => self.achieve(22),
            _ => {}
        }
        if (it::TOOL + 20..it::TOOL + 25).contains(&id) {
            self.player.crystal_tools |= 1 << (id - it::TOOL - 20);
            if self.player.crystal_tools == 31 {
                self.achieve(23);
            }
        }
        self.got(Stack::of(id, 0));
    }

    /// Uses the held item or the block in front. Returns a screen to open.
    fn use_item(&mut self, aim: Aim, pressed: bool) -> Option<Open> {
        let held = self.player.held();
        let def = content::item(held.id);
        let kind = def.as_ref().map(|d| d.kind);
        let creative = self.creative();
        // Creatures first: shears, wheat.
        if let Aim::Mob(i, _) = aim {
            if !pressed {
                return None;
            }
            if kind == Some(ItemKind::Shears) {
                let m = &mut self.ents.mobs[i];
                if let Some(wool) = m.shear(&mut self.rng) {
                    let at = m.center();
                    self.ents.drop_item(wool, at, v3(0.0, 2.5, 0.0));
                    self.wear_held(1);
                }
                self.player.place_cd = 0.3;
                return None;
            }
            let m = &mut self.ents.mobs[i];
            if held.id == it::WHEAT && m.kind.likes_wheat() && m.age >= 0.0 && m.love <= 0.0 {
                m.love = 30.0;
                let at = m.center() + v3(0.0, 0.5, 0.0);
                self.ents.burst(at, None, 0xF06070, 5, &mut self.rng);
                if !creative {
                    self.player.inv.take(it::WHEAT, 1);
                }
            }
            self.player.place_cd = 0.3;
            return None;
        }
        // Food.
        if let Some(ItemKind::Food(f)) = kind {
            if pressed && (self.player.hunger < 20.0 || creative) && self.player.eat_cd <= 0.0 {
                self.player.hunger = (self.player.hunger + f as f32).min(20.0);
                self.player.eat_cd = 0.5;
                if !creative {
                    self.player.inv.take(held.id, 1);
                }
                self.events.push(Event::Eat);
                return None;
            }
        }
        let Aim::Block(h) = aim else {
            // Buckets can also scoop liquid the solid ray skipped.
            if let Some(ItemKind::Bucket(b::AIR)) = kind {
                if pressed {
                    self.scoop();
                }
            }
            return None;
        };
        let (x, y, z) = h.pos;
        let target = self.world.get(x, y, z);
        let st = self.world.state(x, y, z);
        let sneaking = self.player.sneaking;
        // Blocks that do something.
        if !sneaking && pressed {
            match target {
                b::WORKBENCH => return Some(Open::Bench),
                b::CHEST => return Some(Open::Chest(h.pos)),
                b::FURNACE => return Some(Open::Furnace(h.pos)),
                b::DOOR => {
                    let other = if st & 8 != 0 { y - 1 } else { y + 1 };
                    self.world.set(x, y, z, b::DOOR, st ^ 4);
                    self.world.touch_around(x, z);
                    if self.world.get(x, other, z) == b::DOOR {
                        let o = self.world.state(x, other, z);
                        self.world.set(x, other, z, b::DOOR, o ^ 4);
                    }
                    self.player.place_cd = 0.3;
                    self.events.push(Event::Door);
                    return None;
                }
                b::BED => {
                    self.sleep((x, y, z));
                    return None;
                }
                _ => {}
            }
        }
        let n = (x + h.normal.0, y + h.normal.1, z + h.normal.2);
        match kind {
            Some(ItemKind::Tool { kind: ToolKind::Hoe, .. }) if pressed => {
                if matches!(target, b::DIRT | b::GRASS | b::SNOWY_GRASS) && self.world.get(x, y + 1, z) == b::AIR {
                    self.set_block(x, y, z, b::FARMLAND, 0);
                    self.wear_held(1);
                    self.player.swing = 1.0;
                }
                return None;
            }
            Some(ItemKind::Seeds) => {
                if target == b::FARMLAND && h.normal == (0, 1, 0) && self.world.get(x, y + 1, z) == b::AIR {
                    self.set_block(x, y + 1, z, b::WHEAT, 0);
                    self.consume_held();
                }
                self.player.place_cd = 0.25;
                return None;
            }
            Some(ItemKind::Bucket(b::AIR)) => {
                if pressed {
                    self.scoop();
                }
                return None;
            }
            Some(ItemKind::Bucket(liquid)) => {
                if pressed {
                    let place = if content::block(target).replaceable { h.pos } else { n };
                    if content::block(self.world.get(place.0, place.1, place.2)).replaceable {
                        self.set_block(place.0, place.1, place.2, liquid, 0);
                        if !creative {
                            self.player.inv.slots[self.player.sel] = Stack::of(it::BUCKET, 1);
                        }
                    }
                }
                return None;
            }
            Some(ItemKind::Door) => {
                if pressed {
                    self.place_door(n);
                }
                return None;
            }
            Some(ItemKind::Bed) => {
                if pressed {
                    self.place_bed(n);
                }
                return None;
            }
            Some(ItemKind::Block(id)) => {
                self.place_block(id, h, n);
                return None;
            }
            _ => {}
        }
        None
    }

    fn consume_held(&mut self) {
        if self.creative() {
            return;
        }
        let s = &mut self.player.inv.slots[self.player.sel];
        s.n = s.n.saturating_sub(1);
        if s.n == 0 {
            *s = Stack::EMPTY;
        }
    }

    fn scoop(&mut self) {
        let Some(h) = ray(&self.world, self.player.eye(), self.player.forward(), self.reach(), true) else { return };
        let (x, y, z) = h.pos;
        let id = self.world.get(x, y, z);
        if content::is_liquid(id) && self.world.state(x, y, z) & 7 == 0 {
            self.set_block(x, y, z, b::AIR, 0);
            let full = Stack::of(if id == b::WATER { it::WATER_BUCKET } else { it::LAVA_BUCKET }, 1);
            if self.creative() {
                return;
            }
            let s = &mut self.player.inv.slots[self.player.sel];
            if s.n > 1 {
                s.n -= 1;
                let left = self.player.inv.add(full);
                let at = self.player.body.pos;
                self.ents.drop_item(left, at, V3::ZERO);
            } else {
                *s = full;
            }
        }
    }

    /// Whether a solid block at (x, y, z) would overlap the player or a creature.
    fn occupied(&self, x: i32, y: i32, z: i32) -> bool {
        let (lo, hi) = (v3(x as f32, y as f32, z as f32), v3(x as f32 + 1.0, y as f32 + 1.0, z as f32 + 1.0));
        let overlaps = |a: V3, b2: V3| a.x < hi.x && b2.x > lo.x && a.y < hi.y && b2.y > lo.y && a.z < hi.z && b2.z > lo.z;
        if overlaps(self.player.body.lo(), self.player.body.hi()) {
            return true;
        }
        self.ents.mobs.iter().any(|m| {
            let (a, b2) = m.aabb();
            overlaps(a, b2)
        })
    }

    fn place_block(&mut self, id: u8, h: Hit, n: (i32, i32, i32)) {
        let target = self.world.get(h.pos.0, h.pos.1, h.pos.2);
        let (x, y, z) = if content::block(target).replaceable && !content::is_liquid(target) && target != b::AIR {
            h.pos
        } else {
            n
        };
        if !(1..H).contains(&y) {
            return;
        }
        let here = self.world.get(x, y, z);
        if !content::block(here).replaceable {
            return;
        }
        let d = content::block(id);
        if d.solid && self.occupied(x, y, z) {
            return;
        }
        if content::needs_floor(id) {
            let below = self.world.get(x, y - 1, z);
            let ok = match id {
                b::WHEAT => below == b::FARMLAND,
                b::SAP_OAK | b::SAP_BIRCH | b::SAP_PINE | b::DAISY | b::BLUEBELL | b::EMBER | b::TALL_GRASS => {
                    matches!(below, b::GRASS | b::DIRT | b::SNOWY_GRASS | b::FARMLAND)
                }
                b::DEAD_BUSH => below == b::SAND,
                _ => content::block(below).cull,
            };
            if !ok {
                return;
            }
        }
        let mut state = 0u8;
        match d.shape {
            Shape::Torch => {
                state = match h.normal {
                    (1, 0, 0) => 1,
                    (-1, 0, 0) => 2,
                    (0, 0, 1) => 3,
                    (0, 0, -1) => 4,
                    _ => 0,
                };
                if state == 0 && !content::block(self.world.get(x, y - 1, z)).cull {
                    return;
                }
            }
            Shape::Ladder => {
                state = match h.normal {
                    (-1, 0, 0) => 0,
                    (1, 0, 0) => 1,
                    (0, 0, -1) => 2,
                    (0, 0, 1) => 3,
                    _ => return,
                };
            }
            Shape::Slab => {
                let hit_y = self.player.eye().y + self.player.forward().y * h.dist;
                if h.normal == (0, -1, 0) || (h.normal.1 == 0 && hit_y - (hit_y.floor()) > 0.5) {
                    state = 1;
                }
            }
            _ => {}
        }
        if matches!(id, b::FURNACE | b::CHEST) {
            // Face the player.
            state = match yaw_facing(self.player.yaw) {
                0 => 1,
                1 => 0,
                2 => 3,
                _ => 2,
            };
        }
        if content::is_leaves(id) {
            state = 1;
        }
        self.set_block(x, y, z, id, state);
        self.consume_held();
        self.player.place_cd = 0.25;
        self.player.swing = 1.0;
        self.events.push(Event::Placed(id));
        match id {
            b::TORCH => self.achieve(4),
            b::CHEST => self.achieve(12),
            _ => {}
        }
    }

    fn place_door(&mut self, (x, y, z): (i32, i32, i32)) {
        if !content::block(self.world.get(x, y, z)).replaceable || !content::block(self.world.get(x, y + 1, z)).replaceable {
            return;
        }
        if !content::block(self.world.get(x, y - 1, z)).cull || self.occupied(x, y, z) || self.occupied(x, y + 1, z) {
            return;
        }
        let f = yaw_facing(self.player.yaw);
        self.set_block(x, y, z, b::DOOR, f);
        self.set_block(x, y + 1, z, b::DOOR, f | 8);
        self.consume_held();
        self.player.place_cd = 0.3;
        self.achieve(11);
    }

    fn place_bed(&mut self, (x, y, z): (i32, i32, i32)) {
        let f = yaw_facing(self.player.yaw);
        let (dx, dz) = facing_dir(f);
        let (hx, hz) = (x + dx, z + dz);
        for (px, pz) in [(x, z), (hx, hz)] {
            if !content::block(self.world.get(px, y, pz)).replaceable || !content::block(self.world.get(px, y - 1, pz)).cull || self.occupied(px, y, pz) {
                return;
            }
        }
        self.set_block(x, y, z, b::BED, f);
        self.set_block(hx, y, hz, b::BED, f | 8);
        self.consume_held();
        self.player.place_cd = 0.3;
    }

    fn sleep(&mut self, pos: (i32, i32, i32)) {
        if !self.is_night() {
            self.status = Some((text::SLEEP_NO.get().to_string(), 2.5));
            return;
        }
        let p = self.player.body.pos;
        if self.ents.mobs.iter().any(|m| m.kind.hostile() && (m.body.pos - p).len() < 8.0) {
            self.status = Some((text::SLEEP_MONSTERS.get().to_string(), 2.5));
            return;
        }
        self.player.bed = Some(pos);
        self.sleeping = 2.0;
        self.status = Some((text::SPAWN_SET.get().to_string(), 2.5));
        self.achieve(13);
    }

    /// Health, hunger, air and fire.
    fn meters(&mut self, dt: f32) {
        let creative = self.creative();
        let difficulty = self.info.difficulty;
        let p = &mut self.player;
        p.hurt_cd = (p.hurt_cd - dt).max(0.0);
        p.hurt_flash = (p.hurt_flash - dt).max(0.0);
        if creative {
            p.health = 20.0;
            p.hunger = 20.0;
            p.oxygen = 10.0;
            p.burn = 0.0;
            return;
        }
        let mut damage = 0.0;
        if p.body.head_in_water {
            p.oxygen -= dt;
            if p.oxygen <= 0.0 {
                p.oxygen = 0.0;
                damage += 2.0 * dt;
            }
        } else {
            p.oxygen = (p.oxygen + dt * 4.0).min(10.0);
        }
        if p.body.in_lava {
            damage += 4.0 * dt;
            p.burn = 4.0;
        } else if p.body.in_water {
            p.burn = 0.0;
        }
        if p.burn > 0.0 {
            p.burn -= dt;
            if !p.body.in_lava {
                damage += 1.0 * dt;
            }
        }
        // Hunger.
        while p.exhaustion >= 4.0 {
            p.exhaustion -= 4.0;
            p.hunger = (p.hunger - 1.0).max(0.0);
        }
        p.exhaustion += dt * 0.004;
        if p.hunger >= 18.0 && p.health < 20.0 {
            p.regen += dt;
            if p.regen >= 4.0 {
                p.regen = 0.0;
                p.health = (p.health + 1.0).min(20.0);
                p.exhaustion += 3.0;
            }
        } else {
            p.regen = 0.0;
        }
        if p.hunger <= 0.0 {
            p.starve += dt;
            if p.starve >= 4.0 {
                p.starve = 0.0;
                let floor = match difficulty {
                    0 => 20.0,
                    1 => 1.0,
                    _ => 0.0,
                };
                if p.health > floor {
                    p.health = (p.health - 1.0).max(floor.min(p.health));
                    p.hurt_flash = 0.3;
                    if p.health <= 0.0 {
                        self.die();
                        return;
                    }
                }
            }
        }
        if damage > 0.0 {
            let p = &mut self.player;
            p.health -= damage;
            p.hurt_flash = p.hurt_flash.max(0.15);
            if p.health <= 0.0 {
                self.die();
            }
        }
    }

    /// Once a second: where the player has been and what they wear.
    pub fn every_second(&mut self) {
        if self.preview || self.player.dead {
            return;
        }
        let p = self.player.body.pos;
        let biome = gen::biome(self.info.seed, p.x.floor() as i32, p.z.floor() as i32);
        let near_sea = gen::height(self.info.seed, p.x.floor() as i32, p.z.floor() as i32) < SEA - 2;
        let b2 = if near_sea { gen::Biome::Ocean } else { biome };
        self.player.biomes |= 1 << b2.index();
        if self.player.biomes == 0b111111 {
            self.achieve(17);
        }
        if p.y < 10.0 {
            self.achieve(9);
        }
        if p.y > 110.0 && self.player.body.on_ground {
            self.achieve(18);
        }
        if self.player.inv.is_full_set(1) {
            self.achieve(20);
        }
        if self.player.inv.is_full_set(2) {
            self.achieve(24);
        }
    }

    /// Applies what creatures did this frame: attacks, deaths, births.
    pub fn handle_events(&mut self, events: Vec<Event>) {
        for e in events {
            match e {
                Event::Attack { damage, from, burn } => {
                    if self.player.dead {
                        continue;
                    }
                    self.hurt(damage, Some(from));
                    if burn > 0.0 && !self.creative() {
                        self.player.burn = self.player.burn.max(burn);
                    }
                    continue;
                }
                Event::MobDied(kind, _, true) if kind.hostile() => {
                    self.player.kills |= 1 << (kind as u8 - 3);
                    if self.player.kills == 7 {
                        self.achieve(21);
                    }
                }
                Event::BabyBorn => self.achieve(16),
                Event::ShotWisp => self.achieve(19),
                _ => {}
            }
            self.events.push(e);
        }
    }
}

/// The icon shown with a milestone's toast.
pub fn milestone_icon(i: usize) -> u16 {
    match i {
        0 => b::LOG_OAK as u16,
        1 => b::WORKBENCH as u16,
        2 => content::tool_id(0, ToolKind::Pick),
        3 => b::COBBLE as u16,
        4 => b::TORCH as u16,
        5 => b::BED as u16,
        6 => it::COAL,
        7 => it::INGOT_COPPER,
        8 => it::INGOT_IRON,
        9 => b::BASALT as u16,
        10 => it::CRYSTAL,
        11 => it::DOOR,
        12 => b::CHEST as u16,
        13 => it::BED,
        14 => it::WHEAT,
        15 => it::BREAD,
        16 => it::SEEDS,
        17 => b::GRASS as u16,
        18 => b::SNOW as u16,
        19 => it::BOW,
        20 => content::armor_id(1, 1),
        21 => content::tool_id(3, ToolKind::Sword),
        22 => b::LAMP as u16,
        23 => content::tool_id(4, ToolKind::Pick),
        _ => content::armor_id(2, 1),
    }
}
