//! The game's data: blocks, items, recipes, smelting and the journal's
//! milestones. Ids are stored in saves: never renumber them.

use crate::art::Tile;
use crate::text::{t, Text};

/// Block ids. Item ids below 256 are the same blocks.
pub mod b {
    pub const AIR: u8 = 0;
    pub const STONE: u8 = 1;
    pub const DIRT: u8 = 2;
    pub const GRASS: u8 = 3;
    pub const SAND: u8 = 4;
    pub const GRAVEL: u8 = 5;
    pub const SNOW: u8 = 6;
    pub const ICE: u8 = 7;
    pub const BEDROCK: u8 = 8;
    pub const WATER: u8 = 9;
    pub const LAVA: u8 = 10;
    pub const COBBLE: u8 = 11;
    pub const SANDSTONE: u8 = 12;
    pub const CLAY: u8 = 13;
    pub const LOG_OAK: u8 = 14;
    pub const LOG_BIRCH: u8 = 15;
    pub const LOG_PINE: u8 = 16;
    pub const LEAVES_OAK: u8 = 17;
    pub const LEAVES_BIRCH: u8 = 18;
    pub const LEAVES_PINE: u8 = 19;
    pub const PLANKS_OAK: u8 = 20;
    pub const PLANKS_BIRCH: u8 = 21;
    pub const PLANKS_PINE: u8 = 22;
    pub const ORE_COAL: u8 = 23;
    pub const ORE_COPPER: u8 = 24;
    pub const ORE_IRON: u8 = 25;
    pub const ORE_GOLD: u8 = 26;
    pub const ORE_CRYSTAL: u8 = 27;
    pub const WORKBENCH: u8 = 28;
    pub const FURNACE: u8 = 29;
    pub const CHEST: u8 = 30;
    pub const GLASS: u8 = 31;
    pub const BRICK: u8 = 32;
    pub const STONEBRICK: u8 = 33;
    pub const MOSSBRICK: u8 = 34;
    pub const BASALT: u8 = 35;
    pub const LAMP: u8 = 36;
    pub const WOOL: u8 = 37;
    pub const FARMLAND: u8 = 38;
    pub const TORCH: u8 = 39;
    pub const LADDER: u8 = 40;
    pub const DOOR: u8 = 41;
    pub const FENCE: u8 = 42;
    pub const BED: u8 = 43;
    pub const SLAB_STONE: u8 = 44;
    pub const SLAB_WOOD: u8 = 45;
    pub const TALL_GRASS: u8 = 46;
    pub const DAISY: u8 = 47;
    pub const BLUEBELL: u8 = 48;
    pub const EMBER: u8 = 49;
    pub const SAP_OAK: u8 = 50;
    pub const SAP_BIRCH: u8 = 51;
    pub const SAP_PINE: u8 = 52;
    pub const WHEAT: u8 = 53;
    pub const CACTUS: u8 = 54;
    pub const GOLD_BLOCK: u8 = 55;
    pub const IRON_BLOCK: u8 = 56;
    pub const CRYSTAL_BLOCK: u8 = 57;
    pub const DEAD_BUSH: u8 = 58;
    pub const SNOWY_GRASS: u8 = 59;
    pub const WOOL_GREY: u8 = 60;
    pub const WOOL_BROWN: u8 = 61;
    pub const WOOL_BLACK: u8 = 62;
    pub const COUNT: usize = 63;
}

/// Item ids from 256.
pub mod it {
    pub const STICK: u16 = 256;
    pub const COAL: u16 = 257;
    pub const INGOT_COPPER: u16 = 258;
    pub const INGOT_IRON: u16 = 259;
    pub const INGOT_GOLD: u16 = 260;
    pub const CRYSTAL: u16 = 261;
    pub const SHARD: u16 = 262;
    pub const FLINT: u16 = 263;
    pub const FEATHER: u16 = 264;
    pub const LEATHER: u16 = 265;
    pub const RAW_BIRD: u16 = 266;
    pub const COOKED_BIRD: u16 = 267;
    pub const RAW_BEEF: u16 = 268;
    pub const COOKED_BEEF: u16 = 269;
    pub const APPLE: u16 = 270;
    pub const BREAD: u16 = 271;
    pub const WHEAT: u16 = 272;
    pub const SEEDS: u16 = 273;
    pub const MOSS: u16 = 274;
    pub const GLOWDUST: u16 = 275;
    pub const CLAY_BALL: u16 = 276;
    pub const BRICK: u16 = 277;
    pub const ARROW: u16 = 278;
    pub const BOW: u16 = 279;
    pub const SHEARS: u16 = 280;
    pub const BUCKET: u16 = 281;
    pub const WATER_BUCKET: u16 = 282;
    pub const LAVA_BUCKET: u16 = 283;
    pub const DOOR: u16 = 284;
    pub const BED: u16 = 285;
    /// Tools: `TOOL + material * 5 + kind` (kind: pickaxe, axe, shovel, sword, hoe).
    pub const TOOL: u16 = 300;
    /// Armor: `ARMOR + material * 4 + slot` (material: leather, iron, crystal).
    pub const ARMOR: u16 = 330;
    pub const END: u16 = 342;
    /// Recipe ingredients that accept any of a group.
    pub const ANY_PLANKS: u16 = 0xF001;
    pub const ANY_LOG: u16 = 0xF002;
    pub const ANY_WOOL: u16 = 0xF003;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Air,
    Cube,
    Liquid,
    Cross,
    Torch,
    Ladder,
    Door,
    Fence,
    Bed,
    Slab,
    Crop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    None,
    Pick,
    Axe,
    Shovel,
    Sword,
    Hoe,
}

