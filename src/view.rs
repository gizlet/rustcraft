//! Drawing one frame of the world: sky, terrain, creatures and items, the
//! aimed block's outline and cracks, clouds, and the hand or the body.

use crate::art::Tile;
use crate::content::{self, ItemKind, Shape};
use crate::game::{Game, RIDE_LIFT};
use crate::math::{hash, v3, M4, V3};
use crate::mobs::{light_at, rgba};
use crate::play::Aim;
use crate::player::ray;
use crate::render::{BoxDraw, View};
use crate::settings::Settings;
use raylib_sys as ffi;

/// Skin, shirt, trousers, hair.
pub const LOOKS: [[u32; 4]; 6] = [
    [0xE8B894, 0x3E7CB8, 0x3A3F5A, 0x4A3220],
    [0xC98E6A, 0xC8423A, 0x5A4A3A, 0x1E1A18],
    [0xF2D2B8, 0x4E9A5A, 0x6A5A42, 0xD8B040],
    [0x8A5A3E, 0xE8B83A, 0x2E3A4A, 0x161210],
    [0xE0B090, 0x8A5AC8, 0x3A3A44, 0xB8503A],
    [0xD8A880, 0xE8E2D6, 0x4A6A8A, 0x5A3A2A],
];

/// The camera for this frame.
pub fn camera(game: &Game, s: &Settings, aspect: f32) -> View {
    let p = &game.player;
    let mut eye = p.eye();
    if s.bobbing && p.body.on_ground && !p.flying && !game.preview {
        let speed = p.body.vel.x.hypot(p.body.vel.z).min(6.0) / 6.0;
        eye.y += (p.step_dist * 2.4).sin().abs() * 0.07 * speed;
    }
    let mut view = View { eye, yaw: p.yaw, pitch: p.pitch, fov: s.fov as f32, aspect, far: (game.radius as f32 + 1.5) * 16.0 + 32.0 };
    if p.sprinting {
        view.fov += 8.0;
    }
    if p.third_person && !game.preview {
        let back = -view.forward();
        let dist = ray(&game.world, eye, back, 4.0, false).map_or(4.0, |h| (h.dist - 0.3).max(0.5));
        view.eye = eye + back * dist;
    }
    if p.dead {
        view.eye.y -= 1.2;
    }
    view
}

fn color(c: [f32; 3]) -> ffi::Color {
    ffi::Color { r: (c[0].clamp(0.0, 1.0) * 255.0) as u8, g: (c[1].clamp(0.0, 1.0) * 255.0) as u8, b: (c[2].clamp(0.0, 1.0) * 255.0) as u8, a: 255 }
}

/// Projects a direction onto the screen, if it is in front.
fn project(view: &View, dir: V3, w: f32, h: f32) -> Option<(f32, f32)> {
    let m = crate::math::M4::perspective(view.fov, view.aspect, 0.1, 100.0).mul(&crate::math::M4::look_dir(view.forward(), v3(0.0, 1.0, 0.0)));
    let p = m.0;
    let (x, y, z) = (dir.x, dir.y, dir.z);
    let cx = p[0] * x + p[4] * y + p[8] * z;
    let cy = p[1] * x + p[5] * y + p[9] * z;
    let cw = p[3] * x + p[7] * y + p[11] * z;
    if cw <= 0.01 {
        return None;
    }
    Some(((cx / cw * 0.5 + 0.5) * w, (0.5 - cy / cw * 0.5) * h))
}

