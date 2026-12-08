//! The inventory with crafting, the chest and the furnace: one screen with
//! the player's 36 slots below and the container or the recipes above.
//! The D-pad moves the focus to the nearest slot or recipe in that
//! direction; A picks up or puts down, Y takes half or puts one, X moves an
//! item across, L1/R1 change the recipe tab, B closes.

use crate::content::{self, ItemKind, RECIPES};
use crate::game::Game;
use crate::hud::{self, rgba, Icons, ACCENT, BAD, DIM, GOLD, INK};
use crate::input::{Button, Controls};
use crate::inv::{Stack, HOTBAR, SLOTS};
use crate::math::v3;
use crate::save::BlockEntity;
use crate::text;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Player { bench: bool },
    Chest((i32, i32, i32)),
    Furnace((i32, i32, i32)),
}

/// What the focus is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Slot(usize),
    Armor(usize),
    Chest(usize),
    Furnace(usize),
    Recipe(usize),
    Palette(usize),
}

pub struct InvUi {
    pub kind: Kind,
    focus: Target,
    tab: usize,
    scroll: usize,
    hold: f32,
    /// Remembers whether there was a workbench to feed the hints.
    bench: bool,
}

const SIZE: f32 = 52.0;
const GAP: f32 = 5.0;
const GRID_W: f32 = SIZE * 9.0 + GAP * 8.0;
const PAD: f32 = 16.0;
const HEADER: f32 = 50.0;
/// The inventory panel: its header, three backpack rows, then the hotbar.
const INV_H: f32 = HEADER + SIZE * 3.0 + GAP * 2.0 + 14.0 + SIZE + PAD;
/// The recipe (or creative palette) panel beside it.
const SIDE_W: f32 = 300.0;
const LIST_W: f32 = SIDE_W - 28.0;
const ROW_H: f32 = 58.0;
const CELL: f32 = 48.0;
const CELL_GAP: f32 = 8.0;
const PAL_COLS: usize = 5;
const TOP: f32 = 16.0;
/// Kept free at the bottom for the button hints.
const HINTS: f32 = 62.0;

/// Where the panels sit, in logical units. Everything fits 960×720.
struct Rects {
    inv: (f32, f32, f32, f32),
    /// The first backpack slot.
    grid: (f32, f32),
    armor_x: f32,
    side: (f32, f32, f32, f32),
    /// The chest's or furnace's panel.
    top: (f32, f32, f32, f32),
    list_y: f32,
    rows: usize,
}

/// The icon of each recipe tab.
fn tab_icon(i: usize) -> u16 {
    match i {
        0 => content::tool_id(3, content::ToolKind::Pick),
        1 => content::b::GRASS as u16,
        2 => content::b::TORCH as u16,
        3 => content::it::BREAD,
        _ => content::it::INGOT_IRON,
    }
}

/// All creative items in order.
fn palette() -> Vec<u16> {
    let mut v: Vec<u16> = (1..content::b::COUNT as u16)
        .filter(|&id| content::item(id).is_some() && !matches!(id as u8, content::b::WHEAT | content::b::DOOR | content::b::BED | content::b::FARMLAND))
        .collect();
    v.extend((256..content::it::END).filter(|&id| content::item(id).is_some()));
    v
}

impl InvUi {
    pub fn new(kind: Kind, creative: bool) -> InvUi {
        let bench = matches!(kind, Kind::Player { bench: true });
        let focus = match kind {
            Kind::Player { .. } => {
                if creative {
                    Target::Palette(0)
                } else {
                    Target::Recipe(0)
                }
            }
            Kind::Chest(_) => Target::Chest(0),
            Kind::Furnace(_) => Target::Furnace(0),
        };
        InvUi { kind, focus, tab: 0, scroll: 0, hold: 0.0, bench }
    }

    /// The recipes on the current tab: makeable ones first.
    fn recipes(&self, game: &Game) -> Vec<usize> {
        let inv = &game.player.inv;
        let mut v: Vec<(bool, usize)> = RECIPES
            .iter()
            .enumerate()
            .filter(|(_, r)| content::item(r.out).is_some_and(|d| d.tab as usize == self.tab))
            .map(|(i, r)| (inv.craftable(r) > 0 && (!r.bench || self.bench), i))
            .collect();
        v.sort_by_key(|(ok, i)| (!*ok, *i));
        v.into_iter().map(|(_, i)| i).collect()
    }