/// How a block sounds when walked on, dug and placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Stone,
    Dirt,
    Grass,
    Wood,
    Sand,
    Snow,
    Glass,
    Wool,
    Plant,
}

pub struct BlockDef {
    pub name: Text,
    pub top: Tile,
    pub bottom: Tile,
    pub side: Tile,
    /// The face that looks at the player who placed it (furnace, chest).
    pub front: Tile,
    pub shape: Shape,
    /// Players and creatures collide with it.
    pub solid: bool,
    /// A full opaque cube: hides the faces next to it and stops light.
    pub cull: bool,
    /// How much it dims light passing through, 0–15.
    pub opacity: u8,
    pub light: u8,
    /// Seconds to break by hand; negative: unbreakable.
    pub hardness: f32,
    pub tool: ToolKind,
    /// The pickaxe tier needed to get anything (1 wood … 5 crystal), 0 for none.
    pub tier: u8,
    /// What breaking it gives: `SELF`, `NONE` or an item id.
    pub drop: u16,
    /// Placing something here replaces it (grass, flowers, liquids).
    pub replaceable: bool,
    pub sfx: Sfx,
}

pub const SELF: u16 = 0xFFFE;
pub const NONE: u16 = 0xFFFF;

const fn blk(name: Text, top: Tile, bottom: Tile, side: Tile, hardness: f32, tool: ToolKind, sfx: Sfx) -> BlockDef {
    BlockDef {
        name,
        top,
        bottom,
        side,
        front: side,
        shape: Shape::Cube,
        solid: true,
        cull: true,
        opacity: 15,
        light: 0,
        hardness,
        tool,
        tier: 0,
        drop: SELF,
        replaceable: false,
        sfx,
    }
}

const fn cube(name: Text, tile: Tile, hardness: f32, tool: ToolKind, sfx: Sfx) -> BlockDef {
    blk(name, tile, tile, tile, hardness, tool, sfx)
}

const fn rock(name: Text, tile: Tile, hardness: f32, tier: u8) -> BlockDef {
    let mut d = cube(name, tile, hardness, ToolKind::Pick, Sfx::Stone);
    d.tier = tier;
    d
}

const fn plant(name: Text, tile: Tile, drop: u16) -> BlockDef {
    let mut d = cube(name, tile, 0.0, ToolKind::None, Sfx::Plant);
    d.shape = Shape::Cross;
    d.solid = false;
    d.cull = false;
    d.opacity = 0;
    d.drop = drop;
    d.replaceable = true;
    d
}

const fn see_through(mut d: BlockDef, opacity: u8) -> BlockDef {
    d.cull = false;
    d.opacity = opacity;
    d
}

const fn shaped(mut d: BlockDef, shape: Shape) -> BlockDef {
    d.shape = shape;
    d.cull = false;
    d.opacity = 0;
    d
}

const fn drops(mut d: BlockDef, drop: u16) -> BlockDef {
    d.drop = drop;
    d
}

const fn glow(mut d: BlockDef, light: u8) -> BlockDef {
    d.light = light;
    d
}

const fn liquid(name: Text, tile: Tile, light: u8, opacity: u8) -> BlockDef {
    let mut d = cube(name, tile, -1.0, ToolKind::None, Sfx::Sand);
    d.shape = Shape::Liquid;
    d.solid = false;
    d.cull = false;
    d.opacity = opacity;
    d.light = light;
    d.drop = NONE;
    d.replaceable = true;
    d
}

use Sfx as S;
use Tile as T;
use ToolKind as K;