/// The sky behind the world: gradient, sun or moon, stars.
fn sky(game: &Game, view: &View, w: f32, h: f32, atlas: ffi::Texture2D) {
    let env = game.env(0.0);
    let d = game.daylight();
    let k = ((d - 0.25) / 0.75).clamp(0.0, 1.0);
    let top = [0.02 + 0.30 * k, 0.03 + 0.52 * k, 0.10 + 0.78 * k];
    let horizon = env.fog;
    // Where the horizon sits on screen moves with the pitch.
    let hy = project(view, v3(view.forward().x, 0.0, view.forward().z).norm(), w, h).map_or(h * 0.5, |p| p.1).clamp(-h, h * 2.0);
    unsafe {
        ffi::DrawRectangle(0, 0, w as i32, h as i32, color(horizon));
        if hy > 0.0 {
            ffi::DrawRectangleGradientV(0, 0, w as i32, hy as i32, color(top), color(horizon));
        }
    }
    let a = game.sun_angle();
    let sun = v3(a.cos(), a.sin(), 0.25).norm();
    let size = h * 0.09;
    let tile = |t: Tile| {
        let s = crate::art::TILE as f32;
        ffi::Rectangle { x: (t as usize % 16) as f32 * s, y: (t as usize / 16) as f32 * s, width: s, height: s }
    };
    unsafe {
        if game.player.body.head_in_water {
            return;
        }
        if 1.0 - k > 0.2 {
            let alpha = ((1.0 - k - 0.2) * 1.2).min(1.0);
            for i in 0..90u64 {
                let r = hash(77, i);
                let az = (r & 0xFFFF) as f32 / 65535.0 * std::f32::consts::TAU;
                let el = ((r >> 16) & 0xFFFF) as f32 / 65535.0 * 1.3 + 0.12;
                let dir = v3(az.cos() * el.cos(), el.sin(), az.sin() * el.cos());
                if let Some((x, y)) = project(view, dir, w, h) {
                    let s = if (r >> 40) & 3 == 0 { 2.0 } else { 1.0 } * (h / 360.0).max(1.0);
                    ffi::DrawRectangle(x as i32, y as i32, s as i32, s as i32, ffi::Color { r: 230, g: 235, b: 255, a: (alpha * 220.0) as u8 });
                }
            }
        }
        for (dir, t) in [(sun, Tile::Sun), (-sun, Tile::Moon)] {
            if dir.y < -0.1 {
                continue;
            }
            if let Some((x, y)) = project(view, dir, w, h) {
                let glow = if t == Tile::Sun { 1.8 } else { 1.4 };
                ffi::DrawRectangle(
                    (x - size * glow / 2.0) as i32,
                    (y - size * glow / 2.0) as i32,
                    (size * glow) as i32,
                    (size * glow) as i32,
                    ffi::Color { r: 255, g: 250, b: 220, a: 40 },
                );
                ffi::DrawTexturePro(
                    atlas,
                    tile(t),
                    ffi::Rectangle { x: x - size / 2.0, y: y - size / 2.0, width: size, height: size },
                    ffi::Vector2 { x: 0.0, y: 0.0 },
                    0.0,
                    ffi::Color { r: 255, g: 255, b: 255, a: 255 },
                );
            }
        }
    }
}

fn clouds(game: &Game, time: f32, out: &mut Vec<BoxDraw>) {
    let p = game.player.body.pos;
    let drift = time * 1.2;
    let cell = 12.0;
    let (gx, gz) = (((p.x - drift) / cell).floor() as i32, (p.z / cell).floor() as i32);
    let d = game.daylight();
    let c = [0.95 * d + 0.05, 0.96 * d + 0.06, 0.98 * d + 0.1, 0.82];
    for dz in -10..=10 {
        for dx in -10..=10 {
            let (x, z) = (gx + dx, gz + dz);
            let r = hash(game.info.seed ^ 0xC10D, ((x as u32 as u64) << 32) | z as u32 as u64);
            if r % 100 >= 22 {
                continue;
            }
            let w = cell * (1.0 + (r >> 8 & 1) as f32);
            let center = v3(x as f32 * cell + drift + w / 2.0, 118.0, z as f32 * cell + cell / 2.0);
            out.push(BoxDraw { model: M4::translate(center).mul(&M4::scale(v3(w, 1.5, cell))), color: c, light: (1.0, 0.0), tile: None });
        }
    }
}