    fn rects(&self, game: &Game, p: &Painter) -> Rects {
        let bottom = p.h - HINTS;
        let player = matches!(self.kind, Kind::Player { .. });
        let inv_w = if player { PAD + SIZE + 14.0 + GRID_W + PAD } else { PAD + GRID_W + PAD };
        let total = if player { SIDE_W + 14.0 + inv_w } else { inv_w };
        let x0 = ((p.w - total) / 2.0).max(0.0);
        let inv_x = if player { x0 + SIDE_W + 14.0 } else { x0 };
        let inv_y = bottom - INV_H;
        let armor_x = inv_x + PAD;
        let gx = if player { armor_x + SIZE + 14.0 } else { inv_x + PAD };
        let top_h = HEADER + SIZE * 3.0 + GAP * 2.0 + PAD;
        let creative = game.creative();
        let list_y = if creative { TOP + 62.0 } else { TOP + 104.0 };
        let rows = if creative {
            ((bottom - 16.0 - list_y + CELL_GAP) / (CELL + CELL_GAP)).floor()
        } else {
            ((bottom - 44.0 - list_y + 6.0) / ROW_H).floor()
        };
        Rects {
            inv: (inv_x, inv_y, inv_w, INV_H),
            grid: (gx, inv_y + HEADER),
            armor_x,
            side: (x0, TOP, SIDE_W, bottom - TOP),
            top: (inv_x, inv_y - 14.0 - top_h, inv_w, top_h),
            list_y,
            rows: (rows as usize).max(3),
        }
    }

    /// Where every target sits on screen, for drawing and moving the focus.
    fn layout(&self, game: &Game, p: &Painter) -> Vec<(Target, f32, f32, f32, f32)> {
        let r = self.rects(game, p);
        let mut out = Vec::new();
        let (gx, gy) = r.grid;
        let row_y = |row: usize| gy + row as f32 * (SIZE + GAP) + if row == 3 { 14.0 - GAP } else { 0.0 };
        for i in 0..SLOTS {
            let (col, row) = if i < HOTBAR { (i, 3) } else { ((i - HOTBAR) % 9, (i - HOTBAR) / 9) };
            out.push((Target::Slot(i), gx + col as f32 * (SIZE + GAP), row_y(row), SIZE, SIZE));
        }
        match self.kind {
            Kind::Player { .. } => {
                for i in 0..4 {
                    out.push((Target::Armor(i), r.armor_x, row_y(i), SIZE, SIZE));
                }
                let lx = r.side.0 + 14.0;
                if game.creative() {
                    let pal = palette();
                    let start = self.scroll * PAL_COLS;
                    for k in 0..(r.rows * PAL_COLS) {
                        let i = start + k;
                        if i >= pal.len() {
                            break;
                        }
                        let (c, rr) = ((k % PAL_COLS) as f32, (k / PAL_COLS) as f32);
                        out.push((Target::Palette(i), lx + c * (CELL + CELL_GAP), r.list_y + rr * (CELL + CELL_GAP), CELL, CELL));
                    }
                } else {
                    let list = self.recipes(game);
                    for (row, _) in list.iter().enumerate().skip(self.scroll).take(r.rows) {
                        out.push((Target::Recipe(row), lx, r.list_y + (row - self.scroll) as f32 * ROW_H, LIST_W, ROW_H - 6.0));
                    }
                }
            }
            Kind::Chest(_) => {
                let (tx, ty, _, _) = r.top;
                for i in 0..27 {
                    let (c, rr) = ((i % 9) as f32, (i / 9) as f32);
                    out.push((Target::Chest(i), tx + PAD + c * (SIZE + GAP), ty + HEADER + rr * (SIZE + GAP), SIZE, SIZE));
                }
            }
            Kind::Furnace(_) => {
                let (tx, ty, tw, _) = r.top;
                let (cx, y0) = (tx + tw / 2.0, ty + HEADER);
                out.push((Target::Furnace(0), cx - 170.0, y0, SIZE, SIZE));
                out.push((Target::Furnace(1), cx - 170.0, y0 + 114.0, SIZE, SIZE));
                out.push((Target::Furnace(2), cx + 80.0, y0 + 51.0, SIZE + 12.0, SIZE + 12.0));
            }
        }
        out
    }