pub static BLOCKS: [BlockDef; b::COUNT] = [
    {
        let mut d = cube(t("空气", "Air"), T::Stone, 0.0, K::None, S::Stone);
        d.shape = Shape::Air;
        d.solid = false;
        d.cull = false;
        d.opacity = 0;
        d.drop = NONE;
        d.replaceable = true;
        d
    },
    drops(rock(t("石头", "Stone"), T::Stone, 6.0, 1), b::COBBLE as u16),
    cube(t("泥土", "Dirt"), T::Dirt, 0.6, K::Shovel, S::Dirt),
    drops(blk(t("草方块", "Grass block"), T::GrassTop, T::Dirt, T::GrassSide, 0.7, K::Shovel, S::Grass), b::DIRT as u16),
    cube(t("沙子", "Sand"), T::Sand, 0.6, K::Shovel, S::Sand),
    cube(t("砾石", "Gravel"), T::Gravel, 0.7, K::Shovel, S::Sand),
    cube(t("雪", "Snow"), T::Snow, 0.4, K::Shovel, S::Snow),
    see_through(cube(t("冰", "Ice"), T::Ice, 0.8, K::Pick, S::Glass), 2),
    cube(t("基岩", "Bedrock"), T::Bedrock, -1.0, K::None, S::Stone),
    liquid(t("水", "Water"), T::Water, 0, 2),
    liquid(t("岩浆", "Lava"), T::Lava, 15, 15),
    rock(t("碎石", "Cobblestone"), T::Cobble, 7.0, 1),
    rock(t("砂岩", "Sandstone"), T::Sandstone, 3.0, 1),
    drops(cube(t("黏土", "Clay"), T::Clay, 0.9, K::Shovel, S::Dirt), it::CLAY_BALL),
    blk(t("橡木", "Oak log"), T::LogTop, T::LogTop, T::LogOak, 3.0, K::Axe, S::Wood),
    blk(t("桦木", "Birch log"), T::LogTop, T::LogTop, T::LogBirch, 3.0, K::Axe, S::Wood),
    blk(t("松木", "Pine log"), T::LogTop, T::LogTop, T::LogPine, 3.0, K::Axe, S::Wood),
    see_through(drops(cube(t("橡树叶", "Oak leaves"), T::LeavesOak, 0.3, K::None, S::Plant), NONE), 1),
    see_through(drops(cube(t("桦树叶", "Birch leaves"), T::LeavesBirch, 0.3, K::None, S::Plant), NONE), 1),
    see_through(drops(cube(t("松针", "Pine needles"), T::LeavesPine, 0.3, K::None, S::Plant), NONE), 1),
    cube(t("橡木板", "Oak planks"), T::PlanksOak, 3.0, K::Axe, S::Wood),
    cube(t("桦木板", "Birch planks"), T::PlanksBirch, 3.0, K::Axe, S::Wood),
    cube(t("松木板", "Pine planks"), T::PlanksPine, 3.0, K::Axe, S::Wood),
    drops(rock(t("煤矿石", "Coal ore"), T::OreCoal, 9.0, 1), it::COAL),
    rock(t("铜矿石", "Copper ore"), T::OreCopper, 9.0, 2),
    rock(t("铁矿石", "Iron ore"), T::OreIron, 9.0, 2),
    rock(t("金矿石", "Gold ore"), T::OreGold, 9.0, 4),
    drops(rock(t("晶石矿石", "Crystal ore"), T::OreCrystal, 10.0, 4), it::CRYSTAL),
    blk(t("工作台", "Workbench"), T::WorkbenchTop, T::PlanksOak, T::WorkbenchSide, 3.5, K::Axe, S::Wood),
    {
        let mut d = rock(t("熔炉", "Furnace"), T::FurnaceSide, 8.0, 1);
        d.front = T::FurnaceFront;
        d.top = T::StoneBrick;
        d
    },
    {
        let mut d = blk(t("箱子", "Chest"), T::ChestTop, T::ChestTop, T::ChestSide, 3.5, K::Axe, S::Wood);
        d.front = T::ChestFront;
        d
    },
    see_through(drops(cube(t("玻璃", "Glass"), T::Glass, 0.4, K::None, S::Glass), NONE), 0),
    rock(t("砖块", "Bricks"), T::Brick, 8.0, 1),
    rock(t("石砖", "Stone bricks"), T::StoneBrick, 7.0, 1),
    rock(t("苔石砖", "Mossy bricks"), T::MossBrick, 7.0, 1),
    rock(t("玄武岩", "Basalt"), T::Basalt, 9.0, 1),
    glow(cube(t("萤灯", "Glow lamp"), T::Lamp, 0.5, K::None, S::Glass), 15),
    cube(t("白羊毛", "White wool"), T::Wool0, 1.2, K::None, S::Wool),
    drops(blk(t("耕地", "Farmland"), T::FarmDry, T::Dirt, T::Dirt, 0.6, K::Shovel, S::Dirt), b::DIRT as u16),
    glow(shaped(plant(t("火把", "Torch"), T::Torch, SELF), Shape::Torch), 14),
    {
        let mut d = shaped(cube(t("梯子", "Ladder"), T::Ladder, 0.6, K::Axe, S::Wood), Shape::Ladder);
        d.solid = false;
        d
    },
    drops(shaped(cube(t("木门", "Door"), T::DoorLow, 3.0, K::Axe, S::Wood), Shape::Door), it::DOOR),
    shaped(cube(t("栅栏", "Fence"), T::Fence, 3.0, K::Axe, S::Wood), Shape::Fence),
    drops(shaped(blk(t("床", "Bed"), T::BedFoot, T::PlanksOak, T::BedSide, 0.5, K::None, S::Wool), Shape::Bed), it::BED),
    {
        let mut d = shaped(rock(t("石台阶", "Stone slab"), T::StoneBrick, 6.0, 1), Shape::Slab);
        d.opacity = 0;
        d
    },
    shaped(cube(t("木台阶", "Wooden slab"), T::PlanksOak, 3.0, K::Axe, S::Wood), Shape::Slab),
    plant(t("高草", "Tall grass"), T::TallGrass, NONE),
    plant(t("野菊", "Daisy"), T::Daisy, SELF),
    plant(t("蓝铃花", "Bluebell"), T::Bluebell, SELF),
    plant(t("火焰花", "Emberbloom"), T::Ember, SELF),
    plant(t("橡树苗", "Oak sapling"), T::SapOak, SELF),
    plant(t("桦树苗", "Birch sapling"), T::SapBirch, SELF),
    plant(t("松树苗", "Pine sapling"), T::SapPine, SELF),
    {
        let mut d = plant(t("小麦", "Wheat"), T::Wheat0, NONE);
        d.shape = Shape::Crop;
        d.replaceable = false;
        d
    },
    {
        let mut d = blk(t("仙人掌", "Cactus"), T::CactusTop, T::CactusTop, T::CactusSide, 0.6, K::None, S::Wool);
        d.cull = false;
        d
    },
    rock(t("金块", "Gold block"), T::GoldBlock, 9.0, 2),
    rock(t("铁块", "Iron block"), T::IronBlock, 9.0, 2),
    glow(rock(t("晶石块", "Crystal block"), T::CrystalBlock, 10.0, 2), 6),
    plant(t("枯灌木", "Dead bush"), T::DeadBush, it::STICK),
    drops(blk(t("积雪草方块", "Snowy grass"), T::Snow, T::Dirt, T::SnowSide, 0.7, K::Shovel, S::Snow), b::DIRT as u16),
    cube(t("灰羊毛", "Grey wool"), T::Wool1, 1.2, K::None, S::Wool),
    cube(t("棕羊毛", "Brown wool"), T::Wool2, 1.2, K::None, S::Wool),
    cube(t("黑羊毛", "Black wool"), T::Wool3, 1.2, K::None, S::Wool),
];

