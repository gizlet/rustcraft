//! Replays of real play without a window: the game loop with scripted
//! buttons, checked against what should happen.

use crate::content::{self, b, it, RECIPES};
use crate::game::{Game, DAY};
use crate::input::{Button, Controls, BUTTONS};
use crate::inv::Stack;
use crate::math::v3;
use crate::mobs::Kind;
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
