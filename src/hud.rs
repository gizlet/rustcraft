//! Interface drawing helpers, the item icon atlas and the in-game HUD.
//! Everything is laid out in rayui's logical units: the short side of the
//! screen is 720 units, the long side at least 960.

use crate::art::{self, Tile};
use crate::content::{self, it, Shape, ToolKind};
use crate::game::Game;
use crate::input::{Button, Controls};
use crate::inv::Stack;
use crate::play::Aim;
use crate::settings::Settings;
use crate::text;
use raylib_sys as ffi;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;

pub type Color = ffi::Color;

pub const fn rgb(c: u32) -> Color {
    Color { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8, a: 255 }
}
pub const fn rgba(c: u32, a: u8) -> Color {
    Color { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8, a }
}

pub const INK: Color = rgb(0xF2F0F6);
pub const DIM: Color = rgb(0xA8A4B8);
pub const PANEL: Color = rgba(0x1C1A26, 236);
pub const SLOT: Color = rgba(0x2C2938, 255);
pub const SLOT_HI: Color = rgba(0x3E3A50, 255);
pub const ACCENT: Color = rgb(0xB57BFF);
pub const GOLD: Color = rgb(0xE8B83A);
pub const BAD: Color = rgb(0xFF8A7A);

const CELL: usize = 32;
const COLS: usize = 16;

/// Inventory icons: blocks as little cubes, items as their sprites.
pub struct Icons {
    pub tex: ffi::Texture2D,
}

fn icon_index(id: u16) -> usize {
    if id < 256 {
        id as usize
    } else {
        64 + (id - 256) as usize
    }
}

