//! Interface strings in Simplified Chinese and English.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// The language the system asks for: English unless `GIZLET_LANG` (or `LANG`) is Chinese.
pub fn system_english() -> bool {
    let lang = std::env::var("GIZLET_LANG").or_else(|_| std::env::var("LANG")).unwrap_or_default();
    !lang.to_ascii_lowercase().starts_with("zh")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub zh: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(zh: &'static str, en: &'static str) -> Text {
        Text { zh, en }
    }
    pub fn get(self) -> &'static str {
        if english() {
            self.en
        } else {
            self.zh
        }
    }
}

pub const fn t(zh: &'static str, en: &'static str) -> Text {
    Text::new(zh, en)
}

/// `s` with each `{}` replaced by the next value.
pub fn fill(s: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut it = values.iter();
    let mut rest = s;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(v) = it.next() {
            out.push_str(&v.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

pub const TITLE_SUB: Text = t("原创方块生存沙盒", "An original block survival sandbox");
pub const PLAY: Text = t("开始游戏", "Play");
pub const SETTINGS: Text = t("设置", "Settings");
pub const WORLDS: Text = t("选择世界", "Choose a world");
pub const NEW_WORLD: Text = t("新建世界", "New world");
pub const NO_WORLDS: Text = t("还没有世界，新建一个吧", "No worlds yet. Create one");
pub const CONTINUE: Text = t("继续", "Continue");
pub const RENAME: Text = t("改名", "Rename");
pub const COPY: Text = t("复制", "Copy");
pub const DELETE: Text = t("删除", "Delete");
pub const CONFIRM_DELETE: Text = t("确认删除", "Delete?");
pub const COPY_OF: Text = t("{} 副本", "{} copy");
pub const WORLD_N: Text = t("世界 {}", "World {}");
pub const NAME: Text = t("名称", "Name");
pub const SEED: Text = t("种子", "Seed");
pub const SEED_RANDOM: Text = t("随机", "Random");
pub const MODE: Text = t("模式", "Mode");
pub const SURVIVAL: Text = t("生存", "Survival");
pub const CREATIVE: Text = t("创造", "Creative");
pub const DIFFICULTY: Text = t("难度", "Difficulty");
pub const PEACEFUL: Text = t("和平", "Peaceful");
pub const NORMAL: Text = t("普通", "Normal");
pub const HARD: Text = t("困难", "Hard");
pub const LOOK: Text = t("外观", "Look");
pub const CREATE: Text = t("创建世界", "Create world");
pub const BACK: Text = t("返回", "Back");
pub const GENERATING: Text = t("正在生成世界", "Generating the world");
pub const LOADING: Text = t("正在载入世界", "Loading the world");
pub const PAUSED: Text = t("暂停", "Paused");
pub const RESUME: Text = t("继续游戏", "Resume");
pub const JOURNAL: Text = t("手册", "Journal");
pub const SAVE_QUIT: Text = t("存档并退出", "Save and quit");
pub const SAVED: Text = t("已存档", "Saved");
pub const SAVE_FAILED: Text = t("存档失败：{}", "Saving failed: {}");
pub const READ_FAILED: Text = t("有一块世界读不出来（{}），先不载入，过会儿再试", "Part of the world could not be read ({}); it stays out and is tried again");
pub const PLAYER_UNREADABLE: Text = t("读不出玩家存档（{}），这个世界先不打开", "The player's save could not be read ({}); the world stays closed");
pub const RECOVER_FAILED: Text = t("上次存档没写完，现在也补不上：{}", "The last save could not be finished: {}");
pub const YOU_DIED: Text = t("你倒下了", "You died");
pub const RESPAWN: Text = t("重生", "Respawn");
pub const TO_TITLE: Text = t("回到标题", "Back to title");
pub const DIED_ITEMS: Text = t("物品掉在了原地，5 分钟内回去捡", "Your items are where you fell for 5 minutes");
pub const INVENTORY: Text = t("背包", "Inventory");
pub const CRAFTING: Text = t("合成", "Crafting");
pub const NEAR_BENCH: Text = t("在工作台旁", "At a workbench");
pub const NO_BENCH: Text = t("走到工作台旁能做更多", "Stand by a workbench to make more");
pub const HAVE: Text = t("背包里有：{}", "You have: {}");
pub const CRAFT_ONE: Text = t("合成 1 个", "Craft one");
pub const CRAFT_HOLD: Text = t("按住连续合成", "Hold to keep crafting");
pub const CRAFT_MAX: Text = t("能做几个做几个", "Craft all you can");
pub const SWITCH_TAB: Text = t("切换分类", "Switch tab");
pub const CLOSE: Text = t("关闭", "Close");
pub const MOVE_ITEM: Text = t("拿起或放下", "Pick up or put down");
pub const HALF: Text = t("拿一半、放一个", "Take half, put one");
pub const QUICK_MOVE: Text = t("移到另一栏", "Move across");
pub const CHEST: Text = t("箱子", "Chest");
pub const FURNACE: Text = t("熔炉", "Furnace");
pub const INPUT: Text = t("原料", "Input");
pub const FUEL: Text = t("燃料", "Fuel");
pub const OUTPUT: Text = t("成品", "Output");
pub const PALETTE: Text = t("所有物品", "All items");
pub const TABS: [Text; 5] = [t("工具", "Tools"), t("方块", "Blocks"), t("装饰", "Decor"), t("食物", "Food"), t("杂项", "Misc")];
pub const DURABILITY: Text = t("耐久 {}", "Durability {}");
pub const SPEED: Text = t("挖掘速度 ×{}", "Mining speed ×{}");
pub const DAMAGE: Text = t("伤害 {}", "Damage {}");
pub const RESTORES: Text = t("恢复饱食 {}", "Restores {} hunger");
pub const ARMOR_PTS: Text = t("护甲 {}", "Armor {}");
pub const MILESTONE: Text = t("达成里程碑", "Milestone");
pub const SWITCH_CHAPTER: Text = t("切换章节", "Switch chapter");
pub const CHAPTER: Text = t("第 {} 章", "Chapter {}");
pub const DONE_OF: Text = t("已达成 {}/{}", "{} of {} done");
pub const SLEEP_NO: Text = t("只能在夜里睡觉", "You can only sleep at night");
pub const SLEEP_MONSTERS: Text = t("附近有怪物，睡不着", "You can't sleep with monsters nearby");
pub const SPAWN_SET: Text = t("重生点已设在床边", "Respawn point set");
pub const FLY_ON: Text = t("飞行", "Flying");
pub const DAY_N: Text = t("第 {} 天", "Day {}");
pub const VIEW_DISTANCE: Text = t("视距", "View distance");
pub const FOV: Text = t("视野", "Field of view");
pub const SENSITIVITY: Text = t("视角灵敏度", "Look sensitivity");
pub const INVERT_Y: Text = t("反转 Y 轴", "Invert Y");
pub const BOBBING: Text = t("视角晃动", "View bobbing");
pub const AUTO_SPRINT: Text = t("自动冲刺", "Auto sprint");
pub const MUSIC: Text = t("音乐音量", "Music volume");
pub const SOUND: Text = t("音效音量", "Sound volume");
pub const LANGUAGE: Text = t("语言", "Language");
pub const LANG_NAME: Text = t("简体中文", "English");
pub const TARGET_NAMES: Text = t("准星名称提示", "Show target names");
pub const MOUNT: Text = t("L2 骑马", "L2 Ride");
pub const CLOSER: Text = t("再靠近小马一点", "Move closer to the pony");
pub const NO_ROOM: Text = t("这里太挤，换个空旷的地方上马", "Find more room to mount");
pub const DISMOUNT: Text = t("下马", "Dismount");
pub const JUMP: Text = t("跳跃", "Jump");
pub const HOLD_SELECT: Text = t("长按 Select 查看", "Hold Select for info");
pub const AIM_CLOSER: Text = t("请对准近处的方块或生物", "Aim at a nearby block or creature");
pub const PERMANENT: Text = t("无法挖掘", "Unbreakable");
pub const CREATIVE_BREAK: Text = t("创造模式 · 立即破坏", "Creative · Instant break");
pub const NEED_PICK: Text = t("采集至少需要", "Minimum tool");
pub const AXE_FAST: Text = t("用斧头更快", "Faster with an axe");
pub const SHOVEL_FAST: Text = t("用铲子更快", "Faster with a shovel");
pub const BY_HAND: Text = t("可徒手破坏", "Break by hand");
pub const PASSIVE: Text = t("温和生物", "Passive");
pub const HOSTILE: Text = t("敌对生物", "Hostile");
pub const PERF: Text = t("性能面板", "Performance panel");
pub const ON: Text = t("开", "On");
pub const OFF: Text = t("关", "Off");
pub const CHUNKS: Text = t("{} 区块", "{} chunks");
pub const CHOOSE: Text = t("选择", "Choose");
pub const CHANGE: Text = t("调整", "Change");
pub const CONFIRM: Text = t("确认", "Confirm");
pub const LOCKED_RECIPE: Text = t("还没见过的材料：{}", "Not found yet: {}");
pub const NEED_BENCH: Text = t("需要工作台", "Needs a workbench");
pub const DRAW_BOW: Text = t("拉弓", "Draw");
pub const QUIT_HINT: Text = t("按 FN 退出游戏", "Press FN to quit");
pub const KEYBOARD_HINT: Text = t("改名：方向键选字，A 输入，B 删除，Start 完成", "Rename: D-pad picks, A types, B deletes, Start finishes");

/// One practical tip for each block, using the state of the targeted cell.
pub fn block_use(id: u8, state: u8) -> Text {
    use crate::content::b::*;
    match id {
        STONE => t("采集得到碎石，可用来做石制工具和熔炉。", "Drops cobblestone for stone tools and furnaces."),
        GRASS | SNOWY_GRASS | DIRT => t("清空上方，手持锄头按 L2 开垦成耕地。", "Clear the space above, then use a hoe with L2 to till it."),
        SAND => t("放进熔炉烧成玻璃，也能用 4 个沙子合成砂岩。", "Smelt into glass or craft 4 sand into sandstone."),
        GRAVEL => t("采集时有一成概率得到燧石。", "Mining gravel has a 10% chance to yield flint."),
        SNOW => t("用来铺雪地或搭建白色屋顶。", "Build a snowy path or a white roof."),
        ICE => t("生存模式下打破冰会留下水。", "Breaking ice in Survival leaves water behind."),
        BEDROCK => t("位于世界底部，无法继续向下挖。", "The bottom of the world. You cannot dig any deeper."),
        WATER => t("能灌溉附近的耕地，用空桶可以取水。", "Hydrates nearby farmland. Scoop up a source with a bucket."),
        LAVA => t("触碰会着火。装进桶后可作为熔炉燃料。", "Burns on contact. A lava bucket can fuel a furnace."),
        COBBLE => t("用 8 个碎石合成熔炉，也可以烧成石头。", "Craft 8 into a furnace or smelt into stone."),
        CLAY => t("采集得到 4 个黏土球，放进熔炉烧成砖。", "Drops 4 clay balls. Smelt them into bricks."),
        LOG_OAK | LOG_BIRCH | LOG_PINE => t("打开背包可合成 4 块木板，也能放进熔炉烧成煤。", "Craft into 4 planks in your inventory or smelt into coal."),
        LEAVES_OAK => t("有机会掉落橡树苗和苹果。", "May drop oak saplings and apples."),
        LEAVES_BIRCH | LEAVES_PINE => t("有机会掉落树苗。移除附近的原木后树叶会逐渐消失。", "May drop saplings. Natural leaves decay away from logs."),
        PLANKS_OAK | PLANKS_BIRCH | PLANKS_PINE => t("用 2 块木板合成木棍，4 块合成工作台。", "Use 2 planks for sticks or 4 for a workbench."),
        ORE_COAL => t("掉落的煤能合成火把，也能在熔炉里烧炼 8 件物品。", "Coal makes torches and fuels 8 furnace smelts."),
        ORE_COPPER => t("在熔炉中炼成铜锭，可制作铜制工具。", "Smelt into copper ingots to make copper tools."),
        ORE_IRON => t("在熔炉中炼成铁锭，可制作工具、护甲和桶。", "Smelt into iron ingots for tools, armor and buckets."),
        ORE_GOLD => t("在熔炉中炼成金锭，可用来制作晶石工具。", "Smelt into gold ingots for crystal tools."),
        ORE_CRYSTAL => t("采集得到晶石，可制作晶石工具和护甲。", "Drops crystals for tools and armor."),
        WORKBENCH => t("按 L2 打开工作台，合成工具、护甲和家具。", "Press L2 to craft tools, armor and furniture."),
        FURNACE => t("按 L2 打开熔炉，放入原料和燃料来炼矿或烤食物。", "Press L2 and add fuel to smelt ore or cook food."),
        CHEST => t("按 L2 存取物品。箱子有 27 格，拆掉后物品会掉出来。", "Press L2 for 27 storage slots. Breaking it spills the contents."),
        GLASS => t("用来做透光的窗户。打碎后不会掉落玻璃。", "Build windows that let light through. Glass breaks without drops."),
        STONEBRICK => t("用来砌墙，也能合成石台阶或苔石砖。", "Build walls or craft stone slabs and mossy bricks."),
        BRICK | MOSSBRICK | SANDSTONE | BASALT => t("可用来砌墙、铺路或搭建地基。", "Build walls, paths or foundations."),
        LAMP => t("能照亮四周，可直接嵌进墙壁或地板。", "Lights its surroundings. Set it into a wall or floor."),
        WOOL | WOOL_GREY | WOOL_BROWN | WOOL_BLACK => t("任意颜色的羊毛 3 块加木板 3 块，可以在工作台做床。", "Craft a bed with 3 wool of any color and 3 planks."),
        FARMLAND if state & 1 != 0 => t("土壤湿润，小麦长得更快。拿种子对准顶面按 L2 播种。", "Wet soil speeds growth. Use seeds on top with L2."),
        FARMLAND => t("土壤干燥。在 4 格内引水灌溉，手持种子按 L2 播种。", "Dry soil. Bring water within 4 blocks and use seeds with L2."),
        TORCH => t("放在地面或墙上照明，减少暗处出现的怪物。", "Light up floors or walls to keep monsters from spawning."),
        LADDER => t("贴着梯子按住跳跃键往上爬，按住潜行键停在原处。", "Hold jump to climb up or sneak to stay in place."),
        DOOR if state & 4 != 0 => t("门开着。按 L2 关门。", "Open. Press L2 to close the door."),
        DOOR => t("门关着。按 L2 开门。", "Closed. Press L2 to open the door."),
        FENCE => t("可围出牧场。栅栏高一格半，普通跳跃翻不过去。", "Build a pen. Fences stand one and a half blocks tall."),
        BED => t("夜间附近没有怪物时按 L2 入睡，并设置重生点。", "Press L2 at night to sleep and set your spawn when safe."),
        SLAB_STONE | SLAB_WOOD => t("半格高，适合铺台阶和屋檐。", "A half-height block for steps and eaves."),
        TALL_GRASS => t("打掉高草有机会得到小麦种子，可种在耕地上。", "May drop wheat seeds to plant on farmland."),
        DAISY | BLUEBELL | EMBER => t("可采下移植到草方块、泥土或耕地上。", "Pick and replant on grass, dirt or farmland."),
        SAP_OAK | SAP_BIRCH | SAP_PINE => t("种在土上，留出上方空间和充足的日光就能长成树。", "Plant in soil with daylight and room above to grow a tree."),
        WHEAT if state & 3 == 3 => t("小麦已成熟。按 R2 收获小麦和种子。", "Ripe. Press R2 to harvest wheat and seeds."),
        WHEAT => t("小麦还没成熟，现在只会掉种子。保持光照和土壤湿润。", "Unripe. Only seeds drop now. Keep the soil lit and watered."),
        CACTUS => t("沙漠植物，可以用来布置庭院。", "A desert plant for decorating a garden."),
        GOLD_BLOCK => t("可在背包里拆成 9 个金锭。", "Craft back into 9 gold ingots in your inventory."),
        IRON_BLOCK => t("可在背包里拆成 9 个铁锭。", "Craft back into 9 iron ingots in your inventory."),
        CRYSTAL_BLOCK => t("由 9 个晶石合成，放置后会发出微光。", "Crafted from 9 crystals. Gives off a soft glow."),
        DEAD_BUSH => t("打掉枯灌木能得到木棍。", "Break the bush for a stick."),
        _ => AIM_CLOSER,
    }
}

pub fn creature_use(kind: crate::mobs::Kind) -> Text {
    use crate::mobs::Kind::*;
    match kind {
        Puffbird | Hornox => t("手持小麦可以吸引它，按 L2 喂食两只成年的同类可繁殖。", "Lure with wheat. Feed two adults of the same kind with L2."),
        Fluffle => t("手持剪刀，对准长出羊毛的成年毛团按 L2 剪毛。", "Use shears with L2 on a woolly adult to collect wool."),
        Mossling => t("常在夜间出没，阳光下会燃烧。", "Comes out at night and burns in sunlight."),
        Shardmite => t("出没在深洞中，掉落的晶屑可合成晶石。", "Lives in deep caves. Its shards can be crafted into crystals."),
        Wisp => t("夜里在空中游荡，掉落的萤粉可以合成萤灯。", "Floats at night. Use its glowdust to craft glow lamps."),
        Cat => t("竖着尾巴的小猫，常在草原和森林里散步。", "Look for its upright tail in the woods and grasslands."),
        Dog => t("垂着耳朵的小狗，喜欢在草地和林间跑动。", "A floppy-eared pup that roams woods and meadows."),
        Pony => t("靠近后按 L2 骑上小马，移动和跳跃的按键不变。", "Move close and press L2 to ride. Move and jump as usual."),
    }
}