pub fn block(id: u8) -> &'static BlockDef {
    BLOCKS.get(id as usize).unwrap_or(&BLOCKS[0])
}

pub fn is_liquid(id: u8) -> bool {
    id == b::WATER || id == b::LAVA
}

pub fn is_leaves(id: u8) -> bool {
    matches!(id, b::LEAVES_OAK | b::LEAVES_BIRCH | b::LEAVES_PINE)
}

pub fn is_log(id: u8) -> bool {
    matches!(id, b::LOG_OAK | b::LOG_BIRCH | b::LOG_PINE)
}

pub fn is_planks(id: u16) -> bool {
    matches!(id as u8, b::PLANKS_OAK | b::PLANKS_BIRCH | b::PLANKS_PINE) && id < 256
}

pub fn is_wool(id: u16) -> bool {
    id < 256 && matches!(id as u8, b::WOOL | b::WOOL_GREY | b::WOOL_BROWN | b::WOOL_BLACK)
}

/// Blocks that need a solid block below them.
pub fn needs_floor(id: u8) -> bool {
    matches!(block(id).shape, Shape::Cross | Shape::Crop) || id == b::DOOR || id == b::BED
}

// ---------------------------------------------------------------- items

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ItemKind {
    Block(u8),
    Plain,
    Tool { kind: ToolKind, tier: u8, durability: u16, speed: f32, damage: f32 },
    Food(u8),
    Armor { slot: u8, points: u8, durability: u16 },
    Bow,
    Arrow,
    Shears,
    Bucket(u8),
    Seeds,
    Door,
    Bed,
}

pub struct ItemDef {
    pub name: Text,
    pub icon: Tile,
    pub kind: ItemKind,
    pub stack: u8,
    /// The crafting tab: 0 tools, 1 blocks, 2 decor, 3 food, 4 misc.
    pub tab: u8,
}

const TOOL_NAMES: [[Text; 5]; 5] = [
    [t("木镐", "Wooden pickaxe"), t("木斧", "Wooden axe"), t("木铲", "Wooden shovel"), t("木剑", "Wooden sword"), t("木锄", "Wooden hoe")],
    [t("石镐", "Stone pickaxe"), t("石斧", "Stone axe"), t("石铲", "Stone shovel"), t("石剑", "Stone sword"), t("石锄", "Stone hoe")],
    [t("铜镐", "Copper pickaxe"), t("铜斧", "Copper axe"), t("铜铲", "Copper shovel"), t("铜剑", "Copper sword"), t("铜锄", "Copper hoe")],
    [t("铁镐", "Iron pickaxe"), t("铁斧", "Iron axe"), t("铁铲", "Iron shovel"), t("铁剑", "Iron sword"), t("铁锄", "Iron hoe")],
    [t("晶石镐", "Crystal pickaxe"), t("晶石斧", "Crystal axe"), t("晶石铲", "Crystal shovel"), t("晶石剑", "Crystal sword"), t("晶石锄", "Crystal hoe")],
];
const ARMOR_NAMES: [[Text; 4]; 3] = [
    [t("皮帽", "Leather cap"), t("皮衣", "Leather tunic"), t("皮裤", "Leather pants"), t("皮靴", "Leather boots")],
    [t("铁头盔", "Iron helmet"), t("铁胸甲", "Iron chestplate"), t("铁护腿", "Iron leggings"), t("铁靴子", "Iron boots")],
    [t("晶石头盔", "Crystal helmet"), t("晶石胸甲", "Crystal chestplate"), t("晶石护腿", "Crystal leggings"), t("晶石靴子", "Crystal boots")],
];
pub const DURABILITY: [u16; 5] = [60, 130, 190, 250, 1200];
pub const SPEED: [f32; 5] = [2.0, 4.0, 5.0, 6.0, 8.0];
const SWORD: [f32; 5] = [4.0, 5.0, 6.0, 7.0, 9.0];
const ARMOR_POINTS: [[u8; 4]; 3] = [[1, 2, 2, 1], [2, 6, 5, 2], [3, 8, 6, 3]];
const ARMOR_DURABILITY: [u16; 3] = [80, 240, 700];

fn plain(name: Text, icon: Tile, tab: u8) -> ItemDef {
    ItemDef { name, icon, kind: ItemKind::Plain, stack: 64, tab }
}