/// The player's body, for the third-person view.
fn body(game: &Game, out: &mut Vec<BoxDraw>) {
    let p = &game.player;
    let look = LOOKS[(game.info.look as usize).min(5)];
    let light = light_at(&game.world, p.body.pos + v3(0.0, 1.0, 0.0));
    let riding = p.pony.is_some();
    let lift = if riding { RIDE_LIFT } else { 0.0 };
    let base = M4::translate(p.body.pos + v3(0.0, lift, 0.0)).mul(&M4::rot_y(-p.yaw));
    let swing = if riding { 0.0 } else { (p.step_dist * 2.4).sin() * 0.6 * (p.body.vel.x.hypot(p.body.vel.z) / 4.3).min(1.0) };
    let armor = |slot: usize, fallback: u32| -> u32 {
        let s = p.inv.armor[slot];
        if s.is_empty() {
            return fallback;
        }
        match (s.id - content::it::ARMOR) / 4 {
            0 => crate::art::Mat::Leather.color(),
            1 => crate::art::Mat::Iron.color(),
            _ => crate::art::Mat::Crystal.color(),
        }
    };
    let mut part = |at: V3, size: V3, color: u32, a: f32| {
        let pivot = v3(at.x, at.y + size.y / 2.0, at.z);
        let m = base.mul(&M4::translate(pivot)).mul(&M4::rot_x(a)).mul(&M4::translate(at - pivot)).mul(&M4::scale(size));
        out.push(BoxDraw { model: m, color: rgba(color, 1.0), light, tile: None });
    };
    let sneak = if p.sneaking { 0.15 } else { 0.0 };
    if riding {
        for side in [-1.0, 1.0] {
            part(v3(side * 0.28, 0.79, -0.05), v3(0.36, 0.19, 0.25), armor(2, look[2]), 0.0);
            part(v3(side * 0.46, 0.56, -0.08), v3(0.19, 0.54, 0.22), armor(2, look[2]), 0.0);
            part(v3(side * 0.46, 0.3, -0.11), v3(0.21, 0.16, 0.3), armor(3, 0x3A2A1E), 0.0);
        }
    } else {
        part(v3(-0.12, 0.38, 0.0), v3(0.24, 0.76, 0.24), armor(2, look[2]), swing);
        part(v3(0.12, 0.38, 0.0), v3(0.24, 0.76, 0.24), armor(2, look[2]), -swing);
        part(v3(-0.12, 0.06, 0.0), v3(0.25, 0.12, 0.25), armor(3, 0x3A2A1E), swing);
        part(v3(0.12, 0.06, 0.0), v3(0.25, 0.12, 0.25), armor(3, 0x3A2A1E), -swing);
    }
    part(v3(0.0, 1.13 - sneak, 0.0), v3(0.5, 0.74, 0.26), armor(1, look[1]), 0.0);
    part(v3(-0.37, 1.12 - sneak, 0.0), v3(0.22, 0.72, 0.22), look[0], -swing - p.swing * 1.2);
    part(v3(0.37, 1.12 - sneak, 0.0), v3(0.22, 0.72, 0.22), look[0], swing);
    part(v3(0.0, 1.72 - sneak, 0.0), v3(0.46, 0.46, 0.46), look[0], 0.0);
    part(v3(0.0, 1.92 - sneak, 0.03), v3(0.5, 0.12, 0.5), armor(0, look[3]), 0.0);
    part(v3(-0.1, 1.75 - sneak, -0.235), v3(0.07, 0.07, 0.02), 0x1A1A1A, 0.0);
    part(v3(0.1, 1.75 - sneak, -0.235), v3(0.07, 0.07, 0.02), 0x1A1A1A, 0.0);
}

/// The first-person hand and the held item.
fn hand(game: &Game, view: &View, out: &mut Vec<BoxDraw>) {
    let p = &game.player;
    let light = light_at(&game.world, p.eye());
    let look = LOOKS[(game.info.look as usize).min(5)];
    let bob = (p.step_dist * 2.4).sin() * 0.025 * (p.body.vel.x.hypot(p.body.vel.z) / 4.3).min(1.0);
    let swing = (p.swing * std::f32::consts::PI).sin();
    let cam = M4::translate(view.eye).mul(&M4::rot_y(-view.yaw)).mul(&M4::rot_x(view.pitch));
    let arm = cam
        .mul(&M4::translate(v3(0.42, -0.42 + bob - swing * 0.08, -0.55 - swing * 0.15)))
        .mul(&M4::rot_x(0.9 - swing * 0.7))
        .mul(&M4::rot_y(-0.25));
    let held = p.held();
    if held.is_empty() {
        out.push(BoxDraw { model: arm.mul(&M4::scale(v3(0.14, 0.14, 0.5))), color: rgba(look[0], 1.0), light, tile: None });
        return;
    }
    let def = content::item(held.id);
    let is_cube = held.id < 256 && content::block(held.id as u8).shape == Shape::Cube;
    let item = cam.mul(&M4::translate(v3(0.38, -0.36 + bob - swing * 0.1, -0.62 - swing * 0.2))).mul(&M4::rot_y(-0.5)).mul(&M4::rot_x(-swing * 0.6));
    if is_cube {
        let t = content::block(held.id as u8).side as u8;
        out.push(BoxDraw { model: item.mul(&M4::scale(v3(0.24, 0.24, 0.24))), color: [1.0; 4], light, tile: Some(t) });
    } else if let Some(d) = def {
        let draw = if matches!(d.kind, ItemKind::Bow) { p.bow.min(1.0) * 0.1 } else { 0.0 };
        let m = item.mul(&M4::translate(v3(0.0, 0.06, draw))).mul(&M4::rot_y(0.5)).mul(&M4::scale(v3(0.36, 0.36, 0.004)));
        out.push(BoxDraw { model: m, color: [1.0; 4], light, tile: Some(d.icon as u8) });
    }
}

