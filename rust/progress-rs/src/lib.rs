//! Cross-run progression: gold, inventory, equipment, quests, cleared stages (`src/progress.js`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
pub const STORAGE_KEY: &str = "nano-dnf.progress.v1";

pub const EQUIP_SLOTS: [&str; 10] = [
    "weapon", "top", "bottom", "shoulder", "belt", "shoes", "necklace", "bracelet", "ring",
    "support",
];

/// Fixed binding of the bottom-left 6 consumable quickbar slots (`1`–`6`).
/// Slot 1 = HP potion, Slot 2 = MP potion, Slot 4 = Magic Flower (`魔力之花`), Slot 6 = Resurrect Coin (`复活币`).
pub const CONSUMABLE_QUICKBAR_SLOTS: [Option<&str>; 6] = [
    Some("hpPotion"),
    Some("mpPotion"),
    None,
    Some("magicFlower"),
    None,
    Some("resurrectCoin"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemCategory {
    Consumable,
    Material,
    Profession,
    Equipment,
    Quest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeaponKind {
    #[default]
    None,
    Katana,
    Greatsword,
    ShortSword,
}

impl WeaponKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Katana => "katana",
            Self::Greatsword => "greatsword",
            Self::ShortSword => "shortsword",
        }
    }

    pub fn atk_speed_mult(self) -> f32 {
        match self {
            Self::Katana => 1.06,
            Self::Greatsword => 0.90,
            Self::ShortSword => 1.00,
            Self::None => 1.00,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: ItemCategory,
    pub price: u32,
    pub hp: u32,
    pub mp: u32,
    pub phys_atk: u32,
    pub mag_atk: u32,
    pub phys_def: u32,
    pub max_durability: u32,
    pub weapon_kind: WeaponKind,
    pub grade: &'static str,
    pub slot: Option<&'static str>,
    pub min_level: Option<u32>,
    pub jobs: &'static [&'static str],
    pub icon: Option<&'static str>,
    pub note: &'static str,
}

pub const ITEMS: [ItemSpec; 23] = [
    ItemSpec {
        id: "hpPotion",
        name: "HP 药水",
        category: ItemCategory::Consumable,
        price: 30,
        hp: 40,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "普通",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "回复 40 点生命",
    },
    ItemSpec {
        id: "mpPotion",
        name: "MP 药水",
        category: ItemCategory::Consumable,
        price: 30,
        hp: 0,
        mp: 40,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "普通",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "回复 40 点法力",
    },
    ItemSpec {
        id: "magicFlower",
        name: "魔力之花",
        category: ItemCategory::Consumable,
        price: 45,
        hp: 0,
        mp: 65,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "普通",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "雷鸣废墟掉落，回复 65 点法力",
    },
    ItemSpec {
        id: "resurrectCoin",
        name: "复活币",
        category: ItemCategory::Consumable,
        price: 500,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "稀有",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "倒地时消耗 1 枚在原地满血复活",
    },
    ItemSpec {
        id: "material",
        name: "下级硬化剂",
        category: ItemCategory::Material,
        price: 12,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "普通",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "铁匠分解与商店回收的材料",
    },
    ItemSpec {
        id: "frostCrystal",
        name: "寒气结晶",
        category: ItemCategory::Quest,
        price: 10,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "任务",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "任务材料：从雷鸣废墟冰霜哥布林身上获得",
    },
    ItemSpec {
        id: "goblinGlue",
        name: "哥布林胶水",
        category: ItemCategory::Quest,
        price: 10,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "任务",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "任务材料：从雷鸣废墟十夫长身上获得",
    },
    ItemSpec {
        id: "catFluid",
        name: "猫妖体液",
        category: ItemCategory::Quest,
        price: 10,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "任务",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "任务材料：从雷鸣废墟猫妖身上获得",
    },
    ItemSpec {
        id: "starterBlade",
        name: "生锈的铁剑",
        category: ItemCategory::Equipment,
        price: 120,
        hp: 0,
        mp: 0,
        phys_atk: 24,
        mag_atk: 18,
        phys_def: 0,
        max_durability: 30,
        weapon_kind: WeaponKind::ShortSword,
        grade: "中级",
        slot: Some("weapon"),
        min_level: None,
        jobs: &[],
        icon: None,
        note: "鬼剑士短剑，生锈的入门铁剑",
    },
    ItemSpec {
        id: "rustyBlade",
        name: "锈蚀短剑",
        category: ItemCategory::Equipment,
        price: 90,
        hp: 0,
        mp: 0,
        phys_atk: 18,
        mag_atk: 22,
        phys_def: 0,
        max_durability: 28,
        weapon_kind: WeaponKind::ShortSword,
        grade: "下级",
        slot: Some("weapon"),
        min_level: None,
        jobs: &[],
        icon: None,
        note: "精英掉落短剑",
    },
    ItemSpec {
        id: "ironGreatsword",
        name: "精炼的铁剑",
        category: ItemCategory::Equipment,
        price: 1600,
        hp: 0,
        mp: 0,
        phys_atk: 60,
        mag_atk: 44,
        phys_def: 0,
        max_durability: 35,
        weapon_kind: WeaponKind::Greatsword,
        grade: "最上级",
        slot: Some("weapon"),
        min_level: Some(5),
        jobs: &[],
        icon: None,
        note: "鬼剑士巨剑，物攻极高、挥砍略重",
    },
    ItemSpec {
        id: "syaShoulder",
        name: "破旧的蔚芽护肩",
        category: ItemCategory::Equipment,
        price: 400,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 92,
        max_durability: 30,
        weapon_kind: WeaponKind::None,
        grade: "下级",
        slot: Some("shoulder"),
        min_level: Some(5),
        jobs: &[],
        icon: None,
        note: "轻甲头肩，物理防御力 +92",
    },
    ItemSpec {
        id: "clothArmor",
        name: "粗布上衣",
        category: ItemCategory::Equipment,
        price: 80,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 36,
        max_durability: 28,
        weapon_kind: WeaponKind::None,
        grade: "下级",
        slot: Some("top"),
        min_level: None,
        jobs: &[],
        icon: None,
        note: "轻甲上衣，物理防御力 +36",
    },
    ItemSpec {
        id: "leatherNecklace",
        name: "破损的牛皮项圈",
        category: ItemCategory::Equipment,
        price: 380,
        hp: 35,
        mp: 20,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 18,
        max_durability: 25,
        weapon_kind: WeaponKind::None,
        grade: "中级",
        slot: Some("necklace"),
        min_level: Some(5),
        jobs: &[],
        icon: None,
        note: "雷鸣废墟翻牌奖励，HP+35 / MP+20",
    },
    ItemSpec {
        id: "ancientStaff",
        name: "古老的法杖",
        category: ItemCategory::Equipment,
        price: 2100,
        hp: 0,
        mp: 0,
        phys_atk: 16,
        mag_atk: 42,
        phys_def: 0,
        max_durability: 30,
        weapon_kind: WeaponKind::None,
        grade: "中级",
        slot: Some("weapon"),
        min_level: Some(3),
        jobs: &["mage", "at mage", "creator mage"],
        icon: Some("staffIcon"),
        note: "魔法师武器",
    },
    ItemSpec {
        id: "kunicTotem",
        name: "古老的库尼族图腾",
        category: ItemCategory::Equipment,
        price: 3500,
        hp: 0,
        mp: 0,
        phys_atk: 54,
        mag_atk: 30,
        phys_def: 0,
        max_durability: 32,
        weapon_kind: WeaponKind::None,
        grade: "上级",
        slot: Some("weapon"),
        min_level: Some(5),
        jobs: &["priest"],
        icon: Some("totemIcon"),
        note: "圣职者武器",
    },
    ItemSpec {
        id: "copperRing",
        name: "铜戒指",
        category: ItemCategory::Equipment,
        price: 70,
        hp: 20,
        mp: 10,
        phys_atk: 4,
        mag_atk: 0,
        phys_def: 8,
        max_durability: 25,
        weapon_kind: WeaponKind::None,
        grade: "下级",
        slot: Some("ring"),
        min_level: None,
        jobs: &[],
        icon: None,
        note: "精英掉落戒指，HP+20 / 物攻+4",
    },
    ItemSpec {
        id: "guiquanBell",
        name: "归泉之铃",
        category: ItemCategory::Equipment,
        price: 3800,
        hp: 0,
        mp: 20,
        phys_atk: 34,
        mag_atk: 64,
        phys_def: 0,
        max_durability: 35,
        weapon_kind: WeaponKind::None,
        grade: "上级",
        slot: Some("weapon"),
        min_level: Some(10),
        jobs: &["priest"],
        icon: Some("rosaryIcon"),
        note: "圣职者念珠，猛毒雷鸣废墟翻牌参考品",
    },
    ItemSpec {
        id: "steelKatana",
        name: "精钢太刀",
        category: ItemCategory::Equipment,
        price: 2200,
        hp: 0,
        mp: 0,
        phys_atk: 68,
        mag_atk: 54,
        phys_def: 0,
        max_durability: 35,
        weapon_kind: WeaponKind::Katana,
        grade: "上级",
        slot: Some("weapon"),
        min_level: Some(10),
        jobs: &[],
        icon: None,
        note: "鬼剑士 Lv.10 太刀，攻速轻快、物魔双修",
    },
    ItemSpec {
        id: "poisonScaleArmor",
        name: "毒鳞轻甲上衣",
        category: ItemCategory::Equipment,
        price: 960,
        hp: 40,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 112,
        max_durability: 32,
        weapon_kind: WeaponKind::None,
        grade: "中级",
        slot: Some("top"),
        min_level: Some(8),
        jobs: &[],
        icon: None,
        note: "猛毒雷鸣废墟轻甲上衣，物理防御力 +112 / HP +40",
    },
    ItemSpec {
        id: "antidoteHerb",
        name: "解毒草",
        category: ItemCategory::Consumable,
        price: 60,
        hp: 65,
        mp: 20,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "普通",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "猛毒雷鸣废墟草药，回复 65 HP / 20 MP",
    },
    ItemSpec {
        id: "fenrirPoisonBag",
        name: "毒猫王的毒药袋",
        category: ItemCategory::Quest,
        price: 0,
        hp: 0,
        mp: 0,
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        max_durability: 0,
        weapon_kind: WeaponKind::None,
        grade: "任务",
        slot: None,
        min_level: None,
        jobs: &[],
        icon: None,
        note: "任务材料：在猛毒雷鸣废墟击败领主毒猫王获得",
    },
    ItemSpec {
        id: "strawNecklace",
        name: "强韧的稻草项链",
        category: ItemCategory::Equipment,
        price: 820,
        hp: 25,
        mp: 20,
        phys_atk: 0,
        mag_atk: 4,
        phys_def: 12,
        max_durability: 28,
        weapon_kind: WeaponKind::None,
        grade: "中级",
        slot: Some("necklace"),
        min_level: Some(8),
        jobs: &[],
        icon: None,
        note: "Lv.8 项链，猛毒雷鸣废墟主线《毒香》奖励（防+12 / HP+25 / MP+20）",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestKind {
    Clear,
    Kill,
    Break,
    Collect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestReward {
    pub gold: u32,
    pub xp: u32,
    pub item: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub npc: &'static str,
    pub kind: QuestKind,
    pub stage: Option<&'static str>,
    pub target: Option<&'static str>,
    pub min_difficulty: Option<u8>,
    pub goal: u32,
    pub reward: QuestReward,
}

pub const QUESTS: [QuestSpec; 7] = [
    QuestSpec {
        id: "main",
        title: "通关幽暗密林深处",
        npc: "seria",
        kind: QuestKind::Clear,
        stage: Some("mirkwooddeep"),
        target: None,
        min_difficulty: None,
        goal: 1,
        reward: QuestReward {
            gold: 500,
            xp: 400,
            item: Some("starterBlade"),
        },
    },
    QuestSpec {
        id: "cats",
        title: "击杀 10 只猫妖",
        npc: "minet",
        kind: QuestKind::Kill,
        stage: None,
        target: Some("cat"),
        min_difficulty: None,
        goal: 10,
        reward: QuestReward {
            gold: 200,
            xp: 180,
            item: Some("hpPotion"),
        },
    },
    QuestSpec {
        id: "breakables",
        title: "打碎 5 个木桶/宝箱",
        npc: "gsd",
        kind: QuestKind::Break,
        stage: None,
        target: None,
        min_difficulty: None,
        goal: 5,
        reward: QuestReward {
            gold: 200,
            xp: 150,
            item: Some("mpPotion"),
        },
    },
    QuestSpec {
        id: "repairMagicCircle",
        title: "修补大魔法阵的材料",
        npc: "sharan",
        kind: QuestKind::Collect,
        stage: Some("sunderland"),
        target: None,
        min_difficulty: None,
        goal: 6,
        reward: QuestReward {
            gold: 500,
            xp: 775,
            item: Some("ironGreatsword"),
        },
    },
    QuestSpec {
        id: "poisonFragrance",
        title: "[主线] 毒香",
        npc: "gsd",
        kind: QuestKind::Collect,
        stage: Some("sunderlandpoison"),
        target: Some("penrilBoss"),
        min_difficulty: None,
        goal: 1,
        reward: QuestReward {
            gold: 600,
            xp: 1200,
            item: Some("strawNecklace"),
        },
    },
    QuestSpec {
        id: "slayerRoad4",
        title: "[主线] 鬼剑士之路 - 第四次修炼",
        npc: "gsd",
        kind: QuestKind::Kill,
        stage: Some("sunderlandpoison"),
        target: Some("kurogaru"),
        min_difficulty: None,
        goal: 6,
        reward: QuestReward {
            gold: 500,
            xp: 900,
            item: Some("steelKatana"),
        },
    },
    QuestSpec {
        id: "strongerEnemy",
        title: "[主线] 更强的敌人",
        npc: "gsd",
        kind: QuestKind::Clear,
        stage: Some("sunderlandpoison"),
        target: None,
        min_difficulty: Some(2),
        goal: 1,
        reward: QuestReward {
            gold: 600,
            xp: 1100,
            item: None,
        },
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuestState {
    Available,
    Active,
    TurnedIn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    pub state: QuestState,
    pub progress: u32,
    pub done: bool,
}

pub const STAGE_UNLOCK_CHAIN: [&str; 8] = [
    "mirkwood",
    "mirkwooddeep",
    "sunderland",
    "mirkwoodfrost",
    "sunderlandpoison",
    "grakkarak",
    "grakkarakburning",
    "sunderlanddark",
];

pub const PLAYABLE_STAGES: [&str; 4] =
    ["mirkwood", "mirkwooddeep", "sunderland", "sunderlandpoison"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailItem {
    pub id: String,
    pub sender: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub gold: u32,
    #[serde(default)]
    pub items: Vec<(String, u32)>,
    #[serde(default)]
    pub read: bool,
    #[serde(default)]
    pub claimed: bool,
}

impl MailItem {
    pub fn has_unclaimed_attachment(&self) -> bool {
        !self.claimed && (self.gold > 0 || self.items.iter().any(|(_, cnt)| *cnt > 0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailClaimResult {
    pub gold: u32,
    pub items: Vec<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressProfile {
    pub version: u32,
    pub gold: u32,
    pub items: IndexMap<String, u32>,
    pub equipment: IndexMap<String, Option<String>>,
    pub quests: IndexMap<String, QuestProgress>,
    pub cleared: Vec<String>,
    /// Highest cleared difficulty tier per stage (`1 = 普通级`, `2 = 冒险级`, `3 = 勇士级`, `4 = 王者级`).
    #[serde(default)]
    pub stage_difficulties: IndexMap<String, u8>,
    /// Current durability per equipped slot (`"weapon"`, `"top"`, `"shoulder"`, ...).
    /// Missing entries default to the equipped item's `max_durability` for legacy save compatibility.
    #[serde(default)]
    pub durability: IndexMap<String, u32>,
    /// Persistent single-player mailbox entries.
    #[serde(default)]
    pub mails: Vec<MailItem>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquipmentCombatStats {
    pub phys_atk: u32,
    pub mag_atk: u32,
    pub phys_def: u32,
    pub bonus_hp: u32,
    pub bonus_mp: u32,
    pub atk_speed_mult: f32,
    pub weapon_kind: WeaponKind,
    pub broken_slots: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseItemEffect {
    pub hp: u32,
    pub mp: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SalvageResult {
    pub material: u32,
    pub gold: u32,
}

pub fn item_spec(id: &str) -> Option<&'static ItemSpec> {
    ITEMS.iter().find(|item| item.id == id)
}

pub fn quest_spec(id: &str) -> Option<&'static QuestSpec> {
    QUESTS.iter().find(|q| q.id == id)
}

pub fn defaults() -> ProgressProfile {
    let mut items = IndexMap::new();
    items.insert("hpPotion".to_string(), 5);
    items.insert("mpPotion".to_string(), 5);
    items.insert("resurrectCoin".to_string(), 3);
    items.insert("material".to_string(), 0);

    let mut equipment = IndexMap::new();
    for slot in EQUIP_SLOTS {
        equipment.insert(slot.to_string(), None);
    }
    // Equip an entry-level Slayer short sword so new characters can immediately test weapon equip/unequip.
    equipment.insert("weapon".to_string(), Some("rustyBlade".to_string()));
    let mut durability = IndexMap::new();
    durability.insert("weapon".to_string(), 28);

    let mut quests = IndexMap::new();
    for q in QUESTS {
        quests.insert(
            q.id.to_string(),
            QuestProgress {
                state: QuestState::Available,
                progress: 0,
                done: false,
            },
        );
    }

    let mails = vec![MailItem {
        id: "welcome_seria_supply".to_string(),
        sender: "赛丽亚".to_string(),
        subject: "冒险家欢迎补给".to_string(),
        body: "欢迎来到赫顿玛尔！这里为你准备了一点旅途补给，请及时领取。".to_string(),
        gold: 300,
        items: vec![("hpPotion".to_string(), 3), ("mpPotion".to_string(), 3)],
        read: false,
        claimed: false,
    }];

    ProgressProfile {
        version: VERSION,
        gold: 0,
        items,
        equipment,
        quests,
        cleared: Vec::new(),
        stage_difficulties: IndexMap::new(),
        durability,
        mails,
    }
}

/// Merge raw JSON onto the current profile schema so old saves survive.
pub fn normalize(raw: Option<&serde_json::Value>) -> ProgressProfile {
    let mut out = defaults();
    let Some(obj) = raw.and_then(|v| v.as_object()) else {
        return out;
    };
    if let Some(gold) = obj.get("gold").and_then(|v| v.as_f64()) {
        if gold.is_finite() && gold >= 0.0 {
            out.gold = gold.floor() as u32;
        }
    }
    if let Some(raw_items) = obj.get("items").and_then(|v| v.as_object()) {
        for spec in ITEMS {
            if let Some(cnt) = raw_items.get(spec.id).and_then(|v| v.as_f64()) {
                if cnt.is_finite() && cnt >= 0.0 {
                    out.items.insert(spec.id.to_string(), cnt.floor() as u32);
                }
            }
        }
    }
    if let Some(raw_eq) = obj.get("equipment").and_then(|v| v.as_object()) {
        for slot in EQUIP_SLOTS {
            if let Some(item_id) = raw_eq.get(slot).and_then(|v| v.as_str()) {
                if let Some(spec) = item_spec(item_id) {
                    if spec.category == ItemCategory::Equipment && spec.slot == Some(slot) {
                        out.equipment
                            .insert(slot.to_string(), Some(item_id.to_string()));
                    }
                }
            }
        }
    }
    if let Some(raw_quests) = obj.get("quests").and_then(|v| v.as_object()) {
        for spec in QUESTS {
            let Some(q) = raw_quests.get(spec.id).and_then(|v| v.as_object()) else {
                continue;
            };
            let state = match q.get("state").and_then(|v| v.as_str()) {
                Some("active") => QuestState::Active,
                Some("turnedIn") => QuestState::TurnedIn,
                _ => QuestState::Available,
            };
            let progress = q
                .get("progress")
                .and_then(|v| v.as_f64())
                .filter(|n| n.is_finite() && *n >= 0.0)
                .map(|n| (n as u32).min(spec.goal))
                .unwrap_or(0);
            let done = q.get("done").and_then(|v| v.as_bool()).unwrap_or(false);
            out.quests.insert(
                spec.id.to_string(),
                QuestProgress {
                    state,
                    progress,
                    done,
                },
            );
        }
    }
    if let Some(cleared) = obj.get("cleared").and_then(|v| v.as_array()) {
        out.cleared = cleared
            .iter()
            .filter_map(|v| v.as_str().map(ToString::to_string))
            .collect();
    }
    if let Some(raw_diffs) = obj.get("stage_difficulties").and_then(|v| v.as_object()) {
        for (stage_id, val) in raw_diffs {
            if let Some(tier) = val.as_u64() {
                let clamped = (tier as u8).clamp(1, 4);
                out.stage_difficulties.insert(stage_id.clone(), clamped);
            }
        }
    }
    // Migrate legacy `cleared` entries so previously cleared stages start with Normal (1) cleared.
    for stage_id in &out.cleared {
        let entry = out.stage_difficulties.entry(stage_id.clone()).or_insert(0);
        if *entry < 1 {
            *entry = 1;
        }
    }
    if let Some(raw_dur) = obj.get("durability").and_then(|v| v.as_object()) {
        for slot in EQUIP_SLOTS {
            if let Some(d) = raw_dur.get(slot).and_then(|v| v.as_u64()) {
                out.durability.insert(slot.to_string(), d as u32);
            }
        }
    }
    // Fill missing durability entries for equipped items to their max_durability (ADR 0076).
    for slot in EQUIP_SLOTS {
        if let Some(Some(item_id)) = out.equipment.get(slot) {
            if let Some(spec) = item_spec(item_id) {
                let entry = out
                    .durability
                    .entry(slot.to_string())
                    .or_insert(spec.max_durability);
                *entry = (*entry).min(spec.max_durability);
            }
        }
    }
    if let Some(raw_mails) = obj.get("mails").and_then(|v| v.as_array()) {
        let mut parsed = Vec::with_capacity(raw_mails.len());
        for entry in raw_mails {
            if let Ok(mut mail) = serde_json::from_value::<MailItem>(entry.clone()) {
                mail.items
                    .retain(|(id, cnt)| *cnt > 0 && item_spec(id).is_some());
                parsed.push(mail);
            }
        }
        out.mails = parsed;
    }
    out.version = VERSION;
    out
}

pub fn deserialize(text: &str) -> ProgressProfile {
    if text.is_empty() {
        return defaults();
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(val) => normalize(Some(&val)),
        Err(_) => defaults(),
    }
}

pub fn serialize(profile: &ProgressProfile) -> String {
    serde_json::to_string(profile).unwrap_or_else(|_| "{}".to_string())
}

pub fn add_gold(profile: &mut ProgressProfile, amount: i64) {
    let next = (i64::from(profile.gold) + amount).max(0);
    profile.gold = next.min(i64::from(u32::MAX)) as u32;
}

pub fn add_item(profile: &mut ProgressProfile, id: &str, count: u32) -> bool {
    if item_spec(id).is_none() {
        return false;
    }
    let amount = count.max(1);
    let current = profile.items.get(id).copied().unwrap_or(0);
    profile
        .items
        .insert(id.to_string(), current.saturating_add(amount));
    true
}

pub fn consumable_count(profile: &ProgressProfile, id: &str) -> u32 {
    profile.items.get(id).copied().unwrap_or(0)
}

pub fn consume_resurrect_coin(profile: &mut ProgressProfile) -> bool {
    let count = profile.items.get("resurrectCoin").copied().unwrap_or(0);
    if count == 0 {
        return false;
    }
    profile.items.insert("resurrectCoin".to_string(), count - 1);
    true
}

pub fn use_item(profile: &mut ProgressProfile, id: &str) -> Option<UseItemEffect> {
    if id == "resurrectCoin" {
        return None;
    }
    let spec = item_spec(id)?;
    if spec.category != ItemCategory::Consumable {
        return None;
    }
    let count = profile.items.get(id).copied().unwrap_or(0);
    if count == 0 {
        return None;
    }
    profile.items.insert(id.to_string(), count - 1);
    Some(UseItemEffect {
        hp: spec.hp,
        mp: spec.mp,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipError {
    UnknownItem,
    NotEquipment,
    NotInBag,
    WrongJob(&'static [&'static str]),
    LevelTooLow(u32),
}

pub fn job_label_zh(job: &str) -> &'static str {
    match job {
        "berserker" | "swordman" | "slayer" => "鬼剑士",
        "mage" | "at mage" | "creator mage" => "魔法师",
        "priest" => "圣职者",
        "fighter" => "格斗家",
        "gunner" => "神枪手",
        "thief" => "暗夜使者",
        _ => "其他职业",
    }
}

pub fn format_jobs_zh(jobs: &[&str]) -> String {
    let mut labels: Vec<&'static str> = Vec::new();
    for &j in jobs {
        let lbl = job_label_zh(j);
        if !labels.contains(&lbl) {
            labels.push(lbl);
        }
    }
    labels.join("/")
}

pub fn format_equip_error(id: &str, err: &EquipError) -> String {
    let name = item_spec(id).map(|s| s.name).unwrap_or(id);
    match err {
        EquipError::WrongJob(jobs) => format!(
            "职业不符：鬼剑士无法穿戴 {name}（限{}）",
            format_jobs_zh(jobs)
        ),
        EquipError::LevelTooLow(min_lv) => {
            format!("等级不足：需要 Lv.{min_lv} 才能穿戴 {name}")
        }
        EquipError::NotEquipment => format!("{name} 不是可穿戴装备"),
        EquipError::NotInBag => format!("背包中没有 {name}"),
        EquipError::UnknownItem => format!("未知装备：{name}"),
    }
}

pub fn check_equip(
    profile: &ProgressProfile,
    id: &str,
    job: &str,
    level: u32,
) -> Result<(), EquipError> {
    let Some(spec) = item_spec(id) else {
        return Err(EquipError::UnknownItem);
    };
    if spec.category != ItemCategory::Equipment || spec.slot.is_none() {
        return Err(EquipError::NotEquipment);
    }
    if profile.items.get(id).copied().unwrap_or(0) == 0 {
        return Err(EquipError::NotInBag);
    }
    if !spec.jobs.is_empty() && !spec.jobs.contains(&job) {
        return Err(EquipError::WrongJob(spec.jobs));
    }
    if let Some(min) = spec.min_level {
        if level < min {
            return Err(EquipError::LevelTooLow(min));
        }
    }
    Ok(())
}

pub fn can_equip(profile: &ProgressProfile, id: &str, job: &str, level: u32) -> bool {
    check_equip(profile, id, job, level).is_ok()
}

pub fn try_equip(
    profile: &mut ProgressProfile,
    id: &str,
    job: &str,
    level: u32,
) -> Result<(), EquipError> {
    check_equip(profile, id, job, level)?;
    let Some(spec) = item_spec(id) else {
        return Err(EquipError::UnknownItem);
    };
    let Some(slot) = spec.slot else {
        return Err(EquipError::NotEquipment);
    };
    let next_count = profile
        .items
        .get(id)
        .copied()
        .unwrap_or(0)
        .saturating_sub(1);
    if next_count == 0 {
        profile.items.shift_remove(id);
    } else {
        profile.items.insert(id.to_string(), next_count);
    }
    let old = profile.equipment.get(slot).and_then(|v| v.clone());
    profile
        .equipment
        .insert(slot.to_string(), Some(id.to_string()));
    profile
        .durability
        .insert(slot.to_string(), spec.max_durability);
    if let Some(old_id) = old {
        add_item(profile, &old_id, 1);
    }
    Ok(())
}

pub fn equip(profile: &mut ProgressProfile, id: &str, job: &str, level: u32) -> bool {
    try_equip(profile, id, job, level).is_ok()
}

pub fn unequip(profile: &mut ProgressProfile, slot: &str) -> bool {
    let Some(entry) = profile.equipment.get_mut(slot) else {
        return false;
    };
    let Some(old_id) = entry.take() else {
        return false;
    };
    add_item(profile, &old_id, 1);
    true
}

pub fn salvage(profile: &mut ProgressProfile, id: &str) -> Option<SalvageResult> {
    let spec = item_spec(id)?;
    if spec.category != ItemCategory::Equipment {
        return None;
    }
    let count = profile.items.get(id).copied().unwrap_or(0);
    if count == 0 {
        return None;
    }
    if count == 1 {
        profile.items.shift_remove(id);
    } else {
        profile.items.insert(id.to_string(), count - 1);
    }
    add_item(profile, "material", 2);
    let gold = ((f64::from(spec.price) * 0.4) + 0.5).floor() as u32;
    add_gold(profile, i64::from(gold));
    Some(SalvageResult { material: 2, gold })
}

/// Returns whether `id` is unlocked for acceptance by the player's current progression.
///
/// `sunderlandpoison` (`猛毒雷鸣废墟`) quests unlock once `sunderland` (`雷鸣废墟`) or
/// `mirkwoodice` / `sunderlandpoison` has been cleared (matching dungeon unlock order).
pub fn is_quest_unlocked(profile: &ProgressProfile, id: &str) -> bool {
    let Some(spec) = quest_spec(id) else {
        return false;
    };
    if spec.stage == Some("sunderlandpoison") {
        return profile
            .cleared
            .iter()
            .any(|s| s == "sunderland" || s == "mirkwoodice" || s == "sunderlandpoison");
    }
    true
}

pub fn accept(profile: &mut ProgressProfile, id: &str) -> bool {
    if !is_quest_unlocked(profile, id) {
        return false;
    }
    let Some(q) = profile.quests.get_mut(id) else {
        return false;
    };
    if q.state != QuestState::Available {
        return false;
    }
    q.state = QuestState::Active;
    true
}

pub fn note_kill(profile: &mut ProgressProfile, target: &str, count: u32) {
    for spec in QUESTS {
        if spec.kind != QuestKind::Kill || spec.stage.is_some() || spec.target != Some(target) {
            continue;
        }
        if let Some(q) = profile.quests.get_mut(spec.id) {
            if q.state == QuestState::Active {
                q.progress = (q.progress + count).min(spec.goal);
                q.done = q.progress >= spec.goal;
            }
        }
    }
}

pub fn note_break(profile: &mut ProgressProfile, count: u32) {
    for spec in QUESTS {
        if spec.kind != QuestKind::Break {
            continue;
        }
        if let Some(q) = profile.quests.get_mut(spec.id) {
            if q.state == QuestState::Active {
                q.progress = (q.progress + count).min(spec.goal);
                q.done = q.progress >= spec.goal;
            }
        }
    }
}

pub fn note_clear(profile: &mut ProgressProfile, stage_id: &str) {
    record_stage_difficulty_clear(profile, stage_id, 1);
}

/// Record clearing `stage_id` at `difficulty_tier` (`1=普通级..=4=王者级`).
/// Clearing Normal (1) unlocks both Expert (2) on this stage and Normal (1) on the next stage.
pub fn record_stage_difficulty_clear(
    profile: &mut ProgressProfile,
    stage_id: &str,
    difficulty_tier: u8,
) {
    if !stage_id.is_empty() {
        if !profile.cleared.iter().any(|s| s == stage_id) {
            profile.cleared.push(stage_id.to_string());
        }
        let tier = difficulty_tier.clamp(1, 4);
        let entry = profile
            .stage_difficulties
            .entry(stage_id.to_string())
            .or_insert(0);
        if tier > *entry {
            *entry = tier;
        }
    }
    for spec in QUESTS {
        if spec.kind != QuestKind::Clear {
            continue;
        }
        if let Some(req_stage) = spec.stage {
            if req_stage != stage_id {
                continue;
            }
        }
        if let Some(min_diff) = spec.min_difficulty {
            if difficulty_tier < min_diff {
                continue;
            }
        }
        if let Some(q) = profile.quests.get_mut(spec.id) {
            if q.state == QuestState::Active {
                q.progress = spec.goal;
                q.done = true;
            }
        }
    }
}

pub fn max_cleared_difficulty(profile: &ProgressProfile, stage_id: &str) -> u8 {
    let from_map = profile
        .stage_difficulties
        .get(stage_id)
        .copied()
        .unwrap_or(0);
    if from_map > 0 {
        from_map.min(4)
    } else if profile.cleared.iter().any(|s| s == stage_id) {
        1
    } else {
        0
    }
}

/// Highest unlocked difficulty tier (`1..=4`) for `stage_id`.
/// Even in `test_mode`, difficulties still unlock tier-by-tier via actual clears (ADR 0075).
pub fn max_unlocked_difficulty(profile: &ProgressProfile, stage_id: &str) -> u8 {
    (max_cleared_difficulty(profile, stage_id) + 1).clamp(1, 4)
}

pub fn is_difficulty_unlocked(profile: &ProgressProfile, stage_id: &str, tier: u8) -> bool {
    let t = tier.clamp(1, 4);
    t <= max_unlocked_difficulty(profile, stage_id)
}

/// Whether `stage_id` can be entered.
/// In `test_mode`, all playable stages are unlocked immediately; otherwise each stage unlocks
/// once the nearest preceding playable stage in `STAGE_UNLOCK_CHAIN` has at least Normal cleared
/// (skipping unimplemented intermediate stages such as `mirkwoodfrost`).
pub fn is_stage_unlocked(profile: &ProgressProfile, stage_id: &str, test_mode: bool) -> bool {
    if !PLAYABLE_STAGES.contains(&stage_id) {
        return false;
    }
    if test_mode {
        return true;
    }
    let Some(idx) = STAGE_UNLOCK_CHAIN.iter().position(|&s| s == stage_id) else {
        return false;
    };
    let Some(prev_playable) = STAGE_UNLOCK_CHAIN[..idx]
        .iter()
        .rev()
        .find(|&&s| PLAYABLE_STAGES.contains(&s))
    else {
        return true;
    };
    max_cleared_difficulty(profile, prev_playable) >= 1
}

/// Current and max durability for an equipped slot.
pub fn slot_durability(profile: &ProgressProfile, slot: &str) -> Option<(u32, u32)> {
    let item_id = profile.equipment.get(slot)?.as_deref()?;
    let spec = item_spec(item_id)?;
    let cur = profile
        .durability
        .get(slot)
        .copied()
        .unwrap_or(spec.max_durability)
        .min(spec.max_durability);
    Some((cur, spec.max_durability))
}

/// Aggregate active combat stats across all equipped slots whose durability > 0 (ADR 0076).
/// Items at 0 durability contribute 0 stats and increment `broken_slots`, but are never destroyed.
pub fn effective_equipment_stats(profile: &ProgressProfile) -> EquipmentCombatStats {
    let mut out = EquipmentCombatStats {
        phys_atk: 0,
        mag_atk: 0,
        phys_def: 0,
        bonus_hp: 0,
        bonus_mp: 0,
        atk_speed_mult: 1.0,
        weapon_kind: WeaponKind::None,
        broken_slots: 0,
    };
    for slot in EQUIP_SLOTS {
        let Some(Some(item_id)) = profile.equipment.get(slot) else {
            continue;
        };
        let Some(spec) = item_spec(item_id) else {
            continue;
        };
        if slot == "weapon" && spec.weapon_kind != WeaponKind::None {
            out.weapon_kind = spec.weapon_kind;
            out.atk_speed_mult = spec.weapon_kind.atk_speed_mult();
        }
        let cur_dur = profile
            .durability
            .get(slot)
            .copied()
            .unwrap_or(spec.max_durability);
        if spec.max_durability > 0 && cur_dur == 0 {
            out.broken_slots += 1;
            continue;
        }
        out.phys_atk += spec.phys_atk;
        out.mag_atk += spec.mag_atk;
        out.phys_def += spec.phys_def;
        out.bonus_hp += spec.hp;
        out.bonus_mp += spec.mp;
    }
    out
}

/// Full 16-attribute character stat sheet displayed in `个人信息(M)` (`角色` tab).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterStats {
    pub max_hp: u32,
    pub max_mp: u32,
    pub strength: u32,
    pub intelligence: u32,
    pub vitality: u32,
    pub spirit: u32,
    pub phys_atk: u32,
    pub mag_atk: u32,
    pub phys_def: u32,
    pub mag_def: u32,
    pub phys_crit_pct: f32,
    pub mag_crit_pct: f32,
    pub atk_speed_pct: f32,
    pub cast_speed_pct: f32,
    pub move_speed_pct: f32,
    pub exorcism: u32,
}

/// Compute all 16 live character attributes from player level and non-broken equipped gear.
pub fn compute_character_stats(profile: &ProgressProfile, level: u32) -> CharacterStats {
    let lv = level.max(1);
    let eq = effective_equipment_stats(profile);
    let strength = 22 + (lv - 1) * 4 + eq.phys_atk / 3;
    let intelligence = 20 + (lv - 1) * 4 + eq.mag_atk / 3;
    let vitality = 20 + (lv - 1) * 3 + eq.phys_def / 10 + eq.bonus_hp / 15;
    let spirit = 18 + (lv - 1) * 2 + eq.bonus_mp / 15;
    let max_hp = 240 + (lv - 1) * 44 + eq.bonus_hp + (vitality - 20) * 2;
    let max_mp = 180 + (lv - 1) * 48 + eq.bonus_mp + (spirit - 18) * 2;
    let phys_atk = 36 + (lv - 1) * 4 + eq.phys_atk + strength / 4;
    let mag_atk = 28 + (lv - 1) * 3 + eq.mag_atk + intelligence / 4;
    let phys_def = 110 + (lv - 1) * 24 + eq.phys_def + vitality * 2;
    let mag_def = 96 + (lv - 1) * 18 + eq.phys_def / 2 + spirit * 2;
    let phys_crit_pct = 1.5
        + match eq.weapon_kind {
            WeaponKind::Katana => 2.0,
            _ => 0.0,
        };
    let mag_crit_pct = 1.5
        + match eq.weapon_kind {
            WeaponKind::ShortSword => 2.0,
            _ => 0.0,
        };
    let atk_speed_pct = (eq.atk_speed_mult - 1.0) * 100.0;
    let cast_speed_pct = match eq.weapon_kind {
        WeaponKind::Katana => 4.0,
        WeaponKind::ShortSword => 2.0,
        WeaponKind::Greatsword => -2.0,
        WeaponKind::None => 0.0,
    };
    let shoes_active = profile
        .equipment
        .get("shoes")
        .and_then(|v| v.as_ref())
        .is_some_and(|_| slot_durability(profile, "shoes").is_none_or(|(cur, _)| cur > 0));
    let move_speed_pct = if shoes_active { 4.0 } else { 0.0 };
    CharacterStats {
        max_hp,
        max_mp,
        strength,
        intelligence,
        vitality,
        spirit,
        phys_atk,
        mag_atk,
        phys_def,
        mag_def,
        phys_crit_pct,
        mag_crit_pct,
        atk_speed_pct,
        cast_speed_pct,
        move_speed_pct,
        exorcism: 0,
    }
}

/// Degrade weapon durability by `amount`. Returns `true` if the weapon is now broken (0 durability).
pub fn degrade_weapon_durability(profile: &mut ProgressProfile, amount: u32) -> bool {
    let Some((cur, _max)) = slot_durability(profile, "weapon") else {
        return false;
    };
    let next = cur.saturating_sub(amount.max(1));
    profile.durability.insert("weapon".to_string(), next);
    next == 0
}

/// Degrade one equipped armor piece chosen deterministically by `rng_idx`.
pub fn degrade_armor_durability(
    profile: &mut ProgressProfile,
    rng_idx: usize,
    amount: u32,
) -> bool {
    const ARMOR_SLOTS: [&str; 5] = ["shoulder", "top", "bottom", "belt", "shoes"];
    let equipped: Vec<&str> = ARMOR_SLOTS
        .iter()
        .copied()
        .filter(|s| slot_durability(profile, s).is_some())
        .collect();
    if equipped.is_empty() {
        return false;
    }
    let slot = equipped[rng_idx % equipped.len()];
    let Some((cur, _)) = slot_durability(profile, slot) else {
        return false;
    };
    let next = cur.saturating_sub(amount.max(1));
    profile.durability.insert(slot.to_string(), next);
    next == 0
}

pub fn repair_cost_slot(profile: &ProgressProfile, slot: &str) -> u32 {
    let Some((cur, max)) = slot_durability(profile, slot) else {
        return 0;
    };
    if cur >= max || max == 0 {
        return 0;
    }
    let item_id = match profile.equipment.get(slot).and_then(|v| v.as_deref()) {
        Some(id) => id,
        None => return 0,
    };
    let price = item_spec(item_id).map(|s| s.price).unwrap_or(100);
    let lost = max - cur;
    ((price.max(40) * lost) / (max * 4)).max(lost * 3)
}

pub fn repair_all_cost(profile: &ProgressProfile) -> u32 {
    EQUIP_SLOTS
        .iter()
        .map(|slot| repair_cost_slot(profile, slot))
        .sum()
}

pub fn repair_slot(profile: &mut ProgressProfile, slot: &str) -> Option<u32> {
    let cost = repair_cost_slot(profile, slot);
    if cost == 0 || profile.gold < cost {
        return None;
    }
    let (_, max) = slot_durability(profile, slot)?;
    profile.gold -= cost;
    profile.durability.insert(slot.to_string(), max);
    Some(cost)
}

pub fn repair_all(profile: &mut ProgressProfile) -> Option<u32> {
    let cost = repair_all_cost(profile);
    if cost == 0 || profile.gold < cost {
        return None;
    }
    profile.gold -= cost;
    for slot in EQUIP_SLOTS {
        if let Some((_, max)) = slot_durability(profile, slot) {
            profile.durability.insert(slot.to_string(), max);
        }
    }
    Some(cost)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SellError {
    UnknownItem,
    NotInBag,
    UnsellableResurrectCoin,
    UnsellableQuestItem,
}

pub fn can_sell_item(id: &str) -> Result<&'static ItemSpec, SellError> {
    let spec = item_spec(id).ok_or(SellError::UnknownItem)?;
    if id == "resurrectCoin" {
        return Err(SellError::UnsellableResurrectCoin);
    }
    if spec.category == ItemCategory::Quest {
        return Err(SellError::UnsellableQuestItem);
    }
    Ok(spec)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuybackEntry {
    pub item_id: String,
    pub count: u32,
    pub total_gold: u32,
}

pub fn sell_unit_price(spec: &ItemSpec) -> u32 {
    (spec.price / 2).max(1)
}

pub fn try_sell_item_qty(
    profile: &mut ProgressProfile,
    id: &str,
    qty: u32,
) -> Result<(u32, u32), SellError> {
    let spec = can_sell_item(id)?;
    let count = profile.items.get(id).copied().unwrap_or(0);
    if count == 0 || qty == 0 {
        return Err(SellError::NotInBag);
    }
    let sold_qty = qty.min(count);
    let total_gold = sell_unit_price(spec).saturating_mul(sold_qty);
    if count <= sold_qty {
        profile.items.shift_remove(id);
    } else {
        profile.items.insert(id.to_string(), count - sold_qty);
    }
    add_gold(profile, i64::from(total_gold));
    Ok((sold_qty, total_gold))
}

pub fn try_sell_item(profile: &mut ProgressProfile, id: &str) -> Result<u32, SellError> {
    try_sell_item_qty(profile, id, 1).map(|(_, gold)| gold)
}

pub fn try_buyback(profile: &mut ProgressProfile, entry: &BuybackEntry) -> bool {
    if entry.count == 0 || item_spec(&entry.item_id).is_none() || profile.gold < entry.total_gold {
        return false;
    }
    profile.gold -= entry.total_gold;
    add_item(profile, &entry.item_id, entry.count);
    true
}

pub fn mark_mail_read(profile: &mut ProgressProfile, idx: usize) -> bool {
    let Some(mail) = profile.mails.get_mut(idx) else {
        return false;
    };
    if mail.read {
        return false;
    }
    mail.read = true;
    true
}

pub fn claim_mail_attachment(profile: &mut ProgressProfile, idx: usize) -> Option<MailClaimResult> {
    let mail = profile.mails.get(idx)?;
    if !mail.has_unclaimed_attachment() {
        return None;
    }
    let gold = mail.gold;
    let items: Vec<(String, u32)> = mail
        .items
        .iter()
        .filter(|(id, cnt)| *cnt > 0 && item_spec(id).is_some())
        .cloned()
        .collect();
    if gold > 0 {
        add_gold(profile, i64::from(gold));
    }
    for (id, cnt) in &items {
        add_item(profile, id, *cnt);
    }
    if let Some(mail) = profile.mails.get_mut(idx) {
        mail.claimed = true;
        mail.read = true;
    }
    Some(MailClaimResult { gold, items })
}

pub fn delete_mail(profile: &mut ProgressProfile, idx: usize) -> bool {
    let Some(mail) = profile.mails.get(idx) else {
        return false;
    };
    if !mail.read || mail.has_unclaimed_attachment() {
        return false;
    }
    profile.mails.remove(idx);
    true
}

pub fn sell_item(profile: &mut ProgressProfile, id: &str) -> Option<u32> {
    try_sell_item(profile, id).ok()
}

/// Danji (`火罐`) random equipment pot: costs 600 gold, awards one Lv.5–9 equipment item.
pub const DANJI_POT_PRICE: u32 = 600;
const DANJI_POT_POOL: [&str; 3] = ["ironGreatsword", "syaShoulder", "leatherNecklace"];

pub fn buy_danji_pot(profile: &mut ProgressProfile, seed: u32) -> Option<&'static str> {
    if profile.gold < DANJI_POT_PRICE {
        return None;
    }
    profile.gold -= DANJI_POT_PRICE;
    let item_id = DANJI_POT_POOL[(seed as usize) % DANJI_POT_POOL.len()];
    add_item(profile, item_id, 1);
    Some(item_id)
}

/// Items currently in the player's bag belonging to a given 4-tab inventory category.
pub fn items_in_category(
    profile: &ProgressProfile,
    category: ItemCategory,
) -> Vec<(&'static ItemSpec, u32)> {
    ITEMS
        .iter()
        .filter(|spec| spec.category == category)
        .filter_map(|spec| {
            let cnt = profile.items.get(spec.id).copied().unwrap_or(0);
            if cnt > 0 {
                Some((spec, cnt))
            } else {
                None
            }
        })
        .collect()
}

fn category_sort_rank(cat: ItemCategory) -> u8 {
    match cat {
        ItemCategory::Equipment => 0,
        ItemCategory::Consumable => 1,
        ItemCategory::Material => 2,
        ItemCategory::Profession => 3,
        ItemCategory::Quest => 4,
    }
}

fn grade_sort_rank(grade: &str) -> u8 {
    match grade {
        "史诗" => 8,
        "神器" => 7,
        "稀有" => 6,
        "最上级" => 5,
        "上级" => 4,
        "中级" => 3,
        "下级" => 2,
        "普通" => 1,
        _ => 0,
    }
}

fn item_sort_key(
    id: &str,
) -> (
    u8,
    std::cmp::Reverse<u8>,
    std::cmp::Reverse<u32>,
    std::cmp::Reverse<u32>,
    &str,
) {
    match item_spec(id) {
        Some(spec) => (
            category_sort_rank(spec.category),
            std::cmp::Reverse(grade_sort_rank(spec.grade)),
            std::cmp::Reverse(spec.min_level.unwrap_or(0)),
            std::cmp::Reverse(spec.price),
            id,
        ),
        None => (
            u8::MAX,
            std::cmp::Reverse(0),
            std::cmp::Reverse(0),
            std::cmp::Reverse(0),
            id,
        ),
    }
}

/// Compact zero-count bag entries and sort inventory deterministically by
/// category, grade/rarity descending, required level descending, price descending,
/// and item ID ascending. Returns `true` if the bag order or entries changed.
pub fn sort_inventory(profile: &mut ProgressProfile) -> bool {
    let before: Vec<(String, u32)> = profile.items.iter().map(|(k, &v)| (k.clone(), v)).collect();

    let mut entries: Vec<(String, u32)> = profile
        .items
        .drain(..)
        .filter(|(_, count)| *count > 0)
        .collect();

    entries.sort_by(|(id_a, _), (id_b, _)| item_sort_key(id_a).cmp(&item_sort_key(id_b)));

    let changed = before != entries;
    for (id, count) in entries {
        profile.items.insert(id, count);
    }
    changed
}

impl ProgressProfile {
    /// Compact and sort inventory entries in-place.
    pub fn sort_inventory(&mut self) -> bool {
        sort_inventory(self)
    }
}

/// Sync active collect-quest progress from current quest-tab item stacks.
pub fn sync_collect_quests(profile: &mut ProgressProfile) {
    let frost = profile
        .items
        .get("frostCrystal")
        .copied()
        .unwrap_or(0)
        .min(2);
    let glue = profile.items.get("goblinGlue").copied().unwrap_or(0).min(2);
    let fluid = profile.items.get("catFluid").copied().unwrap_or(0).min(2);
    let total = frost + glue + fluid;
    if let Some(q) = profile.quests.get_mut("repairMagicCircle") {
        if q.state == QuestState::Active {
            q.progress = total;
            q.done = frost >= 2 && glue >= 2 && fluid >= 2;
        }
    }
    let poison_bags = profile
        .items
        .get("fenrirPoisonBag")
        .copied()
        .unwrap_or(0)
        .min(1);
    if let Some(q) = profile.quests.get_mut("poisonFragrance") {
        if q.state == QuestState::Active {
            q.progress = poison_bags;
            q.done = poison_bags >= 1;
        }
    }
}

/// Consume quest materials when turning in `repairMagicCircle` at Sharan.
pub fn turn_in_sharan_quest(profile: &mut ProgressProfile) -> Option<QuestReward> {
    sync_collect_quests(profile);
    let reward = turn_in(profile, "repairMagicCircle")?;
    for mat in ["frostCrystal", "goblinGlue", "catFluid"] {
        let cur = profile.items.get(mat).copied().unwrap_or(0);
        if cur <= 2 {
            profile.items.shift_remove(mat);
        } else {
            profile.items.insert(mat.to_string(), cur - 2);
        }
    }
    Some(reward)
}

pub const WEAPON_DURABILITY_SWING_INTERVAL: u32 = 16;

/// Map a dungeon pickup's display name to its canonical bag item ID.
pub fn bag_item_id_for_loot_name(name: &str) -> &'static str {
    match name {
        "诺顿的新手HP药剂" | "HP 药水" | "野生草莓" | "越桔" | "烤硬的黑面包" => {
            "hpPotion"
        }
        "MP 药水" | "冰冻水" | "魔力之花" => "mpPotion",
        "复活币" | "命运硬币" => "resurrectCoin",
        "古老的法杖" => "ancientStaff",
        "古老的库尼族图腾" => "kunicTotem",
        "归泉之铃" => "guiquanBell",
        "精钢太刀" => "steelKatana",
        "毒鳞轻甲上衣" => "poisonScaleArmor",
        "解毒草" => "antidoteHerb",
        "粗布上衣" => "clothArmor",
        "锈蚀短剑" => "rustyBlade",
        "生锈的铁剑" => "starterBlade",
        "铜戒指" => "copperRing",
        _ => "material",
    }
}

/// Apply an item+gold pickup collected in a dungeon run.
pub fn note_loot_collected(profile: &mut ProgressProfile, item_name: &str, gold: u32) {
    if gold > 0 {
        add_gold(profile, i64::from(gold));
    }
    add_item(profile, bag_item_id_for_loot_name(item_name), 1);
}

/// Apply a pure gold coin pickup collected in a dungeon run (never grants a bag item).
pub fn note_gold_collected(profile: &mut ProgressProfile, gold: u32) {
    if gold > 0 {
        add_gold(profile, i64::from(gold));
    }
}

/// Record a monster kill in `stage_id`, including stage-specific quest material drops.
pub fn note_stage_kill(
    profile: &mut ProgressProfile,
    stage_id: &str,
    enemy_type: &str,
    count: u32,
) {
    if count == 0 {
        return;
    }
    note_kill(profile, enemy_type, count);
    if stage_id == "sunderland" {
        let mat = match enemy_type {
            "goblinBlue" | "frostGoblinChampion" => Some("frostCrystal"),
            "throwerElite" => Some("goblinGlue"),
            "cat" => Some("catFluid"),
            _ => None,
        };
        if let Some(mat_id) = mat {
            add_item(profile, mat_id, count);
            sync_collect_quests(profile);
        }
    } else if stage_id == "sunderlandpoison" {
        if enemy_type == "penrilBoss"
            && profile
                .quests
                .get("poisonFragrance")
                .is_some_and(|q| q.state == QuestState::Active && !q.done)
        {
            add_item(profile, "fenrirPoisonBag", 1);
            sync_collect_quests(profile);
        }
        if matches!(enemy_type, "kurogaru" | "kurogaruChampion") {
            if let Some(q) = profile.quests.get_mut("slayerRoad4") {
                if q.state == QuestState::Active {
                    q.progress = (q.progress + count).min(6);
                    q.done = q.progress >= 6;
                }
            }
        }
    }
}

/// Tracks intra-run combat wear counts so weapon/armor durability rules stay inside `progress-rs`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunWearTracker {
    swings_since_wear: u32,
    armor_hits_taken: u32,
}

impl RunWearTracker {
    pub fn reset(&mut self) {
        self.swings_since_wear = 0;
        self.armor_hits_taken = 0;
    }

    /// Record one landed player swing. Returns `true` if equipped weapon durability just reached 0.
    pub fn note_swing_landed(&mut self, profile: &mut ProgressProfile) -> bool {
        self.swings_since_wear += 1;
        if self.swings_since_wear >= WEAPON_DURABILITY_SWING_INTERVAL {
            self.swings_since_wear = 0;
            return degrade_weapon_durability(profile, 1);
        }
        false
    }

    /// Record one hit taken by the player. Returns `true` if any equipped armor piece just reached 0.
    pub fn note_hit_taken(&mut self, profile: &mut ProgressProfile) -> bool {
        self.armor_hits_taken += 1;
        degrade_armor_durability(profile, self.armor_hits_taken as usize, 1)
    }
}

pub fn turn_in(profile: &mut ProgressProfile, id: &str) -> Option<QuestReward> {
    if id == "poisonFragrance" {
        sync_collect_quests(profile);
    }
    let spec = quest_spec(id)?;
    let q = profile.quests.get_mut(id)?;
    if q.state != QuestState::Active || !q.done {
        return None;
    }
    q.state = QuestState::TurnedIn;
    if id == "poisonFragrance" {
        let cur = profile.items.get("fenrirPoisonBag").copied().unwrap_or(0);
        if cur <= 1 {
            profile.items.shift_remove("fenrirPoisonBag");
        } else {
            profile.items.insert("fenrirPoisonBag".to_string(), cur - 1);
        }
    }
    add_gold(profile, i64::from(spec.reward.gold));
    if let Some(item_id) = spec.reward.item {
        add_item(profile, item_id, 1);
    }
    Some(spec.reward)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equip_swap_and_job_restriction() {
        let mut p = defaults();
        assert_eq!(
            p.equipment.get("weapon").and_then(|v| v.as_deref()),
            Some("rustyBlade"),
            "new character starts with entry-level rustyBlade equipped"
        );
        assert!(unequip(&mut p, "weapon"));
        assert!(add_item(&mut p, "starterBlade", 1));
        assert!(add_item(&mut p, "ancientStaff", 1));
        assert!(add_item(&mut p, "ironGreatsword", 1));

        assert!(!can_equip(&p, "ancientStaff", "swordman", 5));
        assert!(matches!(
            try_equip(&mut p, "ancientStaff", "berserker", 4),
            Err(EquipError::WrongJob(_))
        ));
        assert!(matches!(
            try_equip(&mut p, "ironGreatsword", "berserker", 4),
            Err(EquipError::LevelTooLow(5))
        ));
        assert!(equip(&mut p, "starterBlade", "swordman", 1));
        assert_eq!(
            p.equipment.get("weapon").and_then(|v| v.as_deref()),
            Some("starterBlade")
        );
        assert!(equip(&mut p, "rustyBlade", "swordman", 1));
        assert_eq!(p.items.get("starterBlade").copied(), Some(1));
        assert!(unequip(&mut p, "weapon"));
        assert_eq!(p.equipment.get("weapon").and_then(|v| v.as_deref()), None);
        assert_eq!(p.items.get("rustyBlade").copied(), Some(1));
    }

    #[test]
    fn test_quest_lifecycle() {
        let mut p = defaults();
        let before_hp = consumable_count(&p, "hpPotion");
        assert!(accept(&mut p, "cats"));
        note_kill(&mut p, "cat", 10);
        let reward = turn_in(&mut p, "cats");
        assert_eq!(reward.map(|r| r.gold), Some(200));
        assert_eq!(p.gold, 200);
        assert_eq!(consumable_count(&p, "hpPotion"), before_hp + 1);
    }

    #[test]
    fn test_starter_consumables_quickbar_and_resurrect_coin() {
        let mut p = defaults();
        assert_eq!(CONSUMABLE_QUICKBAR_SLOTS[0], Some("hpPotion"));
        assert_eq!(CONSUMABLE_QUICKBAR_SLOTS[1], Some("mpPotion"));
        assert_eq!(CONSUMABLE_QUICKBAR_SLOTS[3], Some("magicFlower"));
        assert_eq!(CONSUMABLE_QUICKBAR_SLOTS[5], Some("resurrectCoin"));

        assert_eq!(consumable_count(&p, "hpPotion"), 5);
        assert_eq!(consumable_count(&p, "mpPotion"), 5);
        assert_eq!(consumable_count(&p, "resurrectCoin"), 3);

        let eff = use_item(&mut p, "hpPotion").expect("use hpPotion");
        assert_eq!(eff, UseItemEffect { hp: 40, mp: 0 });
        assert_eq!(consumable_count(&p, "hpPotion"), 4);

        assert!(consume_resurrect_coin(&mut p));
        assert_eq!(consumable_count(&p, "resurrectCoin"), 2);
        assert!(consume_resurrect_coin(&mut p));
        assert!(consume_resurrect_coin(&mut p));
        assert_eq!(consumable_count(&p, "resurrectCoin"), 0);
        assert!(!consume_resurrect_coin(&mut p));

        // Explicit 0 in saved JSON stays 0; missing key inherits starter 3
        let zero_json = serde_json::json!({ "items": { "resurrectCoin": 0 } });
        assert_eq!(
            consumable_count(&normalize(Some(&zero_json)), "resurrectCoin"),
            0
        );
        let legacy_json = serde_json::json!({ "items": { "hpPotion": 2 } });
        assert_eq!(
            consumable_count(&normalize(Some(&legacy_json)), "resurrectCoin"),
            3
        );
    }

    #[test]
    fn test_loot_name_mapping_sunderland_drops_and_wear_tracker() {
        assert_eq!(bag_item_id_for_loot_name("野生草莓"), "hpPotion");
        assert_eq!(bag_item_id_for_loot_name("魔力之花"), "mpPotion");
        assert_eq!(bag_item_id_for_loot_name("命运硬币"), "resurrectCoin");
        assert_eq!(bag_item_id_for_loot_name("古老的库尼族图腾"), "kunicTotem");
        assert_eq!(bag_item_id_for_loot_name("铜戒指"), "copperRing");
        assert_eq!(bag_item_id_for_loot_name("苎麻花叶"), "material");

        let mut p = defaults();
        assert!(accept(&mut p, "repairMagicCircle"));
        note_stage_kill(&mut p, "sunderland", "goblinBlue", 2);
        note_stage_kill(&mut p, "sunderland", "throwerElite", 2);
        note_stage_kill(&mut p, "sunderland", "cat", 2);
        assert_eq!(p.items.get("frostCrystal").copied(), Some(2));
        assert_eq!(p.items.get("goblinGlue").copied(), Some(2));
        assert_eq!(p.items.get("catFluid").copied(), Some(2));
        assert!(p.quests["repairMagicCircle"].done);

        let before_items = p.items.clone();
        note_gold_collected(&mut p, 75);
        assert_eq!(p.gold, 75);
        assert_eq!(p.items, before_items);

        // Wear tracker triggers weapon wear exactly every WEAPON_DURABILITY_SWING_INTERVAL swings
        assert!(add_item(&mut p, "ironGreatsword", 1));
        assert!(equip(&mut p, "ironGreatsword", "swordman", 10));
        p.durability.insert("weapon".to_string(), 1);
        let mut wear = RunWearTracker::default();
        for _ in 0..(WEAPON_DURABILITY_SWING_INTERVAL - 1) {
            assert!(!wear.note_swing_landed(&mut p));
        }
        assert!(wear.note_swing_landed(&mut p));
        assert_eq!(p.durability.get("weapon").copied(), Some(0));
    }

    #[test]
    fn test_use_item_rejects_resurrect_coin_and_preserves_stack() {
        let mut p = defaults();
        assert_eq!(consumable_count(&p, "resurrectCoin"), 3);
        assert_eq!(use_item(&mut p, "resurrectCoin"), None);
        assert_eq!(
            consumable_count(&p, "resurrectCoin"),
            3,
            "use_item must not consume resurrectCoin; only consume_resurrect_coin on defeat may"
        );
        assert!(consume_resurrect_coin(&mut p));
        assert_eq!(consumable_count(&p, "resurrectCoin"), 2);
    }

    #[test]
    fn test_stage_difficulty_unlock_chain_and_test_mode() {
        let mut p = defaults();
        assert!(is_stage_unlocked(&p, "mirkwood", false));
        assert!(!is_stage_unlocked(&p, "mirkwooddeep", false));
        assert!(!is_stage_unlocked(&p, "sunderland", false));
        assert_eq!(max_unlocked_difficulty(&p, "mirkwood"), 1);

        // Test mode unlocks all playable stages, but difficulty still unlocks tier-by-tier.
        assert!(is_stage_unlocked(&p, "mirkwooddeep", true));
        assert!(is_stage_unlocked(&p, "sunderland", true));
        assert_eq!(max_unlocked_difficulty(&p, "sunderland"), 1);
        assert!(!is_difficulty_unlocked(&p, "sunderland", 2));

        // Clearing mirkwood Normal (1) unlocks mirkwood Expert (2) AND mirkwooddeep Normal (1).
        record_stage_difficulty_clear(&mut p, "mirkwood", 1);
        assert_eq!(max_unlocked_difficulty(&p, "mirkwood"), 2);
        assert!(is_stage_unlocked(&p, "mirkwooddeep", false));
        assert!(!is_stage_unlocked(&p, "sunderland", false));

        record_stage_difficulty_clear(&mut p, "mirkwood", 2);
        assert_eq!(max_unlocked_difficulty(&p, "mirkwood"), 3);
        record_stage_difficulty_clear(&mut p, "mirkwood", 3);
        assert_eq!(max_unlocked_difficulty(&p, "mirkwood"), 4);

        // Legacy save migration: `cleared: ["mirkwood"]` maps to Normal (1) cleared -> Expert (2) unlocked.
        let legacy = serde_json::json!({ "cleared": ["mirkwood"] });
        let migrated = normalize(Some(&legacy));
        assert_eq!(max_cleared_difficulty(&migrated, "mirkwood"), 1);
        assert_eq!(max_unlocked_difficulty(&migrated, "mirkwood"), 2);
        assert!(is_stage_unlocked(&migrated, "mirkwooddeep", false));
    }

    #[test]
    fn test_sunderlandpoison_unlocks_directly_after_sunderland_skipping_mirkwoodfrost() {
        let mut p = defaults();
        assert!(PLAYABLE_STAGES.contains(&"sunderlandpoison"));
        assert!(!is_stage_unlocked(&p, "sunderlandpoison", false));
        assert!(is_stage_unlocked(&p, "sunderlandpoison", true));
        assert_eq!(max_unlocked_difficulty(&p, "sunderlandpoison"), 1);

        record_stage_difficulty_clear(&mut p, "mirkwood", 1);
        record_stage_difficulty_clear(&mut p, "mirkwooddeep", 1);
        assert!(is_stage_unlocked(&p, "sunderland", false));
        assert!(
            !is_stage_unlocked(&p, "sunderlandpoison", false),
            "sunderlandpoison must stay locked until sunderland is cleared"
        );

        // Clearing sunderland Normal (1) unlocks sunderlandpoison directly (skipping unimplemented mirkwoodfrost)
        record_stage_difficulty_clear(&mut p, "sunderland", 1);
        assert!(
            is_stage_unlocked(&p, "sunderlandpoison", false),
            "clearing sunderland must unlock sunderlandpoison without mirkwoodfrost"
        );
        assert!(!is_stage_unlocked(&p, "mirkwoodfrost", false));
    }

    #[test]
    fn test_equipment_real_stats_durability_repair_shop_and_sharan_quest() {
        let mut p = defaults();
        add_gold(&mut p, 2000);
        add_item(&mut p, "ironGreatsword", 1);
        add_item(&mut p, "syaShoulder", 1);
        assert!(equip(&mut p, "ironGreatsword", "swordman", 9));
        assert!(equip(&mut p, "syaShoulder", "swordman", 9));

        let stats = effective_equipment_stats(&p);
        assert_eq!(stats.phys_atk, 60);
        assert_eq!(stats.phys_def, 92);
        assert_eq!(stats.weapon_kind, WeaponKind::Greatsword);
        assert_eq!(stats.broken_slots, 0);

        // Degrade weapon durability to 0 -> stats disable, item is NOT destroyed!
        assert!(degrade_weapon_durability(&mut p, 999));
        assert_eq!(
            p.equipment.get("weapon").and_then(|v| v.as_deref()),
            Some("ironGreatsword")
        );
        let broken = effective_equipment_stats(&p);
        assert_eq!(broken.phys_atk, 0, "0-durability weapon grants 0 atk");
        assert_eq!(broken.phys_def, 92, "undamaged armor still grants def");
        assert_eq!(broken.broken_slots, 1);

        // Repair all restores full durability and deducts gold
        let cost = repair_all_cost(&p);
        assert!(cost > 0);
        assert_eq!(repair_all(&mut p), Some(cost));
        assert_eq!(effective_equipment_stats(&p).phys_atk, 60);
        assert_eq!(repair_all_cost(&p), 0);

        // Danji random pot & selling
        let pot_item = buy_danji_pot(&mut p, 1).expect("danji pot");
        assert!(p.items.get(pot_item).copied().unwrap_or(0) >= 1);
        assert!(sell_item(&mut p, pot_item).is_some());

        // Sharan quest 《修补大魔法阵的材料》 full collect -> turn in loop
        assert!(accept(&mut p, "repairMagicCircle"));
        add_item(&mut p, "frostCrystal", 2);
        add_item(&mut p, "goblinGlue", 2);
        add_item(&mut p, "catFluid", 2);
        assert_eq!(items_in_category(&p, ItemCategory::Quest).len(), 3);
        sync_collect_quests(&mut p);
        assert!(p.quests["repairMagicCircle"].done);
        let rw = turn_in_sharan_quest(&mut p).expect("sharan reward");
        assert_eq!(rw.xp, 775);
        assert_eq!(items_in_category(&p, ItemCategory::Quest).len(), 0);
    }

    #[test]
    fn test_sell_item_rules_single_unit_and_protected_items() {
        let mut p = defaults();
        p.gold = 100;
        add_item(&mut p, "ironGreatsword", 1);
        add_item(&mut p, "material", 4);
        add_item(&mut p, "frostCrystal", 2);

        // Single equipment sells immediately and removes entry from bag
        let expected_sword_gold = item_spec("ironGreatsword").unwrap().price / 2;
        assert_eq!(
            try_sell_item(&mut p, "ironGreatsword"),
            Ok(expected_sword_gold)
        );
        assert_eq!(p.items.get("ironGreatsword").copied().unwrap_or(0), 0);
        assert_eq!(p.gold, 100 + expected_sword_gold);

        // Stacked consumable sells exactly 1 unit per call
        let expected_pot_gold = item_spec("hpPotion").unwrap().price / 2;
        assert_eq!(p.items.get("hpPotion").copied(), Some(5));
        assert_eq!(try_sell_item(&mut p, "hpPotion"), Ok(expected_pot_gold));
        assert_eq!(p.items.get("hpPotion").copied(), Some(4));

        // Stacked material sells exactly 1 unit per call
        let expected_mat_gold = item_spec("material").unwrap().price / 2;
        assert_eq!(try_sell_item(&mut p, "material"), Ok(expected_mat_gold));
        assert_eq!(p.items.get("material").copied(), Some(3));

        // Resurrect coin is unsellable
        let gold_before = p.gold;
        assert_eq!(
            try_sell_item(&mut p, "resurrectCoin"),
            Err(SellError::UnsellableResurrectCoin)
        );
        assert_eq!(sell_item(&mut p, "resurrectCoin"), None);
        assert_eq!(p.items.get("resurrectCoin").copied(), Some(3));
        assert_eq!(p.gold, gold_before);

        // Quest items are unsellable
        assert_eq!(
            try_sell_item(&mut p, "frostCrystal"),
            Err(SellError::UnsellableQuestItem)
        );
        assert_eq!(sell_item(&mut p, "frostCrystal"), None);
        assert_eq!(p.items.get("frostCrystal").copied(), Some(2));
        assert_eq!(p.gold, gold_before);
    }

    #[test]
    fn test_mail_defaults_migration_claim_and_delete_lifecycle() {
        // 1. New save has 1 welcome supply mail from 赛丽亚 with gold + HP/MP potions
        let mut p = defaults();
        assert_eq!(p.mails.len(), 1);
        let welcome = &p.mails[0];
        assert_eq!(welcome.sender, "赛丽亚");
        assert_eq!(welcome.subject, "冒险家欢迎补给");
        assert!(!welcome.read);
        assert!(!welcome.claimed);
        assert!(welcome.has_unclaimed_attachment());
        assert!(welcome.gold > 0);
        assert!(!welcome.items.is_empty());

        // 2. Cannot delete unread mail or mail with unclaimed attachment
        assert!(!delete_mail(&mut p, 0));
        assert!(mark_mail_read(&mut p, 0));
        assert!(!mark_mail_read(&mut p, 0), "second mark_read is a no-op");
        assert!(p.mails[0].read);
        assert!(
            !delete_mail(&mut p, 0),
            "cannot delete mail while attachment is unclaimed"
        );

        // 3. Claiming attachment adds gold + items to bag and prevents double-claim
        let gold_before = p.gold;
        let hp_before = consumable_count(&p, "hpPotion");
        let mp_before = consumable_count(&p, "mpPotion");
        let expected_gold = p.mails[0].gold;
        let claimed = claim_mail_attachment(&mut p, 0).expect("claim welcome mail");
        assert_eq!(claimed.gold, expected_gold);
        assert_eq!(p.gold, gold_before + expected_gold);
        assert!(consumable_count(&p, "hpPotion") > hp_before);
        assert!(consumable_count(&p, "mpPotion") > mp_before);
        assert!(p.mails[0].claimed);
        assert!(!p.mails[0].has_unclaimed_attachment());
        assert_eq!(
            claim_mail_attachment(&mut p, 0),
            None,
            "double-claim must be prevented"
        );
        assert_eq!(p.gold, gold_before + expected_gold);

        // 4. Read + claimed mail can now be deleted, and empty mailbox persists across serialize/deserialize
        assert!(delete_mail(&mut p, 0));
        assert!(p.mails.is_empty());
        assert!(!delete_mail(&mut p, 0));
        let json = serialize(&p);
        let reloaded = deserialize(&json);
        assert!(
            reloaded.mails.is_empty(),
            "deleted empty mailbox must stay empty after reload"
        );
        assert_eq!(reloaded.gold, p.gold);

        // 5. Legacy save without `mails` field smoothly migrates without losing existing data
        let legacy_json =
            r#"{"version":1,"gold":777,"items":{"hpPotion":9},"cleared":["mirkwood"]}"#;
        let migrated = deserialize(legacy_json);
        assert_eq!(migrated.gold, 777);
        assert_eq!(consumable_count(&migrated, "hpPotion"), 9);
        assert_eq!(migrated.cleared, vec!["mirkwood".to_string()]);
        assert_eq!(
            migrated.mails.len(),
            1,
            "legacy save without mails field receives default welcome mail"
        );
        assert_eq!(migrated.mails[0].subject, "冒险家欢迎补给");
    }

    #[test]
    fn test_sunderlandpoison_items_equip_restrictions_and_sellability() {
        let mut p = defaults();

        // 1. Reference item 归泉之铃 (guiquanBell): Priest weapon, cannot be equipped by Slayer, sellable
        let bell = item_spec("guiquanBell").expect("guiquanBell must exist in ITEMS");
        assert_eq!(bell.name, "归泉之铃");
        assert_eq!(bell.category, ItemCategory::Equipment);
        assert_eq!(bell.slot, Some("weapon"));
        assert_eq!(bag_item_id_for_loot_name("归泉之铃"), "guiquanBell");

        assert!(add_item(&mut p, "guiquanBell", 1));
        assert!(!can_equip(&p, "guiquanBell", "swordman", 12));
        assert!(matches!(
            try_equip(&mut p, "guiquanBell", "berserker", 12),
            Err(EquipError::WrongJob(_))
        ));
        assert!(can_equip(&p, "guiquanBell", "priest", 10));

        let gold_before = p.gold;
        let sold_gold = sell_item(&mut p, "guiquanBell").expect("guiquanBell must be sellable");
        assert!(sold_gold > 0);
        assert_eq!(p.gold, gold_before + sold_gold);
        assert_eq!(p.items.get("guiquanBell").copied().unwrap_or(0), 0);

        // 2. Lv.8-12 Slayer gear & consumable in sunderlandpoison pool
        let katana = item_spec("steelKatana").expect("steelKatana must exist in ITEMS");
        assert_eq!(katana.name, "精钢太刀");
        assert_eq!(katana.weapon_kind, WeaponKind::Katana);
        assert_eq!(katana.min_level, Some(10));
        assert_eq!(bag_item_id_for_loot_name("精钢太刀"), "steelKatana");
        assert!(add_item(&mut p, "steelKatana", 1));
        assert!(matches!(
            try_equip(&mut p, "steelKatana", "swordman", 8),
            Err(EquipError::LevelTooLow(10))
        ));
        assert!(equip(&mut p, "steelKatana", "swordman", 10));

        let armor = item_spec("poisonScaleArmor").expect("poisonScaleArmor must exist in ITEMS");
        assert_eq!(armor.name, "毒鳞轻甲上衣");
        assert_eq!(armor.slot, Some("top"));
        assert_eq!(armor.min_level, Some(8));
        assert_eq!(
            bag_item_id_for_loot_name("毒鳞轻甲上衣"),
            "poisonScaleArmor"
        );
        assert!(add_item(&mut p, "poisonScaleArmor", 1));
        assert!(equip(&mut p, "poisonScaleArmor", "swordman", 8));

        let herb = item_spec("antidoteHerb").expect("antidoteHerb must exist in ITEMS");
        assert_eq!(herb.name, "解毒草");
        assert_eq!(herb.category, ItemCategory::Consumable);
        assert!(herb.hp > 0);
        assert_eq!(bag_item_id_for_loot_name("解毒草"), "antidoteHerb");
    }

    #[test]
    fn test_compute_character_stats_reacts_to_level_and_equipment() {
        let mut p = defaults();
        let s1 = compute_character_stats(&p, 1);
        let s11 = compute_character_stats(&p, 11);
        assert!(s11.max_hp > s1.max_hp && s11.max_mp > s1.max_mp);
        assert!(s11.strength > s1.strength && s11.intelligence > s1.intelligence);
        assert!(s11.vitality > s1.vitality && s11.spirit > s1.spirit);
        assert!(s11.phys_atk > s1.phys_atk && s11.mag_atk > s1.mag_atk);
        assert!(s11.phys_def > s1.phys_def && s11.mag_def > s1.mag_def);
        assert!(s11.phys_crit_pct >= 1.5 && s11.mag_crit_pct >= 1.5);
        assert_eq!(s11.exorcism, 0);

        // Unequipping starter weapon lowers phys_atk and mag_atk immediately
        let with_weapon = compute_character_stats(&p, 11);
        assert!(unequip(&mut p, "weapon"));
        let unarmed = compute_character_stats(&p, 11);
        assert!(unarmed.phys_atk < with_weapon.phys_atk);
        assert!(unarmed.mag_atk < with_weapon.mag_atk);

        // Equipping a katana raises phys_crit and atk_speed_pct
        assert!(add_item(&mut p, "steelKatana", 1));
        assert!(equip(&mut p, "steelKatana", "swordman", 11));
        let with_katana = compute_character_stats(&p, 11);
        assert!(with_katana.phys_atk > unarmed.phys_atk);
        assert!(with_katana.atk_speed_pct > 0.0);
        assert!(with_katana.phys_crit_pct > unarmed.phys_crit_pct);

        // Equipping armor raises phys_def and mag_def
        assert!(add_item(&mut p, "poisonScaleArmor", 1));
        assert!(equip(&mut p, "poisonScaleArmor", "swordman", 11));
        let with_armor = compute_character_stats(&p, 11);
        assert!(with_armor.phys_def > with_katana.phys_def);
        assert!(with_armor.mag_def > with_katana.mag_def);

        // Broken weapon (0 durability) contributes 0 attack bonus
        p.durability.insert("weapon".to_string(), 0);
        let broken_weapon = compute_character_stats(&p, 11);
        assert!(broken_weapon.phys_atk < with_armor.phys_atk);
    }

    #[test]
    fn test_sell_qty_and_session_buyback_exact_price() {
        let mut p = defaults();
        p.gold = 100;
        add_item(&mut p, "ironGreatsword", 1);
        add_item(&mut p, "material", 5);
        add_item(&mut p, "frostCrystal", 2);

        // Unsellable guards apply to qty sells too
        assert_eq!(
            try_sell_item_qty(&mut p, "resurrectCoin", 1),
            Err(SellError::UnsellableResurrectCoin)
        );
        assert_eq!(
            try_sell_item_qty(&mut p, "frostCrystal", 2),
            Err(SellError::UnsellableQuestItem)
        );

        // Single equipment sell returns BuybackEntry for 1 unit at half price
        let sword_unit = sell_unit_price(item_spec("ironGreatsword").unwrap());
        let (qty, gold) = try_sell_item_qty(&mut p, "ironGreatsword", 1).expect("sell sword");
        assert_eq!(qty, 1);
        assert_eq!(gold, sword_unit);
        assert_eq!(p.items.get("ironGreatsword").copied().unwrap_or(0), 0);
        assert_eq!(p.gold, 100 + sword_unit);

        // Full-stack sell on material (qty = u32::MAX clamps to available stack of 5)
        let mat_unit = sell_unit_price(item_spec("material").unwrap());
        let (mat_qty, mat_gold) =
            try_sell_item_qty(&mut p, "material", u32::MAX).expect("sell full stack");
        assert_eq!(mat_qty, 5);
        assert_eq!(mat_gold, mat_unit * 5);
        assert_eq!(p.items.get("material").copied().unwrap_or(0), 0);
        assert_eq!(p.gold, 100 + sword_unit + mat_gold);

        // Buyback restores exact stack at exact sell price
        let entry = BuybackEntry {
            item_id: "material".to_string(),
            count: mat_qty,
            total_gold: mat_gold,
        };
        assert!(try_buyback(&mut p, &entry));
        assert_eq!(p.items.get("material").copied(), Some(5));
        assert_eq!(p.gold, 100 + sword_unit);

        // Insufficient gold rejects buyback without mutating bag or gold
        p.gold = 0;
        let sword_entry = BuybackEntry {
            item_id: "ironGreatsword".to_string(),
            count: 1,
            total_gold: sword_unit,
        };
        assert!(!try_buyback(&mut p, &sword_entry));
        assert_eq!(p.items.get("ironGreatsword").copied().unwrap_or(0), 0);
        assert_eq!(p.gold, 0);
    }

    #[test]
    fn test_sort_inventory_compacts_and_orders_deterministically() {
        let mut p = defaults();
        p.items.clear();
        // Insert out of order across categories, grades, levels, plus a 0-count stale entry
        p.items.insert("frostCrystal".to_string(), 2); // Quest
        p.items.insert("staleEmpty".to_string(), 0); // Zero-count -> must be compacted away
        p.items.insert("hpPotion".to_string(), 4); // Consumable (普通)
        p.items.insert("rustyBlade".to_string(), 1); // Equipment (下级, Lv.1)
        p.items.insert("resurrectCoin".to_string(), 3); // Consumable (稀有)
        p.items.insert("ironGreatsword".to_string(), 1); // Equipment (最上级, Lv.5)
        p.items.insert("steelKatana".to_string(), 1); // Equipment (上级, Lv.6)
        p.items.insert("material".to_string(), 5); // Material

        assert!(p.sort_inventory(), "unsorted bag must report changed=true");
        let ordered: Vec<&str> = p.items.keys().map(String::as_str).collect();
        assert_eq!(
            ordered,
            vec![
                "ironGreatsword", // Equipment, 最上级
                "steelKatana",    // Equipment, 上级
                "rustyBlade",     // Equipment, 下级
                "resurrectCoin",  // Consumable, 稀有
                "hpPotion",       // Consumable, 普通
                "material",       // Material
                "frostCrystal",   // Quest
            ]
        );
        assert!(!p.items.contains_key("staleEmpty"));
        assert!(
            !p.sort_inventory(),
            "sorting an already-sorted bag must be idempotent (changed=false)"
        );
    }

    #[test]
    fn test_sunderlandpoison_quest_chain_unlock_drop_difficulty_and_turn_in() {
        let mut p = defaults();
        // 1. Locked before clearing sunderland; cannot accept or silently drop
        assert!(!is_quest_unlocked(&p, "poisonFragrance"));
        assert!(!accept(&mut p, "poisonFragrance"));
        assert!(!accept(&mut p, "slayerRoad4"));
        assert!(!accept(&mut p, "strongerEnemy"));
        note_stage_kill(&mut p, "sunderlandpoison", "penrilBoss", 1);
        assert_eq!(p.items.get("fenrirPoisonBag").copied().unwrap_or(0), 0);

        // 2. Clearing sunderland unlocks all 3 Poison Sunderland main quests
        record_stage_difficulty_clear(&mut p, "sunderland", 1);
        assert!(is_quest_unlocked(&p, "poisonFragrance"));
        assert!(accept(&mut p, "poisonFragrance"));
        assert!(accept(&mut p, "slayerRoad4"));
        assert!(accept(&mut p, "strongerEnemy"));

        // 3. `毒香`: killing penrilBoss drops 毒猫王的毒药袋 x1 (unsellable), turning in consumes it and grants 强韧的稻草项链
        note_stage_kill(&mut p, "sunderlandpoison", "penrilBoss", 1);
        assert_eq!(p.items.get("fenrirPoisonBag").copied(), Some(1));
        assert_eq!(
            can_sell_item("fenrirPoisonBag").err(),
            Some(SellError::UnsellableQuestItem)
        );
        assert!(p.quests["poisonFragrance"].done);
        let rw = turn_in(&mut p, "poisonFragrance").expect("turn in poisonFragrance");
        assert_eq!(rw.gold, 600);
        assert_eq!(rw.xp, 1200);
        assert_eq!(rw.item, Some("strawNecklace"));
        assert_eq!(p.items.get("fenrirPoisonBag").copied().unwrap_or(0), 0);
        assert_eq!(p.items.get("strawNecklace").copied(), Some(1));

        // 4. `鬼剑士之路 - 第四次修炼`: 6 kurogaru kills in sunderlandpoison
        note_stage_kill(&mut p, "sunderlandpoison", "kurogaru", 4);
        note_stage_kill(&mut p, "sunderlandpoison", "kurogaruChampion", 2);
        assert!(p.quests["slayerRoad4"].done);
        let rw2 = turn_in(&mut p, "slayerRoad4").expect("turn in slayerRoad4");
        assert_eq!(rw2.item, Some("steelKatana"));

        // 5. `更强的敌人`: Normal (tier 1) does NOT complete it; Adventure (tier 2) DOES
        record_stage_difficulty_clear(&mut p, "sunderlandpoison", 1);
        assert!(!p.quests["strongerEnemy"].done);
        record_stage_difficulty_clear(&mut p, "sunderlandpoison", 2);
        assert!(p.quests["strongerEnemy"].done);
        let rw3 = turn_in(&mut p, "strongerEnemy").expect("turn in strongerEnemy");
        assert_eq!(rw3.gold, 600);
    }
}
