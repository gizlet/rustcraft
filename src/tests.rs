//! Replays of real play without a window: the game loop with scripted
//! buttons, checked against what should happen.

use crate::content::{self, b, it, RECIPES};
use crate::game::{Game, DAY};
use crate::input::{Button, Controls, BUTTONS};
use crate::inv::Stack;
use crate::math::v3;
use crate::mobs::{Kind, Shot};
use crate::save::{self, BlockEntity, Mode, WorldInfo};
use crate::settings::Settings;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rustcraft-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn world(name: &str, mode: Mode) -> Game {
    let seed = 20261209;
    let info = WorldInfo {
        dir: temp_dir(name),
        name: name.into(),
        seed,
        gen: 1,
        mode,
        difficulty: 1,
        time: DAY * 0.25,
        spawn: crate::game::spawn_point(seed),
        played: 0.0,
        look: 0,
        saved_at: 0,
    };
    info.write().unwrap();
    let mut g = Game::new(info, false, 2, 2, false);
    load(&mut g);
    g
}

/// Streams until the columns around the player are lit and meshed.
fn load(g: &mut Game) {
    let start = std::time::Instant::now();
    loop {
        g.stream();
        let (d, a) = g.progress(2);
        if d >= a {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "loading took too long ({d}/{a})");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

struct Pad {
    c: Controls,
}

impl Pad {
    fn new() -> Pad {
        Pad { c: Controls::new() }
    }
    fn hold(&mut self, buttons: &[Button], left: (f32, f32)) {
        let mut b = [false; BUTTONS];
        for x in buttons {
            b[*x as usize] = true;
        }
        self.c.inject(b, left, (0.0, 0.0), 1.0 / 60.0);
    }
}

fn run(g: &mut Game, pad: &mut Pad, buttons: &[Button], frames: usize) {
    let s = Settings::default();
    for _ in 0..frames {
        pad.hold(buttons, (0.0, 0.0));
        g.stream();
        g.frame(Some(&pad.c), &s, 1.0 / 60.0);
    }
}

fn settle(g: &mut Game, pad: &mut Pad) {
    run(g, pad, &[], 240);
    assert!(g.player.body.on_ground, "the player never landed (y {})", g.player.body.pos.y);
}

#[test]
fn the_player_lands_and_walks() {
    let mut g = world("walk", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let start = g.player.body.pos;
    let s = Settings::default();
    for _ in 0..120 {
        pad.c.inject([false; BUTTONS], (0.0, -1.0), (0.0, 0.0), 1.0 / 60.0);
        g.stream();
        g.frame(Some(&pad.c), &s, 1.0 / 60.0);
        // Jump over anything in the way.
        if g.player.body.bumped {
            let mut b2 = [false; BUTTONS];
            b2[Button::A as usize] = true;
            pad.c.inject(b2, (0.0, -1.0), (0.0, 0.0), 1.0 / 60.0);
            g.frame(Some(&pad.c), &s, 1.0 / 60.0);
        }
    }
    let moved = (g.player.body.pos - start).len();
    assert!(moved > 2.0, "walked only {moved}");
    assert!(!g.player.body.stuck(&g.world));
}

#[test]
fn target_names_follow_the_closest_aimable_block_or_creature() {
    let mut g = world("target-names", Mode::Survival);
    g.player.body.pos.y = 120.0;
    g.player.pitch = 0.0;
    let eye = g.player.eye();
    let (x, y, z) = eye.floor_i();
    g.world.set(x, y, z - 6, b::STONE, 0);
    assert_eq!(g.aim().name(&g), None); // Beyond survival reach.
    g.world.set(x, y, z - 3, b::ORE_COAL, 0);
    assert_eq!(g.aim().name(&g), Some(content::block(b::ORE_COAL).name));
    g.ents.spawn(Kind::Puffbird, eye + v3(0.0, -0.2, -1.5), &mut g.rng);
    assert_eq!(g.aim().name(&g), Some(Kind::Puffbird.def().name));
    g.player.pitch = 1.5;
    assert_eq!(g.aim().name(&g), None);
}

#[test]
fn select_taps_open_the_journal_and_holds_inspect_until_release() {
    use crate::play::Open;
    let mut g = world("inspect", Mode::Survival);
    let mut pad = Pad::new();
    let s = Settings { target_names: false, ..Settings::default() };
    let mut step = |game: &mut Game, buttons: &[Button]| {
        pad.hold(buttons, (0.0, 0.0));
        game.frame(Some(&pad.c), &s, 1.0 / 60.0)
    };
    assert_eq!(step(&mut g, &[Button::Select]), None);
    assert!(!g.inspecting());
    assert_eq!(step(&mut g, &[]), Some(Open::Journal));
    for _ in 0..30 {
        assert_eq!(step(&mut g, &[Button::Select]), None);
    }
    assert!(g.inspecting());
    assert_eq!(step(&mut g, &[]), None);
    assert!(!g.inspecting());
    // Switching screens cancels a pending short press.
    step(&mut g, &[Button::Select]);
    assert_eq!(step(&mut g, &[Button::Select, Button::Start]), Some(Open::Pause));
    assert_eq!(step(&mut g, &[]), None);
}

#[test]
fn block_tips_cover_the_catalog_and_follow_live_state() {
    use crate::text::{block_use, AIM_CLOSER};
    for id in 1..b::COUNT as u8 {
        let tip = block_use(id, 0);
        assert_ne!(tip, AIM_CLOSER, "missing tip for block {id}");
        assert!(!tip.zh.is_empty() && !tip.en.is_empty());
    }
    assert_ne!(block_use(b::FARMLAND, 0), block_use(b::FARMLAND, 1));
    assert_ne!(block_use(b::WHEAT, 2), block_use(b::WHEAT, 3));
    assert_ne!(block_use(b::DOOR, 8), block_use(b::DOOR, 12));
}

#[test]
fn digging_the_ground_drops_it_into_the_inventory() {
    let mut g = world("dig", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.pitch = -1.5;
    let (x, y, z) = g.player.body.pos.floor_i();
    let below = g.world.get(x, y - 1, z);
    assert!(content::block(below).solid, "standing on {below}");
    run(&mut g, &mut pad, &[Button::R2], 150);
    assert_ne!(g.world.get(x, y - 1, z), below, "the block was not broken");
    run(&mut g, &mut pad, &[], 90);
    let expected = match content::block(below).drop {
        content::SELF => below as u16,
        other => other,
    };
    assert!(g.player.inv.count_id(expected) >= 1, "nothing picked up; inventory {:?}", &g.player.inv.slots[..3]);
}

#[test]
fn logs_become_a_workbench_and_a_wooden_pickaxe() {
    let mut g = world("craft", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.inv.add(Stack::of(b::LOG_OAK as u16, 3));
    g.got(Stack::of(b::LOG_OAK as u16, 3));
    let by_out = |id: u16| RECIPES.iter().find(|r| r.out == id).unwrap();
    for _ in 0..3 {
        g.player.inv.craft(by_out(b::PLANKS_OAK as u16)).unwrap();
    }
    g.player.inv.craft(by_out(b::WORKBENCH as u16)).unwrap();
    g.crafted(b::WORKBENCH as u16);
    g.player.inv.craft(by_out(it::STICK)).unwrap();
    let pick = content::tool_id(0, content::ToolKind::Pick);
    g.player.inv.craft(by_out(pick)).unwrap();
    g.crafted(pick);
    assert_eq!(g.player.inv.count_id(pick), 1);
    assert!(g.player.milestones & 0b111 == 0b111, "milestones {:b}", g.player.milestones);
    // Place the workbench where the player looks.
    let slot = g.player.inv.slots.iter().position(|s| s.id == b::WORKBENCH as u16).unwrap();
    g.player.inv.slots.swap(0, slot);
    g.player.sel = 0;
    g.player.pitch = -1.0;
    run(&mut g, &mut pad, &[Button::L2], 2);
    assert_eq!(g.player.inv.count_id(b::WORKBENCH as u16), 0, "the workbench was not placed");
}

#[test]
fn edits_and_the_inventory_survive_saving_and_loading() {
    let mut g = world("save", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let (x, y, z) = g.player.body.pos.floor_i();
    let spot = (x + 3, y + 2, z + 1);
    g.set_block(spot.0, spot.1, spot.2, b::GOLD_BLOCK, 0);
    g.set_block(x + 4, y, z, b::CHEST, 0);
    if let Some(BlockEntity::Chest(slots)) = g.bents.get_mut(&(x + 4, y, z)) {
        slots[5] = Stack::of(it::CRYSTAL, 7);
    }
    g.player.inv.slots[2] = Stack::of(it::BREAD, 5);
    g.player.milestones = 0b1011;
    let dir = g.info.dir.clone();
    g.mark_all_things();
    g.save(true).unwrap();
    drop(g);
    let text = std::fs::read_to_string(dir.join("world.txt")).unwrap();
    let info = WorldInfo::parse(dir.clone(), &text).unwrap();
    let mut g = Game::new(info, false, 2, 2, false);
    load(&mut g);
    assert_eq!(g.world.get(spot.0, spot.1, spot.2), b::GOLD_BLOCK);
    assert_eq!(g.player.inv.slots[2], Stack::of(it::BREAD, 5));
    assert_eq!(g.player.milestones, 0b1011);
    match g.bents.get(&(x + 4, y, z)) {
        Some(BlockEntity::Chest(slots)) => assert_eq!(slots[5], Stack::of(it::CRYSTAL, 7)),
        other => panic!("chest lost: {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_furnace_smelts_iron_with_coal() {
    let mut g = world("furnace", Mode::Survival);
    let (x, y, z) = g.player.body.pos.floor_i();
    let at = (x + 2, y + 1, z);
    g.set_block(at.0, at.1, at.2, b::FURNACE, 0);
    if let Some(BlockEntity::Furnace(f)) = g.bents.get_mut(&at) {
        f.input = Stack::of(b::ORE_IRON as u16, 2);
        f.fuel = Stack::of(it::COAL, 1);
    }
    for _ in 0..(20 * 60) {
        g.tick(1.0 / 60.0);
    }
    match g.bents.get(&at) {
        Some(BlockEntity::Furnace(f)) => {
            assert_eq!(f.output, Stack::of(it::INGOT_IRON, 2));
            assert!(f.fuel.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn water_flows_out_and_down() {
    let mut g = world("water", Mode::Creative);
    let (x, _, z) = g.player.body.pos.floor_i();
    // A stone floor high in the air with water on it.
    let y = 100;
    for dz in -8..=8 {
        for dx in -8..=8 {
            g.set_block(x + dx, y, z + dz, b::STONE, 0);
        }
    }
    g.set_block(x, y + 1, z, b::WATER, 0);
    for _ in 0..(10 * 60) {
        g.tick(1.0 / 60.0);
    }
    assert_eq!(g.world.get(x + 3, y + 1, z), b::WATER, "water did not spread");
    assert_eq!(g.world.state(x + 3, y + 1, z) & 7, 3);
    assert_ne!(g.world.get(x + 8, y + 1, z), b::WATER, "water spread too far");
    // Off the edge it falls.
    assert_eq!(g.world.get(x + 7, y + 1, z), b::AIR);
}

#[test]
fn a_mossling_attacks_at_night() {
    let mut g = world("night", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.info.time = DAY * 0.8;
    let p = g.player.body.pos;
    let m = g.ents.spawn(Kind::Mossling, p + v3(1.2, 0.0, 0.0), &mut g.rng);
    m.attack_cd = 0.0;
    let before = g.player.health;
    run(&mut g, &mut pad, &[], 120);
    assert!(g.player.health < before, "no damage taken (health {})", g.player.health);
}

#[test]
fn dying_drops_everything_and_respawn_restores_health() {
    let mut g = world("death", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.inv.slots[0] = Stack::of(b::DIRT as u16, 10);
    g.player.hurt_cd = 0.0;
    g.hurt(30.0, None);
    assert!(g.player.dead);
    assert!(g.player.inv.slots.iter().all(|s| s.is_empty()));
    assert!(g.ents.items.iter().any(|i| i.stack.id == b::DIRT as u16));
    g.respawn();
    assert!(!g.player.dead);
    assert_eq!(g.player.health, 20.0);
}

#[test]
fn the_save_file_is_written_atomically() {
    let d = temp_dir("atomic");
    let p = d.join("x.txt");
    save::write_atomic(&p, b"one").unwrap();
    save::write_atomic(&p, b"two").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"two");
    assert!(!d.join("x.tmp").exists());
    let _ = std::fs::remove_dir_all(d);
}

/// Moves a dropped stack to the player and plays until it is picked up.
fn pick_up(g: &mut Game, pad: &mut Pad, id: u16) {
    let at = g.player.body.pos;
    for i in g.ents.items.iter_mut().filter(|i| i.stack.id == id) {
        i.body.pos = at;
    }
    run(g, pad, &[], 120);
    assert!(!g.ents.items.iter().any(|i| i.stack.id == id), "the stack was not picked up");
}

fn reopen(g: Game) -> Game {
    let dir = g.info.dir.clone();
    drop(g);
    let text = std::fs::read_to_string(dir.join("world.txt")).unwrap();
    let mut g = Game::new(WorldInfo::parse(dir, &text).unwrap(), false, 2, 2, false);
    load(&mut g);
    g
}

/// Flat, elevated meadow with room to cross a column boundary.
fn meadow(name: &str) -> (Game, Pad) {
    let mut g = world(name, Mode::Survival);
    g.ents.mobs.clear();
    let (x, _, z) = g.info.spawn;
    let z = (z + 8).div_euclid(16) * 16 + 5;
    for xx in x - 4..=x + 4 {
        for zz in z - 24..=z + 3 {
            assert!(g.world.set(xx, 114, zz, b::GRASS, 0));
        }
    }
    g.player.body.pos = v3(x as f32 + 0.5, 115.0, z as f32 + 0.5);
    g.player.body.fall_from = 115.0;
    g.player.pitch = -0.32;
    let mut pad = Pad::new();
    run(&mut g, &mut pad, &[], 2);
    (g, pad)
}

#[test]
fn meadow_animals_keep_their_kinds_without_wheat_or_drops() {
    let (mut g, mut pad) = meadow("meadow");
    let at = g.player.body.pos;
    g.player.inv.slots[0] = Stack::of(it::WHEAT, 3);
    for (i, kind) in [Kind::Cat, Kind::Dog, Kind::Pony].into_iter().enumerate() {
        assert_eq!(Kind::from(6 + i as u8), Some(kind));
        let index = g.ents.mobs.len();
        let m = g.ents.spawn(kind, at + v3(0.0, 0.0, -3.0), &mut g.rng);
        m.think = 5.0;
        assert!(m.drops(&mut g.rng).is_empty());
        run(&mut g, &mut pad, &[], 20);
        assert_eq!(g.ents.mobs[index].body.pos.z, at.z - 3.0);
        if kind != Kind::Pony {
            g.player.pitch = -0.4;
            run(&mut g, &mut pad, &[Button::L2], 1);
            assert_eq!(g.ents.mobs[index].love, 0.0);
            assert_eq!(g.player.held().n, 3);
        }
        g.ents.mobs[index].body.pos.x += 2.0;
    }
    g.mark_all_things();
    g.save(true).unwrap();
    let g = reopen(g);
    for kind in [Kind::Cat, Kind::Dog, Kind::Pony] {
        assert!(g.ents.mobs.iter().any(|m| m.kind == kind && m.body.pos.y > 110.0));
    }
}

#[test]
fn ride_jump_save_across_columns_and_dismount_once() {
    let (mut g, mut pad) = meadow("ride");
    let at = g.player.body.pos;
    let pos = at + v3(0.0, 0.0, -2.0);
    g.ents.spawn(Kind::Pony, pos, &mut g.rng).health = 13.0;
    g.mark_all_things();
    g.save(true).unwrap();
    run(&mut g, &mut pad, &[Button::L2], 1);
    assert!(g.player.pony.is_some());
    let pony = g.player.pony.as_ref().unwrap();
    assert!(!g.ents.mobs.iter().any(|m| m.id == pony.id));
    assert!(g.player.eye().y > pos.y + 2.0);
    run(&mut g, &mut pad, &[Button::Up, Button::A], 15);
    assert!(g.player.body.pos.y > pos.y + 1.0);
    run(&mut g, &mut pad, &[Button::Up], 120);
    let dest = g.player.body.pos;
    assert!(pos.z - dest.z > 14.0);
    assert_ne!((pos.z.floor() as i32).div_euclid(16), (dest.z.floor() as i32).div_euclid(16));
    g.mark_all_things();
    g.save(true).unwrap();
    let mut g = reopen(g);
    assert_eq!(g.player.pony.as_ref().unwrap().health, 13.0);
    assert!((g.player.body.pos - dest).len() < 0.01);
    assert!(!g.ents.mobs.iter().any(|m| m.kind == Kind::Pony && m.body.pos.y > 110.0));
    run(&mut g, &mut pad, &[Button::B], 1);
    assert!(g.player.pony.is_none());
    assert!(!g.player.body.stuck(&g.world));
    assert_eq!(g.player.body.height, crate::game::PLAYER_HEIGHT);
    assert!((g.player.body.pos - dest).len() > 0.8);
    g.mark_all_things();
    g.save(true).unwrap();
    let g = reopen(g);
    assert!(g.player.pony.is_none());
    assert_eq!(g.ents.mobs.iter().filter(|m| m.kind == Kind::Pony && m.body.pos.y > 110.0).count(), 1);
}

#[test]
fn pony_needs_clearance_and_stays_behind_on_death() {
    let (mut g, mut pad) = meadow("pony-room");
    let at = g.player.body.pos + v3(0.0, 0.0, -2.0);
    let index = g.ents.mobs.len();
    let pony_id = g.ents.spawn(Kind::Pony, at, &mut g.rng).id;
    let (x, y, z) = at.floor_i();
    g.world.set(x, y + 2, z, b::STONE, 0);
    g.mount(index);
    assert!(g.player.pony.is_none());
    g.world.set(x, y + 2, z, b::AIR, 0);
    g.world.set(x, y, z + 1, b::FENCE, 0);
    g.mount(index);
    assert!(g.player.pony.is_none());
    g.world.set(x, y, z + 1, b::AIR, 0);
    g.mount(index);
    g.world.set(x, y + 2, z - 2, b::STONE, 0);
    run(&mut g, &mut pad, &[Button::Up], 45);
    assert!(g.player.body.pos.z > at.z - 1.1);
    assert!(!g.player.body.stuck(&g.world));
    g.hurt(100.0, None);
    assert!(g.player.dead && g.player.pony.is_none());
    assert_eq!(g.ents.mobs.iter().filter(|m| m.kind == Kind::Pony && m.id == pony_id).count(), 1);
    g.respawn();
    assert!(g.player.pony.is_none());
}

#[test]
fn riding_prevents_creative_flight_and_finds_the_free_side() {
    let (mut g, mut pad) = meadow("pony-creative");
    g.info.mode = Mode::Creative;
    g.player.flying = true;
    let pos = g.player.body.pos + v3(0.0, 0.0, -2.0);
    g.ents.spawn(Kind::Pony, pos, &mut g.rng);
    run(&mut g, &mut pad, &[Button::L2], 1);
    assert!(g.player.pony.is_some());
    run(&mut g, &mut pad, &[Button::A], 1);
    run(&mut g, &mut pad, &[], 2);
    run(&mut g, &mut pad, &[Button::A], 1);
    run(&mut g, &mut pad, &[], 60);
    assert!(!g.player.flying && g.player.body.on_ground);
    let (x, y, z) = pos.floor_i();
    g.world.set(x + 1, y, z, b::STONE, 0);
    run(&mut g, &mut pad, &[Button::B], 1);
    assert!(g.player.pony.is_none());
    assert!(g.player.body.pos.x < pos.x - 0.8);
    assert!(!g.player.body.stuck(&g.world));
}

#[test]
fn rider_can_get_off_in_a_pit_without_crossing_a_wall() {
    let (mut g, mut pad) = meadow("pony-pit");
    let pos = g.player.body.pos + v3(0.0, 0.0, -2.0);
    g.ents.spawn(Kind::Pony, pos, &mut g.rng);
    run(&mut g, &mut pad, &[Button::L2], 1);
    assert!(g.player.pony.is_some());
    let (x, y, z) = pos.floor_i();
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for h in 0..3 {
            g.world.set(x + dx, y + h, z + dz, b::STONE, 0);
        }
    }
    run(&mut g, &mut pad, &[Button::B], 1);
    assert!(g.player.pony.is_none());
    assert!(!g.player.body.stuck(&g.world));
    assert!((g.player.body.pos - pos).len() < 0.05);
}

#[test]
fn a_picked_up_stack_stays_picked_up_after_saving() {
    let mut g = world("pickup", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let p = g.player.body.pos;
    g.ents.drop_item(Stack::of(it::BREAD, 3), p + v3(6.0, 1.0, 0.0), v3(0.0, 0.0, 0.0));
    run(&mut g, &mut pad, &[], 60);
    g.mark_all_things();
    g.save(true).unwrap();
    let mut g = reopen(g);
    assert!(g.ents.items.iter().any(|i| i.stack.id == it::BREAD), "the dropped stack was not saved");
    // Picked up, it leaves the column's file at the next save, which touches no block.
    pick_up(&mut g, &mut pad, it::BREAD);
    g.mark_all_things();
    g.save(true).unwrap();
    let g = reopen(g);
    assert!(!g.ents.items.iter().any(|i| i.stack.id == it::BREAD), "the stack came back on the ground");
    assert_eq!(g.player.inv.count_id(it::BREAD), 3);
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn a_stack_held_in_the_inventory_screen_is_saved() {
    let mut g = world("cursor", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.cursor = Stack::of(it::BREAD, 4);
    // As on SIGTERM or closing the window with the inventory open.
    g.mark_all_things();
    g.save(true).unwrap();
    let g = reopen(g);
    assert_eq!(g.player.inv.count_id(it::BREAD), 4);
    assert!(g.player.cursor.is_empty());
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn the_dpad_walks_forward_and_turns() {
    let mut g = world("dpad", Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let (yaw, start) = (g.player.yaw, g.player.body.pos);
    run(&mut g, &mut pad, &[Button::Right], 30);
    assert!(g.player.yaw > yaw + 0.3, "turned only {}", g.player.yaw - yaw);
    let moved = g.player.body.pos - start;
    assert!(moved.x.hypot(moved.z) < 0.1, "turning moved the player {moved:?}");
    run(&mut g, &mut pad, &[Button::Left], 30);
    assert!((g.player.yaw - yaw).abs() < 0.05, "left did not turn back");
    // Forward goes where the player faces.
    g.player.flying = true;
    let start = g.player.body.pos;
    run(&mut g, &mut pad, &[Button::Up], 60);
    let moved = g.player.body.pos - start;
    let facing = v3(g.player.yaw.sin(), 0.0, -g.player.yaw.cos());
    assert!(moved.x * facing.x + moved.z * facing.z > 2.0, "forward moved {moved:?}");
}

/// Moves the player by whole columns and streams until the area there is ready.
fn travel(g: &mut Game, columns: i32) {
    let p = g.player.body.pos;
    g.player.body.pos = v3(p.x + (columns * 16) as f32, p.y, p.z);
    g.player.body.vel = v3(0.0, 0.0, 0.0);
    g.player.flying = true;
    load(g);
}

#[test]
fn an_unloaded_column_waits_in_memory_until_its_save_is_written() {
    let mut g = world("kept", Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let (x, y, z) = g.player.body.pos.floor_i();
    let spot = (x + 3, y + 3, z);
    g.set_block(spot.0, spot.1, spot.2, b::GOLD_BLOCK, 0);
    let col = save::column_path(&g.info.dir, spot.0.div_euclid(16), spot.2.div_euclid(16));
    // The card is full (a file where the columns folder goes): the save fails.
    std::fs::write(g.info.dir.join("columns"), b"in the way").unwrap();
    assert!(g.save(true).is_err());
    // Walking away unloads the column, which writes nothing on its own ...
    travel(&mut g, 20);
    assert!(!g.world.loaded(spot.0, spot.2), "the column did not unload");
    // ... and coming back takes it from memory, not from the disk.
    travel(&mut g, -20);
    assert_eq!(g.world.get(spot.0, spot.1, spot.2), b::GOLD_BLOCK, "the edit was lost while its save waited");
    // Once there is room the save goes through, and the world reopens with it.
    std::fs::remove_file(g.info.dir.join("columns")).unwrap();
    g.save(true).unwrap();
    assert!(col.exists());
    let g = reopen(g);
    assert_eq!(g.world.get(spot.0, spot.1, spot.2), b::GOLD_BLOCK);
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn a_column_is_never_saved_alone_with_the_player() {
    let mut g = world("alone", Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let (x, y, z) = g.player.body.pos.floor_i();
    g.set_block(x + 3, y + 3, z, b::GOLD_BLOCK, 0);
    // Unloading it writes nothing: it goes out with the next whole save.
    travel(&mut g, 20);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!g.info.dir.join("player.txt").exists(), "an unload saved the player");
    assert!(!g.info.dir.join("columns").exists(), "an unload saved a column");
    g.save(true).unwrap();
    assert!(save::column_path(&g.info.dir, (x + 3).div_euclid(16), z.div_euclid(16)).exists());
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn water_still_flowing_when_saved_flows_on_after_loading() {
    let mut g = world("flow", Mode::Creative);
    let (x, _, z) = g.player.body.pos.floor_i();
    let y = 100;
    for dz in -8..=8 {
        for dx in -8..=8 {
            g.set_block(x + dx, y, z + dz, b::STONE, 0);
        }
    }
    g.set_block(x, y + 1, z, b::WATER, 0);
    // Saved after it has spread a block or two.
    for _ in 0..40 {
        g.tick(1.0 / 60.0);
    }
    assert_ne!(g.world.get(x + 3, y + 1, z), b::WATER, "it spread too fast for this test");
    g.mark_all_things();
    g.save(true).unwrap();
    let mut g = reopen(g);
    for _ in 0..(10 * 60) {
        g.tick(1.0 / 60.0);
    }
    assert_eq!(g.world.get(x + 3, y + 1, z), b::WATER, "the flow stopped at the save");
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn saving_on_the_death_screen_reopens_on_it() {
    let mut g = world("dead", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.hurt_cd = 0.0;
    g.hurt(30.0, None);
    assert!(g.player.dead);
    g.save(true).unwrap();
    let mut g = reopen(g);
    assert!(g.player.dead, "reopened alive where they died");
    assert_eq!(g.player.health, 0.0);
    g.respawn();
    assert_eq!(g.player.health, 20.0);
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn the_player_recovers_from_a_hit_under_the_inventory_screen() {
    let mut g = world("overlay", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    g.player.hurt_cd = 0.5;
    let s = Settings::default();
    // The inventory screen steps the game without controls.
    for _ in 0..60 {
        g.stream();
        g.frame(None, &s, 1.0 / 60.0);
    }
    assert_eq!(g.player.hurt_cd, 0.0, "the hit cooldown froze");
    assert!(g.player.body.on_ground);
}

#[test]
fn an_arrow_in_a_slow_frame_stops_at_a_wall() {
    let mut g = world("arrow", Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let eye = g.player.eye();
    let (x, y, z) = eye.floor_i();
    // A one-block wall two blocks ahead (+x), with open air beyond.
    for dy in -2..=2 {
        for dz in -2..=2 {
            g.set_block(x + 2, y + dy, z + dz, b::STONE, 0);
            for dx in 3..=6 {
                g.set_block(x + dx, y + dy, z + dz, b::AIR, 0);
            }
        }
    }
    g.ents.shots.push(Shot { pos: eye, vel: v3(32.0, 0.0, 0.0), age: 0.0, arrow: true, damage: 8.0, stuck: false });
    let s = Settings::default();
    g.frame(None, &s, 0.1);
    let shot = &g.ents.shots[0];
    assert!(shot.stuck, "the arrow flew on");
    assert!(shot.pos.x < (x + 2) as f32, "the arrow passed the wall (x {})", shot.pos.x);
}

/// Opens a saved world and streams until `done` holds (or fails after 20 s).
fn open_until(dir: PathBuf, done: impl Fn(&Game) -> bool) -> Game {
    let text = std::fs::read_to_string(dir.join("world.txt")).unwrap();
    let mut g = Game::new(WorldInfo::parse(dir, &text).unwrap(), false, 2, 2, false);
    let start = std::time::Instant::now();
    while !done(&g) {
        assert!(start.elapsed().as_secs() < 20, "it never happened");
        g.stream();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

/// A world with an edit saved in the column east of the player's; that column's file.
fn saved_edit(name: &str) -> (PathBuf, (i32, i32, i32), PathBuf) {
    saved_edit_at(name, 1)
}

/// The same, `east` columns east of the player's.
fn saved_edit_at(name: &str, east: i32) -> (PathBuf, (i32, i32, i32), PathBuf) {
    let mut g = world(name, Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let (x, y, z) = g.player.body.pos.floor_i();
    let spot = ((x.div_euclid(16) + east) * 16 + 4, y + 3, z);
    g.set_block(spot.0, spot.1, spot.2, b::GOLD_BLOCK, 0);
    g.save(true).unwrap();
    let file = save::column_path(&g.info.dir, spot.0.div_euclid(16), spot.2.div_euclid(16));
    assert!(file.exists());
    (g.info.dir.clone(), spot, file)
}

#[test]
fn an_unreadable_column_stays_out_and_its_file_is_left_alone() {
    let (dir, spot, file) = saved_edit("unreadable");
    // A file from a newer version: never generated over, never written.
    let newer = b"GZC1\x02from a later version".to_vec();
    std::fs::write(&file, &newer).unwrap();
    let mut g = open_until(dir.clone(), |g| g.read_error.is_some());
    for _ in 0..200 {
        g.stream();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(!g.world.loaded(spot.0, spot.2), "the column was generated over its file");
    g.mark_all_things();
    g.save(true).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), newer, "the file was written over");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_column_is_set_aside_and_generated_again() {
    let (dir, spot, file) = saved_edit("damaged");
    std::fs::write(&file, b"GZC1\x01damaged").unwrap();
    let g = open_until(dir.clone(), |g| g.world.loaded(spot.0, spot.2));
    assert!(g.read_error.is_none());
    let kept = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".col.damaged-"));
    assert!(kept, "the damaged file was not kept");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_save_that_fails_in_the_background_shows_at_once() {
    let mut g = world("shows", Mode::Creative);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    std::fs::write(g.info.dir.join("columns"), b"in the way").unwrap();
    let (x, y, z) = g.player.body.pos.floor_i();
    g.set_block(x + 2, y + 2, z, b::GOLD_BLOCK, 0);
    g.save(false).unwrap();
    let s = Settings::default();
    let start = std::time::Instant::now();
    while g.save_error.is_none() {
        assert!(start.elapsed().as_secs() < 5, "the failed save never showed");
        g.frame(None, &s, 1.0 / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = std::fs::remove_dir_all(&g.info.dir);
}

#[test]
fn loading_finishes_beside_a_column_that_cannot_be_read() {
    let (dir, spot, file) = saved_edit_at("beside", 2);
    std::fs::write(&file, b"GZC1\x02from a later version").unwrap();
    let g = open_until(dir.clone(), |g| {
        let (d, a) = g.progress(2);
        d >= a
    });
    assert!(g.read_error.is_some());
    assert!(!g.world.loaded(spot.0, spot.2));
    // It cannot be mined or built against: it is only a placeholder.
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unreadable_player_file_is_never_saved_over() {
    let (dir, _, _) = saved_edit("player");
    let bad = b"pos 1 2 3\n\xff\xfe not text".to_vec();
    std::fs::write(dir.join("player.txt"), &bad).unwrap();
    assert!(save::read_player(&dir).is_err());
    let text = std::fs::read_to_string(dir.join("world.txt")).unwrap();
    let mut g = Game::new(WorldInfo::parse(dir.clone(), &text).unwrap(), false, 2, 2, false);
    assert!(g.save_error.is_some(), "no error shown");
    g.mark_all_things();
    g.save(true).unwrap();
    assert_eq!(std::fs::read(dir.join("player.txt")).unwrap(), bad, "the player's file was written over");
    drop(g);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unloaded_places_cannot_be_mined() {
    let mut g = world("placeholder", Mode::Survival);
    let mut pad = Pad::new();
    settle(&mut g, &mut pad);
    let far = (g.player.body.pos.x as i32 + 16 * 40, 40, g.player.body.pos.z as i32);
    assert!(!g.world.loaded(far.0, far.2));
    let before = g.ents.items.len();
    g.break_block(far.0, far.1, far.2, true);
    assert_eq!(g.ents.items.len(), before, "breaking an unloaded place dropped something");
}
