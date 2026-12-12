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