/// The definition of any item id, blocks included. Unknown ids give `None`.
pub fn item(id: u16) -> Option<ItemDef> {
    if id < 256 {
        let bid = id as u8;
        if (bid as usize) >= b::COUNT || bid == b::AIR || is_liquid(bid) {
            return None;
        }
        let d = block(bid);
        let tab = match bid {
            b::TORCH | b::LAMP | b::GLASS | b::LADDER | b::FENCE | b::SLAB_STONE | b::SLAB_WOOD | b::BRICK
            | b::STONEBRICK | b::MOSSBRICK | b::GOLD_BLOCK | b::IRON_BLOCK | b::CRYSTAL_BLOCK | b::WOOL
            | b::WOOL_GREY | b::WOOL_BROWN | b::WOOL_BLACK | b::DAISY | b::BLUEBELL | b::EMBER => 2,
            _ => 1,
        };
        let icon = match d.shape {
            Shape::Cross | Shape::Torch | Shape::Ladder | Shape::Crop => d.side,
            _ => d.side,
        };
        return Some(ItemDef { name: d.name, icon, kind: ItemKind::Block(bid), stack: 64, tab });
    }
    use ItemKind as I;
    Some(match id {
        it::STICK => plain(t("木棍", "Stick"), Tile::Stick, 4),
        it::COAL => plain(t("煤炭", "Coal"), Tile::Coal, 4),
        it::INGOT_COPPER => plain(t("铜锭", "Copper ingot"), Tile::IngotCopper, 4),
        it::INGOT_IRON => plain(t("铁锭", "Iron ingot"), Tile::IngotIron, 4),
        it::INGOT_GOLD => plain(t("金锭", "Gold ingot"), Tile::IngotGold, 4),
        it::CRYSTAL => plain(t("晶石", "Crystal"), Tile::CrystalGem, 4),
        it::SHARD => plain(t("晶屑", "Crystal shard"), Tile::Shard, 4),
        it::FLINT => plain(t("燧石", "Flint"), Tile::Flint, 4),
        it::FEATHER => plain(t("羽毛", "Feather"), Tile::Feather, 4),
        it::LEATHER => plain(t("皮革", "Leather"), Tile::Leather, 4),
        it::RAW_BIRD => ItemDef { name: t("生鸟肉", "Raw puffbird"), icon: Tile::RawBird, kind: I::Food(2), stack: 64, tab: 3 },
        it::COOKED_BIRD => ItemDef { name: t("熟鸟肉", "Roast puffbird"), icon: Tile::CookedBird, kind: I::Food(6), stack: 64, tab: 3 },
        it::RAW_BEEF => ItemDef { name: t("生牛肉", "Raw hornox"), icon: Tile::RawBeef, kind: I::Food(2), stack: 64, tab: 3 },
        it::COOKED_BEEF => ItemDef { name: t("熟牛肉", "Hornox steak"), icon: Tile::CookedBeef, kind: I::Food(8), stack: 64, tab: 3 },
        it::APPLE => ItemDef { name: t("苹果", "Apple"), icon: Tile::Apple, kind: I::Food(4), stack: 64, tab: 3 },
        it::BREAD => ItemDef { name: t("面包", "Bread"), icon: Tile::Bread, kind: I::Food(5), stack: 64, tab: 3 },
        it::WHEAT => plain(t("小麦", "Wheat"), Tile::WheatItem, 3),
        it::SEEDS => ItemDef { name: t("小麦种子", "Wheat seeds"), icon: Tile::Seeds, kind: I::Seeds, stack: 64, tab: 3 },
        it::MOSS => plain(t("苔藓", "Moss"), Tile::Moss, 4),
        it::GLOWDUST => plain(t("萤粉", "Glowdust"), Tile::Glowdust, 4),
        it::CLAY_BALL => plain(t("黏土球", "Clay ball"), Tile::ClayBall, 4),
        it::BRICK => plain(t("砖", "Brick"), Tile::BrickItem, 4),
        it::ARROW => ItemDef { name: t("箭", "Arrow"), icon: Tile::Arrow, kind: I::Arrow, stack: 64, tab: 0 },
        it::BOW => ItemDef { name: t("弓", "Bow"), icon: Tile::Bow, kind: I::Bow, stack: 1, tab: 0 },
        it::SHEARS => ItemDef { name: t("剪刀", "Shears"), icon: Tile::Shears, kind: I::Shears, stack: 1, tab: 0 },
        it::BUCKET => ItemDef { name: t("桶", "Bucket"), icon: Tile::Bucket, kind: I::Bucket(b::AIR), stack: 16, tab: 0 },
        it::WATER_BUCKET => ItemDef { name: t("水桶", "Water bucket"), icon: Tile::WaterBucket, kind: I::Bucket(b::WATER), stack: 1, tab: 0 },
        it::LAVA_BUCKET => ItemDef { name: t("岩浆桶", "Lava bucket"), icon: Tile::LavaBucket, kind: I::Bucket(b::LAVA), stack: 1, tab: 0 },
        it::DOOR => ItemDef { name: t("木门", "Door"), icon: Tile::DoorItem, kind: I::Door, stack: 64, tab: 2 },
        it::BED => ItemDef { name: t("床", "Bed"), icon: Tile::BedItem, kind: I::Bed, stack: 1, tab: 2 },
        id if (it::TOOL..it::TOOL + 25).contains(&id) => {
            let (m, k) = (((id - it::TOOL) / 5) as usize, ((id - it::TOOL) % 5) as usize);
            let kind = [ToolKind::Pick, ToolKind::Axe, ToolKind::Shovel, ToolKind::Sword, ToolKind::Hoe][k];
            let icons = [Tile::PickWood, Tile::AxeWood, Tile::ShovelWood, Tile::SwordWood, Tile::HoeWood];
            let icon = Tile::ALL[icons[k] as usize + m];
            let damage = match kind {
                ToolKind::Sword => SWORD[m],
                ToolKind::Axe => SWORD[m] - 1.0,
                _ => 2.0 + m as f32 * 0.5,
            };
            ItemDef {
                name: TOOL_NAMES[m][k],
                icon,
                kind: I::Tool { kind, tier: m as u8 + 1, durability: DURABILITY[m], speed: SPEED[m], damage },
                stack: 1,
                tab: 0,
            }
        }
        id if (it::ARMOR..it::END).contains(&id) => {
            let (m, s) = (((id - it::ARMOR) / 4) as usize, ((id - it::ARMOR) % 4) as usize);
            let icons = [Tile::HelmLeather, Tile::ChestLeather, Tile::LegsLeather, Tile::BootsLeather];
            ItemDef {
                name: ARMOR_NAMES[m][s],
                icon: Tile::ALL[icons[s] as usize + m],
                kind: I::Armor { slot: s as u8, points: ARMOR_POINTS[m][s], durability: ARMOR_DURABILITY[m] },
                stack: 1,
                tab: 0,
            }
        }
        _ => return None,
    })
}