/// Draws the world and returns the same target for the HUD and the outline.
pub fn draw(game: &mut Game, s: &Settings, time: f32, w: f32, h: f32) -> Aim {
    let view = camera(game, s, w / h);
    let env = game.env(time);
    let Some(atlas) = game.renderer.as_ref().map(|r| r.atlas) else { return Aim::Nothing };
    sky(game, &view, w, h, atlas);
    let radius = game.radius;
    if let Some(r) = &mut game.renderer {
        r.draw_world(&view, &env, radius);
    }
    let mut boxes = Vec::with_capacity(160);
    let world = &game.world;
    let eye = game.player.body.pos;
    for m in &game.ents.mobs {
        if (m.body.pos - eye).len() > (game.radius as f32 + 0.5) * 16.0 {
            continue;
        }
        m.draw(light_at(world, m.center()), &mut boxes);
    }
    if let Some(pony) = &game.player.pony {
        pony.draw(light_at(world, pony.center()), &mut boxes);
    }
    game.ents.draw_small(world, &mut boxes);
    let mut aim = Aim::Nothing;
    if !game.preview && !game.player.dead {
        aim = game.aim();
        if let Aim::Block(hit) = aim {
            let (x, y, z) = hit.pos;
            let c = v3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
            let t = 0.012;
            let col = [0.05, 0.05, 0.06, 0.75];
            for (o, sz) in [
                (v3(0.0, 0.5, 0.5), v3(1.0 + t, t, t)),
                (v3(0.0, -0.5, 0.5), v3(1.0 + t, t, t)),
                (v3(0.0, 0.5, -0.5), v3(1.0 + t, t, t)),
                (v3(0.0, -0.5, -0.5), v3(1.0 + t, t, t)),
                (v3(0.5, 0.0, 0.5), v3(t, 1.0 + t, t)),
                (v3(-0.5, 0.0, 0.5), v3(t, 1.0 + t, t)),
                (v3(0.5, 0.0, -0.5), v3(t, 1.0 + t, t)),
                (v3(-0.5, 0.0, -0.5), v3(t, 1.0 + t, t)),
                (v3(0.5, 0.5, 0.0), v3(t, t, 1.0 + t)),
                (v3(-0.5, 0.5, 0.0), v3(t, t, 1.0 + t)),
                (v3(0.5, -0.5, 0.0), v3(t, t, 1.0 + t)),
                (v3(-0.5, -0.5, 0.0), v3(t, t, 1.0 + t)),
            ] {
                boxes.push(BoxDraw { model: M4::translate(c + o).mul(&M4::scale(sz)), color: col, light: (1.0, 1.0), tile: None });
            }
            if let Some((pos, progress)) = game.player.breaking {
                if pos == hit.pos {
                    let stage = ((progress * 4.0) as u8).min(3);
                    let tile = Tile::Crack0 as u8 + stage;
                    boxes.push(BoxDraw { model: M4::translate(c).mul(&M4::scale(v3(1.006, 1.006, 1.006))), color: [1.0; 4], light: (1.0, 1.0), tile: Some(tile) });
                }
            }
        }
    }
    if game.player.third_person && !game.preview && !game.player.dead {
        body(game, &mut boxes);
    }
    clouds(game, time, &mut boxes);
    if let Some(r) = &mut game.renderer {
        r.draw_boxes(&view, &env, &boxes, false);
    }
    if !game.player.third_person && !game.preview && !game.player.dead && game.player.pony.is_none() {
        let mut hand_boxes = Vec::new();
        hand(game, &view, &mut hand_boxes);
        if let Some(r) = &mut game.renderer {
            r.draw_boxes(&view, &env, &hand_boxes, true);
        }
    }
    unsafe {
        ffi::rlEnableDepthTest();
        ffi::rlDisableDepthTest();
        ffi::rlEnableColorBlend();
    }
    aim
}