    fn get(&self, game: &Game, t: Target) -> Stack {
        match t {
            Target::Slot(i) => game.player.inv.slots[i],
            Target::Armor(i) => game.player.inv.armor[i],
            Target::Chest(i) => match self.kind {
                Kind::Chest(pos) => match game.bents.get(&pos) {
                    Some(BlockEntity::Chest(s)) => s.get(i).copied().unwrap_or(Stack::EMPTY),
                    _ => Stack::EMPTY,
                },
                _ => Stack::EMPTY,
            },
            Target::Furnace(i) => match self.kind {
                Kind::Furnace(pos) => match game.bents.get(&pos) {
                    Some(BlockEntity::Furnace(f)) => [f.input, f.fuel, f.output][i],
                    _ => Stack::EMPTY,
                },
                _ => Stack::EMPTY,
            },
            _ => Stack::EMPTY,
        }
    }

    fn set(&self, game: &mut Game, t: Target, s: Stack) {
        let s = if s.n == 0 { Stack::EMPTY } else { s };
        match t {
            Target::Slot(i) => game.player.inv.slots[i] = s,
            Target::Armor(i) => game.player.inv.armor[i] = s,
            Target::Chest(i) => {
                if let Kind::Chest(pos) = self.kind {
                    if let Some(BlockEntity::Chest(v)) = game.bents.get_mut(&pos) {
                        if i < v.len() {
                            v[i] = s;
                        }
                    }
                    mark(game, pos);
                }
            }
            Target::Furnace(i) => {
                if let Kind::Furnace(pos) = self.kind {
                    if let Some(BlockEntity::Furnace(f)) = game.bents.get_mut(&pos) {
                        match i {
                            0 => f.input = s,
                            1 => f.fuel = s,
                            _ => f.output = s,
                        }
                    }
                    mark(game, pos);
                }
            }
            _ => {}
        }
    }

    /// Whether `s` may go into target `t`.
    fn accepts(&self, t: Target, s: &Stack) -> bool {
        match t {
            Target::Armor(slot) => matches!(content::item(s.id).map(|d| d.kind), Some(ItemKind::Armor { slot: a, .. }) if a as usize == slot),
            Target::Furnace(2) => false,
            Target::Furnace(1) => content::fuel(s.id) > 0.0,
            _ => true,
        }
    }