pub fn tool_id(material: u16, kind: ToolKind) -> u16 {
    let k = match kind {
        ToolKind::Pick => 0,
        ToolKind::Axe => 1,
        ToolKind::Shovel => 2,
        ToolKind::Sword => 3,
        _ => 4,
    };
    it::TOOL + material * 5 + k
}

pub fn armor_id(material: u16, slot: u16) -> u16 {
    it::ARMOR + material * 4 + slot
}

pub fn item_name(id: u16) -> &'static str {
    item(id).map_or("?", |d| d.name.get())
}

pub fn max_durability(id: u16) -> u16 {
    match item(id).map(|d| d.kind) {
        Some(ItemKind::Tool { durability, .. }) | Some(ItemKind::Armor { durability, .. }) => durability,
        Some(ItemKind::Bow) => 300,
        Some(ItemKind::Shears) => 200,
        _ => 0,
    }
}

// ---------------------------------------------------------------- recipes

pub struct Recipe {
    pub out: u16,
    pub count: u8,
    pub ins: &'static [(u16, u8)],
    pub bench: bool,
}

const fn r(out: u16, count: u8, ins: &'static [(u16, u8)], bench: bool) -> Recipe {
    Recipe { out, count, ins, bench }
}

const P: u16 = it::ANY_PLANKS;
const STK: u16 = it::STICK;
const fn bl(id: u8) -> u16 {
    id as u16
}
const fn tool(m: u16, k: u16) -> u16 {
    it::TOOL + m * 5 + k
}
const fn arm(m: u16, s: u16) -> u16 {
    it::ARMOR + m * 4 + s
}

pub static RECIPES: &[Recipe] = &[
    r(bl(b::PLANKS_OAK), 4, &[(bl(b::LOG_OAK), 1)], false),
    r(bl(b::PLANKS_BIRCH), 4, &[(bl(b::LOG_BIRCH), 1)], false),
    r(bl(b::PLANKS_PINE), 4, &[(bl(b::LOG_PINE), 1)], false),
    r(STK, 4, &[(P, 2)], false),
    r(bl(b::WORKBENCH), 1, &[(P, 4)], false),
    r(bl(b::TORCH), 4, &[(it::COAL, 1), (STK, 1)], false),
    // Tools at a workbench: wood, stone, copper, iron, crystal.
    r(tool(0, 0), 1, &[(P, 3), (STK, 2)], true),
    r(tool(0, 1), 1, &[(P, 3), (STK, 2)], true),
    r(tool(0, 2), 1, &[(P, 1), (STK, 2)], true),
    r(tool(0, 3), 1, &[(P, 2), (STK, 1)], true),
    r(tool(0, 4), 1, &[(P, 2), (STK, 2)], true),
    r(tool(1, 0), 1, &[(bl(b::COBBLE), 3), (STK, 2)], true),
    r(tool(1, 1), 1, &[(bl(b::COBBLE), 3), (STK, 2)], true),
    r(tool(1, 2), 1, &[(bl(b::COBBLE), 1), (STK, 2)], true),
    r(tool(1, 3), 1, &[(bl(b::COBBLE), 2), (STK, 1)], true),
    r(tool(1, 4), 1, &[(bl(b::COBBLE), 2), (STK, 2)], true),
    r(tool(2, 0), 1, &[(it::INGOT_COPPER, 3), (STK, 2)], true),
    r(tool(2, 1), 1, &[(it::INGOT_COPPER, 3), (STK, 2)], true),
    r(tool(2, 2), 1, &[(it::INGOT_COPPER, 1), (STK, 2)], true),
    r(tool(2, 3), 1, &[(it::INGOT_COPPER, 2), (STK, 1)], true),
    r(tool(2, 4), 1, &[(it::INGOT_COPPER, 2), (STK, 2)], true),
    r(tool(3, 0), 1, &[(it::INGOT_IRON, 3), (STK, 2)], true),
    r(tool(3, 1), 1, &[(it::INGOT_IRON, 3), (STK, 2)], true),
    r(tool(3, 2), 1, &[(it::INGOT_IRON, 1), (STK, 2)], true),
    r(tool(3, 3), 1, &[(it::INGOT_IRON, 2), (STK, 1)], true),
    r(tool(3, 4), 1, &[(it::INGOT_IRON, 2), (STK, 2)], true),
    r(tool(4, 0), 1, &[(it::CRYSTAL, 3), (STK, 2), (it::INGOT_GOLD, 1)], true),
    r(tool(4, 1), 1, &[(it::CRYSTAL, 3), (STK, 2), (it::INGOT_GOLD, 1)], true),
    r(tool(4, 2), 1, &[(it::CRYSTAL, 1), (STK, 2), (it::INGOT_GOLD, 1)], true),
    r(tool(4, 3), 1, &[(it::CRYSTAL, 2), (STK, 1), (it::INGOT_GOLD, 1)], true),
    r(tool(4, 4), 1, &[(it::CRYSTAL, 2), (STK, 2), (it::INGOT_GOLD, 1)], true),
    r(it::BOW, 1, &[(STK, 3), (it::FEATHER, 1), (bl(b::WOOL), 1)], true),
    r(it::ARROW, 4, &[(it::FLINT, 1), (STK, 1), (it::FEATHER, 1)], true),
    r(it::SHEARS, 1, &[(it::INGOT_IRON, 2)], true),
    r(it::BUCKET, 1, &[(it::INGOT_IRON, 3)], true),
    r(arm(0, 0), 1, &[(it::LEATHER, 5)], true),
    r(arm(0, 1), 1, &[(it::LEATHER, 8)], true),
    r(arm(0, 2), 1, &[(it::LEATHER, 7)], true),
    r(arm(0, 3), 1, &[(it::LEATHER, 4)], true),
    r(arm(1, 0), 1, &[(it::INGOT_IRON, 5)], true),
    r(arm(1, 1), 1, &[(it::INGOT_IRON, 8)], true),
    r(arm(1, 2), 1, &[(it::INGOT_IRON, 7)], true),
    r(arm(1, 3), 1, &[(it::INGOT_IRON, 4)], true),
    r(arm(2, 0), 1, &[(it::CRYSTAL, 5)], true),
    r(arm(2, 1), 1, &[(it::CRYSTAL, 8)], true),
    r(arm(2, 2), 1, &[(it::CRYSTAL, 7)], true),
    r(arm(2, 3), 1, &[(it::CRYSTAL, 4)], true),
    // Blocks.
    r(bl(b::FURNACE), 1, &[(bl(b::COBBLE), 8)], true),
    r(bl(b::CHEST), 1, &[(P, 8)], true),
    r(bl(b::STONEBRICK), 4, &[(bl(b::STONE), 4)], true),
    r(bl(b::MOSSBRICK), 1, &[(bl(b::STONEBRICK), 1), (it::MOSS, 1)], true),
    r(bl(b::BRICK), 1, &[(it::BRICK, 4)], true),
    r(bl(b::SANDSTONE), 1, &[(bl(b::SAND), 4)], false),
    r(bl(b::IRON_BLOCK), 1, &[(it::INGOT_IRON, 9)], true),
    r(bl(b::GOLD_BLOCK), 1, &[(it::INGOT_GOLD, 9)], true),
    r(bl(b::CRYSTAL_BLOCK), 1, &[(it::CRYSTAL, 9)], true),
    r(it::CRYSTAL, 1, &[(it::SHARD, 4)], false),
    r(it::INGOT_IRON, 9, &[(bl(b::IRON_BLOCK), 1)], false),
    r(it::INGOT_GOLD, 9, &[(bl(b::GOLD_BLOCK), 1)], false),
    // Decor.
    r(bl(b::LAMP), 1, &[(it::GLOWDUST, 4)], false),
    r(bl(b::LADDER), 3, &[(STK, 7)], true),
    r(bl(b::FENCE), 3, &[(P, 2), (STK, 4)], true),
    r(it::DOOR, 1, &[(P, 6)], true),
    r(it::BED, 1, &[(it::ANY_WOOL, 3), (P, 3)], true),
    r(bl(b::SLAB_STONE), 6, &[(bl(b::STONEBRICK), 3)], true),
    r(bl(b::SLAB_WOOD), 6, &[(P, 3)], true),
    r(bl(b::WOOL), 1, &[(bl(b::WOOL_GREY), 1), (it::FEATHER, 1)], false),
    // Food.
    r(it::BREAD, 1, &[(it::WHEAT, 3)], false),
    // Misc.
    r(it::SEEDS, 1, &[(it::WHEAT, 1)], false),
];