impl Icons {
    pub fn new() -> Icons {
        let rows = (icon_index(it::END) + COLS) / COLS;
        let (w, h) = (CELL * COLS, CELL * rows);
        let mut px = vec![0u8; w * h * 4];
        let mut ids: Vec<u16> = (1..content::b::COUNT as u16).collect();
        ids.extend(256..it::END);
        for id in ids {
            let Some(d) = content::item(id) else { continue };
            let i = icon_index(id);
            let (ox, oy) = ((i % COLS) * CELL, (i / COLS) * CELL);
            if id < 256 && content::block(id as u8).shape == Shape::Cube {
                let b = content::block(id as u8);
                art::cube_icon(&mut px, w, ox + 1, oy + 1, CELL - 2, b.top, b.front, b.side);
            } else if id < 256 && content::block(id as u8).shape == Shape::Slab {
                let b = content::block(id as u8);
                art::cube_icon(&mut px, w, ox + 1, oy + 8, CELL - 2, b.top, b.side, b.side);
            } else {
                art::sprite_icon(&mut px, w, ox, oy, CELL, d.icon);
            }
        }
        let image = ffi::Image {
            data: px.as_mut_ptr() as *mut _,
            width: w as i32,
            height: h as i32,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        let tex = unsafe {
            let t = ffi::LoadTextureFromImage(image);
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
            t
        };
        Icons { tex }
    }

    /// Draws an item's icon in a `size`-unit square at (x, y).
    pub fn draw(&self, p: &Painter, id: u16, x: f32, y: f32, size: f32, alpha: f32) {
        if id == 0 {
            return;
        }
        let i = icon_index(id);
        let src = ffi::Rectangle { x: ((i % COLS) * CELL) as f32, y: ((i / COLS) * CELL) as f32, width: CELL as f32, height: CELL as f32 };
        let s = p.scale;
        let dst = ffi::Rectangle { x: (x + p.origin.0) * s, y: (y + p.origin.1) * s, width: size * s, height: size * s };
        let a = (alpha * p.opacity * 255.0) as u8;
        unsafe { ffi::DrawTexturePro(self.tex, src, dst, ffi::Vector2 { x: 0.0, y: 0.0 }, 0.0, Color { r: 255, g: 255, b: 255, a }) };
    }

    /// A tile of the world atlas, such as a heart.
    pub fn tile(&self, p: &Painter, atlas: ffi::Texture2D, t: Tile, x: f32, y: f32, size: f32) {
        let ts = art::TILE as f32;
        let src = ffi::Rectangle { x: (t as usize % 16) as f32 * ts, y: (t as usize / 16) as f32 * ts, width: ts, height: ts };
        let s = p.scale;
        let dst = ffi::Rectangle { x: (x + p.origin.0) * s, y: (y + p.origin.1) * s, width: size * s, height: size * s };
        unsafe { ffi::DrawTexturePro(atlas, src, dst, ffi::Vector2 { x: 0.0, y: 0.0 }, 0.0, Color { r: 255, g: 255, b: 255, a: (p.opacity * 255.0) as u8 }) };
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        unsafe { ffi::UnloadTexture(self.tex) };
    }
}

/// A slot with its item, count and wear bar.
pub fn slot(p: &mut Painter, icons: &Icons, s: &Stack, x: f32, y: f32, size: f32, focused: bool) {
    p.rect(x, y, size, size, 6.0, if focused { SLOT_HI } else { SLOT });
    if focused {
        p.outline(x - 1.0, y - 1.0, size + 2.0, size + 2.0, 7.0, 3.0, INK);
    }
    stack(p, icons, s, x, y, size);
}

pub fn stack(p: &mut Painter, icons: &Icons, s: &Stack, x: f32, y: f32, size: f32) {
    if s.is_empty() {
        return;
    }
    let pad = size * 0.12;
    icons.draw(p, s.id, x + pad, y + pad, size - pad * 2.0, 1.0);
    if s.n > 1 {
        let t = s.n.to_string();
        let fs = size * 0.34;
        p.text_right(&t, x + size - 3.0, y + size - fs * 0.55, fs, Weight::Bold, rgba(0x000000, 200));
        p.text_right(&t, x + size - 5.0, y + size - fs * 0.65, fs, Weight::Bold, INK);
    }
    let max = content::max_durability(s.id);
    if max > 0 && s.dmg > 0 {
        let k = 1.0 - s.dmg as f32 / max as f32;
        let w = (size - pad * 2.0) * k;
        p.rect(x + pad, y + size - pad, size - pad * 2.0, 4.0, 1.0, rgba(0x000000, 200));
        let c = if k > 0.5 { rgb(0x6FD06A) } else if k > 0.2 { GOLD } else { BAD };
        p.rect(x + pad, y + size - pad, w, 4.0, 1.0, c);
    }
}

/// A button glyph: a small rounded key with its label.
pub fn key(p: &mut Painter, label: &str, x: f32, cy: f32) -> f32 {
    let fs = 18.0;
    let w = p.measure(label, fs, Weight::Bold).max(14.0) + 14.0;
    p.rect(x, cy - 13.0, w, 26.0, 8.0, INK);
    p.text_center(label, x + w / 2.0, cy, fs, Weight::Bold, rgb(0x1C1A26));
    w
}

/// A row of button hints, centered at the bottom.
pub fn hints(p: &mut Painter, items: &[(&str, &str)]) {
    let y = p.h - 30.0;
    let fs = 19.0;
    let mut total = 0.0;
    for (k, t) in items {
        total += p.measure(k, 18.0, Weight::Bold).max(14.0) + 14.0 + 8.0 + p.measure(t, fs, Weight::Regular) + 26.0;
    }
    let mut x = (p.w - total) / 2.0;
    p.rect(x - 14.0, y - 22.0, total + 4.0, 44.0, 12.0, rgba(0x1C1A26, 200));
    for (k, t) in items {
        x += key(p, k, x, y) + 8.0;
        x += p.text_mid(t, x, y, fs, Weight::Regular, INK) + 26.0;
    }
}

pub fn panel(p: &mut Painter, x: f32, y: f32, w: f32, h: f32) {
    p.shadow(x, y, w, h, 18.0, 10.0, 0.5);
    p.rect(x, y, w, h, 18.0, PANEL);
}

const TARGET_SIZE: f32 = 24.0;
const HINT_SIZE: f32 = 18.0;

/// Large rayui atlases omit the body seed. Queue both languages before the
/// first frame at each scale so a new target never spends a frame as `?`.
pub fn prewarm_targets(p: &mut Painter) {
    for name in crate::mobs::KINDS.iter().map(|k| k.name).chain(content::BLOCKS.iter().map(|b| b.name)) {
        p.prewarm_text(name.zh, TARGET_SIZE, Weight::Bold);
        p.prewarm_text(name.en, TARGET_SIZE, Weight::Bold);
    }
    for hint in [text::MOUNT, text::HOLD_SELECT, text::JUMP, text::DISMOUNT] {
        p.prewarm_text(hint.zh, HINT_SIZE, Weight::Regular);
        p.prewarm_text(hint.en, HINT_SIZE, Weight::Regular);
    }
}

/// While Select is held, use the same live target as the outline. The tool
/// requirement comes from the block definition and the actual mining check.
fn inspect(p: &mut Painter, icons: &Icons, game: &Game, aim: Aim) {
    let cx = p.w / 2.0;
    let Some(name) = aim.name(game) else {
        let msg = text::AIM_CLOSER.get();
        let w = p.measure(msg, 20.0, Weight::Bold) + 36.0;
        p.rect(cx - w / 2.0, 22.0, w, 44.0, 10.0, PANEL);
        p.text_center(msg, cx, 44.0, 20.0, Weight::Bold, INK);
        return;
    };
    let mut pick_name = None;
    let (icon, tip, note, color) = match aim {
        Aim::Block(hit) => {
            let (x, y, z) = hit.pos;
            let id = game.world.get(x, y, z);
            let block = content::block(id);
            let tip = text::block_use(id, game.world.state(x, y, z));
            let (note, color) = if block.hardness < 0.0 {
                (text::PERMANENT, BAD)
            } else if game.creative() {
                (text::CREATIVE_BREAK, DIM)
            } else if block.tier > 0 {
                let pick = content::tool_id(u16::from(block.tier - 1), ToolKind::Pick);
                let color = if game.break_time(id).1 { INK } else { BAD };
                pick_name = Some(content::item_name(pick));
                (text::NEED_PICK, color)
            } else if block.tool == ToolKind::Axe || content::is_leaves(id) {
                (text::AXE_FAST, INK)
            } else if block.tool == ToolKind::Shovel {
                (text::SHOVEL_FAST, INK)
            } else {
                (text::BY_HAND, INK)
            };
            (Some(id), tip, note, color)
        }
        Aim::Mob(i, _) => {
            let kind = game.ents.mobs[i].kind;
            let (note, color) = if kind.hostile() { (text::HOSTILE, BAD) } else { (text::PASSIVE, INK) };
            (None, text::creature_use(kind), note, color)
        }
        Aim::Nothing => return,
    };
    let mut header = p.measure(name.get(), TARGET_SIZE, Weight::Bold) + p.measure(note.get(), 20.0, Weight::Bold) + 128.0;
    if let Some(pick) = pick_name {
        header += p.measure(pick, 20.0, Weight::Bold) + 8.0;
    }
    let width = (p.measure(tip.get(), 20.0, Weight::Regular) + 48.0).max(header).max(500.0);
    let x = cx - width / 2.0;
    p.rect(x, 20.0, width, 98.0, 12.0, PANEL);
    let mut left = x + 22.0;
    if let Some(id) = icon {
        icons.draw(p, id as u16, left, 30.0, 36.0, 1.0);
        left += 46.0;
    }
    p.text_mid(name.get(), left, 48.0, TARGET_SIZE, Weight::Bold, GOLD);
    let mut right = x + width - 22.0;
    if let Some(pick) = pick_name {
        right -= p.text_right(pick, right, 48.0, 20.0, Weight::Bold, color) + 8.0;
    }
    p.text_right(note.get(), right, 48.0, 20.0, Weight::Bold, color);
    p.text_mid(tip.get(), x + 22.0, 89.0, 20.0, Weight::Regular, INK);
}

/// The in-game overlay.
pub fn hud(p: &mut Painter, icons: &Icons, game: &Game, aim: Aim, fps: f32, frame_ms: f32, settings: &Settings, ctl: &Controls) {
    let Some(renderer) = &game.renderer else { return };
    let atlas = renderer.atlas;
    let pl = &game.player;
    let (w, h) = (p.w, p.h);
    // Hurt flash and water tint.
    if pl.hurt_flash > 0.0 {
        let a = (pl.hurt_flash * 300.0).min(110.0) as u8;
        p.rect(0.0, 0.0, w, h, 0.0, rgba(0xC0201A, a));
    }
    if pl.burn > 0.0 && !game.creative() {
        p.gradient_v(0.0, h * 0.55, w, h * 0.45, rgba(0xFF6A1A, 0), rgba(0xFF6A1A, 90));
    }
    if game.sleeping > 0.0 {
        let k = (1.0 - (game.sleeping - 1.0).abs()).clamp(0.0, 1.0);
        p.rect(0.0, 0.0, w, h, 0.0, rgba(0x05050C, (k * 255.0) as u8));
        return;
    }
    if pl.dead {
        return;
    }
    // Crosshair.
    let (cx, cy) = (w / 2.0, h / 2.0);
    p.rect(cx - 12.0, cy - 2.0, 24.0, 4.0, 1.0, rgba(0xFFFFFF, 220));
    p.rect(cx - 2.0, cy - 12.0, 4.0, 24.0, 1.0, rgba(0xFFFFFF, 220));
    // Leave the crosshair clear and keep the target separate from the held item.
    let inspecting = game.inspecting();
    if inspecting {
        inspect(p, icons, game, aim);
    } else if pl.pony.is_some() {
        let jump = text::JUMP.get();
        let off = text::DISMOUNT.get();
        let width = 96.0 + p.measure(jump, HINT_SIZE, Weight::Regular) + p.measure(off, HINT_SIZE, Weight::Regular);
        let mut x = cx - width / 2.0;
        p.rect(x - 12.0, 22.0, width + 24.0, 44.0, 10.0, rgba(0x14121C, 205));
        x += key(p, ctl.label(Button::A), x, 44.0) + 8.0;
        x += p.text_mid(jump, x, 44.0, HINT_SIZE, Weight::Regular, INK) + 24.0;
        x += key(p, ctl.label(Button::B), x, 44.0) + 8.0;
        p.text_mid(off, x, 44.0, HINT_SIZE, Weight::Regular, INK);
    } else if settings.target_names {
        if let Some(name) = aim.name(game) {
            let label = name.get();
            let pony = matches!(aim, Aim::Mob(i, _) if game.ents.mobs[i].kind == crate::mobs::Kind::Pony);
            let hint = if pony { text::MOUNT } else { text::HOLD_SELECT }.get();
            let show_hint = !settings.perf && game.toasts.is_empty();
            let extra = if show_hint { p.measure(hint, HINT_SIZE, Weight::Regular) + 18.0 } else { 0.0 };
            let width = p.measure(label, TARGET_SIZE, Weight::Bold) + 36.0 + extra;
            p.rect(cx - width / 2.0, 22.0, width, 44.0, 10.0, rgba(0x14121C, 205));
            p.text_center(label, cx - extra / 2.0, 44.0, TARGET_SIZE, Weight::Bold, INK);
            if show_hint {
                p.text_right(hint, cx + width / 2.0 - 18.0, 44.0, HINT_SIZE, Weight::Regular, GOLD);
            }
        }
    }
    // Hotbar.
    let size = 64.0;
    let gap = 6.0;
    let bw = size * 9.0 + gap * 8.0;
    let (bx, by) = ((w - bw) / 2.0, h - size - 18.0);
    p.rect(bx - 10.0, by - 10.0, bw + 20.0, size + 20.0, 14.0, rgba(0x14121C, 170));
    for i in 0..9 {
        let x = bx + i as f32 * (size + gap);
        slot(p, icons, &pl.inv.slots[i], x, by, size, i == pl.sel);
    }
    // Health, hunger, air, armor.
    if !game.creative() {
        let icon = 26.0;
        let y = by - icon - 16.0;
        for i in 0..10 {
            let hp = pl.health - i as f32 * 2.0;
            let t = if hp >= 2.0 { Tile::Heart } else if hp >= 1.0 { Tile::HeartHalf } else { Tile::HeartEmpty };
            let shake = if pl.health <= 4.0 { ((game.info.time * 30.0 + i as f64).sin() * 2.0) as f32 } else { 0.0 };
            icons.tile(p, atlas, t, bx + i as f32 * (icon + 2.0), y + shake, icon);
        }
        for i in 0..10 {
            let f = pl.hunger - i as f32 * 2.0;
            let t = if f >= 2.0 { Tile::Food } else if f >= 1.0 { Tile::FoodHalf } else { Tile::FoodEmpty };
            icons.tile(p, atlas, t, bx + bw - (i as f32 + 1.0) * (icon + 2.0), y, icon);
        }
        if pl.oxygen < 10.0 {
            let n = (pl.oxygen.ceil() as i32).clamp(0, 10);
            for i in 0..n {
                icons.tile(p, atlas, Tile::Bubble, bx + bw - (i as f32 + 1.0) * (icon + 2.0), y - icon - 6.0, icon);
            }
        }
        let armor = pl.inv.armor_points();
        if armor > 0 {
            icons.tile(p, atlas, Tile::Armor, bx, y - icon - 6.0, icon);
            p.text_mid(&armor.to_string(), bx + icon + 6.0, y - icon / 2.0 - 6.0, 20.0, Weight::Bold, INK);
        }
    } else if pl.flying {
        p.text_mid(text::FLY_ON.get(), bx, by - 28.0, 20.0, Weight::Bold, INK);
    }
    // The held item's name after switching.
    if pl.name_shown > 0.0 {
        let s = pl.held();
        if !s.is_empty() {
            let a = (pl.name_shown.min(0.5) * 2.0 * 255.0) as u8;
            let name = content::item_name(s.id);
            let y = if game.creative() { by - 60.0 } else { by - 84.0 };
            p.text_center(name, w / 2.0 + 2.0, y + 2.0, 24.0, Weight::Bold, rgba(0x000000, a / 2));
            p.text_center(name, w / 2.0, y, 24.0, Weight::Bold, rgba(0xFFFFFF, a));
        }
    }
    // Bow draw.
    if pl.bow > 0.0 {
        let k = pl.bow.min(1.0);
        p.rect(cx - 30.0, cy + 26.0, 60.0, 6.0, 3.0, rgba(0x000000, 140));
        p.rect(cx - 30.0, cy + 26.0, 60.0 * k, 6.0, 3.0, if k >= 1.0 { GOLD } else { INK });
    }
    // Toasts.
    let mut ty = if inspecting { 132.0 } else { 20.0 };
    for t in game.toasts.iter().take(3) {
        let a = (t.life.min(0.4) / 0.4).min(1.0);
        p.opacity = a;
        let tw = 330.0;
        let tx = w - tw - 20.0;
        p.rect(tx, ty, tw, 78.0, 12.0, rgba(0x14121C, 225));
        p.rect(tx, ty, 6.0, 78.0, 3.0, GOLD);
        icons.draw(p, t.icon, tx + 18.0, ty + 15.0, 48.0, 1.0);
        p.text_mid(&t.title, tx + 80.0, ty + 24.0, 18.0, Weight::Bold, GOLD);
        let line = p.fit(&t.text, tw - 92.0, 22.0, Weight::Regular);
        p.text_mid(&line, tx + 80.0, ty + 52.0, 22.0, Weight::Regular, INK);
        p.opacity = 1.0;
        ty += 90.0;
    }
    if let Some((msg, life)) = &game.status {
        let a = (life.min(0.5) * 2.0 * 255.0) as u8;
        let tw = p.measure(msg, 24.0, Weight::Bold) + 40.0;
        p.rect((w - tw) / 2.0, h * 0.3 - 24.0, tw, 48.0, 12.0, rgba(0x14121C, a.min(210)));
        p.text_center(msg, w / 2.0, h * 0.3, 24.0, Weight::Bold, rgba(0xFFFFFF, a));
    }
    if let Some(e) = &game.save_error {
        p.text_mid(&text::fill(text::SAVE_FAILED.get(), &[e]), 20.0, h - 120.0, 18.0, Weight::Bold, BAD);
    }
    if let Some(e) = &game.read_error {
        let msg = p.fit(&text::fill(text::READ_FAILED.get(), &[e]), w - 40.0, 18.0, Weight::Bold);
        p.text_mid(&msg, 20.0, h - 146.0, 18.0, Weight::Bold, BAD);
    }
    if settings.perf {
        let stats = &renderer.stats;
        let pos = pl.body.pos;
        let lines = [
            format!("{fps:.0} FPS  {frame_ms:.1} ms"),
            format!("draws {}  tris {}  clusters {}", stats.draws, stats.tris, stats.clusters),
            format!("columns {}  view {}", game.world.cols.len(), game.radius),
            format!("x {:.1}  y {:.1}  z {:.1}", pos.x, pos.y, pos.z),
            format!("{:?}  {}", crate::gen::biome(game.info.seed, pos.x as i32, pos.z as i32), text::fill(text::DAY_N.get(), &[&game.day_number()])),
        ];
        let top = if inspecting { 132.0 } else { 10.0 };
        p.rect(10.0, top, 360.0, 22.0 * lines.len() as f32 + 16.0, 8.0, rgba(0x000000, 150));
        for (i, l) in lines.iter().enumerate() {
            p.text_mid(l, 20.0, top + 20.0 + i as f32 * 22.0, 17.0, Weight::Regular, INK);
        }
    }
}

/// Every text the interface may show, for the font atlas.
pub fn seed_texts() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for id in (1..content::b::COUNT as u16).chain(256..it::END) {
        if let Some(d) = content::item(id) {
            v.push(d.name.zh.to_string());
            v.push(d.name.en.to_string());
        }
    }
    for m in &content::MILESTONES {
        v.extend([m.name.zh, m.name.en, m.hint.zh, m.hint.en].map(String::from));
    }
    for (c, _) in &content::CHAPTERS {
        v.push(c.zh.to_string());
        v.push(c.en.to_string());
    }
    for k in &crate::mobs::KINDS {
        v.push(k.name.zh.to_string());
    }
    v.push("0123456789×/%：，。、？！（）“”".to_string());
    v
}