    /// Handles a frame of input. Returns false when the screen closes.
    pub fn update(&mut self, game: &mut Game, c: &Controls, p: &Painter, dt: f32) -> bool {
        if c.pressed(Button::B) {
            self.close(game);
            return false;
        }
        if let Kind::Chest(pos) | Kind::Furnace(pos) = self.kind {
            if !game.bents.contains_key(&pos) {
                self.close(game);
                return false;
            }
        }
        let layout = self.layout(game, p);
        let rows = self.rects(game, p).rows;
        // Tabs.
        if matches!(self.kind, Kind::Player { .. }) && !game.creative() {
            let n = text::TABS.len();
            if c.pressed(Button::L1) {
                self.tab = (self.tab + n - 1) % n;
                self.scroll = 0;
                if matches!(self.focus, Target::Recipe(_)) {
                    self.focus = Target::Recipe(0);
                }
            }
            if c.pressed(Button::R1) {
                self.tab = (self.tab + 1) % n;
                self.scroll = 0;
                if matches!(self.focus, Target::Recipe(_)) {
                    self.focus = Target::Recipe(0);
                }
            }
        }
        // Moving within lists scrolls; otherwise the focus goes to the nearest target.
        for (b, d) in [(Button::Up, (0.0, -1.0)), (Button::Down, (0.0, 1.0)), (Button::Left, (-1.0, 0.0)), (Button::Right, (1.0, 0.0))] {
            if !c.nav(b) {
                continue;
            }
            match self.focus {
                Target::Recipe(i) if d.1 != 0.0 => {
                    let n = self.recipes(game).len();
                    let ni = if d.1 < 0.0 { i.saturating_sub(1) } else { (i + 1).min(n.saturating_sub(1)) };
                    self.focus = Target::Recipe(ni);
                    if ni < self.scroll {
                        self.scroll = ni;
                    }
                    if ni >= self.scroll + rows {
                        self.scroll = ni + 1 - rows;
                    }
                    continue;
                }
                Target::Palette(i) if d.1 != 0.0 => {
                    let n = palette().len();
                    let ni = if d.1 < 0.0 { i.checked_sub(PAL_COLS) } else { Some(i + PAL_COLS).filter(|&j| j < n) };
                    if let Some(ni) = ni {
                        self.focus = Target::Palette(ni);
                        let row = ni / PAL_COLS;
                        if row < self.scroll {
                            self.scroll = row;
                        }
                        if row >= self.scroll + rows {
                            self.scroll = row + 1 - rows;
                        }
                        continue;
                    }
                    if d.1 < 0.0 {
                        continue;
                    }
                }
                _ => {}
            }
            let Some(&(_, x, y, w, h)) = layout.iter().find(|e| e.0 == self.focus) else {
                self.focus = layout[0].0;
                continue;
            };
            let (cx, cy) = (x + w / 2.0, y + h / 2.0);
            let mut best: Option<(f32, Target)> = None;
            for &(t, tx, ty, tw, th) in &layout {
                if t == self.focus {
                    continue;
                }
                let (ex, ey) = (tx + tw / 2.0 - cx, ty + th / 2.0 - cy);
                let along = ex * d.0 + ey * d.1;
                if along <= 4.0 {
                    continue;
                }
                let across = (ex * d.1 - ey * d.0).abs();
                let score = along + across * 2.5;
                if best.is_none_or(|b2| score < b2.0) {
                    best = Some((score, t));
                }
            }
            if let Some((_, t)) = best {
                self.focus = t;
            }
        }
        // Actions.
        match self.focus {
            Target::Recipe(i) => {
                let list = self.recipes(game);
                if let Some(&ri) = list.get(i) {
                    let r = &RECIPES[ri];
                    if c.down(Button::A) {
                        self.hold += dt;
                    } else {
                        self.hold = 0.0;
                    }
                    let repeat = self.hold > 0.45 && ((self.hold - 0.45) / 0.15).floor() != ((self.hold - dt - 0.45) / 0.15).floor();
                    let times = if c.pressed(Button::X) {
                        game.player.inv.craftable(r).min(64)
                    } else if c.pressed(Button::A) || repeat {
                        1
                    } else {
                        0
                    };
                    for _ in 0..times {
                        if r.bench && !self.bench {
                            break;
                        }
                        match game.player.inv.craft(r) {
                            Some(left) => {
                                let at = game.player.body.pos + v3(0.0, 1.2, 0.0);
                                game.ents.drop_item(left, at, v3(0.0, 1.0, 0.0));
                                game.crafted(r.out);
                            }
                            None => break,
                        }
                    }
                }
            }
            Target::Palette(i) => {
                let pal = palette();
                if let Some(&id) = pal.get(i) {
                    let max = content::item(id).map_or(64, |d| d.stack);
                    if c.pressed(Button::A) {
                        game.player.cursor = Stack::of(id, max);
                    } else if c.pressed(Button::Y) {
                        game.player.cursor = Stack::of(id, 1);
                    } else if c.pressed(Button::X) {
                        let s = game.player.sel;
                        game.player.inv.slots[s] = Stack::of(id, max);
                    }
                }
            }
            t => {
                if c.pressed(Button::A) {
                    self.click(game, t, false);
                } else if c.pressed(Button::Y) {
                    self.click(game, t, true);
                } else if c.pressed(Button::X) {
                    self.quick_move(game, t);
                }
            }
        }
        true
    }

    fn click(&mut self, game: &mut Game, t: Target, half: bool) {
        let mut held = game.player.cursor;
        self.click_held(game, t, half, &mut held);
        game.player.cursor = held;
    }