/// Whether `have` satisfies the ingredient `want` (groups included).
pub fn ingredient_matches(want: u16, have: u16) -> bool {
    match want {
        it::ANY_PLANKS => is_planks(have),
        it::ANY_LOG => have < 256 && is_log(have as u8),
        it::ANY_WOOL => is_wool(have),
        _ => want == have,
    }
}

pub fn ingredient_name(id: u16) -> &'static str {
    match id {
        it::ANY_PLANKS => t("木板", "Planks").get(),
        it::ANY_LOG => t("原木", "Logs").get(),
        it::ANY_WOOL => t("羊毛", "Wool").get(),
        _ => item_name(id),
    }
}

/// The ingredient's own icon item (for groups, the first member).
pub fn ingredient_icon(id: u16) -> u16 {
    match id {
        it::ANY_PLANKS => b::PLANKS_OAK as u16,
        it::ANY_LOG => b::LOG_OAK as u16,
        it::ANY_WOOL => b::WOOL as u16,
        _ => id,
    }
}

/// What a furnace makes of an item.
pub fn smelt(id: u16) -> Option<u16> {
    Some(match id {
        x if x == b::ORE_COPPER as u16 => it::INGOT_COPPER,
        x if x == b::ORE_IRON as u16 => it::INGOT_IRON,
        x if x == b::ORE_GOLD as u16 => it::INGOT_GOLD,
        x if x == b::SAND as u16 => b::GLASS as u16,
        x if x == b::COBBLE as u16 => b::STONE as u16,
        x if x < 256 && is_log(x as u8) => it::COAL,
        it::RAW_BIRD => it::COOKED_BIRD,
        it::RAW_BEEF => it::COOKED_BEEF,
        it::CLAY_BALL => it::BRICK,
        _ => return None,
    })
}

/// How many items a unit of fuel smelts.
pub fn fuel(id: u16) -> f32 {
    match id {
        it::COAL => 8.0,
        it::LAVA_BUCKET => 100.0,
        it::STICK => 0.5,
        x if x < 256 && (is_log(x as u8) || is_planks(x)) => 1.5,
        x if x < 256 && matches!(x as u8, b::SAP_OAK | b::SAP_BIRCH | b::SAP_PINE) => 0.5,
        x if x < 256 && matches!(x as u8, b::WORKBENCH | b::CHEST | b::FENCE | b::LADDER | b::SLAB_WOOD) => 1.5,
        _ => 0.0,
    }
}

/// Seconds a furnace takes per item.
pub const SMELT_SECONDS: f32 = 8.0;

// ---------------------------------------------------------------- journal

pub struct Milestone {
    pub name: Text,
    pub hint: Text,
}

const fn m(name: Text, hint: Text) -> Milestone {
    Milestone { name, hint }
}