#[test]
fn first_target_frame_has_glyphs_even_after_hotbar_digits() {
    use rayui::platform::fonts::Fonts;
    use rayui::theme::Theme;

    let mut p = Painter::new(Fonts::new([include_str!("mobs.rs"), include_str!("text.rs")]), Theme::dark());
    p.scale = 1280.0 / 720.0;
    // At 1920x1280, hotbar counts and names share the sparse 52px bold atlas.
    p.measure("37", 64.0 * 0.34, Weight::Bold);
    prewarm_targets(&mut p);
    p.begin_frame();
    for name in crate::mobs::KINDS.iter().map(|k| k.name).chain(content::BLOCKS.iter().map(|b| b.name)) {
        p.measure(name.zh, TARGET_SIZE, Weight::Bold);
        assert!(!p.fonts.has_pending(), "{} needs a second frame", name.zh);
    }
    // At higher DPI the smaller hint also moves into a sparse atlas.
    p.dpi = 2.0;
    p.measure("L2", HINT_SIZE, Weight::Regular);
    prewarm_targets(&mut p);
    p.begin_frame();
    for hint in [text::MOUNT, text::HOLD_SELECT, text::JUMP, text::DISMOUNT] {
        p.measure(hint.zh, HINT_SIZE, Weight::Regular);
        assert!(!p.fonts.has_pending(), "{} needs a second frame", hint.zh);
    }
}