    fn click_held(&mut self, game: &mut Game, t: Target, half: bool, held: &mut Stack) {
        let mut s = self.get(game, t);
        if t == Target::Furnace(2) {
            // Output: take only.
            if !s.is_empty() && (held.is_empty() || (held.joins(&s) && held.n as u16 + s.n as u16 <= s.max() as u16)) {
                if held.is_empty() {
                    *held = s;
                } else {
                    held.n += s.n;
                }
                game.got(s);
                self.set(game, t, Stack::EMPTY);
            }
            return;
        }
        if held.is_empty() {
            if s.is_empty() {
                return;
            }
            let take = if half { s.n.div_ceil(2) } else { s.n };
            *held = Stack { n: take, ..s };
            s.n -= take;
            self.set(game, t, s);
            return;
        }
        if !self.accepts(t, held) {
            return;
        }
        if s.is_empty() {
            let put = if half { 1 } else { held.n };
            let put = put.min(if matches!(t, Target::Armor(_)) { 1 } else { put });
            self.set(game, t, Stack { n: put, ..*held });
            held.n -= put;
            if held.n == 0 {
                *held = Stack::EMPTY;
            }
        } else if s.joins(held) {
            let room = s.max() - s.n;
            let put = if half { 1.min(room) } else { room.min(held.n) };
            s.n += put;
            held.n -= put;
            if held.n == 0 {
                *held = Stack::EMPTY;
            }
            self.set(game, t, s);
        } else if !half {
            let h = *held;
            *held = s;
            self.set(game, t, h);
        }
    }

    /// Moves a whole stack across: hotbar ↔ backpack, inventory ↔ container, armor on and off.
    fn quick_move(&mut self, game: &mut Game, t: Target) {
        let s = self.get(game, t);
        if s.is_empty() {
            return;
        }
        let into_inventory = |game: &mut Game, s: Stack| game.player.inv.add(s);
        match (t, self.kind) {
            (Target::Slot(i), Kind::Chest(_)) => {
                let mut left = s;
                for k in 0..27 {
                    let tk = Target::Chest(k);
                    let mut c2 = self.get(game, tk);
                    if c2.joins(&left) {
                        let put = (c2.max() - c2.n).min(left.n);
                        c2.n += put;
                        left.n -= put;
                        self.set(game, tk, c2);
                    }
                }
                for k in 0..27 {
                    if left.n == 0 {
                        break;
                    }
                    let tk = Target::Chest(k);
                    if self.get(game, tk).is_empty() {
                        self.set(game, tk, left);
                        left.n = 0;
                    }
                }
                game.player.inv.slots[i] = if left.n == 0 { Stack::EMPTY } else { left };
            }
            (Target::Slot(i), Kind::Furnace(_)) => {
                let tk = if content::smelt(s.id).is_some() {
                    Target::Furnace(0)
                } else if content::fuel(s.id) > 0.0 {
                    Target::Furnace(1)
                } else {
                    return;
                };
                let mut f = self.get(game, tk);
                if f.is_empty() {
                    self.set(game, tk, s);
                    game.player.inv.slots[i] = Stack::EMPTY;
                } else if f.joins(&s) {
                    let put = (f.max() - f.n).min(s.n);
                    f.n += put;
                    self.set(game, tk, f);
                    let mut rest = s;
                    rest.n -= put;
                    game.player.inv.slots[i] = if rest.n == 0 { Stack::EMPTY } else { rest };
                }
            }
            (Target::Slot(i), Kind::Player { .. }) => {
                // Armor goes on; otherwise hotbar ↔ backpack.
                if let Some(ItemKind::Armor { slot, .. }) = content::item(s.id).map(|d| d.kind) {
                    if game.player.inv.armor[slot as usize].is_empty() {
                        game.player.inv.armor[slot as usize] = s;
                        game.player.inv.slots[i] = Stack::EMPTY;
                        return;
                    }
                }
                let range = if i < HOTBAR { HOTBAR..SLOTS } else { 0..HOTBAR };
                let mut left = s;
                for k in range.clone() {
                    let o = &mut game.player.inv.slots[k];
                    if o.joins(&left) {
                        let put = (o.max() - o.n).min(left.n);
                        o.n += put;
                        left.n -= put;
                    }
                }
                for k in range {
                    if left.n == 0 {
                        break;
                    }
                    if game.player.inv.slots[k].is_empty() {
                        game.player.inv.slots[k] = left;
                        left.n = 0;
                    }
                }
                game.player.inv.slots[i] = if left.n == 0 { Stack::EMPTY } else { left };
            }
            (Target::Armor(_) | Target::Chest(_) | Target::Furnace(_), _) => {
                let left = into_inventory(game, s);
                if t == Target::Furnace(2) {
                    game.got(Stack { n: s.n - left.n, ..s });
                }
                self.set(game, t, left);
            }
            _ => {}
        }
    }