pub const CHAPTERS: [(Text, std::ops::Range<usize>); 5] = [
    (t("第一天", "Day one"), 0..6),
    (t("地下", "Underground"), 6..11),
    (t("家园", "Home"), 11..17),
    (t("远行", "Far and wide"), 17..21),
    (t("大师", "Master"), 21..25),
];

pub static MILESTONES: [Milestone; 25] = [
    m(t("砍下第一块原木", "Chop your first log"), t("对着树干按住 R2。", "Hold R2 on a tree trunk.")),
    m(t("做一张工作台", "Make a workbench"), t("把原木做成木板，四块木板做一张工作台。", "Turn logs into planks; four planks make a workbench.")),
    m(t("做一把木镐", "Make a wooden pickaxe"), t("站在工作台旁边，打开背包（X）选木镐。", "Stand by the workbench, open the inventory (X) and pick the wooden pickaxe.")),
    m(t("挖到石头", "Mine some stone"), t("用镐挖石头，会得到碎石。", "Mine stone with a pickaxe to get cobblestone.")),
    m(t("点亮第一支火把", "Light your first torch"), t("煤炭加木棍做火把，用 L2 插在地上或墙上。", "Coal and a stick make torches; place one with L2.")),
    m(t("熬过第一个夜晚", "Survive the first night"), t("天黑前搭好屋子，或者点亮周围。", "Build a shelter before dark, or light up around you.")),
    m(t("挖到煤", "Find coal"), t("煤矿石常见于山坡和浅层洞穴。", "Coal ore shows on hillsides and in shallow caves.")),
    m(t("炼出第一块铜锭", "Smelt a copper ingot"), t("铜矿石放进熔炉，下面加燃料。", "Put copper ore in a furnace with fuel below.")),
    m(t("炼出第一块铁锭", "Smelt an iron ingot"), t("铁矿石要用石镐以上才挖得下来。", "Iron ore needs a stone pickaxe or better.")),
    m(t("下到 y=10 以下", "Go below y=10"), t("往下挖，小心岩浆。", "Dig down, and watch out for lava.")),
    m(t("找到晶石", "Find a crystal"), t("晶石在 y=16 以下，要用铁镐挖。", "Crystals lie below y=16 and need an iron pickaxe.")),
    m(t("装一扇门", "Hang a door"), t("六块木板做一扇门。", "Six planks make a door.")),
    m(t("造一个箱子", "Build a chest"), t("八块木板在工作台做箱子。", "Eight planks make a chest at a workbench.")),
    m(t("在床上睡一觉", "Sleep in a bed"), t("三块羊毛加三块木板做床，夜里躺上去。", "Three wool and three planks make a bed; use it at night.")),
    m(t("收获小麦", "Harvest wheat"), t("锄地，种下种子，等它长成金黄色。", "Hoe the soil, plant seeds and wait until it turns gold.")),
    m(t("烤出面包", "Bake bread"), t("三份小麦做一个面包。", "Three wheat make a loaf.")),
    m(t("让两只动物生下幼崽", "Breed two animals"), t("拿着小麦对两只同种动物按 L2。", "Hold wheat and use it on two animals of a kind.")),
    m(t("六个群系都去过", "Visit all six biomes"), t("草原、森林、针叶林、雪原、沙漠、海洋。", "Plains, forest, taiga, snowfield, desert and ocean.")),
    m(t("站到 y=110 以上", "Stand above y=110"), t("爬上最高的山顶。", "Climb the tallest peak.")),
    m(t("用弓射中灯笼灵", "Shoot a lanternwisp"), t("按住 L2 拉弓，松开放箭。", "Hold L2 to draw, release to shoot.")),
    m(t("穿上全套铁护甲", "Wear full iron armor"), t("头盔、胸甲、护腿、靴子各一件。", "A helmet, chestplate, leggings and boots.")),
    m(t("三种敌对生物各打败一只", "Defeat each hostile creature"), t("苔行者、晶刺虫、灯笼灵。", "Mossling, shardmite and lanternwisp.")),
    m(t("做出萤灯", "Make a glow lamp"), t("四份萤粉做一盏萤灯。", "Four glowdust make a glow lamp.")),
    m(t("做齐一套晶石工具", "Make every crystal tool"), t("晶石镐、斧、铲、剑、锄。", "Crystal pickaxe, axe, shovel, sword and hoe.")),
    m(t("穿上全套晶石护甲", "Wear full crystal armor"), t("最硬的护甲。", "The toughest armor there is.")),
];

/// Where a door's panel lies (0 +x, 1 −x, 2 +z, 3 −z edge of its block)
/// for its state: the facing it was placed with, turned a quarter (+x → +z →
/// −x → −z) when it is open.
pub fn door_panel(state: u8) -> u8 {
    const OPEN: [u8; 4] = [2, 3, 1, 0];
    let facing = state & 3;
    if state & 4 != 0 {
        OPEN[facing as usize]
    } else {
        facing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_makes_a_real_item_from_real_items() {
        for rc in RECIPES {
            assert!(item(rc.out).is_some(), "recipe output {} is unknown", rc.out);
            for (id, n) in rc.ins {
                assert!(*n > 0);
                assert!(*id >= 0xF000 || item(*id).is_some(), "ingredient {id} is unknown");
            }
        }
    }

    #[test]
    fn every_tool_and_armor_has_a_name_and_icon() {
        for id in it::TOOL..it::TOOL + 25 {
            assert!(item(id).is_some());
        }
        for id in it::ARMOR..it::END {
            assert!(item(id).is_some());
        }
        assert_eq!(BLOCKS.len(), b::COUNT);
    }
}