    pub fn close(&mut self, game: &mut Game) {
        let held = std::mem::replace(&mut game.player.cursor, Stack::EMPTY);
        if !held.is_empty() {
            let left = game.player.inv.add(held);
            let at = game.player.eye();
            let dir = game.player.forward();
            game.ents.drop_item(left, at, dir * 3.0);
        }
    }

    pub fn draw(&self, p: &mut Painter, icons: &Icons, game: &Game, ctl: &Controls) {
        p.rect(0.0, 0.0, p.w, p.h, 0.0, rgba(0x0A0910, 160));
        let r = self.rects(game, p);
        let layout = self.layout(game, p);
        let list = self.recipes(game);
        let pal = if game.creative() { palette() } else { Vec::new() };
        let (ix, iy, iw, ih) = r.inv;
        hud::panel(p, ix, iy, iw, ih);
        p.text_mid(text::INVENTORY.get(), ix + PAD, iy + 26.0, 22.0, Weight::Bold, INK);
        match self.kind {
            Kind::Player { .. } => {
                let (sx, sy, sw, sh) = r.side;
                hud::panel(p, sx, sy, sw, sh);
                let lx = sx + 14.0;
                if game.creative() {
                    p.text_mid(text::PALETTE.get(), lx, sy + 30.0, 22.0, Weight::Bold, INK);
                } else {
                    let tab_w = (LIST_W - 4.0 * 4.0) / 5.0;
                    for i in 0..text::TABS.len() {
                        let x = lx + i as f32 * (tab_w + 4.0);
                        let on = i == self.tab;
                        p.rect(x, sy + 14.0, tab_w, 42.0, 10.0, if on { hud::SLOT_HI } else { hud::SLOT });
                        if on {
                            p.outline(x - 1.0, sy + 13.0, tab_w + 2.0, 44.0, 11.0, 2.0, INK);
                        }
                        icons.draw(p, tab_icon(i), x + (tab_w - 30.0) / 2.0, sy + 20.0, 30.0, if on { 1.0 } else { 0.5 });
                    }
                    let name = p.fit(text::TABS[self.tab].get(), LIST_W - 60.0, 20.0, Weight::Bold);
                    p.text_mid(&name, lx, sy + 80.0, 20.0, Weight::Bold, INK);
                    let ay = sy + 80.0;
                    if self.scroll > 0 {
                        let ax = lx + LIST_W - 34.0;
                        p.triangle((ax, ay - 6.0), (ax - 7.0, ay + 5.0), (ax + 7.0, ay + 5.0), DIM);
                    }
                    if self.scroll + r.rows < list.len() {
                        let ax = lx + LIST_W - 10.0;
                        p.triangle((ax - 7.0, ay - 5.0), (ax, ay + 6.0), (ax + 7.0, ay - 5.0), DIM);
                    }
                    let note = if self.bench { text::NEAR_BENCH.get() } else { text::NO_BENCH.get() };
                    let note = p.fit(note, LIST_W, 17.0, Weight::Regular);
                    p.text_mid(&note, lx, sy + sh - 24.0, 17.0, Weight::Regular, if self.bench { ACCENT } else { DIM });
                }
            }
            Kind::Chest(_) | Kind::Furnace(_) => {
                let (tx, ty, tw, th) = r.top;
                hud::panel(p, tx, ty, tw, th);
                let title = if matches!(self.kind, Kind::Chest(_)) { text::CHEST } else { text::FURNACE };
                p.text_mid(title.get(), tx + PAD, ty + 26.0, 22.0, Weight::Bold, INK);
            }
        }
        // The slot in the hand.
        if let Some(&(_, x, y, w, _)) = layout.iter().find(|e| e.0 == Target::Slot(game.player.sel)) {
            p.rect(x + 12.0, y + w + 4.0, w - 24.0, 4.0, 2.0, ACCENT);
        }
        for &(t, x, y, w, h) in &layout {
            let focused = t == self.focus;
            match t {
                Target::Recipe(row) => {
                    let Some(&ri) = list.get(row) else { continue };
                    let rc = &RECIPES[ri];
                    let ok = game.player.inv.craftable(rc) > 0 && (!rc.bench || self.bench);
                    p.rect(x, y, w, h, 8.0, if focused { hud::SLOT_HI } else { hud::SLOT });
                    if focused {
                        p.outline(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 9.0, 3.0, INK);
                    }
                    p.opacity = if ok { 1.0 } else { 0.5 };
                    icons.draw(p, rc.out, x + 6.0, y + 6.0, 40.0, 1.0);
                    let name = if rc.count > 1 {
                        format!("{} ×{}", content::item_name(rc.out), rc.count)
                    } else {
                        content::item_name(rc.out).to_string()
                    };
                    let name = p.fit(&name, w - 64.0, 19.0, Weight::Bold);
                    p.text_mid(&name, x + 54.0, y + 16.0, 19.0, Weight::Bold, INK);
                    let mut cx = x + 54.0;
                    for (id, n) in rc.ins {
                        let have = game.player.inv.count(*id);
                        icons.draw(p, content::ingredient_icon(*id), cx, y + 27.0, 20.0, 1.0);
                        cx += 22.0;
                        let c = if have >= *n as u32 { DIM } else { BAD };
                        cx += p.text_mid(&n.to_string(), cx, y + 37.0, 18.0, Weight::Bold, c) + 12.0;
                    }
                    p.opacity = 1.0;
                }
                Target::Palette(i) => {
                    let Some(&id) = pal.get(i) else { continue };
                    hud::slot(p, icons, &Stack::of(id, 1), x, y, w, focused);
                }
                _ => {
                    let s = self.get(game, t);
                    hud::slot(p, icons, &s, x, y, w, focused);
                    if let Target::Armor(i) = t {
                        if s.is_empty() {
                            icons.draw(p, content::armor_id(0, i as u16), x + 10.0, y + 10.0, w - 20.0, 0.18);
                        }
                    }
                }
            }
        }
        // The furnace's flame, progress arrow and labels.
        if let Kind::Furnace(pos) = self.kind {
            if let Some(BlockEntity::Furnace(f)) = game.bents.get(&pos) {
                let (tx, ty, tw, _) = r.top;
                let (cx, y0) = (tx + tw / 2.0, ty + HEADER);
                let burn = if f.burn_max > 0.0 { (f.burn / f.burn_max).clamp(0.0, 1.0) } else { 0.0 };
                let fx = cx - 170.0 + (SIZE - 30.0) / 2.0;
                p.rect(fx, y0 + 63.0, 30.0, 40.0, 6.0, hud::SLOT);
                p.rect(fx, y0 + 63.0 + 40.0 * (1.0 - burn), 30.0, 40.0 * burn, 6.0, rgba(0xF08A2A, 255));
                let k = (f.progress / content::SMELT_SECONDS).clamp(0.0, 1.0);
                p.rect(cx - 96.0, y0 + 77.0, 152.0, 12.0, 6.0, hud::SLOT);
                p.rect(cx - 96.0, y0 + 77.0, 152.0 * k, 12.0, 6.0, INK);
                let tip = if k > 0.0 { INK } else { hud::SLOT };
                p.triangle((cx + 58.0, y0 + 71.0), (cx + 58.0, y0 + 95.0), (cx + 72.0, y0 + 83.0), tip);
                let lx = cx - 170.0 + SIZE + 12.0;
                p.text_mid(text::INPUT.get(), lx, y0 + 26.0, 18.0, Weight::Regular, DIM);
                p.text_mid(text::FUEL.get(), lx, y0 + 140.0, 18.0, Weight::Regular, DIM);
                p.text_center(text::OUTPUT.get(), cx + 80.0 + (SIZE + 12.0) / 2.0, y0 + 134.0, 18.0, Weight::Regular, DIM);
            }
        }
        // What the focus is on.
        let info_id = match self.focus {
            Target::Recipe(i) => list.get(i).map(|&ri| RECIPES[ri].out),
            Target::Palette(i) => pal.get(i).copied(),
            t => Some(self.get(game, t).id).filter(|&id| id != 0),
        };
        if let Some(id) = info_id {
            if matches!(self.kind, Kind::Player { .. }) {
                self.details(p, game, id, ix, iw, iy - 12.0);
            } else {
                let name = p.fit(content::item_name(id), iw / 2.0, 18.0, Weight::Regular);
                p.text_right(&name, ix + iw - PAD, iy + 26.0, 18.0, Weight::Regular, GOLD);
            }
        }
        // The stack on the cursor follows the focus.
        if !game.player.cursor.is_empty() {
            if let Some(&(_, x, y, w, _)) = layout.iter().find(|e| e.0 == self.focus) {
                hud::stack(p, icons, &game.player.cursor, x + w * 0.45, y - 22.0, 52.0);
            }
        }
        let a = ctl.label(Button::A);
        let y = ctl.label(Button::Y);
        let x = ctl.label(Button::X);
        let b = ctl.label(Button::B);
        match self.focus {
            Target::Recipe(_) => hud::hints(
                p,
                &[(a, text::CRAFT_ONE.get()), (x, text::CRAFT_MAX.get()), ("L1 R1", text::SWITCH_TAB.get()), (b, text::CLOSE.get())],
            ),
            _ => hud::hints(p, &[(a, text::MOVE_ITEM.get()), (y, text::HALF.get()), (x, text::QUICK_MOVE.get()), (b, text::CLOSE.get())]),
        }
    }

    /// The focused item's name and numbers, in a panel above the inventory.
    fn details(&self, p: &mut Painter, game: &Game, id: u16, x: f32, w: f32, bottom: f32) {
        let Some(d) = content::item(id) else { return };
        let mut lines: Vec<String> = Vec::new();
        match d.kind {
            ItemKind::Tool { durability, speed, damage, kind, .. } => {
                lines.push(text::fill(text::DURABILITY.get(), &[&durability]));
                if kind == content::ToolKind::Sword {
                    lines.push(text::fill(text::DAMAGE.get(), &[&damage]));
                } else {
                    lines.push(text::fill(text::SPEED.get(), &[&speed]));
                }
            }
            ItemKind::Food(f) => lines.push(text::fill(text::RESTORES.get(), &[&f])),
            ItemKind::Armor { points, durability, .. } => {
                lines.push(text::fill(text::ARMOR_PTS.get(), &[&points]));
                lines.push(text::fill(text::DURABILITY.get(), &[&durability]));
            }
            _ => {}
        }
        if let Target::Recipe(i) = self.focus {
            if let Some(&ri) = self.recipes(game).get(i) {
                let rc = &RECIPES[ri];
                if rc.bench && !self.bench {
                    lines.push(text::NEED_BENCH.get().to_string());
                }
                let have: Vec<String> =
                    rc.ins.iter().map(|(id, _)| format!("{} {}", content::ingredient_name(*id), game.player.inv.count(*id))).collect();
                let sep = if text::english() { ", " } else { "，" };
                lines.push(text::fill(text::HAVE.get(), &[&have.join(sep)]));
            }
        }
        let h = 54.0 + lines.len() as f32 * 24.0;
        let y = bottom - h;
        if y < TOP {
            return;
        }
        hud::panel(p, x, y, w, h);
        let name = p.fit(d.name.get(), w - PAD * 2.0, 21.0, Weight::Bold);
        p.text_mid(&name, x + PAD, y + 26.0, 21.0, Weight::Bold, GOLD);
        for (i, l) in lines.iter().enumerate() {
            let l = p.fit(l, w - PAD * 2.0, 19.0, Weight::Regular);
            p.text_mid(&l, x + PAD, y + 54.0 + i as f32 * 24.0, 19.0, Weight::Regular, INK);
        }
    }
}

fn mark(game: &mut Game, pos: (i32, i32, i32)) {
    let k = (pos.0.div_euclid(16), pos.2.div_euclid(16));
    if let Some(s) = game.world.cols.get_mut(&k) {
        s.dirty = true;
    }
}
