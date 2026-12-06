//! HUD, minimap, skill bar, loadout/progress panels, and overlays (`src/render.js`).

use crate::canvas::{Canvas, Rgba, TextAlign};
use crate::results::ContinueAction;
use crate::sprites::SpriteStore;
use crate::tables::rect_at;
use core_rs::constants::*;
use core_rs::dungeon::MINIMAP_DIR_E;
use core_rs::dungeon::MINIMAP_DIR_N;
use core_rs::dungeon::MINIMAP_DIR_S;
use core_rs::dungeon::MINIMAP_DIR_W;
use core_rs::types::*;
use progress_rs::{ProgressProfile, ITEMS, QUESTS};
use records_rs::{format_seconds, RecordStore};
use reward_rs::{snapshot as reward_snapshot, RewardPhase, RewardState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressPanelKind {
    None,
    Bag,
    Quest,
    Equip,
    Shop,
    DanjiMenu,
    SystemMenu,
    Mail,
    NpcDialogue(&'static str),
}

/// Live audio toggle state displayed by [`ProgressPanelKind::SystemMenu`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemMenuState {
    pub bgm_enabled: bool,
    pub sfx_enabled: bool,
}

impl Default for SystemMenuState {
    fn default() -> Self {
        Self {
            bgm_enabled: true,
            sfx_enabled: true,
        }
    }
}

/// Top-right dungeon map window presentation mode (ADR 0068 / ADR 0074).
/// Dungeons start in circular `Radar` mode and toggle to fog-free square `Window` mode via Tab or click.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapMode {
    #[default]
    Radar,
    Window,
}

impl MapMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Radar => Self::Window,
            Self::Window => Self::Radar,
        }
    }
}

/// Logical 720x540 HUD rectangle for map window layout & hit-testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Logical 720x540 rect for the Title screen "测试版本" checkbox (ADR 0075).
pub const TITLE_TEST_MODE_RECT: MapRect = MapRect {
    x: (VIEW_LEFT as f32) + 210.0,
    y: 508.0,
    w: 290.0,
    h: 24.0,
};

pub fn hit_test_title_test_mode(ax: f32, ay: f32) -> bool {
    (TITLE_TEST_MODE_RECT.x..=TITLE_TEST_MODE_RECT.x + TITLE_TEST_MODE_RECT.w).contains(&ax)
        && (TITLE_TEST_MODE_RECT.y..=TITLE_TEST_MODE_RECT.y + TITLE_TEST_MODE_RECT.h).contains(&ay)
}

pub fn draw_title_test_mode_toggle(c: &mut Canvas<'_>, test_mode: bool, hovered: bool) {
    let r = TITLE_TEST_MODE_RECT;
    let box_s = 14.0f32;
    let bx = r.x;
    let by = r.y + 4.0;
    c.fill_round_rect(
        bx,
        by,
        box_s,
        box_s,
        2.0,
        if test_mode {
            Rgba::new(42, 92, 46, 245)
        } else {
            Rgba::new(18, 22, 34, 240)
        },
    );
    c.stroke_round_rect(
        bx,
        by,
        box_s,
        box_s,
        2.0,
        if hovered || test_mode {
            Rgba::new(255, 214, 107, 255)
        } else {
            Rgba::new(160, 172, 196, 230)
        },
        1.5,
    );
    if test_mode {
        c.draw_line(
            bx + 3.0,
            by + 7.5,
            bx + 6.2,
            by + 11.0,
            Rgba::new(146, 255, 146, 255),
            2.0,
        );
        c.draw_line(
            bx + 6.2,
            by + 11.0,
            bx + 11.5,
            by + 3.5,
            Rgba::new(146, 255, 146, 255),
            2.0,
        );
    }
    c.fill_text(
        "测试版本（解锁全关卡，难度逐级解锁）",
        bx + box_s + 8.0,
        r.y + 16.0,
        13.0,
        if test_mode {
            Rgba::new(172, 255, 168, 255)
        } else if hovered {
            Rgba::new(255, 236, 178, 255)
        } else {
            Rgba::new(196, 206, 224, 235)
        },
        TextAlign::Left,
        Some(Rgba::new(0, 0, 0, 220)),
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShopMode {
    #[default]
    Browse,
    Sell,
    RepairSingle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShopKind {
    #[default]
    Town,
    Delilah,
}

#[derive(Debug, Clone, Copy)]
pub struct SellConfirmView<'a> {
    pub item_name: &'a str,
    pub qty: u32,
    pub total_gold: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ShopView<'a> {
    pub kind: ShopKind,
    pub mode: ShopMode,
    pub buyback: &'a [progress_rs::BuybackEntry],
    pub sell_confirm: Option<SellConfirmView<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    Close,
    InteractSlot(usize),
    InteractBagSlot(usize),
    InteractEquipSlot(usize),
    SalvageFirst,
    RepairAll,
    ToggleShopSellMode,
    ShopBuy,
    ToggleShopRepairMode,
    BuybackSlot(usize),
    ConfirmSell,
    CancelSell,
    BuyDanjiPot,
    DanjiDialog,
    DanjiOpenShop,
    DanjiOpenQuest,
    SelectLoadoutSlot(usize),
    AssignLoadoutSkill(usize),
    CycleLoadoutSkill(isize),
    SelectBagTab(usize),
    SortBag,
    SellBagSlot(usize),
    RepairEquipSlot(usize),
    ToggleBgm,
    ToggleSfx,
    ReturnToTitle,
    SelectMail(usize),
    ClaimMailAttachment,
    DeleteSelectedMail,
    CloseCharacterInfo,
    SelectCharacterInfoTab(usize),
    ScrollQuest(isize),
}

/// Active mouse drag payload for skill quickbar & inventory drag-and-drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragPayload {
    SkillFromLibrary(String),
    SkillFromSlot(usize, String),
    BagItem(String),
    EquipSlot(&'static str, String),
}

/// Domain-resolved target for a panel slot click or digit shortcut.
///
/// Computed from the exact same ordered lists (`bag_entries_for_tab`, `EQUIP_SLOTS`,
/// `QUESTS`, `shop_items`) used by panel drawing and hit-testing, so callers never
/// duplicate item-filtering logic across the seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelSlotTarget {
    BagItem(String),
    EquipSlot(&'static str),
    Quest(&'static str),
    ShopItem(&'static str),
}

pub fn resolve_panel_slot(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    slot_idx: usize,
) -> Option<PanelSlotTarget> {
    match panel {
        ProgressPanelKind::Bag => bag_entries_for_tab(progress, bag_tab)
            .get(slot_idx)
            .map(|(id, _)| PanelSlotTarget::BagItem((*id).to_string())),
        ProgressPanelKind::Equip => progress_rs::EQUIP_SLOTS
            .get(slot_idx)
            .copied()
            .map(PanelSlotTarget::EquipSlot),
        ProgressPanelKind::Quest => QUESTS.get(slot_idx).map(|q| PanelSlotTarget::Quest(q.id)),
        ProgressPanelKind::Shop => shop_items()
            .get(slot_idx)
            .map(|it| PanelSlotTarget::ShopItem(it.id)),
        ProgressPanelKind::None
        | ProgressPanelKind::DanjiMenu
        | ProgressPanelKind::SystemMenu
        | ProgressPanelKind::Mail
        | ProgressPanelKind::NpcDialogue(_) => None,
    }
}

pub fn resolve_sell_bag_slot(progress: &ProgressProfile, slot_idx: usize) -> Option<String> {
    bag_entries(progress)
        .get(slot_idx)
        .map(|(id, _)| (*id).to_string())
}

#[cfg(test)]
mod slot_resolver_tests {
    use super::*;

    #[test]
    fn test_resolve_panel_slot_and_sell_bag_slot_share_single_source() {
        let mut p = progress_rs::defaults();
        progress_rs::add_item(&mut p, "ironGreatsword", 1);

        // Equipment tab (0) resolves ironGreatsword
        assert_eq!(
            resolve_panel_slot(ProgressPanelKind::Bag, &p, 0, 0),
            Some(PanelSlotTarget::BagItem("ironGreatsword".to_string()))
        );
        // Equip slot 0 is weapon
        assert_eq!(
            resolve_panel_slot(ProgressPanelKind::Equip, &p, 0, 0),
            Some(PanelSlotTarget::EquipSlot("weapon"))
        );
        // Quest slot 0 is main
        assert_eq!(
            resolve_panel_slot(ProgressPanelKind::Quest, &p, 0, 0),
            Some(PanelSlotTarget::Quest("main"))
        );
        // Shop slot 0 matches shop_items()[0]
        assert_eq!(
            resolve_panel_slot(ProgressPanelKind::Shop, &p, 0, 0),
            Some(PanelSlotTarget::ShopItem(shop_items()[0].id))
        );
        // Sell bag slot 0 matches bag_entries()[0]
        assert_eq!(
            resolve_sell_bag_slot(&p, 0),
            bag_entries(&p).first().map(|(id, _)| (*id).to_string())
        );
    }
}

pub struct RenderMeta<'a> {
    pub title: bool,
    pub attract: bool,
    pub paused: bool,
    pub show_help: bool,
    pub loadout: &'a [Option<String>],
    pub loadout_open: bool,
    pub progress_panel: ProgressPanelKind,
    pub progress: &'a ProgressProfile,
    pub records: &'a RecordStore,
    pub reward: Option<&'a RewardState>,
    pub region_open: bool,
    pub region_selected: &'a str,
    pub hint: Option<&'a str>,
    pub seed: u32,
    pub stage_id: &'a str,
    pub map_mode: MapMode,
    pub continue_hover: Option<ContinueAction>,
    pub reward_card_hover: Option<usize>,
}

pub fn render_loading(c: &mut Canvas<'_>, loaded: usize, total: usize) {
    let ratio = if total > 0 {
        (loaded as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = (ARENA_WIDTH * 0.5) as f32;
    let cy = (ARENA_HEIGHT * 0.42) as f32;
    c.clear(Rgba::new(5, 7, 11, 255));
    c.fill_text(
        "NANO DNF",
        cx,
        cy - 18.0,
        46.0,
        Rgba::new(227, 191, 114, 255),
        TextAlign::Center,
        None,
    );
    c.fill_text(
        "鬼剑士 · 地下城试炼",
        cx,
        cy + 14.0,
        15.0,
        Rgba::new(232, 220, 190, 190),
        TextAlign::Center,
        None,
    );
    let bar_w = 300.0;
    let bar_h = 10.0;
    let bx = cx - bar_w * 0.5;
    let by = cy + 54.0;
    c.fill_round_rect(bx, by, bar_w, bar_h, 5.0, Rgba::new(16, 22, 30, 255));
    c.stroke_round_rect(
        bx,
        by,
        bar_w,
        bar_h,
        5.0,
        Rgba::new(226, 191, 114, 120),
        1.0,
    );
    if ratio > 0.0 {
        c.fill_round_rect(
            bx + 2.0,
            by + 2.0,
            ((bar_w - 4.0) * ratio).max(2.0),
            bar_h - 4.0,
            3.0,
            Rgba::new(186, 152, 82, 255),
        );
    }
}

pub fn draw_hud_video(
    c: &mut Canvas<'_>,
    state: &State,
    sprites: &SpriteStore,
    meta: &RenderMeta<'_>,
) {
    crate::hud_classic::draw_bottom_hud(c, state, sprites, meta);

    // Awakening cut-in illustration (魔狱血刹)
    if let Some(sk_id) = state.player.skill_id.as_deref() {
        if matches!(sk_id, "hellbenter" | "hellbenterSlam") && state.player.skill_timer > 0.0 {
            if let Some(aw) = sprites.get("awakening") {
                let dur = core_rs::TABLES
                    .skills
                    .get(sk_id)
                    .map(|s| s.duration.max(0.2))
                    .unwrap_or(1.0);
                let elapsed = (dur - state.player.skill_timer).max(0.0);
                let alpha = if elapsed < 0.12 {
                    (elapsed / 0.12) as f32
                } else if elapsed > 0.88 {
                    (1.0 - (elapsed - 0.88) / 0.12).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                if alpha > 0.01 {
                    let dw = aw.width() as f32 * 0.5;
                    let dh = aw.height() as f32 * 0.5;
                    let slide = (elapsed / 0.12).min(1.0) as f32;
                    let dx = (VIEW_LEFT + VIEW_WIDTH) as f32 - dw * slide;
                    let dy = 500.0 - dh;
                    c.draw_image(
                        aw,
                        0,
                        0,
                        aw.width(),
                        aw.height(),
                        dx,
                        dy,
                        dw,
                        dh,
                        false,
                        alpha * 0.92,
                        0.0,
                    );
                }
            }
        }
    }

    // Current target panel (top-left: avatar, race badge, Lv+name, full-width multi-layer boss HP)
    crate::combat_info::draw_target_panel(c, state, sprites);

    // Combat loot log (top-left directly underneath target bar, hidden behind full-screen title)
    if !meta.title {
        crate::combat_info::draw_combat_log(c, state);
    }

    // Persistent live combat rating panel (right side above bottom HUD; frozen on clear)
    if !meta.title && (!state.victory || state.post_clear) {
        crate::combat_info::draw_rating_panel(c, state, sprites);
    }

    // Hint bar
    if let Some(hint_text) = meta.hint {
        draw_hint_bar(c, hint_text);
    }
}

pub fn draw_hint_bar(c: &mut Canvas<'_>, hint_text: &str) {
    let left = VIEW_LEFT as f32;
    let bottom = ARENA_HEIGHT as f32;
    c.fill_round_rect(
        left + 140.0,
        bottom - 110.0,
        VIEW_WIDTH as f32 - 280.0,
        24.0,
        6.0,
        Rgba::new(12, 18, 28, 215),
    );
    c.fill_text(
        hint_text,
        (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32,
        bottom - 94.0,
        12.0,
        Rgba::new(250, 224, 145, 255),
        TextAlign::Center,
        None,
    );
}

// --- Top-right dual-mode map window (circular radar + fog-free square map) ---
// Measurements from reference recordings V1 (00001-幽暗密林.mp4) and V2 (00002-幽暗密林深处.mp4),
// matching audits 107/108/110/111 and ADR 0068 / ADR 0074.
const MINIMAP_TILE: f32 = 18.0;
const MINIMAP_SCALE: f32 = 1.125;
const MINIMAP_TITLE_H: f32 = 18.0;
const MINIMAP_MARGIN_RIGHT: f32 = 15.0;
const MINIMAP_WINDOW_TOP: f32 = 28.5;
const RADAR_RING_W: f32 = 104.0;
const RADAR_RING_H: f32 = 104.0;
const RADAR_MARGIN_RIGHT: f32 = 9.0;
const RADAR_TOP: f32 = 23.5;
const RADAR_CIRCLE_CX: f32 = 54.5;
const RADAR_CIRCLE_CY: f32 = 49.5;
const RADAR_CONTENT_OX: f32 = 62.0;
const RADAR_CONTENT_OY: f32 = 57.5;
const RADAR_RADIUS: f32 = 45.0;
const RADAR_MARKER_PIVOT_X: f32 = 6.0;
const RADAR_MARKER_PIVOT_Y: f32 = 10.0;

// Piece rects in `assets/minimap.png`: (sx, sy, sw, sh).
const PIECE_BLANK: (u32, u32, u32, u32) = (0, 18, 18, 18);
const PIECE_BOSS: (u32, u32, u32, u32) = (44, 18, 16, 14);
const PIECE_MARKER: (u32, u32, u32, u32) = (64, 18, 14, 19);
const PIECE_RING: (u32, u32, u32, u32) = (82, 18, 104, 104);
const PIECE_TL: (u32, u32, u32, u32) = (190, 18, 5, 5);
const PIECE_TOP: (u32, u32, u32, u32) = (199, 18, 18, 5);
const PIECE_TR: (u32, u32, u32, u32) = (221, 18, 4, 5);
const PIECE_LEFT: (u32, u32, u32, u32) = (229, 18, 5, 18);
const PIECE_CENTRE: (u32, u32, u32, u32) = (238, 18, 18, 18);
const PIECE_RIGHT: (u32, u32, u32, u32) = (260, 18, 4, 18);
const PIECE_BL: (u32, u32, u32, u32) = (268, 18, 5, 4);
const PIECE_BOTTOM: (u32, u32, u32, u32) = (277, 18, 18, 4);
const PIECE_BR: (u32, u32, u32, u32) = (299, 18, 4, 4);
const PIECE_RADAR_BG: (u32, u32, u32, u32) = (307, 18, 74, 74);
const PIECE_RADAR_COUNTER: (u32, u32, u32, u32) = (385, 18, 54, 23);
const PIECE_RADAR_BUTTON: (u32, u32, u32, u32) = (589, 18, 24, 24);
const PIECE_RADAR_BANNER: (u32, u32, u32, u32) = (617, 18, 202, 23);
const PIECE_RADAR_DIGITS: [(u32, u32, u32, u32); 10] = [
    (443, 18, 11, 13),
    (458, 18, 7, 13),
    (469, 18, 11, 13),
    (484, 18, 11, 13),
    (499, 18, 11, 13),
    (514, 18, 11, 13),
    (529, 18, 11, 13),
    (544, 18, 11, 13),
    (559, 18, 11, 13),
    (574, 18, 11, 13),
];

#[derive(Debug, Clone, Copy)]
struct RadarGeometry {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    centre_x: f32,
    centre_y: f32,
    content_x: f32,
    content_y: f32,
    radius: f32,
}

fn hud_right() -> f32 {
    (VIEW_LEFT + VIEW_WIDTH) as f32
}

fn radar_geometry() -> RadarGeometry {
    let w = RADAR_RING_W * MINIMAP_SCALE;
    let h = RADAR_RING_H * MINIMAP_SCALE;
    let x = hud_right() - RADAR_MARGIN_RIGHT - w;
    let y = RADAR_TOP;
    RadarGeometry {
        x,
        y,
        w,
        h,
        centre_x: x + RADAR_CIRCLE_CX * MINIMAP_SCALE,
        centre_y: y + RADAR_CIRCLE_CY * MINIMAP_SCALE,
        content_x: x + RADAR_CONTENT_OX,
        content_y: y + RADAR_CONTENT_OY,
        radius: RADAR_RADIUS * MINIMAP_SCALE,
    }
}

/// Fixed bounding box of the clickable radar magnifying glass toggle button in logical 720x540 HUD coords.
pub fn radar_button_box() -> MapRect {
    MapRect {
        x: hud_right() - 39.5,
        y: 25.75,
        w: PIECE_RADAR_BUTTON.2 as f32 * MINIMAP_SCALE,
        h: PIECE_RADAR_BUTTON.3 as f32 * MINIMAP_SCALE,
    }
}

/// Center `(cx, cy)` and `radius` of the circular radar disc in logical 720x540 HUD coords.
pub fn radar_disc_bounds() -> (f32, f32, f32) {
    let g = radar_geometry();
    (g.centre_x, g.centre_y, g.radius)
}

/// Outer bounding box of the square dungeon map window for a `cols x rows` dungeon in logical 720x540 HUD coords.
pub fn minimap_window_box(cols: usize, rows: usize) -> MapRect {
    let c = cols.max(1) as f32;
    let r = rows.max(1) as f32;
    let w = (c * MINIMAP_TILE + PIECE_LEFT.2 as f32 + PIECE_RIGHT.2 as f32) * MINIMAP_SCALE;
    let h = (r * MINIMAP_TILE + MINIMAP_TITLE_H + PIECE_TOP.3 as f32 + PIECE_BOTTOM.3 as f32)
        * MINIMAP_SCALE;
    MapRect {
        x: hud_right() - w - MINIMAP_MARGIN_RIGHT,
        y: MINIMAP_WINDOW_TOP,
        w,
        h,
    }
}

/// Returns `true` if a mouse click at logical 720x540 view coordinates `(x, y)` hits the map toggle control.
pub fn hit_test_minimap(x: f32, y: f32, mode: MapMode, cols: usize, rows: usize) -> bool {
    match mode {
        MapMode::Radar => {
            let btn = radar_button_box();
            let bx = x - (btn.x + btn.w * 0.5);
            let by = y - (btn.y + btn.h * 0.5);
            let btn_r = btn.w * 0.5;
            if bx * bx + by * by <= btn_r * btn_r {
                return true;
            }
            let (cx, cy, radius) = radar_disc_bounds();
            let dx = x - cx;
            let dy = y - cy;
            dx * dx + dy * dy <= (radius + 3.0) * (radius + 3.0)
        }
        MapMode::Window => {
            let b = minimap_window_box(cols, rows);
            if x < b.x || x > b.x + b.w || y < b.y || y > b.y + b.h {
                return false;
            }
            // Top-right ⊘ close/minimize button in the square map title bar.
            x >= b.x + b.w - 21.0 && y <= b.y + 18.0
        }
    }
}

fn minimap_tile_col(kind: &str, exits: u8) -> Option<u32> {
    if kind == "corr" {
        match exits {
            1 => Some(0),   // corr:N
            2 => Some(1),   // corr:E
            3 => Some(2),   // corr:NE
            4 => Some(3),   // corr:S
            5 => Some(4),   // corr:NS
            6 => Some(5),   // corr:ES
            7 => Some(6),   // corr:NES
            9 => Some(7),   // corr:NW
            10 => Some(8),  // corr:EW
            11 => Some(9),  // corr:NEW
            12 => Some(10), // corr:SW
            13 => Some(11), // corr:NSW
            14 => Some(12), // corr:ESW
            15 => Some(20), // corr:NESW shares room:NESW cross
            8 => Some(17),  // fallback room:W
            _ => None,
        }
    } else {
        match exits {
            1 => Some(13),  // room:N
            2 => Some(14),  // room:E
            3 => Some(2),   // fallback corr:NE
            4 => Some(15),  // room:S
            5 => Some(4),   // fallback corr:NS
            6 => Some(16),  // room:ES
            7 => Some(6),   // fallback corr:NES
            8 => Some(17),  // room:W
            9 => Some(18),  // room:NW
            10 => Some(8),  // fallback corr:EW
            11 => Some(9),  // fallback corr:NEW
            12 => Some(10), // fallback corr:SW
            13 => Some(11), // fallback corr:NSW
            14 => Some(19), // room:ESW
            15 => Some(20), // room:NESW
            _ => None,
        }
    }
}

fn draw_piece(
    c: &mut Canvas<'_>,
    sh: &tiny_skia::Pixmap,
    piece: (u32, u32, u32, u32),
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
) {
    c.draw_image(
        sh, piece.0, piece.1, piece.2, piece.3, dx, dy, dw, dh, false, 1.0, 0.0,
    );
}

fn draw_stage_title_banner(
    c: &mut Canvas<'_>,
    state: &State,
    mm_sheet: Option<&tiny_skia::Pixmap>,
) {
    let right = hud_right();
    let bw = PIECE_RADAR_BANNER.2 as f32 * MINIMAP_SCALE;
    let bh = PIECE_RADAR_BANNER.3 as f32 * MINIMAP_SCALE;
    let bx = right - bw;
    let by = 0.0;
    if let Some(sh) = mm_sheet {
        if sh.width() >= PIECE_RADAR_BANNER.0 + PIECE_RADAR_BANNER.2 {
            draw_piece(c, sh, PIECE_RADAR_BANNER, bx, by, bw, bh);
        } else {
            c.fill_rect(bx, by, bw, bh, Rgba::new(28, 12, 26, 205));
            c.draw_line(
                bx,
                bh - 1.5,
                right,
                bh - 1.5,
                Rgba::new(240, 206, 140, 220),
                1.2,
            );
        }
    } else {
        c.fill_rect(bx, by, bw, bh, Rgba::new(28, 12, 26, 205));
        c.draw_line(
            bx,
            bh - 1.5,
            right,
            bh - 1.5,
            Rgba::new(240, 206, 140, 220),
            1.2,
        );
    }

    let stage_name = core_rs::TABLES
        .stages
        .get(&state.stage_id)
        .map(|s| s.name.as_str())
        .unwrap_or(&state.stage_id);
    // Centered above the radar/map window, clear of the right-edge scroll filigree.
    let text_x = right - 80.0;
    let text_y = 17.0;
    c.fill_text(
        stage_name,
        text_x,
        text_y,
        13.5,
        Rgba::new(248, 236, 208, 255),
        TextAlign::Center,
        Some(Rgba::new(12, 6, 10, 220)),
    );
}

fn draw_radar_header(c: &mut Canvas<'_>, state: &State, mm_sheet: Option<&tiny_skia::Pixmap>) {
    let right = hud_right();
    let btn = radar_button_box();
    let kills = state.stats.kills;
    let text = kills.to_string();

    if let Some(sh) = mm_sheet {
        // Red pouch counter backing (audit 110)
        draw_piece(
            c,
            sh,
            PIECE_RADAR_COUNTER,
            right - 128.25,
            27.0,
            PIECE_RADAR_COUNTER.2 as f32 * MINIMAP_SCALE,
            PIECE_RADAR_COUNTER.3 as f32 * MINIMAP_SCALE,
        );
        // Native orange digits, right-aligned inside the counter pouch
        let mut total_w = 0.0f32;
        for b in text.bytes() {
            let d = (b - b'0') as usize;
            total_w += PIECE_RADAR_DIGITS[d].2 as f32;
        }
        total_w += text.len().saturating_sub(1) as f32;
        let mut dx = right - 74.375 - total_w * MINIMAP_SCALE;
        for b in text.bytes() {
            let d = (b - b'0') as usize;
            let piece = PIECE_RADAR_DIGITS[d];
            draw_piece(
                c,
                sh,
                piece,
                dx,
                32.5,
                piece.2 as f32 * MINIMAP_SCALE,
                piece.3 as f32 * MINIMAP_SCALE,
            );
            dx += (piece.2 as f32 + 1.0) * MINIMAP_SCALE;
        }
        // Native clickable magnifying glass button (audit 111)
        draw_piece(c, sh, PIECE_RADAR_BUTTON, btn.x, btn.y, btn.w, btn.h);
    } else {
        c.fill_round_rect(
            right - 128.25,
            27.0,
            60.0,
            24.0,
            10.0,
            Rgba::new(20, 18, 16, 220),
        );
        c.fill_text(
            &format!("× {text}"),
            right - 98.0,
            43.0,
            12.0,
            Rgba::new(255, 168, 56, 255),
            TextAlign::Center,
            Some(Rgba::new(0, 0, 0, 220)),
        );
        c.fill_ellipse(
            btn.x + btn.w * 0.5,
            btn.y + btn.h * 0.5,
            btn.w * 0.45,
            btn.h * 0.45,
            Rgba::new(110, 168, 240, 230),
        );
    }
}

fn draw_minimap_grid_and_tiles(
    c: &mut Canvas<'_>,
    dun: &Dungeon,
    mm_sheet: Option<&tiny_skia::Pixmap>,
    origin_x: f32,
    origin_y: f32,
    scale: f32,
) {
    let cell_pitch = MINIMAP_TILE * scale;
    // Grid base: blank tile for valid cells, pure black for missing holes (e.g. Mirkwood Deep (0,1)/(4,2))
    for row in 0..dun.rows {
        for col in 0..dun.cols {
            let gx = origin_x + col as f32 * cell_pitch;
            let gy = origin_y + row as f32 * cell_pitch;
            let has_cell = dun
                .cells
                .iter()
                .any(|cell| cell.col == col && cell.row == row);
            if !has_cell {
                c.fill_rect(gx, gy, cell_pitch, cell_pitch, Rgba::new(0, 0, 0, 255));
            } else if let Some(sh) = mm_sheet {
                draw_piece(
                    c,
                    sh,
                    PIECE_BLANK,
                    gx.round(),
                    gy.round(),
                    cell_pitch.round(),
                    cell_pitch.round(),
                );
            } else {
                c.fill_rect(gx, gy, cell_pitch, cell_pitch, Rgba::new(32, 68, 14, 230));
            }
        }
    }

    // ADR 0068: full dungeon layout visible without fog-of-war or '?' masks.
    for cell in &dun.cells {
        let cx = origin_x + cell.col as f32 * cell_pitch;
        let cy = origin_y + cell.row as f32 * cell_pitch;
        if let Some(sh) = mm_sheet {
            if let Some(col_idx) = minimap_tile_col(&cell.kind, cell.exits) {
                c.draw_image(
                    sh,
                    col_idx * 18,
                    0,
                    18,
                    18,
                    cx.round(),
                    cy.round(),
                    cell_pitch,
                    cell_pitch,
                    false,
                    1.0,
                    0.0,
                );
            }
        } else {
            c.fill_rect(
                cx + 2.0,
                cy + 2.0,
                cell_pitch - 4.0,
                cell_pitch - 4.0,
                Rgba::new(112, 116, 47, 230),
            );
            if (cell.exits & MINIMAP_DIR_E) != 0 {
                c.fill_rect(
                    cx + cell_pitch - 2.0,
                    cy + cell_pitch * 0.4,
                    4.0,
                    3.0,
                    Rgba::new(180, 180, 120, 220),
                );
            }
            if (cell.exits & MINIMAP_DIR_W) != 0 {
                c.fill_rect(
                    cx - 2.0,
                    cy + cell_pitch * 0.4,
                    4.0,
                    3.0,
                    Rgba::new(180, 180, 120, 220),
                );
            }
            if (cell.exits & MINIMAP_DIR_N) != 0 {
                c.fill_rect(
                    cx + cell_pitch * 0.4,
                    cy - 2.0,
                    3.0,
                    4.0,
                    Rgba::new(180, 180, 120, 220),
                );
            }
            if (cell.exits & MINIMAP_DIR_S) != 0 {
                c.fill_rect(
                    cx + cell_pitch * 0.4,
                    cy + cell_pitch - 2.0,
                    3.0,
                    4.0,
                    Rgba::new(180, 180, 120, 220),
                );
            }
        }
    }
}

fn draw_map_player_marker(
    c: &mut Canvas<'_>,
    mm_sheet: Option<&tiny_skia::Pixmap>,
    cell_x: f32,
    cell_y: f32,
    cell_size: f32,
) {
    let scale = cell_size / MINIMAP_TILE;
    let w = PIECE_MARKER.2 as f32 * scale;
    let h = PIECE_MARKER.3 as f32 * scale;
    let dx = cell_x + (cell_size - w) * 0.5;
    let dy = cell_y + (cell_size - h) * 0.5;
    if let Some(sh) = mm_sheet {
        draw_piece(
            c,
            sh,
            PIECE_MARKER,
            dx.round(),
            dy.round(),
            w.round(),
            h.round(),
        );
    } else {
        c.fill_rect(
            cell_x + cell_size * 0.35,
            cell_y + cell_size * 0.15,
            cell_size * 0.3,
            cell_size * 0.7,
            Rgba::new(25, 194, 255, 255),
        );
    }
}

fn draw_map_boss_marker(
    c: &mut Canvas<'_>,
    mm_sheet: Option<&tiny_skia::Pixmap>,
    cell_x: f32,
    cell_y: f32,
    cell_size: f32,
) {
    let scale = cell_size / MINIMAP_TILE;
    let w = PIECE_BOSS.2 as f32 * scale;
    let h = PIECE_BOSS.3 as f32 * scale;
    let dx = cell_x + (cell_size - w) * 0.5;
    let dy = cell_y + (cell_size - h) * 0.5;
    if let Some(sh) = mm_sheet {
        draw_piece(
            c,
            sh,
            PIECE_BOSS,
            dx.round(),
            dy.round(),
            w.round(),
            h.round(),
        );
    } else {
        c.fill_ellipse(
            cell_x + cell_size * 0.5,
            cell_y + cell_size * 0.5,
            cell_size * 0.35,
            cell_size * 0.3,
            Rgba::new(233, 74, 0, 255),
        );
    }
}

fn draw_minimap_window_frame(c: &mut Canvas<'_>, mm_sheet: Option<&tiny_skia::Pixmap>, b: MapRect) {
    // Solid brown base (#62543c) under the 50%-black 9-slice centre -> warm (57,48,39) title strip.
    c.fill_rect(b.x, b.y, b.w, b.h, Rgba::new(98, 84, 60, 255));
    if let Some(sh) = mm_sheet {
        let l = PIECE_LEFT.2 as f32 * MINIMAP_SCALE;
        let r = PIECE_RIGHT.2 as f32 * MINIMAP_SCALE;
        let t = PIECE_TOP.3 as f32 * MINIMAP_SCALE;
        let bot = PIECE_BOTTOM.3 as f32 * MINIMAP_SCALE;
        let inner_w = (b.w - l - r).max(0.0);
        let inner_h = (b.h - t - bot).max(0.0);
        draw_piece(
            c,
            sh,
            PIECE_TL,
            b.x.round(),
            b.y.round(),
            l.round(),
            t.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_TR,
            (b.x + b.w - r).round(),
            b.y.round(),
            r.round(),
            t.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_BL,
            b.x.round(),
            (b.y + b.h - bot).round(),
            l.round(),
            bot.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_BR,
            (b.x + b.w - r).round(),
            (b.y + b.h - bot).round(),
            r.round(),
            bot.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_TOP,
            (b.x + l).round(),
            b.y.round(),
            inner_w.round(),
            t.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_BOTTOM,
            (b.x + l).round(),
            (b.y + b.h - bot).round(),
            inner_w.round(),
            bot.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_LEFT,
            b.x.round(),
            (b.y + t).round(),
            l.round(),
            inner_h.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_RIGHT,
            (b.x + b.w - r).round(),
            (b.y + t).round(),
            r.round(),
            inner_h.round(),
        );
        draw_piece(
            c,
            sh,
            PIECE_CENTRE,
            (b.x + l).round(),
            (b.y + t).round(),
            inner_w.round(),
            inner_h.round(),
        );
    } else {
        c.stroke_rect(b.x, b.y, b.w, b.h, Rgba::new(165, 134, 72, 220), 1.5);
    }
}

fn draw_window_close_button(c: &mut Canvas<'_>, b: MapRect) {
    let x = b.x + b.w - 19.0;
    let y = b.y + 4.5;
    c.fill_round_rect(x, y, 15.0, 12.0, 2.5, Rgba::new(196, 186, 166, 220));
    c.stroke_round_rect(x, y, 15.0, 12.0, 2.5, Rgba::new(60, 52, 42, 230), 1.0);
    // ⊘ slash circle glyph
    let cx = x + 7.5;
    let cy = y + 6.0;
    c.stroke_ellipse(cx, cy, 3.6, 3.6, Rgba::new(60, 52, 42, 235), 1.3);
    c.draw_line(
        cx - 2.5,
        cy - 2.5,
        cx + 2.5,
        cy + 2.5,
        Rgba::new(60, 52, 42, 235),
        1.3,
    );
}

pub fn draw_minimap(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore, map_mode: MapMode) {
    let Some(ref dun) = state.dungeon else {
        return;
    };
    let mm_sheet = sprites.get("minimap");
    let here = dun.cells.get(state.cell).or_else(|| dun.cells.first());
    let boss = dun.cells.get(dun.boss);
    let radar = radar_geometry();

    // Top-right dungeon stage title banner (visible in both radar and square map modes).
    draw_stage_title_banner(c, state, mm_sheet);

    if map_mode == MapMode::Radar {
        let cell_pitch = MINIMAP_TILE * MINIMAP_SCALE;
        c.save();
        c.set_clip_circle(radar.centre_x, radar.centre_y, radar.radius);
        // Native radial brown backdrop inside the radar disc (audit 107).
        if let Some(sh) = mm_sheet {
            draw_piece(
                c,
                sh,
                PIECE_RADAR_BG,
                radar.x + 16.0,
                radar.y + 12.0,
                92.0,
                92.0,
            );
        } else {
            c.fill_ellipse(
                radar.centre_x,
                radar.centre_y,
                radar.radius,
                radar.radius,
                Rgba::new(42, 34, 24, 240),
            );
        }

        if let Some(here_cell) = here {
            let origin_x = radar.content_x - (here_cell.col as f32 + 0.5) * cell_pitch;
            let origin_y = radar.content_y - (here_cell.row as f32 + 0.5) * cell_pitch;
            draw_minimap_grid_and_tiles(c, dun, mm_sheet, origin_x, origin_y, MINIMAP_SCALE);

            // Player blue pillar drawn before boss icon so boss red bull-head sits on top in boss room.
            if let Some(sh) = mm_sheet {
                draw_piece(
                    c,
                    sh,
                    PIECE_MARKER,
                    radar.content_x - RADAR_MARKER_PIVOT_X * MINIMAP_SCALE,
                    radar.content_y - RADAR_MARKER_PIVOT_Y * MINIMAP_SCALE,
                    (PIECE_MARKER.2 as f32 * MINIMAP_SCALE).round(),
                    (PIECE_MARKER.3 as f32 * MINIMAP_SCALE).round(),
                );
            } else {
                draw_map_player_marker(
                    c,
                    None,
                    origin_x + here_cell.col as f32 * cell_pitch,
                    origin_y + here_cell.row as f32 * cell_pitch,
                    cell_pitch,
                );
            }

            if let Some(boss_cell) = boss {
                draw_map_boss_marker(
                    c,
                    mm_sheet,
                    origin_x + boss_cell.col as f32 * cell_pitch,
                    origin_y + boss_cell.row as f32 * cell_pitch,
                    cell_pitch,
                );
            }
        }
        c.restore();

        // Ornate gold/brass compass bezel overlaid around the clipped disc.
        if let Some(sh) = mm_sheet {
            draw_piece(c, sh, PIECE_RING, radar.x, radar.y, radar.w, radar.h);
        } else {
            c.stroke_ellipse(
                radar.centre_x,
                radar.centre_y,
                radar.radius,
                radar.radius,
                Rgba::new(205, 185, 130, 240),
                4.0,
            );
        }
        draw_radar_header(c, state, mm_sheet);
        return;
    }

    // Fog-free square map mode: retain native radar rim + header peeking behind the window panel.
    if let Some(sh) = mm_sheet {
        draw_piece(c, sh, PIECE_RING, radar.x, radar.y, radar.w, radar.h);
    }
    draw_radar_header(c, state, mm_sheet);

    let b = minimap_window_box(dun.cols, dun.rows);
    draw_minimap_window_frame(c, mm_sheet, b);

    // Title bar: "地图"
    c.fill_text(
        "地图",
        b.x + b.w * 0.5 + 3.0,
        b.y + 15.5,
        12.0,
        Rgba::new(255, 248, 226, 245),
        TextAlign::Center,
        Some(Rgba::new(20, 16, 12, 200)),
    );

    let grid_left = b.x + PIECE_LEFT.2 as f32 * MINIMAP_SCALE;
    let grid_top = b.y + (MINIMAP_TITLE_H + PIECE_TOP.3 as f32) * MINIMAP_SCALE;
    let cell_pitch = MINIMAP_TILE * MINIMAP_SCALE;

    draw_minimap_grid_and_tiles(c, dun, mm_sheet, grid_left, grid_top, MINIMAP_SCALE);

    // Blue player pillar first, red bull-head boss icon second (boss covers player in boss room).
    if let Some(here_cell) = here {
        draw_map_player_marker(
            c,
            mm_sheet,
            grid_left + here_cell.col as f32 * cell_pitch,
            grid_top + here_cell.row as f32 * cell_pitch,
            cell_pitch,
        );
    }
    if let Some(boss_cell) = boss {
        draw_map_boss_marker(
            c,
            mm_sheet,
            grid_left + boss_cell.col as f32 * cell_pitch,
            grid_top + boss_cell.row as f32 * cell_pitch,
            cell_pitch,
        );
    }

    draw_window_close_button(c, b);
}

pub fn draw_overlay(
    c: &mut Canvas<'_>,
    state: &State,
    sprites: &SpriteStore,
    meta: &RenderMeta<'_>,
) {
    let cx = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32;
    let cy = (ARENA_HEIGHT * 0.5) as f32;

    if meta.region_open {
        crate::region_select::draw_region_select(c, sprites, meta.region_selected, None, false);
        return;
    }

    if meta.title {
        c.fill_rect(
            0.0,
            0.0,
            ARENA_WIDTH as f32,
            ARENA_HEIGHT as f32,
            Rgba::new(5, 7, 14, 220),
        );
        if let Some(sh) = sprites.get("slayer") {
            let scale = 2.4f32;
            let dw = 208.0 * scale;
            let dh = 176.0 * scale;
            c.draw_image(
                sh,
                0,
                0,
                208,
                176,
                VIEW_LEFT as f32 - 80.0,
                96.0,
                dw,
                dh,
                false,
                0.95,
                0.0,
            );
        }
        let tx = VIEW_LEFT as f32 + 210.0;
        c.fill_text(
            "NANO",
            tx,
            108.0,
            50.0,
            Rgba::new(255, 240, 185, 255),
            TextAlign::Left,
            Some(Rgba::new(0, 0, 0, 220)),
        );
        c.fill_text(
            "DNF",
            tx,
            160.0,
            50.0,
            Rgba::new(217, 167, 67, 255),
            TextAlign::Left,
            Some(Rgba::new(0, 0, 0, 220)),
        );
        c.fill_text(
            "鬼剑士 · 地下城试炼",
            tx,
            196.0,
            20.0,
            Rgba::new(235, 240, 250, 255),
            TextAlign::Left,
            None,
        );
        let slot_names: Vec<&str> = (0..6)
            .map(|i| {
                meta.loadout
                    .get(i)
                    .and_then(|s| s.as_deref())
                    .and_then(|id| core_rs::TABLES.skills.get(id))
                    .map(|sk| sk.name.as_str())
                    .unwrap_or("空槽")
            })
            .collect();
        let row_3 = format!("{} / {} / {}", slot_names[0], slot_names[1], slot_names[2]);
        let row_4 = format!("{} / {} / {}", slot_names[3], slot_names[4], slot_names[5]);
        let rows = [
            ("← → ↑ ↓", "移动（↑ ↓ 走进 / 走出屏幕）"),
            ("C / Space", "跳跃"),
            ("X", "普攻（连续按键接续连击）"),
            ("A / S / D", row_3.as_str()),
            ("F / G / H", row_4.as_str()),
            ("Z / V", "上挑（空中为银光落刃） / 魔狱血刹"),
            ("K", "配置技能"),
            ("P / F3", "暂停 / 重开"),
        ];
        for (i, (k, desc)) in rows.iter().enumerate() {
            let y = 236.0 + i as f32 * 26.0;
            c.fill_text(
                k,
                tx,
                y,
                14.0,
                Rgba::new(240, 206, 122, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                desc,
                508.0,
                y,
                14.0,
                Rgba::new(230, 236, 246, 245),
                TextAlign::Left,
                None,
            );
        }
        c.fill_text(
            "清空房间后沿地图出口前进，击败关卡领主即可通关。",
            tx,
            462.0,
            14.0,
            Rgba::new(175, 188, 210, 225),
            TextAlign::Left,
            None,
        );
        c.fill_text(
            "按任意键开始",
            tx,
            496.0,
            16.0,
            Rgba::new(255, 214, 107, 255),
            TextAlign::Left,
            None,
        );
        let right_margin = (VIEW_LEFT + VIEW_WIDTH) as f32 - 24.0;
        c.fill_text(
            &format!("种子 #{}", meta.seed),
            right_margin,
            132.0,
            17.0,
            Rgba::new(240, 206, 122, 255),
            TextAlign::Right,
            None,
        );
        if let Some(best) = records_rs::best_overall(meta.records, Some(meta.stage_id)) {
            c.fill_text(
                &format!(
                    "最佳通关: {} (Lv.{})",
                    format_seconds(best.seconds),
                    best.level
                ),
                right_margin,
                160.0,
                14.0,
                Rgba::new(165, 180, 205, 230),
                TextAlign::Right,
                None,
            );
        }
        c.fill_text(
            "按 N 换一个种子",
            right_margin,
            188.0,
            14.0,
            Rgba::new(220, 230, 245, 230),
            TextAlign::Right,
            None,
        );
        return;
    }

    if meta.show_help {
        c.fill_round_rect(
            cx - 260.0,
            cy - 160.0,
            520.0,
            320.0,
            10.0,
            Rgba::new(10, 14, 24, 240),
        );
        c.stroke_round_rect(
            cx - 260.0,
            cy - 160.0,
            520.0,
            320.0,
            10.0,
            Rgba::new(220, 186, 108, 220),
            1.5,
        );
        let lines = [
            "操作说明",
            "← → ↑ ↓ : 移动",
            "C / Space : 跳跃 (空中 Z 银光落刃)",
            "X : 三段普攻",
            "A S D F G H : 技能栏 · Z : 上挑 · V : 觉醒(魔狱血刹)",
            "P : 暂停 · N : 换种子 · F2 : 音乐 · F3 : 静音 · F4 : 回城 · M : 个人信息",
            "按 F1 或 Esc 关闭",
        ];
        for (i, line) in lines.iter().enumerate() {
            c.fill_text(
                line,
                cx,
                cy - 120.0 + i as f32 * 36.0,
                14.0,
                Rgba::new(235, 240, 250, 255),
                TextAlign::Center,
                None,
            );
        }
        return;
    }

    if meta.paused {
        c.fill_round_rect(
            cx - 180.0,
            cy - 120.0,
            360.0,
            240.0,
            10.0,
            Rgba::new(10, 14, 24, 235),
        );
        c.stroke_round_rect(
            cx - 180.0,
            cy - 120.0,
            360.0,
            240.0,
            10.0,
            Rgba::new(220, 186, 108, 220),
            1.5,
        );
        c.fill_text(
            "游戏暂停",
            cx,
            cy - 70.0,
            22.0,
            Rgba::new(240, 206, 122, 255),
            TextAlign::Center,
            None,
        );
        c.fill_text(
            &format!(
                "用时: {} · 击杀: {}",
                format_seconds(state.time),
                state.stats.kills
            ),
            cx,
            cy - 20.0,
            14.0,
            Rgba::new(225, 235, 245, 240),
            TextAlign::Center,
            None,
        );
        c.fill_text(
            "P 继续 · F3 重开 · F4 回城",
            cx,
            cy + 50.0,
            13.0,
            Rgba::new(190, 205, 225, 220),
            TextAlign::Center,
            None,
        );
        return;
    }

    if state.defeat {
        let coins = progress_rs::consumable_count(meta.progress, "resurrectCoin");
        if coins > 0 {
            c.fill_round_rect(
                cx - 210.0,
                cy - 122.0,
                420.0,
                224.0,
                10.0,
                Rgba::new(12, 14, 24, 238),
            );
            c.stroke_round_rect(
                cx - 210.0,
                cy - 122.0,
                420.0,
                224.0,
                10.0,
                Rgba::new(228, 190, 96, 230),
                2.0,
            );
            c.fill_text(
                "角色已倒地",
                cx,
                cy - 78.0,
                26.0,
                Rgba::new(255, 110, 102, 255),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 230)),
            );
            if let Some(sheet) = sprites.get("consumables") {
                c.draw_image(
                    sheet,
                    56,
                    0,
                    28,
                    28,
                    cx - 20.0,
                    cy - 54.0,
                    40.0,
                    40.0,
                    false,
                    1.0,
                    0.0,
                );
            }
            c.fill_text(
                "使用复活币复活 [X / Space / 6]",
                cx,
                cy + 14.0,
                17.0,
                Rgba::new(255, 224, 120, 255),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 230)),
            );
            c.fill_text(
                &format!("剩余复活币: {coins} 枚"),
                cx,
                cy + 44.0,
                14.0,
                Rgba::new(186, 230, 255, 245),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 220)),
            );
            c.fill_text(
                "F3 重新挑战 · F4 返回城镇",
                cx,
                cy + 78.0,
                13.0,
                Rgba::new(205, 200, 210, 215),
                TextAlign::Center,
                None,
            );
        } else {
            c.fill_round_rect(
                cx - 190.0,
                cy - 110.0,
                380.0,
                220.0,
                10.0,
                Rgba::new(18, 10, 14, 235),
            );
            c.fill_text(
                "挑战失败",
                cx,
                cy - 50.0,
                28.0,
                Rgba::new(245, 88, 88, 255),
                TextAlign::Center,
                None,
            );
            c.fill_text(
                "F3 重新挑战 · F4 返回城镇",
                cx,
                cy + 30.0,
                15.0,
                Rgba::new(235, 220, 220, 240),
                TextAlign::Center,
                None,
            );
        }
        return;
    }

    if state.victory && !state.post_clear {
        if let Some(rw) = meta.reward {
            let snap = reward_snapshot(rw);
            match snap.phase {
                RewardPhase::Stats => {
                    c.save();
                    c.set_clip_rect(
                        VIEW_LEFT as f32,
                        0.0,
                        VIEW_WIDTH as f32,
                        ARENA_HEIGHT as f32,
                    );
                    crate::results::draw_result_backdrop(c, sprites, snap.elapsed.max(snap.t));
                    crate::results::draw_recorded_stats(c, state, sprites, snap.t, true);
                    c.restore();
                }
                RewardPhase::Chest
                | RewardPhase::Cards
                | RewardPhase::Reveal
                | RewardPhase::Fade => {
                    crate::results::draw_reward_page(c, state, rw, sprites, meta.reward_card_hover);
                }
                RewardPhase::Done => {}
            }
        } else {
            c.save();
            c.set_clip_rect(
                VIEW_LEFT as f32,
                0.0,
                VIEW_WIDTH as f32,
                ARENA_HEIGHT as f32,
            );
            let elapsed = state
                .finished_at
                .map(|at| (state.time - at).max(0.0))
                .unwrap_or(9.0);
            crate::results::draw_result_backdrop(c, sprites, elapsed);
            crate::results::draw_recorded_stats(c, state, sprites, elapsed, false);
            c.restore();
        }
        return;
    }

    if state.post_clear && meta.progress_panel == ProgressPanelKind::None {
        crate::results::draw_continue(c, sprites, meta.continue_hover);
    }

    if meta.progress_panel != ProgressPanelKind::None {
        draw_progress_panel(c, sprites, meta.progress_panel, meta.progress, None);
    }
}

// Native `assets/gui.png` atlas coordinates (generated by `assets/import_dnf_gui.py --table`)
const GUI_SHOP_RECT: [u32; 4] = [0, 0, 291, 380];
const GUI_QUEST_RECT: [u32; 4] = [291, 0, 291, 380];
const GUI_GOLD_RECT: [u32; 4] = [618, 410, 17, 21];
const GUI_ICON_POTION0: [u32; 4] = [952, 410, 28, 28];
const GUI_ICON_POTION1: [u32; 4] = [980, 410, 28, 28];
const GUI_ICON_POTION2: [u32; 4] = [1008, 410, 28, 28];
const GUI_ICON_POTION3: [u32; 4] = [1036, 410, 28, 28];
const GUI_ICON_MAT0: [u32; 4] = [1064, 410, 28, 28];
const GUI_ICON_WEAPON0: [u32; 4] = [1120, 410, 28, 28];

const GUI_WIN_W: f32 = 291.0;
/// 70-era newstyle shop height (shorter than 410px inventory, bottom-aligned above HUD matching `00006`).
const GUI_SHOP_H: f32 = 306.0;
const GUI_QUEST_H: f32 = 380.0;
const GUI_INV_H: f32 = 410.0;

/// Number of quest rows that fit cleanly in the upper list box of `questwindow.img`
/// without overlapping the divider headers or reward section.
pub const QUEST_VISIBLE_ROWS: usize = 5;

/// Maximum top-row scroll index for the quest log list.
pub fn quest_max_scroll() -> usize {
    QUESTS.len().saturating_sub(QUEST_VISIBLE_ROWS)
}

pub fn quest_panel_origin_with_offset(offset: (f32, f32)) -> (f32, f32) {
    let (bx, by) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_QUEST_H)
}

// Native 7x7 grid directly below title bar inside 70-era newstyle shop window (`00006` Delilah & Town)
const SHOP_GRID_X: f32 = 24.0;
const SHOP_GRID_Y: f32 = 38.0;
const SHOP_GRID_COLS: usize = 7;
const SHOP_GRID_ROWS: usize = 7;
// Native 7x6 grid inside the skill loadout panel
const LOADOUT_GRID_X: f32 = 27.0;
const LOADOUT_GRID_Y: f32 = 134.0;
const LOADOUT_GRID_COLS: usize = 7;
const LOADOUT_GRID_ROWS: usize = 6;
const GRID_PITCH: f32 = 32.0;
const GRID_CELL_W: f32 = 28.0;
const GRID_CELL_H: f32 = 30.0;

// Native 8x4 grid inside `iteminventorywindow.img` (`bag` & `equip`)
const INV_GRID_X: f32 = 19.0;
const INV_GRID_Y: f32 = 176.0;
const INV_GRID_COLS: usize = 8;
const INV_GRID_ROWS: usize = 4;

// Native 10 equipment slot positions inside `iteminventorywindow.img` matching `progress_rs::EQUIP_SLOTS`
// Order: weapon, top, bottom, shoulder, belt, shoes, necklace, bracelet, ring, support
const EQUIP_SLOT_RECTS: [(f32, f32, &str); 10] = [
    (210.0, 78.0, "武器"),
    (49.0, 46.0, "上衣"),
    (81.0, 46.0, "下装"),
    (17.0, 46.0, "护肩"),
    (49.0, 78.0, "腰带"),
    (17.0, 78.0, "鞋"),
    (210.0, 46.0, "项链"),
    (178.0, 46.0, "手镯"),
    (242.0, 46.0, "戒指"),
    (242.0, 78.0, "辅助"),
];
const EQUIP_SLOT_SIZE: f32 = 30.0;

fn panel_origin(w: f32, h: f32) -> (f32, f32) {
    (
        ((ARENA_WIDTH as f32 - w) * 0.5).floor(),
        ((ARENA_HEIGHT as f32 - h) * 0.5).floor(),
    )
}

fn point_in_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

fn shop_items() -> Vec<&'static progress_rs::ItemSpec> {
    ITEMS
        .iter()
        .filter(|it| it.category != progress_rs::ItemCategory::Material)
        .collect()
}

// 4-tab inventory header buttons seated inside `iteminventorywindow.img`'s dark brown tab strip (y=151..173)
const BAG_TAB_Y: f32 = 152.0;
const BAG_TAB_H: f32 = 19.0;
const BAG_TAB_X0: f32 = 15.0;
const BAG_TAB_W: f32 = 51.0;

// Classic compact DNF NPC popup menu for 火罐 (Danji)
pub const DANJI_GREETING: &str = "谢谢，选一个吧，幸运正等着你呢！";
const DANJI_MENU_W: f32 = 240.0;
const DANJI_MENU_H: f32 = 196.0;
const DANJI_MENU_BTN_X: f32 = 24.0;
const DANJI_MENU_BTN_Y0: f32 = 78.0;
const DANJI_MENU_BTN_W: f32 = 192.0;
const DANJI_MENU_BTN_H: f32 = 24.0;
const DANJI_MENU_BTN_PITCH: f32 = 28.0;
const DANJI_MENU_BUTTONS: [(&str, PanelAction); 4] = [
    ("对话", PanelAction::DanjiDialog),
    ("商店", PanelAction::DanjiOpenShop),
    ("任务", PanelAction::DanjiOpenQuest),
    ("关闭", PanelAction::Close),
];

// Classic compact DNF flavor dialogue popup for Hendon Myre / West Coast NPCs
const NPC_DIALOGUE_W: f32 = 320.0;
const NPC_DIALOGUE_H: f32 = 164.0;
const NPC_DIALOGUE_CLOSE_X: f32 = 100.0;
const NPC_DIALOGUE_CLOSE_Y: f32 = 126.0;
const NPC_DIALOGUE_CLOSE_W: f32 = 120.0;
const NPC_DIALOGUE_CLOSE_H: f32 = 24.0;

// Lightweight 60/70-style System Menu (reusing `assets/gui.png` 291x380 frame)
const SYS_MENU_BTN_X: f32 = 28.0;
const SYS_MENU_BTN_W: f32 = 235.0;
const SYS_MENU_BTN_H: f32 = 28.0;
const SYS_MENU_BGM_Y: f32 = 52.0;
const SYS_MENU_SFX_Y: f32 = 88.0;
const SYS_MENU_TITLE_Y: f32 = 272.0;
const SYS_MENU_CLOSE_Y: f32 = 310.0;

const SYS_MENU_KEYBIND_LINES: [&str; 5] = [
    "方向键 移动 / 双击冲刺",
    "X 普攻 · C 跳跃 · A-H 技能",
    "1-6 消耗品 · Tab 切换地图",
    "I 背包 · K 技能 · L 任务",
    "N 城镇地图 · F4 回城 · Esc 关闭",
];

/// Logical 720x540 view-space rectangle for a System Menu button.
pub fn system_menu_button_rect(action: PanelAction) -> Option<MapRect> {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    let rel_y = match action {
        PanelAction::ToggleBgm => SYS_MENU_BGM_Y,
        PanelAction::ToggleSfx => SYS_MENU_SFX_Y,
        PanelAction::ReturnToTitle => SYS_MENU_TITLE_Y,
        PanelAction::Close => SYS_MENU_CLOSE_Y,
        _ => return None,
    };
    Some(MapRect {
        x: ox + SYS_MENU_BTN_X,
        y: oy + rel_y,
        w: SYS_MENU_BTN_W,
        h: SYS_MENU_BTN_H,
    })
}

const MAIL_LIST_X: f32 = 22.0;
const MAIL_LIST_Y: f32 = 34.0;
const MAIL_ROW_W: f32 = 246.0;
const MAIL_ROW_H: f32 = 30.0;
const MAIL_ROW_PITCH: f32 = 32.0;
const MAIL_VISIBLE_ROWS: usize = 4;
const MAIL_BTN_Y: f32 = 342.0;
const MAIL_BTN_H: f32 = 22.0;

/// Logical 720x540 view-space rectangle for a Mail panel action button.
pub fn mail_panel_button_rect(action: PanelAction) -> Option<MapRect> {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    let (rel_x, w) = match action {
        PanelAction::ClaimMailAttachment => (22.0, 80.0),
        PanelAction::DeleteSelectedMail => (112.0, 60.0),
        PanelAction::Close => (210.0, 58.0),
        _ => return None,
    };
    Some(MapRect {
        x: ox + rel_x,
        y: oy + MAIL_BTN_Y,
        w,
        h: MAIL_BTN_H,
    })
}

/// Logical 720x540 view-space rectangle for a visible Mail panel list row (`0..4`).
pub fn mail_panel_row_rect(index: usize) -> Option<MapRect> {
    if index >= MAIL_VISIBLE_ROWS {
        return None;
    }
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    Some(MapRect {
        x: ox + MAIL_LIST_X,
        y: oy + MAIL_LIST_Y + index as f32 * MAIL_ROW_PITCH,
        w: MAIL_ROW_W,
        h: MAIL_ROW_H,
    })
}
const BAG_TAB_PITCH: f32 = 52.0;

pub const BAG_TAB_CATEGORIES: [progress_rs::ItemCategory; 5] = [
    progress_rs::ItemCategory::Equipment,
    progress_rs::ItemCategory::Consumable,
    progress_rs::ItemCategory::Material,
    progress_rs::ItemCategory::Profession,
    progress_rs::ItemCategory::Quest,
];

pub const BAG_TAB_LABELS: [&str; 5] = ["装备", "消耗品", "材料", "副职材料", "任务"];

const SHOP_SIDE_GAP: f32 = 12.0;
pub const STATUS_WIN_W: f32 = 282.0;
pub const STATUS_WIN_H: f32 = 398.0;
pub const CHARACTER_INFO_TAB_LABELS: [&str; 3] = ["角色", "装扮/宠物", "好感度"];
const CHARACTER_INFO_TAB_WIDTHS: [f32; 3] = [88.0, 90.0, 86.0];

fn clamp_panel_origin(ox: f32, oy: f32, w: f32, h: f32) -> (f32, f32) {
    let min_x = VIEW_LEFT as f32 + 4.0;
    let max_x = (VIEW_LEFT + VIEW_WIDTH) as f32 - w - 4.0;
    let min_y = 4.0;
    let max_y = (ARENA_HEIGHT as f32 - h - 4.0).max(min_y);
    (
        ox.clamp(min_x, max_x).floor(),
        oy.clamp(min_y, max_y).floor(),
    )
}

pub fn shop_panel_origin() -> (f32, f32) {
    let total_w = GUI_WIN_W * 2.0 + SHOP_SIDE_GAP;
    let inv_oy = ((ARENA_HEIGHT as f32 - GUI_INV_H) * 0.5).floor();
    (
        ((ARENA_WIDTH as f32 - total_w) * 0.5).floor(),
        inv_oy + GUI_INV_H - GUI_SHOP_H,
    )
}

pub fn inventory_panel_origin(side_by_side_with_shop: bool) -> (f32, f32) {
    inventory_panel_origin_with_offset(side_by_side_with_shop, (0.0, 0.0))
}

pub fn inventory_panel_origin_with_offset(
    side_by_side_with_shop: bool,
    offset: (f32, f32),
) -> (f32, f32) {
    if side_by_side_with_shop {
        let (shop_ox, _) = shop_panel_origin();
        let bx = shop_ox + GUI_WIN_W + SHOP_SIDE_GAP;
        let by = ((ARENA_HEIGHT as f32 - GUI_INV_H) * 0.5).floor();
        if offset == (0.0, 0.0) {
            (bx, by)
        } else {
            clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_INV_H)
        }
    } else {
        let (bx, by) = panel_origin(GUI_WIN_W, GUI_INV_H);
        clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_INV_H)
    }
}

pub fn status_panel_origin_with_offset(offset: (f32, f32)) -> (f32, f32) {
    character_info_panel_origin(false, offset)
}

pub fn character_info_panel_origin(side_by_side_with_bag: bool, offset: (f32, f32)) -> (f32, f32) {
    let (bx, by) = if side_by_side_with_bag {
        let total_w = STATUS_WIN_W + SHOP_SIDE_GAP + GUI_WIN_W;
        (
            ((ARENA_WIDTH as f32 - total_w) * 0.5).floor(),
            ((ARENA_HEIGHT as f32 - STATUS_WIN_H) * 0.5).floor(),
        )
    } else {
        panel_origin(STATUS_WIN_W, STATUS_WIN_H)
    };
    clamp_panel_origin(bx + offset.0, by + offset.1, STATUS_WIN_W, STATUS_WIN_H)
}

pub fn clamp_character_info_offset(side_by_side_with_bag: bool, offset: (f32, f32)) -> (f32, f32) {
    let (bx, by) = character_info_panel_origin(side_by_side_with_bag, (0.0, 0.0));
    let (cx, cy) = clamp_panel_origin(bx + offset.0, by + offset.1, STATUS_WIN_W, STATUS_WIN_H);
    (cx - bx, cy - by)
}

pub fn character_info_close_rect(
    side_by_side_with_bag: bool,
    offset: (f32, f32),
) -> (f32, f32, f32, f32) {
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    (ox + STATUS_WIN_W - 22.0, oy + 5.0, 16.0, 16.0)
}

pub fn character_info_tab_rect(
    tab_idx: usize,
    side_by_side_with_bag: bool,
    offset: (f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let &w = CHARACTER_INFO_TAB_WIDTHS.get(tab_idx)?;
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    let mut x = ox + 8.0;
    for &prev_w in &CHARACTER_INFO_TAB_WIDTHS[..tab_idx] {
        x += prev_w + 1.0;
    }
    Some((x, oy + 26.0, w, 20.0))
}

/// Rect `(x, y, w, h)` for each of the 10 equipment slots (`progress_rs::EQUIP_SLOTS` order)
/// on the `角色` tab of `个人信息(M)`: 5 armor slots left, 5 accessory/title/weapon slots right.
pub fn character_info_equip_slot_rect(
    slot_idx: usize,
    side_by_side_with_bag: bool,
    offset: (f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    let ix = ox + 8.0;
    let iy = oy + 48.0;
    let (dx, dy) = match *progress_rs::EQUIP_SLOTS.get(slot_idx)? {
        "shoulder" => (6.0, 6.0),
        "top" => (38.0, 6.0),
        "bottom" => (70.0, 6.0),
        "belt" => (6.0, 38.0),
        "shoes" => (38.0, 38.0),
        "bracelet" => (168.0, 6.0),
        "necklace" => (200.0, 6.0),
        "ring" => (232.0, 6.0),
        "support" => (200.0, 38.0),
        "weapon" => (232.0, 38.0),
        _ => return None,
    };
    Some((ix + dx, iy + dy, 28.0, 28.0))
}

pub fn hit_test_character_info_equip_slot(
    tab: usize,
    side_by_side_with_bag: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<usize> {
    if tab != 0 {
        return None;
    }
    for idx in 0..progress_rs::EQUIP_SLOTS.len() {
        if let Some((rx, ry, rw, rh)) =
            character_info_equip_slot_rect(idx, side_by_side_with_bag, offset)
        {
            if point_in_rect(ax, ay, rx, ry, rw, rh) {
                return Some(idx);
            }
        }
    }
    None
}

pub fn hit_test_character_info_title_bar(
    side_by_side_with_bag: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    point_in_rect(ax, ay, ox, oy, STATUS_WIN_W - 24.0, 24.0)
}

pub fn point_in_character_info_panel(
    side_by_side_with_bag: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    point_in_rect(ax, ay, ox, oy, STATUS_WIN_W, STATUS_WIN_H)
}

pub fn hit_test_character_info_panel(
    _tab: usize,
    side_by_side_with_bag: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    let (cx, cy, cw, ch) = character_info_close_rect(side_by_side_with_bag, offset);
    if point_in_rect(ax, ay, cx, cy, cw, ch) {
        return Some(PanelAction::CloseCharacterInfo);
    }
    for tab_idx in 0..CHARACTER_INFO_TAB_LABELS.len() {
        if let Some((tx, ty, tw, th)) =
            character_info_tab_rect(tab_idx, side_by_side_with_bag, offset)
        {
            if point_in_rect(ax, ay, tx, ty, tw, th) {
                return Some(PanelAction::SelectCharacterInfoTab(tab_idx));
            }
        }
    }
    None
}

/// True if `(ax, ay)` lies on the draggable title bar of the currently open panel.
pub fn hit_test_panel_title_bar(
    panel: ProgressPanelKind,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    match panel {
        ProgressPanelKind::Bag => {
            let (ox, oy) = inventory_panel_origin_with_offset(false, offset);
            point_in_rect(ax, ay, ox + 148.0, oy, 134.0, 32.0)
                || point_in_rect(ax, ay, ox, oy + 22.0, GUI_WIN_W, 14.0)
        }
        ProgressPanelKind::Equip => {
            let (ox, oy) = status_panel_origin_with_offset(offset);
            point_in_rect(ax, ay, ox, oy, STATUS_WIN_W, 24.0)
        }
        ProgressPanelKind::Quest => {
            let (ox, oy) = quest_panel_origin_with_offset(offset);
            point_in_rect(ax, ay, ox, oy, GUI_WIN_W, 28.0)
        }
        _ => false,
    }
}

/// Clamp a proposed panel drag offset so the dragged window stays inside the viewport.
pub fn clamp_panel_offset(panel: ProgressPanelKind, offset: (f32, f32)) -> (f32, f32) {
    match panel {
        ProgressPanelKind::Bag => {
            let (bx, by) = panel_origin(GUI_WIN_W, GUI_INV_H);
            let (cx, cy) = clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_INV_H);
            (cx - bx, cy - by)
        }
        ProgressPanelKind::Equip => {
            let (bx, by) = panel_origin(STATUS_WIN_W, STATUS_WIN_H);
            let (cx, cy) =
                clamp_panel_origin(bx + offset.0, by + offset.1, STATUS_WIN_W, STATUS_WIN_H);
            (cx - bx, cy - by)
        }
        ProgressPanelKind::Quest => {
            let (bx, by) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
            let (cx, cy) = clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_QUEST_H);
            (cx - bx, cy - by)
        }
        _ => (0.0, 0.0),
    }
}

pub fn point_in_shop_drop_area(ax: f32, ay: f32) -> bool {
    let (ox, oy) = shop_panel_origin();
    point_in_rect(ax, ay, ox, oy, GUI_WIN_W, GUI_SHOP_H)
}

/// First grid row reserved for session buyback items in town shops (rows 0..4 hold town stock).
pub const SHOP_TOWN_BUYBACK_ROW_START: usize = 4;

/// Delilah's single emergency consumable stocked at slot `(0, 0)` (matches `00005` / `00006`).
pub const DELILAH_STOCK_ITEM_ID: &str = "hpPotion";

/// Exact arena/view rect for the centered `公告` sell confirmation modal (`[确认]` / `[取消]` / `X`).
pub fn sell_confirm_button_rect(action: PanelAction) -> Option<MapRect> {
    const MODAL_W: f32 = 276.0;
    const MODAL_H: f32 = 114.0;
    let (mx, my) = panel_origin(MODAL_W, MODAL_H);
    match action {
        PanelAction::ConfirmSell => Some(MapRect {
            x: mx + 68.0,
            y: my + 80.0,
            w: 56.0,
            h: 23.0,
        }),
        PanelAction::CancelSell => Some(MapRect {
            x: mx + 152.0,
            y: my + 80.0,
            w: 56.0,
            h: 23.0,
        }),
        PanelAction::Close => Some(MapRect {
            x: mx + MODAL_W - 24.0,
            y: my + 6.0,
            w: 18.0,
            h: 18.0,
        }),
        _ => None,
    }
}

/// Exact arena/view rect for each interactive button in the shop window (single source of truth).
pub fn shop_button_rect(action: PanelAction) -> Option<MapRect> {
    let (ox, oy) = shop_panel_origin();
    let btn_y = oy + 271.0;
    match action {
        PanelAction::Close => Some(MapRect {
            x: ox + 260.0,
            y: oy + 6.0,
            w: 20.0,
            h: 18.0,
        }),
        PanelAction::ToggleShopSellMode => Some(MapRect {
            x: ox + 16.0,
            y: btn_y,
            w: 56.0,
            h: 23.0,
        }),
        PanelAction::ShopBuy => Some(MapRect {
            x: ox + 76.0,
            y: btn_y,
            w: 56.0,
            h: 23.0,
        }),
        PanelAction::ToggleShopRepairMode => Some(MapRect {
            x: ox + 136.0,
            y: btn_y,
            w: 56.0,
            h: 23.0,
        }),
        PanelAction::RepairAll => Some(MapRect {
            x: ox + 196.0,
            y: btn_y,
            w: 77.0,
            h: 23.0,
        }),
        _ => None,
    }
}

/// Exact arena/view rect for session buyback entry `idx` inside the shop grid.
///
/// For `ShopKind::Delilah`, slot `(0, 0)` holds Delilah's 1 emergency consumable, so buyback
/// starts at slot `1` (`idx + 1`). For `ShopKind::Town`, buyback starts at `SHOP_TOWN_BUYBACK_ROW_START`.
pub fn shop_buyback_slot_rect(kind: ShopKind, idx: usize) -> Option<MapRect> {
    let (slot_offset, max_slots) = match kind {
        ShopKind::Delilah => (1usize, SHOP_GRID_COLS * SHOP_GRID_ROWS - 1),
        ShopKind::Town => (
            SHOP_TOWN_BUYBACK_ROW_START * SHOP_GRID_COLS,
            SHOP_GRID_COLS * (SHOP_GRID_ROWS - SHOP_TOWN_BUYBACK_ROW_START),
        ),
    };
    if idx >= max_slots {
        return None;
    }
    let (ox, oy) = shop_panel_origin();
    let slot = slot_offset + idx;
    let col = slot % SHOP_GRID_COLS;
    let row = slot / SHOP_GRID_COLS;
    Some(MapRect {
        x: ox + SHOP_GRID_X + col as f32 * GRID_PITCH,
        y: oy + SHOP_GRID_Y + row as f32 * GRID_PITCH,
        w: GRID_CELL_W,
        h: GRID_CELL_H,
    })
}

/// Hit-test the left shop pane (4 bottom buttons, close `X`, stock & buyback slots) and right inventory pane.
pub fn hit_test_shop_panel(
    shop: ShopView<'_>,
    progress: &ProgressProfile,
    bag_tab: usize,
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    if shop.sell_confirm.is_some() {
        if let Some(r) = sell_confirm_button_rect(PanelAction::ConfirmSell) {
            if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                return Some(PanelAction::ConfirmSell);
            }
        }
        if let Some(r) = sell_confirm_button_rect(PanelAction::CancelSell) {
            if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                return Some(PanelAction::CancelSell);
            }
        }
        if let Some(r) = sell_confirm_button_rect(PanelAction::Close) {
            if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                return Some(PanelAction::CancelSell);
            }
        }
        return None;
    }
    for action in [
        PanelAction::Close,
        PanelAction::ToggleShopSellMode,
        PanelAction::ShopBuy,
        PanelAction::ToggleShopRepairMode,
        PanelAction::RepairAll,
    ] {
        if let Some(r) = shop_button_rect(action) {
            if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                return Some(action);
            }
        }
    }
    for idx in 0..shop.buyback.len() {
        let Some(r) = shop_buyback_slot_rect(shop.kind, idx) else {
            break;
        };
        if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
            return Some(PanelAction::BuybackSlot(idx));
        }
    }
    if shop.kind == ShopKind::Delilah {
        let (ox, oy) = shop_panel_origin();
        let gx = ox + SHOP_GRID_X;
        let gy = oy + SHOP_GRID_Y;
        if point_in_rect(ax, ay, gx, gy, GRID_CELL_W, GRID_CELL_H) {
            return Some(PanelAction::InteractSlot(0));
        }
    } else if shop.kind == ShopKind::Town {
        let (ox, oy) = shop_panel_origin();
        let items = shop_items();
        let max_stock = SHOP_GRID_COLS * SHOP_TOWN_BUYBACK_ROW_START;
        for idx in 0..items.len().min(max_stock) {
            let col = idx % SHOP_GRID_COLS;
            let row = idx / SHOP_GRID_COLS;
            let gx = ox + SHOP_GRID_X + col as f32 * GRID_PITCH;
            let gy = oy + SHOP_GRID_Y + row as f32 * GRID_PITCH;
            if point_in_rect(ax, ay, gx, gy, GRID_CELL_W, GRID_CELL_H) {
                return Some(PanelAction::InteractSlot(idx));
            }
        }
    }
    // Right pane: full side-by-side inventory window
    hit_test_inventory_at(
        ProgressPanelKind::Shop,
        progress,
        bag_tab,
        (0.0, 0.0),
        ax,
        ay,
    )
}

fn bag_entries(progress: &ProgressProfile) -> Vec<(&str, u32)> {
    progress
        .items
        .iter()
        .filter(|(_, &cnt)| cnt > 0)
        .map(|(id, &cnt)| (id.as_str(), cnt))
        .collect()
}

pub fn bag_entries_for_tab(progress: &ProgressProfile, bag_tab: usize) -> Vec<(&str, u32)> {
    let Some(&category) = BAG_TAB_CATEGORIES.get(bag_tab) else {
        return bag_entries(progress);
    };
    progress
        .items
        .iter()
        .filter(|(id, &cnt)| {
            cnt > 0 && progress_rs::item_spec(id).is_some_and(|spec| spec.category == category)
        })
        .map(|(id, &cnt)| (id.as_str(), cnt))
        .collect()
}

fn slot_label_zh(slot: &str) -> &'static str {
    match slot {
        "weapon" => "武器",
        "top" => "上衣",
        "bottom" => "下装",
        "shoulder" => "护肩",
        "belt" => "腰带",
        "shoes" => "鞋",
        "necklace" => "项链",
        "bracelet" => "手镯",
        "ring" => "戒指",
        "support" => "辅助装备",
        _ => "装备",
    }
}

fn category_label_zh(cat: progress_rs::ItemCategory) -> &'static str {
    match cat {
        progress_rs::ItemCategory::Equipment => "装备",
        progress_rs::ItemCategory::Consumable => "消耗品",
        progress_rs::ItemCategory::Material => "材料",
        progress_rs::ItemCategory::Profession => "副职材料",
        progress_rs::ItemCategory::Quest => "任务物品",
    }
}

fn weapon_kind_label_zh(kind: progress_rs::WeaponKind) -> Option<&'static str> {
    match kind {
        progress_rs::WeaponKind::Katana => Some("太刀 · 攻速+6%"),
        progress_rs::WeaponKind::Greatsword => Some("巨剑 · 攻速-10%"),
        progress_rs::WeaponKind::ShortSword => Some("短剑"),
        progress_rs::WeaponKind::None => None,
    }
}

fn draw_item_tooltip_card(
    c: &mut Canvas<'_>,
    x: f32,
    y: f32,
    spec: &progress_rs::ItemSpec,
    durability: Option<(u32, u32)>,
    player_level: u32,
) {
    let mut lines: Vec<(String, Rgba)> = Vec::new();
    let title_col = match spec.grade {
        "最上级" | "稀有" => Rgba::new(150, 200, 255, 255),
        "上级" => Rgba::new(255, 214, 108, 255),
        "任务" => Rgba::new(146, 245, 168, 255),
        _ => Rgba::new(245, 236, 205, 255),
    };
    lines.push((format!("{} [{}]", spec.name, spec.grade), title_col));

    let type_line = if let Some(slot) = spec.slot {
        if let Some(wk) = weapon_kind_label_zh(spec.weapon_kind) {
            format!("部位: {} ({wk})", slot_label_zh(slot))
        } else {
            format!("部位: {}", slot_label_zh(slot))
        }
    } else {
        format!("类型: {}", category_label_zh(spec.category))
    };
    lines.push((type_line, Rgba::new(205, 218, 238, 245)));

    let (lvl_str, lvl_col) = match spec.min_level {
        Some(lv) if player_level < lv => (
            format!("需要等级: Lv.{lv} (等级不足)"),
            Rgba::new(255, 96, 96, 255),
        ),
        Some(lv) => (format!("需要等级: Lv.{lv}"), Rgba::new(196, 210, 228, 240)),
        None => (
            "需要等级: 无限制".to_string(),
            Rgba::new(196, 210, 228, 240),
        ),
    };
    lines.push((lvl_str, lvl_col));

    if !spec.jobs.is_empty() {
        let jobs_zh = progress_rs::format_jobs_zh(spec.jobs);
        let can_job = spec.jobs.contains(&"berserker");
        let (job_str, job_col) = if can_job {
            (
                format!("限制职业: {jobs_zh}"),
                Rgba::new(196, 210, 228, 240),
            )
        } else {
            (
                format!("限制职业: {jobs_zh} (无法穿戴)"),
                Rgba::new(255, 96, 96, 255),
            )
        };
        lines.push((job_str, job_col));
    }

    let mut stat_parts: Vec<String> = Vec::new();
    if spec.phys_atk > 0 {
        stat_parts.push(format!("物攻+{}", spec.phys_atk));
    }
    if spec.mag_atk > 0 {
        stat_parts.push(format!("魔攻+{}", spec.mag_atk));
    }
    if spec.phys_def > 0 {
        stat_parts.push(format!("物防+{}", spec.phys_def));
    }
    if spec.hp > 0 {
        stat_parts.push(format!("HP+{}", spec.hp));
    }
    if spec.mp > 0 {
        stat_parts.push(format!("MP+{}", spec.mp));
    }
    if !stat_parts.is_empty() {
        lines.push((stat_parts.join("  "), Rgba::new(146, 235, 162, 255)));
    }

    if let Some((cur_d, max_d)) = durability {
        if max_d > 0 {
            let (d_str, d_col) = if cur_d == 0 {
                (
                    format!("耐久度: 0/{max_d} (已损坏)"),
                    Rgba::new(255, 96, 96, 255),
                )
            } else {
                (
                    format!("耐久度: {cur_d}/{max_d}"),
                    Rgba::new(225, 222, 185, 245),
                )
            };
            lines.push((d_str, d_col));
        }
    } else if spec.max_durability > 0 {
        lines.push((
            format!("耐久度: {}/{}", spec.max_durability, spec.max_durability),
            Rgba::new(225, 222, 185, 245),
        ));
    }

    if progress_rs::can_sell_item(spec.id).is_ok() {
        let sell_price = (spec.price / 2).max(1);
        lines.push((
            format!("出售价格: {sell_price}G"),
            Rgba::new(255, 218, 112, 255),
        ));
    } else {
        lines.push(("不可出售".to_string(), Rgba::new(255, 130, 120, 255)));
    }

    if !spec.note.is_empty() {
        lines.push((spec.note.to_string(), Rgba::new(186, 198, 215, 235)));
    }

    let w = 200.0f32;
    let line_h = 15.0f32;
    let h = 14.0 + lines.len() as f32 * line_h;
    c.fill_round_rect(x, y, w, h, 4.0, Rgba::new(12, 15, 24, 242));
    c.stroke_round_rect(x, y, w, h, 4.0, Rgba::new(210, 178, 102, 235), 1.2);
    for (i, (text, col)) in lines.iter().enumerate() {
        let font_sz = if i == 0 { 11.0 } else { 9.5 };
        c.fill_text(
            text,
            x + 8.0,
            y + 16.0 + i as f32 * line_h,
            font_sz,
            *col,
            TextAlign::Left,
            None,
        );
    }
}

fn draw_gui_button(c: &mut Canvas<'_>, x: f32, y: f32, w: f32, h: f32, label: &str, hovered: bool) {
    let bg = if hovered {
        Rgba::new(72, 60, 38, 245)
    } else {
        Rgba::new(34, 30, 24, 240)
    };
    let border = if hovered {
        Rgba::new(245, 210, 120, 255)
    } else {
        Rgba::new(160, 134, 82, 230)
    };
    c.fill_round_rect(x, y, w, h, 3.0, bg);
    c.stroke_round_rect(x, y, w, h, 3.0, border, 1.2);
    c.fill_text(
        label,
        x + w * 0.5,
        y + h * 0.68,
        11.0,
        Rgba::new(245, 224, 168, 255),
        TextAlign::Center,
        None,
    );
}

pub(crate) fn draw_item_icon(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    item_id: &str,
    dx: f32,
    dy: f32,
    size: f32,
) {
    if item_id == "ancientStaff" || item_id == "kunicTotem" {
        let key = if item_id == "ancientStaff" {
            "staffIcon"
        } else {
            "totemIcon"
        };
        if let (Some(sheet), Some(r)) = (sprites.get("results"), rect_at(&["RESULT_ART", key])) {
            c.draw_image(
                sheet, r[0], r[1], r[2], r[3], dx, dy, size, size, false, 1.0, 0.0,
            );
            return;
        }
    }
    if let Some(sheet) = sprites.get("weaponIcons") {
        let weapon_idx = match item_id {
            "starterBlade" | "rustyBlade" => Some(1u32),
            "ironGreatsword" => Some(2u32),
            "guiquanBell" => Some(3u32),
            "steelKatana" => Some(4u32),
            _ => None,
        };
        if let Some(idx) = weapon_idx {
            c.draw_image(
                sheet,
                idx * 28,
                0,
                28,
                28,
                dx,
                dy,
                size,
                size,
                false,
                1.0,
                0.0,
            );
            return;
        }
    }
    if let Some(sheet) = sprites.get("consumables") {
        let cell_idx = match item_id {
            "hpPotion" => Some(0u32),
            "mpPotion" => Some(1u32),
            "resurrectCoin" => Some(2u32),
            _ => None,
        };
        if let Some(idx) = cell_idx {
            c.draw_image(
                sheet,
                idx * 28,
                0,
                28,
                28,
                dx,
                dy,
                size,
                size,
                false,
                1.0,
                0.0,
            );
            return;
        }
    }
    let rect = match item_id {
        "hpPotion" | "antidoteHerb" => GUI_ICON_POTION0,
        "mpPotion" => GUI_ICON_POTION1,
        "material" => GUI_ICON_MAT0,
        "clothArmor" | "poisonScaleArmor" => GUI_ICON_POTION2,
        "copperRing" => GUI_ICON_POTION3,
        _ => GUI_ICON_WEAPON0,
    };
    if let Some(gui) = sprites.get("gui") {
        c.draw_image(
            gui, rect[0], rect[1], rect[2], rect[3], dx, dy, size, size, false, 1.0, 0.0,
        );
    } else {
        c.fill_rect(dx, dy, size, size, Rgba::new(180, 145, 80, 220));
    }
}

fn draw_gui_window(c: &mut Canvas<'_>, sprites: &SpriteStore, rect: [u32; 4], ox: f32, oy: f32) {
    let w = rect[2] as f32;
    let h = rect[3] as f32;
    if let Some(gui) = sprites.get("gui") {
        c.draw_image(
            gui, rect[0], rect[1], rect[2], rect[3], ox, oy, w, h, false, 1.0, 0.0,
        );
    } else {
        c.fill_round_rect(ox, oy, w, h, 6.0, Rgba::new(18, 22, 32, 240));
        c.stroke_round_rect(ox, oy, w, h, 6.0, Rgba::new(210, 176, 100, 220), 1.5);
    }
}

// Native `assets/shop-ui.png` atlas coordinates (generated by `assets/import_dnf_shop_ui.py --table`)
const SHOP_UI_CURSOR_NORMAL: [u32; 4] = [0, 0, 32, 32];
const SHOP_UI_CURSOR_SELL: [u32; 4] = [71, 0, 39, 28];
const SHOP_UI_CURSOR_REPAIR: [u32; 4] = [110, 0, 34, 30];
const SHOP_UI_WIN_TL: [u32; 4] = [144, 0, 11, 11];
const SHOP_UI_WIN_T: [u32; 4] = [155, 0, 12, 11];
const SHOP_UI_WIN_TR: [u32; 4] = [167, 0, 11, 11];
const SHOP_UI_WIN_L: [u32; 4] = [178, 0, 11, 13];
const SHOP_UI_WIN_C: [u32; 4] = [189, 0, 12, 13];
const SHOP_UI_WIN_R: [u32; 4] = [201, 0, 11, 13];
const SHOP_UI_WIN_BL: [u32; 4] = [212, 0, 11, 11];
const SHOP_UI_WIN_B: [u32; 4] = [223, 0, 12, 11];
const SHOP_UI_WIN_BR: [u32; 4] = [235, 0, 11, 11];
const SHOP_UI_TITLE_L: [u32; 4] = [246, 0, 103, 31];
const SHOP_UI_TITLE_M: [u32; 4] = [349, 0, 12, 31];
const SHOP_UI_TITLE_R: [u32; 4] = [361, 0, 68, 31];
const SHOP_UI_BTN_NORM: [u32; 4] = [429, 0, 56, 23];
const SHOP_UI_BTN_HOVER: [u32; 4] = [0, 32, 56, 23];
const SHOP_UI_BTN_DOWN: [u32; 4] = [56, 32, 56, 23];
const SHOP_UI_BTN_WIDE_NORM: [u32; 4] = [112, 32, 77, 23];
const SHOP_UI_BTN_WIDE_HOVER: [u32; 4] = [189, 32, 77, 23];
const SHOP_UI_BTN_WIDE_DOWN: [u32; 4] = [266, 32, 77, 23];
const SHOP_UI_SCROLL_UP: [u32; 4] = [343, 32, 9, 13];
const SHOP_UI_SCROLL_DOWN: [u32; 4] = [352, 32, 9, 13];
const SHOP_UI_TAB_OFF: [u32; 4] = [361, 32, 60, 20];
const SHOP_UI_TAB_HOVER: [u32; 4] = [421, 32, 60, 20];
const SHOP_UI_TAB_ON: [u32; 4] = [0, 55, 60, 21];
const SHOP_UI_CLOSE_OFF: [u32; 4] = [60, 55, 10, 9];
const SHOP_UI_CLOSE_HOVER: [u32; 4] = [70, 55, 10, 9];
const SHOP_UI_MEDALLION_BAG: [u32; 4] = [80, 55, 30, 30];
const SHOP_UI_MEDALLION_SHOP: [u32; 4] = [110, 55, 30, 30];
const SHOP_UI_INV_ARCH_BG: [u32; 4] = [140, 55, 246, 140];
const SHOP_UI_WEIGHT_FILL: [u32; 4] = [0, 195, 149, 8];
const SHOP_UI_WEIGHT_TRACK: [u32; 4] = [149, 195, 151, 10];
const SHOP_UI_ICON_CERA: [u32; 4] = [300, 195, 23, 23];
const SHOP_UI_ICON_GOLD: [u32; 4] = [323, 195, 23, 23];
const SHOP_UI_CURRENCY_BAR: [u32; 4] = [0, 218, 246, 49];
const SHOP_UI_MAGIC_CIRCLE: [u32; 4] = [246, 218, 109, 45];
/// Per-slot 32x32 native `.NPK` equipment sockets sliced from `SHOP_UI_EQUIP_SOCKETS`
/// (`inventory.img` f21 at `[0, 267, 242, 100]`) in `progress_rs::EQUIP_SLOTS` order:
/// weapon, top, bottom, shoulder, belt, shoes, necklace, bracelet, ring, support.
const SHOP_UI_EQUIP_SOCKET_SLICES: [[u32; 4]; 10] = [
    [174, 267, 32, 32], // weapon
    [34, 267, 32, 32],  // top
    [0, 301, 32, 32],   // bottom
    [0, 267, 32, 32],   // shoulder
    [34, 301, 32, 32],  // belt
    [0, 335, 32, 32],   // shoes
    [208, 301, 32, 32], // necklace
    [174, 301, 32, 32], // bracelet
    [208, 335, 32, 32], // ring
    [208, 267, 32, 32], // support
];

fn draw_shop_ui_slice(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    rect: [u32; 4],
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
) -> bool {
    let Some(img) = sprites.get("shopUi") else {
        return false;
    };
    c.draw_image(
        img, rect[0], rect[1], rect[2], rect[3], dx, dy, dw, dh, false, 1.0, 0.0,
    );
    true
}

/// Render an authentic 60/70 dark-blue DNF `windowcommon.img` 9-slice window with
/// 3-slice ornate title bar, top-left circular medallion, title text, and gold `X` close icon.
#[allow(clippy::too_many_arguments)]
fn draw_newstyle_window(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    title: &str,
    medallion_rect: [u32; 4],
    close_hovered: bool,
) {
    // 100% opaque dark-blue backing so background never leaks through frame seams
    c.fill_rect(
        ox + 2.0,
        oy + 2.0,
        w - 4.0,
        h - 4.0,
        Rgba::new(11, 22, 38, 255),
    );

    if sprites.get("shopUi").is_some() {
        let edge = 11.0;
        let inner_w = (w - edge * 2.0).max(1.0);
        let inner_h = (h - edge * 2.0).max(1.0);
        // 9-slice dark-blue frame
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_WIN_C,
            ox + edge,
            oy + edge,
            inner_w,
            inner_h,
        );
        draw_shop_ui_slice(c, sprites, SHOP_UI_WIN_T, ox + edge, oy, inner_w, edge);
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_WIN_B,
            ox + edge,
            oy + h - edge,
            inner_w,
            edge,
        );
        draw_shop_ui_slice(c, sprites, SHOP_UI_WIN_L, ox, oy + edge, edge, inner_h);
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_WIN_R,
            ox + w - edge,
            oy + edge,
            edge,
            inner_h,
        );
        draw_shop_ui_slice(c, sprites, SHOP_UI_WIN_TL, ox, oy, edge, edge);
        draw_shop_ui_slice(c, sprites, SHOP_UI_WIN_TR, ox + w - edge, oy, edge, edge);
        draw_shop_ui_slice(c, sprites, SHOP_UI_WIN_BL, ox, oy + h - edge, edge, edge);
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_WIN_BR,
            ox + w - edge,
            oy + h - edge,
            edge,
            edge,
        );

        // 3-slice ornate title bar seated across top
        let title_y = oy + 1.0;
        let title_h = 28.0;
        let left_w = 92.0;
        let right_w = 64.0;
        let mid_w = (w - 8.0 - left_w - right_w).max(1.0);
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_TITLE_L,
            ox + 4.0,
            title_y,
            left_w,
            title_h,
        );
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_TITLE_M,
            ox + 4.0 + left_w,
            title_y,
            mid_w,
            title_h,
        );
        draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_TITLE_R,
            ox + 4.0 + left_w + mid_w,
            title_y,
            right_w,
            title_h,
        );

        // Top-left circular medallion (bag / shop scroll)
        draw_shop_ui_slice(c, sprites, medallion_rect, ox - 2.0, oy - 2.0, 30.0, 30.0);

        // Top-right gold `X` close icon
        let close_rect = if close_hovered {
            SHOP_UI_CLOSE_HOVER
        } else {
            SHOP_UI_CLOSE_OFF
        };
        draw_shop_ui_slice(c, sprites, close_rect, ox + w - 21.0, oy + 10.0, 10.0, 9.0);
    } else {
        c.stroke_round_rect(ox, oy, w, h, 4.0, Rgba::new(78, 126, 178, 245), 1.5);
    }

    // Crisp title text centered on title bar
    c.fill_text(
        title,
        ox + w * 0.5 + 4.0,
        oy + 19.0,
        11.5,
        Rgba::new(236, 224, 186, 255),
        TextAlign::Center,
        Some(Rgba::new(0, 0, 0, 230)),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_newstyle_button(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    hovered: bool,
    active: bool,
) {
    let slice = if w >= 70.0 {
        if active {
            SHOP_UI_BTN_WIDE_DOWN
        } else if hovered {
            SHOP_UI_BTN_WIDE_HOVER
        } else {
            SHOP_UI_BTN_WIDE_NORM
        }
    } else if active {
        SHOP_UI_BTN_DOWN
    } else if hovered {
        SHOP_UI_BTN_HOVER
    } else {
        SHOP_UI_BTN_NORM
    };
    if !draw_shop_ui_slice(c, sprites, slice, x, y, w, h) {
        draw_gui_button(c, x, y, w, h, label, hovered || active);
        return;
    }
    if active {
        c.stroke_round_rect(x, y, w, h, 2.0, Rgba::new(255, 224, 108, 255), 1.4);
    }
    let text_col = if active {
        Rgba::new(255, 244, 186, 255)
    } else if hovered {
        Rgba::new(244, 252, 255, 255)
    } else {
        Rgba::new(224, 238, 252, 255)
    };
    c.fill_text(
        label,
        x + w * 0.5,
        y + h * 0.5 + 4.0,
        10.2,
        text_col,
        TextAlign::Center,
        Some(Rgba::new(0, 0, 0, 220)),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_newstyle_tab(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    hovered: bool,
) {
    let slice = if active {
        SHOP_UI_TAB_ON
    } else if hovered {
        SHOP_UI_TAB_HOVER
    } else {
        SHOP_UI_TAB_OFF
    };
    if !draw_shop_ui_slice(c, sprites, slice, x, y, w, h) {
        let bg = if active {
            Rgba::new(26, 56, 92, 255)
        } else {
            Rgba::new(16, 28, 46, 255)
        };
        c.fill_round_rect(x, y, w, h, 2.0, bg);
        c.stroke_round_rect(x, y, w, h, 2.0, Rgba::new(84, 134, 184, 220), 1.0);
    }
    let text_col = if active {
        Rgba::new(255, 238, 178, 255)
    } else if hovered {
        Rgba::new(220, 238, 255, 255)
    } else {
        Rgba::new(178, 202, 228, 255)
    };
    c.fill_text(
        label,
        x + w * 0.5,
        y + h * 0.5 + 3.5,
        9.0,
        text_col,
        TextAlign::Center,
        Some(Rgba::new(0, 0, 0, 210)),
    );
}

/// Draw the native 60/70 gloved pointer / sell / repair cursor from `cursor.img` at `(hx, hy)`.
fn draw_shop_cursor(c: &mut Canvas<'_>, sprites: &SpriteStore, mode: ShopMode, hx: f32, hy: f32) {
    let rect = match mode {
        ShopMode::Browse => SHOP_UI_CURSOR_NORMAL,
        ShopMode::Sell => SHOP_UI_CURSOR_SELL,
        ShopMode::RepairSingle => SHOP_UI_CURSOR_REPAIR,
    };
    draw_shop_ui_slice(c, sprites, rect, hx, hy, rect[2] as f32, rect[3] as f32);
}

pub fn hit_test_progress_panel(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    hit_test_progress_panel_with_state(panel, progress, usize::MAX, ax, ay)
}

fn hit_test_inventory_at(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    hit_test_inventory_panel_side_by_side(
        panel == ProgressPanelKind::Shop,
        progress,
        bag_tab,
        offset,
        ax,
        ay,
    )
}

pub fn hit_test_inventory_panel_side_by_side(
    side_by_side: bool,
    progress: &ProgressProfile,
    bag_tab: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    // Top-right gold `X` close button
    if point_in_rect(ax, ay, ox + GUI_WIN_W - 24.0, oy + 5.0, 18.0, 18.0) {
        return Some(PanelAction::Close);
    }
    // Weight row `整理` button
    if point_in_rect(ax, ay, ox + 225.0, oy + 310.0, 51.0, 22.0) {
        return Some(PanelAction::SortBag);
    }
    if !side_by_side && point_in_rect(ax, ay, ox + 212.0, oy + 345.0, 58.0, 22.0) {
        return Some(PanelAction::Close);
    }
    if !side_by_side && point_in_rect(ax, ay, ox + 148.0, oy + 345.0, 58.0, 22.0) {
        return Some(PanelAction::SalvageFirst);
    }
    for tab_idx in 0..BAG_TAB_CATEGORIES.len() {
        let tx = ox + BAG_TAB_X0 + tab_idx as f32 * BAG_TAB_PITCH;
        let ty = oy + BAG_TAB_Y;
        if point_in_rect(ax, ay, tx, ty, BAG_TAB_W, BAG_TAB_H) {
            return Some(PanelAction::SelectBagTab(tab_idx));
        }
    }
    if let Some(idx) = hit_test_inventory_equip_slot_side_by_side(side_by_side, offset, ax, ay) {
        return Some(PanelAction::InteractEquipSlot(idx));
    }
    if let Some(idx) =
        hit_test_inventory_bag_slot_side_by_side(side_by_side, progress, bag_tab, offset, ax, ay)
    {
        return Some(PanelAction::InteractBagSlot(idx));
    }
    None
}

pub fn hit_test_inventory_title_bar_side_by_side(
    side_by_side: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    point_in_rect(ax, ay, ox, oy, GUI_WIN_W - 26.0, 28.0)
}

pub fn clamp_inventory_offset_side_by_side(side_by_side: bool, offset: (f32, f32)) -> (f32, f32) {
    let (bx, by) = inventory_panel_origin_with_offset(side_by_side, (0.0, 0.0));
    let (cx, cy) = clamp_panel_origin(bx + offset.0, by + offset.1, GUI_WIN_W, GUI_INV_H);
    (cx - bx, cy - by)
}

fn hit_test_character_info_at(offset: (f32, f32), ax: f32, ay: f32) -> Option<PanelAction> {
    hit_test_character_info_panel(0, false, offset, ax, ay)
}

pub fn hit_test_progress_panel_with_state(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    hit_test_progress_panel_with_offset(panel, progress, bag_tab, (0.0, 0.0), ax, ay)
}

pub fn hit_test_progress_panel_with_offset(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    hit_test_progress_panel_with_quest_scroll(panel, progress, bag_tab, 0, offset, ax, ay)
}

pub fn hit_test_progress_panel_with_quest_scroll(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    quest_scroll: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<PanelAction> {
    match panel {
        ProgressPanelKind::None => None,
        ProgressPanelKind::Bag => hit_test_inventory_at(panel, progress, bag_tab, offset, ax, ay),
        ProgressPanelKind::Equip => hit_test_character_info_at(offset, ax, ay),
        ProgressPanelKind::Quest => {
            let (ox, oy) = quest_panel_origin_with_offset(offset);
            if point_in_rect(ax, ay, ox + 210.0, oy + 342.0, 56.0, 22.0) {
                return Some(PanelAction::Close);
            }
            let max_scroll = quest_max_scroll();
            let scroll = quest_scroll.min(max_scroll);
            if max_scroll > 0 && point_in_rect(ax, ay, ox + 252.0, oy + 36.0, 18.0, 140.0) {
                if ay < oy + 52.0 {
                    return Some(PanelAction::ScrollQuest(-1));
                }
                if ay >= oy + 160.0 {
                    return Some(PanelAction::ScrollQuest(1));
                }
                let mid = oy + 106.0;
                return Some(PanelAction::ScrollQuest(if ay < mid { -1 } else { 1 }));
            }
            for slot in 0..QUEST_VISIBLE_ROWS {
                let i = scroll + slot;
                if i >= QUESTS.len() {
                    break;
                }
                let rx = ox + 22.0;
                let ry = oy + 37.0 + slot as f32 * 27.0;
                if point_in_rect(ax, ay, rx, ry, 228.0, 25.0) {
                    return Some(PanelAction::InteractSlot(i));
                }
            }
            None
        }
        ProgressPanelKind::Shop => {
            hit_test_shop_panel(ShopView::default(), progress, bag_tab, ax, ay)
        }
        ProgressPanelKind::DanjiMenu => {
            let (ox, oy) = panel_origin(DANJI_MENU_W, DANJI_MENU_H);
            for (idx, &(_, action)) in DANJI_MENU_BUTTONS.iter().enumerate() {
                let bx = ox + DANJI_MENU_BTN_X;
                let by = oy + DANJI_MENU_BTN_Y0 + idx as f32 * DANJI_MENU_BTN_PITCH;
                if point_in_rect(ax, ay, bx, by, DANJI_MENU_BTN_W, DANJI_MENU_BTN_H) {
                    return Some(action);
                }
            }
            None
        }
        ProgressPanelKind::NpcDialogue(_) => {
            let (ox, oy) = panel_origin(NPC_DIALOGUE_W, NPC_DIALOGUE_H);
            if point_in_rect(ax, ay, ox + NPC_DIALOGUE_W - 24.0, oy + 5.0, 18.0, 18.0)
                || point_in_rect(
                    ax,
                    ay,
                    ox + NPC_DIALOGUE_CLOSE_X,
                    oy + NPC_DIALOGUE_CLOSE_Y,
                    NPC_DIALOGUE_CLOSE_W,
                    NPC_DIALOGUE_CLOSE_H,
                )
            {
                return Some(PanelAction::Close);
            }
            None
        }
        ProgressPanelKind::SystemMenu => {
            for action in [
                PanelAction::ToggleBgm,
                PanelAction::ToggleSfx,
                PanelAction::ReturnToTitle,
                PanelAction::Close,
            ] {
                if let Some(r) = system_menu_button_rect(action) {
                    if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                        return Some(action);
                    }
                }
            }
            None
        }
        ProgressPanelKind::Mail => {
            for action in [
                PanelAction::Close,
                PanelAction::ClaimMailAttachment,
                PanelAction::DeleteSelectedMail,
            ] {
                if let Some(r) = mail_panel_button_rect(action) {
                    if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                        return Some(action);
                    }
                }
            }
            for i in 0..progress.mails.len().min(MAIL_VISIBLE_ROWS) {
                if let Some(r) = mail_panel_row_rect(i) {
                    if point_in_rect(ax, ay, r.x, r.y, r.w, r.h) {
                        return Some(PanelAction::SelectMail(i));
                    }
                }
            }
            None
        }
    }
}

fn loadout_panel_slot_rect(ox: f32, oy: f32, slot_idx: usize) -> [f32; 4] {
    let col = slot_idx % loadout_rs::SLOT_ROW_SIZE;
    let sx = ox + 32.0 + col as f32 * 38.0;
    // Upper row Q..Y (6..12) on top, lower row A..H (0..6) on bottom to mirror the HUD
    let sy = if slot_idx >= loadout_rs::SLOT_ROW_SIZE {
        oy + 26.0
    } else {
        oy + 60.0
    };
    [sx, sy, 30.0, 30.0]
}

pub fn hit_test_loadout_slot(ax: f32, ay: f32) -> Option<usize> {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    for i in 0..loadout_rs::SLOT_COUNT {
        let r = loadout_panel_slot_rect(ox, oy, i);
        if point_in_rect(ax, ay, r[0], r[1], r[2], r[3]) {
            return Some(i);
        }
    }
    crate::hud_classic::hit_test_hud_skill_slot(ax, ay)
}

pub fn hit_test_loadout_library(ax: f32, ay: f32) -> Option<usize> {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    let skill_count = core_rs::TABLES
        .skill_order
        .len()
        .min(LOADOUT_GRID_COLS * LOADOUT_GRID_ROWS);
    for idx in 0..skill_count {
        let col = idx % LOADOUT_GRID_COLS;
        let row = idx / LOADOUT_GRID_COLS;
        let gx = ox + LOADOUT_GRID_X + col as f32 * GRID_PITCH;
        let gy = oy + LOADOUT_GRID_Y + row as f32 * GRID_PITCH;
        if point_in_rect(ax, ay, gx, gy, GRID_CELL_W, GRID_CELL_H) {
            return Some(idx);
        }
    }
    None
}

pub fn hit_test_inventory_equip_slot_for(
    panel: ProgressPanelKind,
    ax: f32,
    ay: f32,
) -> Option<usize> {
    hit_test_inventory_equip_slot_with_offset(panel, (0.0, 0.0), ax, ay)
}

pub fn hit_test_inventory_equip_slot_with_offset(
    panel: ProgressPanelKind,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<usize> {
    hit_test_inventory_equip_slot_side_by_side(panel == ProgressPanelKind::Shop, offset, ax, ay)
}

pub fn hit_test_inventory_equip_slot_side_by_side(
    side_by_side: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<usize> {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    for (idx, &(sx, sy, _)) in EQUIP_SLOT_RECTS.iter().enumerate() {
        if point_in_rect(ax, ay, ox + sx, oy + sy, EQUIP_SLOT_SIZE, EQUIP_SLOT_SIZE) {
            return Some(idx);
        }
    }
    None
}

pub fn hit_test_inventory_bag_slot_for(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    ax: f32,
    ay: f32,
) -> Option<usize> {
    hit_test_inventory_bag_slot_with_offset(panel, progress, bag_tab, (0.0, 0.0), ax, ay)
}

pub fn hit_test_inventory_bag_slot_with_offset(
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<usize> {
    hit_test_inventory_bag_slot_side_by_side(
        panel == ProgressPanelKind::Shop,
        progress,
        bag_tab,
        offset,
        ax,
        ay,
    )
}

pub fn hit_test_inventory_bag_slot_side_by_side(
    side_by_side: bool,
    progress: &ProgressProfile,
    bag_tab: usize,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> Option<usize> {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    let entries = bag_entries_for_tab(progress, bag_tab);
    for idx in 0..entries.len().min(INV_GRID_COLS * INV_GRID_ROWS) {
        let col = idx % INV_GRID_COLS;
        let row = idx / INV_GRID_COLS;
        let gx = ox + INV_GRID_X + col as f32 * GRID_PITCH;
        let gy = oy + INV_GRID_Y + row as f32 * GRID_PITCH;
        if point_in_rect(ax, ay, gx, gy, GRID_CELL_W, GRID_CELL_H) {
            return Some(idx);
        }
    }
    None
}

pub fn point_in_inventory_bag_grid_for(panel: ProgressPanelKind, ax: f32, ay: f32) -> bool {
    point_in_inventory_bag_grid_with_offset(panel, (0.0, 0.0), ax, ay)
}

pub fn point_in_inventory_bag_grid_with_offset(
    panel: ProgressPanelKind,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    point_in_inventory_bag_grid_side_by_side(panel == ProgressPanelKind::Shop, offset, ax, ay)
}

pub fn point_in_inventory_bag_grid_side_by_side(
    side_by_side: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    point_in_rect(
        ax,
        ay,
        ox + INV_GRID_X - 4.0,
        oy + INV_GRID_Y - 4.0,
        INV_GRID_COLS as f32 * GRID_PITCH + 8.0,
        INV_GRID_ROWS as f32 * GRID_PITCH + 8.0,
    )
}

pub fn point_in_inventory_equip_area_for(panel: ProgressPanelKind, ax: f32, ay: f32) -> bool {
    point_in_inventory_equip_area_with_offset(panel, (0.0, 0.0), ax, ay)
}

pub fn point_in_inventory_equip_area_with_offset(
    panel: ProgressPanelKind,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    point_in_inventory_equip_area_side_by_side(panel == ProgressPanelKind::Shop, offset, ax, ay)
}

pub fn point_in_inventory_equip_area_side_by_side(
    side_by_side: bool,
    offset: (f32, f32),
    ax: f32,
    ay: f32,
) -> bool {
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side, offset);
    point_in_rect(ax, ay, ox + 12.0, oy + 36.0, 266.0, 108.0)
}

/// Draw the dragged skill or item icon following the cursor during mouse drag-and-drop.
pub fn draw_drag_ghost(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    payload: &DragPayload,
    cursor: (f32, f32),
) {
    let (cx, cy) = cursor;
    let size = 30.0f32;
    let x = cx - size * 0.5;
    let y = cy - size * 0.5;
    c.fill_round_rect(
        x - 2.0,
        y - 2.0,
        size + 4.0,
        size + 4.0,
        3.0,
        Rgba::new(14, 18, 28, 215),
    );
    match payload {
        DragPayload::SkillFromLibrary(skill_id) | DragPayload::SkillFromSlot(_, skill_id) => {
            if let Some(s_idx) = core_rs::TABLES
                .skill_order
                .iter()
                .position(|id| id == skill_id)
            {
                if let Some(sheet) = sprites.get("skills") {
                    c.draw_image(
                        sheet,
                        (s_idx as u32) * 32,
                        0,
                        32,
                        32,
                        x + 1.0,
                        y + 1.0,
                        28.0,
                        28.0,
                        false,
                        0.92,
                        0.0,
                    );
                }
            }
        }
        DragPayload::BagItem(item_id) | DragPayload::EquipSlot(_, item_id) => {
            draw_item_icon(c, sprites, item_id, x + 1.0, y + 1.0, 28.0);
        }
    }
    c.stroke_round_rect(
        x - 2.0,
        y - 2.0,
        size + 4.0,
        size + 4.0,
        3.0,
        Rgba::new(255, 224, 118, 255),
        1.8,
    );
}

pub fn hit_test_loadout_panel(ax: f32, ay: f32) -> Option<PanelAction> {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    if point_in_rect(ax, ay, ox + 138.0, oy + 331.0, 46.0, 22.0) {
        return Some(PanelAction::Close);
    }
    if point_in_rect(ax, ay, ox + 32.0, oy + 96.0, 24.0, 20.0) {
        return Some(PanelAction::CycleLoadoutSkill(-1));
    }
    if point_in_rect(ax, ay, ox + 230.0, oy + 96.0, 24.0, 20.0) {
        return Some(PanelAction::CycleLoadoutSkill(1));
    }
    for i in 0..loadout_rs::SLOT_COUNT {
        let r = loadout_panel_slot_rect(ox, oy, i);
        if point_in_rect(ax, ay, r[0], r[1], r[2], r[3]) {
            return Some(PanelAction::SelectLoadoutSlot(i));
        }
    }
    let skill_count = core_rs::TABLES
        .skill_order
        .len()
        .min(LOADOUT_GRID_COLS * LOADOUT_GRID_ROWS);
    for idx in 0..skill_count {
        let col = idx % LOADOUT_GRID_COLS;
        let row = idx / LOADOUT_GRID_COLS;
        let gx = ox + LOADOUT_GRID_X + col as f32 * GRID_PITCH;
        let gy = oy + LOADOUT_GRID_Y + row as f32 * GRID_PITCH;
        if point_in_rect(ax, ay, gx, gy, GRID_CELL_W, GRID_CELL_H) {
            return Some(PanelAction::AssignLoadoutSkill(idx));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn draw_recessed_item_grid(
    c: &mut Canvas<'_>,
    grid_x: f32,
    grid_y: f32,
    cols: usize,
    rows: usize,
    pad_left: f32,
    pad_top: f32,
    extra_w: f32,
    extra_h: f32,
) {
    let bg_x = grid_x - pad_left;
    let bg_y = grid_y - pad_top;
    let bg_w = cols as f32 * GRID_PITCH + extra_w;
    let bg_h = rows as f32 * GRID_PITCH + extra_h;
    c.fill_rect(bg_x, bg_y, bg_w, bg_h, Rgba::new(8, 14, 24, 255));
    c.stroke_rect(bg_x, bg_y, bg_w, bg_h, Rgba::new(58, 92, 134, 220), 1.0);
    for row in 0..rows {
        for col in 0..cols {
            let gx = grid_x + col as f32 * GRID_PITCH;
            let gy = grid_y + row as f32 * GRID_PITCH;
            c.fill_rect(gx, gy, GRID_CELL_W, GRID_CELL_H, Rgba::new(13, 21, 34, 255));
            c.stroke_rect(
                gx,
                gy,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(42, 68, 102, 210),
                1.0,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_inventory_panel(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    progress: &ProgressProfile,
    bag_tab: usize,
    hover_pos: Option<(f32, f32)>,
    side_by_side_with_shop: bool,
    offset: (f32, f32),
    player_level: u32,
) {
    let is_hovered = |x: f32, y: f32, w: f32, h: f32| -> bool {
        hover_pos.is_some_and(|(hx, hy)| point_in_rect(hx, hy, x, y, w, h))
    };
    let (ox, oy) = inventory_panel_origin_with_offset(side_by_side_with_shop, offset);

    // Authentic 60/70 dark-blue `windowcommon.img` frame + bag medallion + gold `X`
    let close_hov = is_hovered(ox + GUI_WIN_W - 24.0, oy + 5.0, 18.0, 18.0);
    draw_newstyle_window(
        c,
        sprites,
        ox,
        oy,
        GUI_WIN_W,
        GUI_INV_H,
        "装备栏 (I)",
        SHOP_UI_MEDALLION_BAG,
        close_hov,
    );

    // Top 3 sub-tabs matching 00006 (`物品栏` active / `装扮` / `宠物`)
    for (i, label) in ["物品栏", "装扮", "宠物"].iter().enumerate() {
        let sx = ox + 15.0 + i as f32 * 87.0;
        let sy = oy + 29.0;
        draw_newstyle_tab(c, sprites, sx, sy, 85.0, 15.0, label, i == 0, false);
    }

    // Native dark-blue dungeon arch backdrop + cyan magic circle behind character preview
    let equip_box_x = ox + 13.0;
    let equip_box_y = oy + 44.0;
    let equip_box_w = GUI_WIN_W - 26.0;
    let equip_box_h = 104.0;
    c.fill_rect(
        equip_box_x,
        equip_box_y,
        equip_box_w,
        equip_box_h,
        Rgba::new(10, 16, 28, 255),
    );
    draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_INV_ARCH_BG,
        equip_box_x + 2.0,
        equip_box_y + 2.0,
        equip_box_w - 4.0,
        equip_box_h - 4.0,
    );
    draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_MAGIC_CIRCLE,
        ox + GUI_WIN_W * 0.5 - 46.0,
        oy + 104.0,
        92.0,
        38.0,
    );
    // Native .NPK Slayer idle sprite standing on the cyan magic circle
    let cx = ox + GUI_WIN_W * 0.5;
    if let Some(sh) = sprites.get("slayer") {
        let preview_h = 72.0;
        let preview_w = 54.0 * (preview_h / 84.0);
        c.draw_image(
            sh,
            74,
            74,
            54,
            84,
            cx - preview_w * 0.5,
            oy + 56.0,
            preview_w,
            preview_h,
            false,
            1.0,
            0.0,
        );
    }
    c.stroke_rect(
        equip_box_x,
        equip_box_y,
        equip_box_w,
        equip_box_h,
        Rgba::new(66, 98, 138, 220),
        1.0,
    );

    // Top 10 native equipment slots (directly clickable/draggable in unified inventory)
    let mut hovered_tooltip: Option<(&'static progress_rs::ItemSpec, Option<(u32, u32)>)> = None;
    for (idx, &(sx, sy, slot_label)) in EQUIP_SLOT_RECTS.iter().enumerate() {
        let x = ox + sx;
        let y = oy + sy;
        // Native `.NPK` `inventory.img` f21 equipment socket frame
        let drew_native_socket = draw_shop_ui_slice(
            c,
            sprites,
            SHOP_UI_EQUIP_SOCKET_SLICES[idx],
            x,
            y,
            EQUIP_SLOT_SIZE,
            EQUIP_SLOT_SIZE,
        );
        if !drew_native_socket {
            c.fill_rect(
                x,
                y,
                EQUIP_SLOT_SIZE,
                EQUIP_SLOT_SIZE,
                Rgba::new(14, 22, 36, 235),
            );
            c.stroke_rect(
                x,
                y,
                EQUIP_SLOT_SIZE,
                EQUIP_SLOT_SIZE,
                Rgba::new(112, 134, 158, 225),
                1.0,
            );
        }
        let slot_key = progress_rs::EQUIP_SLOTS[idx];
        let item_id = progress.equipment.get(slot_key).and_then(|v| v.as_deref());
        let hov = is_hovered(x, y, EQUIP_SLOT_SIZE, EQUIP_SLOT_SIZE);
        if let Some(id) = item_id {
            draw_item_icon(c, sprites, id, x + 1.0, y + 1.0, 28.0);
            if let Some((cur_d, max_d)) = progress_rs::slot_durability(progress, slot_key) {
                if max_d > 0 && cur_d == 0 {
                    c.stroke_rect(
                        x,
                        y,
                        EQUIP_SLOT_SIZE,
                        EQUIP_SLOT_SIZE,
                        Rgba::new(255, 62, 62, 245),
                        1.8,
                    );
                }
            }
        } else if !drew_native_socket {
            c.fill_text(
                slot_label,
                x + EQUIP_SLOT_SIZE * 0.5,
                y + EQUIP_SLOT_SIZE * 0.5 + 3.0,
                7.8,
                Rgba::new(98, 122, 148, 190),
                TextAlign::Center,
                None,
            );
        }
        if hov {
            c.stroke_rect(
                x,
                y,
                EQUIP_SLOT_SIZE,
                EQUIP_SLOT_SIZE,
                Rgba::new(255, 226, 130, 255),
                1.5,
            );
            let spec_opt = item_id.and_then(progress_rs::item_spec);
            let dur = progress_rs::slot_durability(progress, slot_key);
            if let Some(sp) = spec_opt {
                hovered_tooltip = Some((sp, dur));
            }
        }
    }

    // Clickable 5-tab inventory category bar (`装备 / 消耗品 / 材料 / 副职材料 / 任务`)
    for (tab_idx, &tab_label) in BAG_TAB_LABELS.iter().enumerate() {
        let tx = ox + BAG_TAB_X0 + tab_idx as f32 * BAG_TAB_PITCH;
        let ty = oy + BAG_TAB_Y;
        let active = bag_tab == tab_idx;
        let hov = is_hovered(tx, ty, BAG_TAB_W, BAG_TAB_H);
        draw_newstyle_tab(
            c, sprites, tx, ty, BAG_TAB_W, BAG_TAB_H, tab_label, active, hov,
        );
    }

    // Middle 8x4 dark-blue recessed inventory grid backdrop
    draw_recessed_item_grid(
        c,
        ox + INV_GRID_X,
        oy + INV_GRID_Y,
        INV_GRID_COLS,
        INV_GRID_ROWS,
        4.0,
        4.0,
        4.0,
        4.0,
    );

    // Middle 8x4 inventory items (filtered by active tab)
    let entries = bag_entries_for_tab(progress, bag_tab);
    for (idx, &(id, cnt)) in entries
        .iter()
        .take(INV_GRID_COLS * INV_GRID_ROWS)
        .enumerate()
    {
        let col = idx % INV_GRID_COLS;
        let row = idx / INV_GRID_COLS;
        let gx = ox + INV_GRID_X + col as f32 * GRID_PITCH;
        let gy = oy + INV_GRID_Y + row as f32 * GRID_PITCH;
        draw_item_icon(c, sprites, id, gx, gy + 1.0, 28.0);
        if progress_rs::item_spec(id)
            .is_some_and(|s| s.category == progress_rs::ItemCategory::Equipment)
            && !progress_rs::can_equip(progress, id, "berserker", player_level)
        {
            c.fill_rect(
                gx,
                gy + 1.0,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(190, 28, 28, 95),
            );
            c.stroke_rect(
                gx,
                gy + 1.0,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(235, 70, 70, 210),
                1.0,
            );
        }
        if cnt > 1 {
            c.fill_text(
                &format!("{cnt}"),
                gx + 26.0,
                gy + 27.0,
                10.0,
                Rgba::new(255, 245, 200, 255),
                TextAlign::Right,
                Some(Rgba::new(0, 0, 0, 255)),
            );
        }
        if is_hovered(gx, gy, GRID_CELL_W, GRID_CELL_H) {
            c.stroke_rect(
                gx,
                gy,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(255, 226, 130, 255),
                1.5,
            );
            if let Some(spec) = progress_rs::item_spec(id) {
                hovered_tooltip = Some((spec, None));
            }
        }
    }

    // Weight bar (`重量`) + native red fill + native blue `整理` button (matching 00006)
    c.fill_text(
        "重量",
        ox + 18.0,
        oy + 324.5,
        10.0,
        Rgba::new(212, 224, 240, 255),
        TextAlign::Left,
        Some(Rgba::new(0, 0, 0, 200)),
    );
    let track_x = ox + 52.0;
    let track_y = oy + 316.0;
    let track_w = 166.0;
    let track_h = 10.0;
    if !draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_WEIGHT_TRACK,
        track_x,
        track_y,
        track_w,
        track_h,
    ) {
        c.fill_rect(
            track_x,
            track_y,
            track_w,
            track_h,
            Rgba::new(14, 18, 26, 255),
        );
    }
    let total_items: u32 = progress.items.values().copied().sum();
    let weight_ratio = ((total_items as f32) / 40.0).clamp(0.08, 1.0);
    let fill_w = ((track_w - 2.0) * weight_ratio).max(6.0);
    if !draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_WEIGHT_FILL,
        track_x + 1.0,
        track_y + 1.0,
        fill_w,
        track_h - 2.0,
    ) {
        c.fill_rect(
            track_x + 1.0,
            track_y + 1.0,
            fill_w,
            track_h - 2.0,
            Rgba::new(196, 42, 42, 255),
        );
    }
    draw_newstyle_button(
        c,
        sprites,
        ox + 225.0,
        oy + 310.0,
        51.0,
        22.0,
        "整理",
        is_hovered(ox + 225.0, oy + 310.0, 51.0, 22.0),
        false,
    );

    // Bottom currency bar (matching 00006: Resurrect Coins, Victory Points, Cera, Gold)
    let coins = progress_rs::consumable_count(progress, "resurrectCoin");
    let bar_x = ox + 15.0;
    let bar_y = oy + 339.0;
    let bar_w = GUI_WIN_W - 30.0;
    let bar_h = 54.0;
    c.fill_rect(bar_x, bar_y, bar_w, bar_h, Rgba::new(9, 15, 25, 255));
    draw_shop_ui_slice(c, sprites, SHOP_UI_CURRENCY_BAR, bar_x, bar_y, bar_w, bar_h);
    draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_ICON_CERA,
        bar_x + 2.0,
        bar_y + 29.0,
        22.0,
        22.0,
    );
    draw_shop_ui_slice(
        c,
        sprites,
        SHOP_UI_ICON_GOLD,
        bar_x + 134.0,
        bar_y + 29.0,
        22.0,
        22.0,
    );
    c.fill_text(
        &format!("{coins} 个"),
        bar_x + 124.0,
        bar_y + 18.0,
        10.0,
        Rgba::new(236, 232, 214, 255),
        TextAlign::Right,
        Some(Rgba::new(0, 0, 0, 220)),
    );
    c.fill_text(
        "0 胜点",
        bar_x + bar_w - 6.0,
        bar_y + 18.0,
        10.0,
        Rgba::new(236, 232, 214, 255),
        TextAlign::Right,
        Some(Rgba::new(0, 0, 0, 220)),
    );
    c.fill_text(
        "0 点券",
        bar_x + 124.0,
        bar_y + 44.0,
        10.0,
        Rgba::new(224, 232, 244, 255),
        TextAlign::Right,
        Some(Rgba::new(0, 0, 0, 220)),
    );
    c.fill_text(
        &format!("{} 金币", progress.gold),
        bar_x + bar_w - 6.0,
        bar_y + 44.0,
        10.2,
        Rgba::new(255, 224, 118, 255),
        TextAlign::Right,
        Some(Rgba::new(0, 0, 0, 220)),
    );

    if !side_by_side_with_shop {
        draw_newstyle_button(
            c,
            sprites,
            ox + 148.0,
            oy + 345.0,
            58.0,
            22.0,
            "分解",
            is_hovered(ox + 148.0, oy + 345.0, 58.0, 22.0),
            false,
        );
        draw_newstyle_button(
            c,
            sprites,
            ox + 212.0,
            oy + 345.0,
            58.0,
            22.0,
            "关闭",
            is_hovered(ox + 212.0, oy + 345.0, 58.0, 22.0),
            false,
        );
    }

    // Rich floating item tooltip card (clamped inside visible 4:3 viewport)
    if let Some((spec, dur)) = hovered_tooltip {
        let right_x = ox + GUI_WIN_W + 6.0;
        let max_right = (core_rs::constants::VIEW_LEFT + core_rs::constants::VIEW_WIDTH) as f32;
        let tip_x = if right_x + 200.0 <= max_right {
            right_x
        } else {
            (ox - 206.0).max(core_rs::constants::VIEW_LEFT as f32 + 4.0)
        };
        draw_item_tooltip_card(c, tip_x, oy + 36.0, spec, dur, player_level);
    }
}

pub fn draw_progress_panel(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    hover_pos: Option<(f32, f32)>,
) {
    draw_progress_panel_with_state(c, sprites, panel, progress, usize::MAX, false, hover_pos);
}

pub fn draw_progress_panel_with_state(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    confirm_repair_all: bool,
    hover_pos: Option<(f32, f32)>,
) {
    draw_progress_panel_full(
        c,
        sprites,
        panel,
        progress,
        bag_tab,
        0,
        confirm_repair_all,
        SystemMenuState::default(),
        hover_pos,
    );
}

fn clamp_live_stat(value: f64, max: u32) -> u32 {
    if !value.is_finite() {
        return max;
    }
    value.round().clamp(0.0, f64::from(max)) as u32
}

pub(crate) fn format_character_info_hp_mp(
    live_hp_mp: Option<(f64, f64)>,
    max_hp: u32,
    max_mp: u32,
) -> (String, String) {
    let (cur_hp, cur_mp) = match live_hp_mp {
        Some((hp, mp)) => (clamp_live_stat(hp, max_hp), clamp_live_stat(mp, max_mp)),
        None => (max_hp, max_mp),
    };
    (format!("{cur_hp}/{max_hp}"), format!("{cur_mp}/{max_mp}"))
}

fn draw_character_info_panel(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    progress: &ProgressProfile,
    hover_pos: Option<(f32, f32)>,
    offset: (f32, f32),
) {
    let cleared_cnt = progress.cleared.len();
    let fallback_lvl = (3 + cleared_cnt as u32 * 2).min(60);
    draw_character_info_panel_full(
        c,
        sprites,
        progress,
        0,
        fallback_lvl,
        "鬼剑士",
        None,
        hover_pos,
        false,
        offset,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_character_info_panel_full(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    progress: &ProgressProfile,
    active_tab: usize,
    player_level: u32,
    player_name: &str,
    live_hp_mp: Option<(f64, f64)>,
    hover_pos: Option<(f32, f32)>,
    side_by_side_with_bag: bool,
    offset: (f32, f32),
) {
    let tab = active_tab.min(3);
    let is_hovered = |x: f32, y: f32, w: f32, h: f32| -> bool {
        hover_pos.is_some_and(|(hx, hy)| point_in_rect(hx, hy, x, y, w, h))
    };
    let (ox, oy) = character_info_panel_origin(side_by_side_with_bag, offset);
    let ix = ox + 8.0;
    let iy = oy + 48.0;

    // Classic 70-era dark navy-slate outer window frame
    c.fill_round_rect(
        ox,
        oy,
        STATUS_WIN_W,
        STATUS_WIN_H,
        4.0,
        Rgba::new(17, 20, 27, 248),
    );
    c.stroke_round_rect(
        ox,
        oy,
        STATUS_WIN_W,
        STATUS_WIN_H,
        4.0,
        Rgba::new(112, 128, 152, 245),
        1.5,
    );
    c.stroke_rect(
        ox + 3.0,
        oy + 3.0,
        STATUS_WIN_W - 6.0,
        STATUS_WIN_H - 6.0,
        Rgba::new(54, 66, 86, 230),
        1.0,
    );

    // Title bar strip with top-left blue emblem, title text, and [X] close button
    c.fill_rect(
        ox + 4.0,
        oy + 4.0,
        STATUS_WIN_W - 8.0,
        19.0,
        Rgba::new(26, 36, 52, 248),
    );
    c.stroke_rect(
        ox + 4.0,
        oy + 4.0,
        STATUS_WIN_W - 8.0,
        19.0,
        Rgba::new(82, 102, 128, 220),
        1.0,
    );
    // Blue circular badge on left of title bar (matching 00006 screenshot)
    c.fill_round_rect(
        ox + 7.0,
        oy + 6.0,
        15.0,
        15.0,
        7.5,
        Rgba::new(42, 138, 178, 255),
    );
    c.stroke_round_rect(
        ox + 7.0,
        oy + 6.0,
        15.0,
        15.0,
        7.5,
        Rgba::new(165, 222, 246, 255),
        1.2,
    );
    c.fill_text(
        "个人信息(M)",
        ox + STATUS_WIN_W * 0.5,
        oy + 17.5,
        10.5,
        Rgba::new(240, 244, 252, 255),
        TextAlign::Center,
        Some(Rgba::new(0, 0, 0, 220)),
    );
    let (cx, cy, cw, ch) = character_info_close_rect(side_by_side_with_bag, offset);
    let close_hov = is_hovered(cx, cy, cw, ch);
    c.fill_round_rect(
        cx,
        cy,
        cw,
        ch,
        2.0,
        if close_hov {
            Rgba::new(112, 46, 46, 255)
        } else {
            Rgba::new(36, 46, 62, 255)
        },
    );
    c.stroke_round_rect(
        cx,
        cy,
        cw,
        ch,
        2.0,
        if close_hov {
            Rgba::new(245, 200, 140, 255)
        } else {
            Rgba::new(124, 142, 168, 245)
        },
        1.0,
    );
    c.fill_text(
        "X",
        cx + cw * 0.5,
        cy + 12.0,
        10.0,
        Rgba::new(236, 240, 248, 255),
        TextAlign::Center,
        None,
    );

    // 3 clickable single-player tabs: 角色 / 装扮/宠物 / 好感度
    for (tab_idx, label) in CHARACTER_INFO_TAB_LABELS.iter().enumerate() {
        let Some((tx, ty, tw, th)) =
            character_info_tab_rect(tab_idx, side_by_side_with_bag, offset)
        else {
            continue;
        };
        let active = tab_idx == tab;
        let hov = is_hovered(tx, ty, tw, th);
        c.fill_round_rect(
            tx,
            ty,
            tw,
            th,
            2.0,
            if active {
                Rgba::new(48, 56, 70, 255)
            } else if hov {
                Rgba::new(34, 40, 52, 250)
            } else {
                Rgba::new(22, 26, 34, 245)
            },
        );
        c.stroke_round_rect(
            tx,
            ty,
            tw,
            th,
            2.0,
            if active {
                Rgba::new(212, 192, 134, 255)
            } else {
                Rgba::new(82, 92, 110, 225)
            },
            if active { 1.3 } else { 1.0 },
        );
        c.fill_text(
            label,
            tx + tw * 0.5,
            ty + 14.0,
            9.5,
            if active {
                Rgba::new(252, 236, 178, 255)
            } else {
                Rgba::new(184, 194, 212, 240)
            },
            TextAlign::Center,
            None,
        );
    }

    // Native client `.NPK` interior (`profile_cn.img` f0 for tab 0, `profile.img` f5/f16/f19 for tabs 1..3)
    let interior_h = if tab == 0 { 337.0 } else { 297.0 };
    c.fill_rect(ix, iy, 266.0, 338.0, Rgba::new(15, 17, 22, 255));
    if let Some(sheet) = sprites.get("profileWindow") {
        c.draw_image(
            sheet,
            (tab as u32) * 266,
            0,
            266,
            interior_h as u32,
            ix,
            iy,
            266.0,
            interior_h,
            false,
            1.0,
            0.0,
        );
    }

    let eq_stats = progress_rs::effective_equipment_stats(progress);
    let display_name = if player_name.trim().is_empty() {
        "鬼剑士"
    } else {
        player_name
    };
    let lv = player_level.max(1);

    match tab {
        0 => {
            // --- Tab 0: 角色 ---
            // Live character sprite standing in center of temple arch
            if let Some(slayer) = sprites.slayer_sheet(eq_stats.weapon_kind.as_str(), false) {
                c.draw_image(
                    slayer,
                    36,
                    44,
                    108,
                    120,
                    ix + 98.0,
                    iy + 12.0,
                    72.0,
                    82.0,
                    false,
                    1.0,
                    0.0,
                );
            }

            // 10 interactive equipment slots (5 armor left, 5 accessory/title/weapon right)
            let mut hovered_tooltip: Option<(&progress_rs::ItemSpec, Option<(u32, u32)>)> = None;
            for (slot_idx, &slot_key) in progress_rs::EQUIP_SLOTS.iter().enumerate() {
                let Some((sx, sy, sw, sh)) =
                    character_info_equip_slot_rect(slot_idx, side_by_side_with_bag, offset)
                else {
                    continue;
                };
                let equipped_id = progress.equipment.get(slot_key).and_then(|v| v.as_deref());
                let dur = progress_rs::slot_durability(progress, slot_key);
                let broken = dur.is_some_and(|(cur, max)| max > 0 && cur == 0);
                let hov = is_hovered(sx, sy, sw, sh);

                c.fill_rect(sx, sy, sw, sh, Rgba::new(14, 16, 22, 225));
                if let Some(id) = equipped_id {
                    draw_item_icon(c, sprites, id, sx, sy, sw);
                    if broken {
                        c.fill_rect(sx, sy, sw, sh, Rgba::new(200, 26, 26, 110));
                    }
                    if hov {
                        if let Some(spec) = progress_rs::item_spec(id) {
                            hovered_tooltip = Some((spec, dur));
                        }
                    }
                } else {
                    let short_lbl = match slot_key {
                        "shoulder" => "肩",
                        "top" => "衣",
                        "bottom" => "裤",
                        "belt" => "腰",
                        "shoes" => "鞋",
                        "bracelet" => "镯",
                        "necklace" => "链",
                        "ring" => "戒",
                        "support" => "称",
                        "weapon" => "武",
                        _ => "",
                    };
                    c.fill_text(
                        short_lbl,
                        sx + sw * 0.5,
                        sy + 18.0,
                        9.0,
                        Rgba::new(108, 114, 126, 165),
                        TextAlign::Center,
                        None,
                    );
                }
                let border_col = if hov {
                    Rgba::new(255, 226, 130, 255)
                } else if broken {
                    Rgba::new(240, 74, 74, 240)
                } else if equipped_id.is_some() {
                    Rgba::new(164, 152, 118, 245)
                } else {
                    Rgba::new(76, 84, 98, 215)
                };
                c.stroke_rect(sx, sy, sw, sh, border_col, if hov { 1.5 } else { 1.0 });
            }

            // Character level, name & class banner along bottom of temple stage
            c.fill_rect(ix + 1.0, iy + 94.0, 264.0, 17.0, Rgba::new(10, 12, 16, 200));
            c.fill_text(
                &format!("Lv.{lv} {display_name}"),
                ix + 8.0,
                iy + 106.5,
                9.8,
                Rgba::new(244, 242, 232, 255),
                TextAlign::Left,
                Some(Rgba::new(0, 0, 0, 220)),
            );
            c.fill_text(
                "[鬼剑士]",
                ix + 258.0,
                iy + 106.5,
                9.8,
                Rgba::new(212, 224, 242, 255),
                TextAlign::Right,
                Some(Rgba::new(0, 0, 0, 220)),
            );

            // Middle 16-stat 2-column grid (8 rows x 2 cols, native 15x15 icons from profile_icon.img)
            type StatCell<'a> = (usize, &'a str, String);
            let stats = progress_rs::compute_character_stats(progress, lv);
            let (hp_text, mp_text) =
                format_character_info_hp_mp(live_hp_mp, stats.max_hp, stats.max_mp);
            let stat_rows: [(StatCell<'_>, StatCell<'_>); 8] = [
                ((0, "HP", hp_text), (1, "MP", mp_text)),
                (
                    (2, "力量", format!("{}", stats.strength)),
                    (3, "智力", format!("{}", stats.intelligence)),
                ),
                (
                    (4, "体力", format!("{}", stats.vitality)),
                    (5, "精神", format!("{}", stats.spirit)),
                ),
                (
                    (6, "物理攻击", format!("{}", stats.phys_atk)),
                    (7, "魔法攻击", format!("{}", stats.mag_atk)),
                ),
                (
                    (8, "物理防御", format!("{}", stats.phys_def)),
                    (9, "魔法防御", format!("{}", stats.mag_def)),
                ),
                (
                    (10, "物理暴击", format!("+{:.1}%", stats.phys_crit_pct)),
                    (11, "魔法暴击", format!("+{:.1}%", stats.mag_crit_pct)),
                ),
                (
                    (12, "攻击速度", format!("{:+.1}%", stats.atk_speed_pct)),
                    (13, "施放速度", format!("{:+.1}%", stats.cast_speed_pct)),
                ),
                (
                    (14, "移动速度", format!("{:+.1}%", stats.move_speed_pct)),
                    (15, "抗魔", format!("{}", stats.exorcism)),
                ),
            ];
            let profile_sheet = sprites.get("profileWindow");
            for (row_idx, ((l_ico, l_lbl, l_val), (r_ico, r_lbl, r_val))) in
                stat_rows.iter().enumerate()
            {
                let ry = iy + 119.0 + row_idx as f32 * 18.0;
                // Left column
                if let Some(sheet) = profile_sheet {
                    c.draw_image(
                        sheet,
                        (*l_ico as u32) * 15,
                        340,
                        15,
                        15,
                        ix + 6.0,
                        ry,
                        14.0,
                        14.0,
                        false,
                        1.0,
                        0.0,
                    );
                }
                c.fill_text(
                    l_lbl,
                    ix + 24.0,
                    ry + 11.0,
                    9.2,
                    Rgba::new(224, 224, 218, 255),
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    l_val,
                    ix + 126.0,
                    ry + 11.0,
                    9.4,
                    Rgba::new(244, 240, 220, 255),
                    TextAlign::Right,
                    None,
                );
                // Right column
                if let Some(sheet) = profile_sheet {
                    c.draw_image(
                        sheet,
                        (*r_ico as u32) * 15,
                        340,
                        15,
                        15,
                        ix + 134.0,
                        ry,
                        14.0,
                        14.0,
                        false,
                        1.0,
                        0.0,
                    );
                }
                c.fill_text(
                    r_lbl,
                    ix + 152.0,
                    ry + 11.0,
                    9.2,
                    Rgba::new(224, 224, 218, 255),
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    r_val,
                    ix + 258.0,
                    ry + 11.0,
                    9.4,
                    Rgba::new(244, 240, 220, 255),
                    TextAlign::Right,
                    None,
                );
            }

            // Bottom read-only section (副职业 / 决斗 / COF 指数 / 无法倾向)
            c.fill_text(
                "副职业",
                ix + 10.0,
                iy + 286.0,
                9.5,
                Rgba::new(212, 216, 224, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "无",
                ix + 256.0,
                iy + 286.0,
                9.5,
                Rgba::new(236, 236, 236, 255),
                TextAlign::Right,
                None,
            );
            c.fill_text(
                "决斗",
                ix + 10.0,
                iy + 305.0,
                9.5,
                Rgba::new(212, 216, 224, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "10级",
                ix + 64.0,
                iy + 305.0,
                9.5,
                Rgba::new(232, 220, 176, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "COF 指数",
                ix + 10.0,
                iy + 324.0,
                9.5,
                Rgba::new(212, 216, 224, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "0.00%",
                ix + 126.0,
                iy + 324.0,
                9.5,
                Rgba::new(236, 236, 236, 255),
                TextAlign::Right,
                None,
            );
            c.fill_text(
                "无法倾向",
                ix + 144.0,
                iy + 324.0,
                9.5,
                Rgba::new(212, 216, 224, 255),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "0",
                ix + 256.0,
                iy + 324.0,
                9.5,
                Rgba::new(236, 236, 236, 255),
                TextAlign::Right,
                None,
            );

            // Floating item tooltip card when hovering an equipped slot
            if let Some((spec, dur)) = hovered_tooltip {
                let right_x = ox + STATUS_WIN_W + 6.0;
                let max_right =
                    (core_rs::constants::VIEW_LEFT + core_rs::constants::VIEW_WIDTH) as f32;
                let tip_x = if !side_by_side_with_bag && right_x + 200.0 <= max_right {
                    right_x
                } else {
                    (ox - 206.0).max(core_rs::constants::VIEW_LEFT as f32 + 4.0)
                };
                draw_item_tooltip_card(c, tip_x, oy + 46.0, spec, dur, lv);
            }
        }
        1 => {
            // --- Tab 1: 装扮/宠物 (read-only authentic view) ---
            if let Some(slayer) = sprites.slayer_sheet(eq_stats.weapon_kind.as_str(), false) {
                c.draw_image(
                    slayer,
                    36,
                    44,
                    108,
                    120,
                    ix + 16.0,
                    iy + 24.0,
                    78.0,
                    90.0,
                    false,
                    1.0,
                    0.0,
                );
            }
            c.fill_text(
                "当前未装备装扮",
                ix + 133.0,
                iy + 150.0,
                9.5,
                Rgba::new(172, 182, 200, 235),
                TextAlign::Center,
                None,
            );
            c.fill_text(
                "宠物：无",
                ix + 76.0,
                iy + 194.0,
                9.5,
                Rgba::new(224, 224, 212, 245),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "宠物装备：红 / 蓝 / 绿",
                ix + 16.0,
                iy + 286.0,
                9.0,
                Rgba::new(166, 174, 190, 220),
                TextAlign::Left,
                None,
            );
            c.fill_text(
                "装扮与宠物系统暂为只读展示",
                ix + 133.0,
                iy + 322.0,
                9.0,
                Rgba::new(150, 158, 172, 220),
                TextAlign::Center,
                None,
            );
        }
        _ => {
            // --- Tab 2: 好感度 (read-only authentic view) ---
            c.fill_text(
                "NPC 好感度一览",
                ix + 14.0,
                iy + 22.0,
                10.0,
                Rgba::new(242, 226, 176, 255),
                TextAlign::Left,
                None,
            );
            let npcs = [
                ("赛丽亚", "普通"),
                ("林纳斯", "普通"),
                ("卡妮娜", "普通"),
                ("辛达", "普通"),
                ("夏洛克", "普通"),
                ("莎兰", "普通"),
                ("风振", "普通"),
            ];
            for (idx, (npc_name, rank)) in npcs.iter().enumerate() {
                let ry = iy + 113.0 + idx as f32 * 25.0;
                c.fill_text(
                    npc_name,
                    ix + 20.0,
                    ry,
                    9.5,
                    Rgba::new(224, 228, 236, 245),
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    rank,
                    ix + 184.0,
                    ry,
                    9.5,
                    Rgba::new(186, 212, 232, 240),
                    TextAlign::Center,
                    None,
                );
            }
            c.fill_text(
                "好感度系统暂为只读展示",
                ix + 133.0,
                iy + 322.0,
                9.0,
                Rgba::new(150, 158, 172, 220),
                TextAlign::Center,
                None,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_panel_full(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    mail_selected: usize,
    confirm_repair_all: bool,
    system_menu: SystemMenuState,
    hover_pos: Option<(f32, f32)>,
) {
    draw_progress_panel_with_offset(
        c,
        sprites,
        panel,
        progress,
        bag_tab,
        mail_selected,
        confirm_repair_all,
        system_menu,
        (0.0, 0.0),
        hover_pos,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_panel_with_offset(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    mail_selected: usize,
    confirm_repair_all: bool,
    system_menu: SystemMenuState,
    panel_offset: (f32, f32),
    hover_pos: Option<(f32, f32)>,
) {
    draw_progress_panel_with_level(
        c,
        sprites,
        panel,
        progress,
        bag_tab,
        mail_selected,
        confirm_repair_all,
        system_menu,
        panel_offset,
        hover_pos,
        1,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_panel_with_level(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    mail_selected: usize,
    confirm_repair_all: bool,
    system_menu: SystemMenuState,
    panel_offset: (f32, f32),
    hover_pos: Option<(f32, f32)>,
    player_level: u32,
) {
    draw_progress_panel_with_shop(
        c,
        sprites,
        panel,
        progress,
        bag_tab,
        mail_selected,
        confirm_repair_all,
        ShopView::default(),
        system_menu,
        panel_offset,
        hover_pos,
        player_level,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_panel_with_shop(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    mail_selected: usize,
    confirm_repair_all: bool,
    shop_view: ShopView<'_>,
    system_menu: SystemMenuState,
    panel_offset: (f32, f32),
    hover_pos: Option<(f32, f32)>,
    player_level: u32,
) {
    draw_progress_panel_with_quest_scroll(
        c,
        sprites,
        panel,
        progress,
        bag_tab,
        mail_selected,
        0,
        confirm_repair_all,
        shop_view,
        system_menu,
        panel_offset,
        hover_pos,
        player_level,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_progress_panel_with_quest_scroll(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    panel: ProgressPanelKind,
    progress: &ProgressProfile,
    bag_tab: usize,
    mail_selected: usize,
    quest_scroll: usize,
    confirm_repair_all: bool,
    shop_view: ShopView<'_>,
    system_menu: SystemMenuState,
    panel_offset: (f32, f32),
    hover_pos: Option<(f32, f32)>,
    player_level: u32,
) {
    if panel == ProgressPanelKind::None {
        return;
    }
    let is_hovered = |x: f32, y: f32, w: f32, h: f32| -> bool {
        hover_pos.is_some_and(|(hx, hy)| point_in_rect(hx, hy, x, y, w, h))
    };

    match panel {
        ProgressPanelKind::Bag => {
            draw_inventory_panel(
                c,
                sprites,
                progress,
                bag_tab,
                hover_pos,
                false,
                panel_offset,
                player_level,
            );
        }
        ProgressPanelKind::Equip => {
            draw_character_info_panel(c, sprites, progress, hover_pos, panel_offset);
        }
        ProgressPanelKind::Quest => {
            let (ox, oy) = quest_panel_origin_with_offset(panel_offset);
            // Opaque backing strictly inside the inner list & reward cavities (avoids leaking
            // dark rectangles outside the rounded/stepped outer corners of `questwindow.img`).
            c.fill_rect(
                ox + 16.0,
                oy + 28.0,
                GUI_WIN_W - 32.0,
                160.0,
                Rgba::new(22, 20, 17, 255),
            );
            c.fill_rect(
                ox + 16.0,
                oy + 234.0,
                GUI_WIN_W - 32.0,
                104.0,
                Rgba::new(22, 20, 17, 255),
            );
            draw_gui_window(c, sprites, GUI_QUEST_RECT, ox, oy);
            // Replace baked Korean labels on `questwindow.img` with clean Chinese headers:
            // - Top Korean bar sits at `y = 181..201` (between `y=178` & `y=202` borders)
            // - Lower Korean tab sits at `y = 221..237` (between `y=220` & `y=238` borders)
            c.fill_rect(
                ox + 20.0,
                oy + 181.0,
                251.0,
                20.0,
                Rgba::new(26, 24, 21, 255),
            );
            c.fill_text(
                "仅显示符合等级的任务",
                ox + 145.0,
                oy + 194.5,
                9.5,
                Rgba::new(210, 215, 224, 235),
                TextAlign::Center,
                None,
            );
            c.fill_rect(
                ox + 36.0,
                oy + 221.0,
                219.0,
                16.0,
                Rgba::new(40, 36, 30, 255),
            );
            c.fill_text(
                "我接取的任务",
                ox + 145.0,
                oy + 232.5,
                10.0,
                Rgba::new(235, 222, 185, 245),
                TextAlign::Center,
                None,
            );
            // Top title cavity spans `y = 16..31` (centered baseline at `oy + 27.0`)
            c.fill_text(
                "任务日志 (L)",
                ox + 145.0,
                oy + 27.0,
                11.0,
                Rgba::new(245, 218, 140, 255),
                TextAlign::Center,
                None,
            );

            let max_scroll = quest_max_scroll();
            let scroll = quest_scroll.min(max_scroll);
            let mut detail_idx = scroll;
            for (slot, (i, q)) in QUESTS
                .iter()
                .enumerate()
                .skip(scroll)
                .take(QUEST_VISIBLE_ROWS)
                .enumerate()
            {
                let rx = ox + 22.0;
                let ry = oy + 37.0 + slot as f32 * 27.0;
                let hov = is_hovered(rx, ry, 228.0, 25.0);
                if hov {
                    detail_idx = i;
                }
                let unlocked = progress_rs::is_quest_unlocked(progress, q.id);
                let qp = progress.quests.get(q.id);
                let prog = qp.map(|p| p.progress).unwrap_or(0);
                let (tag, tag_col) = if !unlocked {
                    ("[未解锁]", Rgba::new(130, 136, 148, 200))
                } else {
                    match qp.map(|p| (&p.state, p.done)) {
                        Some((progress_rs::QuestState::TurnedIn, _)) => {
                            ("[已完成]", Rgba::new(150, 160, 175, 220))
                        }
                        Some((progress_rs::QuestState::Active, true)) => {
                            ("[可交付]", Rgba::new(115, 235, 130, 255))
                        }
                        Some((progress_rs::QuestState::Active, false)) => {
                            ("[进行中]", Rgba::new(125, 200, 255, 255))
                        }
                        _ => ("[可接]", Rgba::new(255, 215, 110, 255)),
                    }
                };
                if hov {
                    c.fill_rect(rx, ry, 228.0, 25.0, Rgba::new(72, 62, 40, 160));
                    c.stroke_rect(rx, ry, 228.0, 25.0, Rgba::new(245, 210, 120, 230), 1.0);
                }
                c.fill_text(
                    &format!("[{}] {tag}", i + 1),
                    rx + 4.0,
                    ry + 10.5,
                    9.5,
                    tag_col,
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    q.title,
                    rx + 68.0,
                    ry + 10.5,
                    9.5,
                    if unlocked {
                        Rgba::new(238, 242, 250, 245)
                    } else {
                        Rgba::new(145, 150, 160, 210)
                    },
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    &format!("进度: {prog}/{}  (点击或按 {} 交互)", q.goal, i + 1),
                    rx + 4.0,
                    ry + 21.5,
                    8.5,
                    Rgba::new(185, 195, 210, 220),
                    TextAlign::Left,
                    None,
                );
            }

            // Right-side scrollbar inside the native track (`x = ox + 255..267`, `y = oy + 36..176`)
            if max_scroll > 0 {
                let sb_x = ox + 255.0;
                let sb_w = 12.0;
                let up_hov = is_hovered(ox + 252.0, oy + 36.0, 18.0, 16.0);
                let dn_hov = is_hovered(ox + 252.0, oy + 160.0, 18.0, 16.0);
                c.fill_rect(
                    sb_x,
                    oy + 38.0,
                    sb_w,
                    12.0,
                    if up_hov {
                        Rgba::new(92, 82, 58, 235)
                    } else {
                        Rgba::new(56, 50, 38, 225)
                    },
                );
                c.fill_text(
                    "▲",
                    sb_x + sb_w * 0.5,
                    oy + 47.0,
                    8.0,
                    if scroll > 0 {
                        Rgba::new(235, 218, 165, 240)
                    } else {
                        Rgba::new(110, 106, 98, 180)
                    },
                    TextAlign::Center,
                    None,
                );
                c.fill_rect(
                    sb_x,
                    oy + 162.0,
                    sb_w,
                    12.0,
                    if dn_hov {
                        Rgba::new(92, 82, 58, 235)
                    } else {
                        Rgba::new(56, 50, 38, 225)
                    },
                );
                c.fill_text(
                    "▼",
                    sb_x + sb_w * 0.5,
                    oy + 171.0,
                    8.0,
                    if scroll < max_scroll {
                        Rgba::new(235, 218, 165, 240)
                    } else {
                        Rgba::new(110, 106, 98, 180)
                    },
                    TextAlign::Center,
                    None,
                );
                let track_y = oy + 52.0;
                let track_h = 108.0;
                let thumb_h = (track_h * QUEST_VISIBLE_ROWS as f32 / QUESTS.len() as f32)
                    .clamp(24.0, track_h);
                let thumb_y = track_y + (track_h - thumb_h) * (scroll as f32 / max_scroll as f32);
                c.fill_rect(
                    sb_x + 1.0,
                    thumb_y,
                    sb_w - 2.0,
                    thumb_h,
                    Rgba::new(138, 122, 88, 230),
                );
                c.stroke_rect(
                    sb_x + 1.0,
                    thumb_y,
                    sb_w - 2.0,
                    thumb_h,
                    Rgba::new(210, 190, 138, 220),
                    1.0,
                );
            }

            // Bottom detail / reward area (interior spans `y = 244..332`, safely below `y=242` border)
            if let Some(q) = QUESTS.get(detail_idx) {
                c.fill_text(
                    &format!("任务奖励 · {}", q.title),
                    ox + 26.0,
                    oy + 258.0,
                    11.0,
                    Rgba::new(245, 216, 130, 255),
                    TextAlign::Left,
                    None,
                );
                if let Some(gui) = sprites.get("gui") {
                    c.draw_image(
                        gui,
                        GUI_GOLD_RECT[0],
                        GUI_GOLD_RECT[1],
                        GUI_GOLD_RECT[2],
                        GUI_GOLD_RECT[3],
                        ox + 28.0,
                        oy + 272.0,
                        17.0,
                        21.0,
                        false,
                        1.0,
                        0.0,
                    );
                }
                c.fill_text(
                    &format!("{} 金币", q.reward.gold),
                    ox + 50.0,
                    oy + 287.0,
                    11.0,
                    Rgba::new(255, 220, 110, 255),
                    TextAlign::Left,
                    None,
                );
                if let Some(item_id) = q.reward.item {
                    draw_item_icon(c, sprites, item_id, ox + 132.0, oy + 268.0, 28.0);
                    let iname = progress_rs::item_spec(item_id)
                        .map(|s| s.name)
                        .unwrap_or(item_id);
                    c.fill_text(
                        iname,
                        ox + 166.0,
                        oy + 287.0,
                        11.0,
                        Rgba::new(235, 240, 250, 245),
                        TextAlign::Left,
                        None,
                    );
                }
            }

            draw_gui_button(
                c,
                ox + 210.0,
                oy + 342.0,
                56.0,
                22.0,
                "关闭",
                is_hovered(ox + 210.0, oy + 342.0, 56.0, 22.0),
            );
        }
        ProgressPanelKind::Shop => {
            let (ox, oy) = shop_panel_origin();
            let shop_title = match shop_view.kind {
                ShopKind::Delilah => "修理商德利拉",
                ShopKind::Town => "商店",
            };
            let close_hovered = shop_view.sell_confirm.is_none()
                && shop_button_rect(PanelAction::Close)
                    .is_some_and(|r| is_hovered(r.x, r.y, r.w, r.h));
            // Left pane: authentic 70-era dark-blue `windowcommon.img` frame + scroll medallion + gold `X`
            // No fabricated top preview card — 7x7 grid starts immediately below title bar (`00006`).
            draw_newstyle_window(
                c,
                sprites,
                ox,
                oy,
                GUI_WIN_W,
                GUI_SHOP_H,
                shop_title,
                SHOP_UI_MEDALLION_SHOP,
                close_hovered,
            );

            // Dark-blue recessed 7x7 shop/buyback grid + native scrollbar track with up/down arrows
            draw_recessed_item_grid(
                c,
                ox + SHOP_GRID_X,
                oy + SHOP_GRID_Y,
                SHOP_GRID_COLS,
                SHOP_GRID_ROWS,
                6.0,
                5.0,
                19.0,
                6.0,
            );
            let sb_x = ox + SHOP_GRID_X + SHOP_GRID_COLS as f32 * GRID_PITCH + 2.0;
            let sb_y = oy + SHOP_GRID_Y;
            let sb_h = SHOP_GRID_ROWS as f32 * GRID_PITCH - 2.0;
            c.fill_rect(sb_x, sb_y, 9.0, sb_h, Rgba::new(11, 18, 30, 255));
            c.stroke_rect(sb_x, sb_y, 9.0, sb_h, Rgba::new(52, 82, 118, 210), 1.0);
            draw_shop_ui_slice(c, sprites, SHOP_UI_SCROLL_UP, sb_x, sb_y, 9.0, 13.0);
            draw_shop_ui_slice(
                c,
                sprites,
                SHOP_UI_SCROLL_DOWN,
                sb_x,
                sb_y + sb_h - 13.0,
                9.0,
                13.0,
            );

            let items = shop_items();
            let mut hovered_tooltip: Option<(String, String, String)> = None;

            if shop_view.kind == ShopKind::Delilah {
                // Slot (0, 0): Delilah's 1 emergency consumable matching `00005` / `00006`
                if let Some(it) = progress_rs::item_spec(DELILAH_STOCK_ITEM_ID) {
                    let gx = ox + SHOP_GRID_X;
                    let gy = oy + SHOP_GRID_Y;
                    draw_item_icon(c, sprites, it.id, gx, gy + 1.0, 28.0);
                    if shop_view.sell_confirm.is_none()
                        && is_hovered(gx, gy, GRID_CELL_W, GRID_CELL_H)
                    {
                        c.stroke_rect(
                            gx,
                            gy,
                            GRID_CELL_W,
                            GRID_CELL_H,
                            Rgba::new(255, 226, 130, 255),
                            1.5,
                        );
                        hovered_tooltip = Some((
                            it.name.to_string(),
                            format!("购买价格: {}G", it.price),
                            it.note.to_string(),
                        ));
                    }
                }
            } else {
                // Town shop stock occupies rows 0..SHOP_TOWN_BUYBACK_ROW_START
                let max_stock = SHOP_GRID_COLS * SHOP_TOWN_BUYBACK_ROW_START;
                for (idx, it) in items.iter().take(max_stock).enumerate() {
                    let col = idx % SHOP_GRID_COLS;
                    let row = idx / SHOP_GRID_COLS;
                    let gx = ox + SHOP_GRID_X + col as f32 * GRID_PITCH;
                    let gy = oy + SHOP_GRID_Y + row as f32 * GRID_PITCH;
                    draw_item_icon(c, sprites, it.id, gx, gy + 1.0, 28.0);
                    if idx < 9 {
                        c.fill_text(
                            &format!("{}", idx + 1),
                            gx + 2.0,
                            gy + 10.0,
                            9.0,
                            Rgba::new(255, 224, 130, 230),
                            TextAlign::Left,
                            None,
                        );
                    }
                    if shop_view.sell_confirm.is_none()
                        && is_hovered(gx, gy, GRID_CELL_W, GRID_CELL_H)
                    {
                        c.stroke_rect(
                            gx,
                            gy,
                            GRID_CELL_W,
                            GRID_CELL_H,
                            Rgba::new(255, 226, 130, 255),
                            1.5,
                        );
                        hovered_tooltip = Some((
                            it.name.to_string(),
                            format!("购买价格: {}G", it.price),
                            it.note.to_string(),
                        ));
                    }
                }
            }

            // Session buyback entries (Delilah: from slot 1; Town: from row 4)
            if shop_view.kind == ShopKind::Town && !shop_view.buyback.is_empty() {
                let sep_y =
                    oy + SHOP_GRID_Y + SHOP_TOWN_BUYBACK_ROW_START as f32 * GRID_PITCH - 2.0;
                c.fill_rect(
                    ox + SHOP_GRID_X,
                    sep_y,
                    SHOP_GRID_COLS as f32 * GRID_PITCH - 2.0,
                    1.0,
                    Rgba::new(112, 188, 224, 180),
                );
            }
            for (b_idx, entry) in shop_view.buyback.iter().enumerate() {
                let Some(r) = shop_buyback_slot_rect(shop_view.kind, b_idx) else {
                    break;
                };
                c.fill_rect(r.x, r.y, r.w, r.h, Rgba::new(28, 44, 58, 190));
                draw_item_icon(c, sprites, &entry.item_id, r.x, r.y + 1.0, 28.0);
                if entry.count > 1 {
                    c.fill_text(
                        &format!("{}", entry.count),
                        r.x + r.w - 2.0,
                        r.y + r.h - 2.0,
                        9.0,
                        Rgba::new(255, 244, 196, 255),
                        TextAlign::Right,
                        Some(Rgba::new(0, 0, 0, 220)),
                    );
                }
                let hovered = shop_view.sell_confirm.is_none() && is_hovered(r.x, r.y, r.w, r.h);
                if hovered {
                    let spec = progress_rs::item_spec(&entry.item_id);
                    let name = spec.map(|s| s.name).unwrap_or(entry.item_id.as_str());
                    hovered_tooltip = Some((
                        format!("{name} x{} (回购)", entry.count),
                        format!("回购价格: {}G", entry.total_gold),
                        spec.map(|s| s.note.to_string()).unwrap_or_default(),
                    ));
                }
                c.stroke_rect(
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    if hovered {
                        Rgba::new(255, 232, 130, 255)
                    } else {
                        Rgba::new(110, 196, 236, 210)
                    },
                    if hovered { 1.6 } else { 1.0 },
                );
            }

            // 4 classic bottom buttons (`出售` / `购买` / `修理` / `全部修理`) using native blue `windowcommon.img` buttons
            if let Some(r) = shop_button_rect(PanelAction::ToggleShopSellMode) {
                draw_newstyle_button(
                    c,
                    sprites,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    if shop_view.mode == ShopMode::Sell {
                        "出售中"
                    } else {
                        "出售"
                    },
                    shop_view.sell_confirm.is_none() && is_hovered(r.x, r.y, r.w, r.h),
                    shop_view.mode == ShopMode::Sell,
                );
            }
            if let Some(r) = shop_button_rect(PanelAction::ShopBuy) {
                draw_newstyle_button(
                    c,
                    sprites,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    "购买",
                    shop_view.sell_confirm.is_none() && is_hovered(r.x, r.y, r.w, r.h),
                    false,
                );
            }
            if let Some(r) = shop_button_rect(PanelAction::ToggleShopRepairMode) {
                draw_newstyle_button(
                    c,
                    sprites,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    if shop_view.mode == ShopMode::RepairSingle {
                        "修理中"
                    } else {
                        "修理"
                    },
                    shop_view.sell_confirm.is_none() && is_hovered(r.x, r.y, r.w, r.h),
                    shop_view.mode == ShopMode::RepairSingle,
                );
            }
            if let Some(r) = shop_button_rect(PanelAction::RepairAll) {
                draw_newstyle_button(
                    c,
                    sprites,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    if confirm_repair_all {
                        "确认修?"
                    } else {
                        "全部修理"
                    },
                    shop_view.sell_confirm.is_none() && is_hovered(r.x, r.y, r.w, r.h),
                    confirm_repair_all,
                );
            }

            // Right pane: full side-by-side opaque inventory window for sell / single-repair / drag-sell
            draw_inventory_panel(
                c,
                sprites,
                progress,
                bag_tab,
                if shop_view.sell_confirm.is_some() {
                    None
                } else {
                    hover_pos
                },
                true,
                (0.0, 0.0),
                player_level,
            );

            // Floating dark hover tooltip for hovered shop stock / buyback item (replaces removed top preview box)
            if let (Some((title, price_line, note)), Some((hx, hy))) = (hovered_tooltip, hover_pos)
            {
                let tw = 196.0f32;
                let th = if note.is_empty() { 42.0 } else { 58.0 };
                let tx = (hx + 14.0).min(ARENA_WIDTH as f32 - tw - 8.0);
                let ty = (hy + 12.0).min(ARENA_HEIGHT as f32 - th - 8.0);
                c.fill_rect(tx, ty, tw, th, Rgba::new(8, 12, 20, 236));
                c.stroke_rect(tx, ty, tw, th, Rgba::new(112, 166, 220, 230), 1.0);
                c.fill_text(
                    &title,
                    tx + 8.0,
                    ty + 15.0,
                    10.5,
                    Rgba::new(255, 226, 130, 255),
                    TextAlign::Left,
                    None,
                );
                c.fill_text(
                    &price_line,
                    tx + 8.0,
                    ty + 31.0,
                    9.5,
                    Rgba::new(240, 210, 120, 255),
                    TextAlign::Left,
                    None,
                );
                if !note.is_empty() {
                    c.fill_text(
                        &note,
                        tx + 8.0,
                        ty + 47.0,
                        8.8,
                        Rgba::new(205, 215, 230, 255),
                        TextAlign::Left,
                        None,
                    );
                }
            }

            // Native `公告` sell confirmation modal (`00006` @ 363s)
            if let Some(sc) = shop_view.sell_confirm {
                const MODAL_W: f32 = 276.0;
                const MODAL_H: f32 = 114.0;
                let (mx, my) = panel_origin(MODAL_W, MODAL_H);
                c.fill_rect(
                    0.0,
                    0.0,
                    ARENA_WIDTH as f32,
                    ARENA_HEIGHT as f32,
                    Rgba::new(0, 0, 0, 110),
                );
                let mclose_hov = sell_confirm_button_rect(PanelAction::Close)
                    .is_some_and(|r| is_hovered(r.x, r.y, r.w, r.h));
                draw_newstyle_window(
                    c,
                    sprites,
                    mx,
                    my,
                    MODAL_W,
                    MODAL_H,
                    "公告",
                    SHOP_UI_MEDALLION_SHOP,
                    mclose_hov,
                );
                let line1 = if sc.qty > 1 {
                    format!("出售[{} x{}]", sc.item_name, sc.qty)
                } else {
                    format!("出售[{}]", sc.item_name)
                };
                let line2 = format!("总出售价为 {} 金币，确定要出售吗？", sc.total_gold);
                c.fill_text(
                    &line1,
                    mx + MODAL_W * 0.5,
                    my + 49.0,
                    10.5,
                    Rgba::new(255, 226, 130, 255),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 220)),
                );
                c.fill_text(
                    &line2,
                    mx + MODAL_W * 0.5,
                    my + 67.0,
                    9.8,
                    Rgba::new(228, 236, 246, 255),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 220)),
                );
                if let Some(r) = sell_confirm_button_rect(PanelAction::ConfirmSell) {
                    draw_newstyle_button(
                        c,
                        sprites,
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        "确认",
                        is_hovered(r.x, r.y, r.w, r.h),
                        false,
                    );
                }
                if let Some(r) = sell_confirm_button_rect(PanelAction::CancelSell) {
                    draw_newstyle_button(
                        c,
                        sprites,
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        "取消",
                        is_hovered(r.x, r.y, r.w, r.h),
                        false,
                    );
                }
            }

            // Native 60/70 gloved pointer / sell / repair cursor from `cursor.img`
            if let Some((hx, hy)) = hover_pos {
                draw_shop_cursor(c, sprites, shop_view.mode, hx, hy);
            }
        }
        ProgressPanelKind::DanjiMenu => {
            let (ox, oy) = panel_origin(DANJI_MENU_W, DANJI_MENU_H);
            // Outer dark frame & classic DNF gold-bronze double border
            c.fill_round_rect(
                ox,
                oy,
                DANJI_MENU_W,
                DANJI_MENU_H,
                6.0,
                Rgba::new(16, 19, 28, 245),
            );
            c.stroke_round_rect(
                ox,
                oy,
                DANJI_MENU_W,
                DANJI_MENU_H,
                6.0,
                Rgba::new(210, 176, 100, 240),
                1.8,
            );
            c.stroke_round_rect(
                ox + 3.0,
                oy + 3.0,
                DANJI_MENU_W - 6.0,
                DANJI_MENU_H - 6.0,
                4.0,
                Rgba::new(92, 76, 46, 200),
                1.0,
            );
            // Header strip with NPC title
            c.fill_round_rect(
                ox + 8.0,
                oy + 7.0,
                DANJI_MENU_W - 16.0,
                22.0,
                3.0,
                Rgba::new(36, 29, 19, 242),
            );
            c.fill_text(
                "火罐",
                ox + DANJI_MENU_W * 0.5,
                oy + 22.0,
                12.0,
                Rgba::new(255, 224, 138, 255),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 230)),
            );
            // Authentic greeting box
            c.fill_round_rect(
                ox + 12.0,
                oy + 35.0,
                DANJI_MENU_W - 24.0,
                34.0,
                3.0,
                Rgba::new(10, 13, 20, 235),
            );
            c.stroke_round_rect(
                ox + 12.0,
                oy + 35.0,
                DANJI_MENU_W - 24.0,
                34.0,
                3.0,
                Rgba::new(112, 96, 66, 185),
                1.0,
            );
            c.fill_text(
                DANJI_GREETING,
                ox + DANJI_MENU_W * 0.5,
                oy + 56.0,
                10.5,
                Rgba::new(238, 228, 200, 255),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 220)),
            );
            // 4 stacked menu buttons: 对话 / 商店 / 任务 / 关闭
            for (idx, &(label, _)) in DANJI_MENU_BUTTONS.iter().enumerate() {
                let bx = ox + DANJI_MENU_BTN_X;
                let by = oy + DANJI_MENU_BTN_Y0 + idx as f32 * DANJI_MENU_BTN_PITCH;
                let hovered = is_hovered(bx, by, DANJI_MENU_BTN_W, DANJI_MENU_BTN_H);
                draw_gui_button(
                    c,
                    bx,
                    by,
                    DANJI_MENU_BTN_W,
                    DANJI_MENU_BTN_H,
                    label,
                    hovered,
                );
            }
        }
        ProgressPanelKind::NpcDialogue(npc_id) => {
            let (ox, oy) = panel_origin(NPC_DIALOGUE_W, NPC_DIALOGUE_H);
            let flavor = core_rs::town::town_npc_flavor(npc_id);
            let name = flavor.map_or(npc_id, |f| f.name);
            let title = flavor.map_or("赫顿玛尔居民", |f| f.title);
            let greeting = flavor.map_or("你好，冒险家！", |f| f.greeting);

            let close_hov = is_hovered(ox + NPC_DIALOGUE_W - 24.0, oy + 5.0, 18.0, 18.0);
            draw_newstyle_window(
                c,
                sprites,
                ox,
                oy,
                NPC_DIALOGUE_W,
                NPC_DIALOGUE_H,
                &format!("{name}  ·  {title}"),
                SHOP_UI_MEDALLION_SHOP,
                close_hov,
            );
            // Dark-blue recessed dialogue text well
            c.fill_rect(
                ox + 14.0,
                oy + 38.0,
                NPC_DIALOGUE_W - 28.0,
                78.0,
                Rgba::new(9, 15, 25, 240),
            );
            c.stroke_rect(
                ox + 14.0,
                oy + 38.0,
                NPC_DIALOGUE_W - 28.0,
                78.0,
                Rgba::new(58, 92, 134, 220),
                1.0,
            );
            // Wrap CJK greeting cleanly into up to 3 lines of ~21 chars
            let chars: Vec<char> = greeting.chars().collect();
            for (line_idx, chunk) in chars.chunks(21).take(3).enumerate() {
                let line: String = chunk.iter().collect();
                c.fill_text(
                    &line,
                    ox + 24.0,
                    oy + 60.0 + line_idx as f32 * 20.0,
                    11.0,
                    Rgba::new(238, 228, 200, 255),
                    TextAlign::Left,
                    Some(Rgba::new(0, 0, 0, 220)),
                );
            }
            let bx = ox + NPC_DIALOGUE_CLOSE_X;
            let by = oy + NPC_DIALOGUE_CLOSE_Y;
            let hovered = is_hovered(bx, by, NPC_DIALOGUE_CLOSE_W, NPC_DIALOGUE_CLOSE_H);
            draw_newstyle_button(
                c,
                sprites,
                bx,
                by,
                NPC_DIALOGUE_CLOSE_W,
                NPC_DIALOGUE_CLOSE_H,
                "关闭",
                hovered,
                false,
            );
        }
        ProgressPanelKind::SystemMenu => {
            let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
            // Solid opaque backing behind `assets/gui.png` frame
            c.fill_rect(
                ox + 2.0,
                oy + 2.0,
                GUI_WIN_W - 4.0,
                GUI_QUEST_H - 4.0,
                Rgba::new(22, 20, 17, 255),
            );
            draw_gui_window(c, sprites, GUI_QUEST_RECT, ox, oy);
            // Clean inner content well preserving the 60/70 bronze-gold outer frame & header bar
            c.fill_round_rect(
                ox + 14.0,
                oy + 26.0,
                GUI_WIN_W - 28.0,
                GUI_QUEST_H - 40.0,
                3.0,
                Rgba::new(18, 17, 15, 252),
            );
            c.stroke_round_rect(
                ox + 14.0,
                oy + 26.0,
                GUI_WIN_W - 28.0,
                GUI_QUEST_H - 40.0,
                3.0,
                Rgba::new(104, 86, 52, 210),
                1.0,
            );
            c.fill_text(
                "系统菜单",
                ox + GUI_WIN_W * 0.5,
                oy + 20.0,
                11.5,
                Rgba::new(248, 222, 144, 255),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 225)),
            );

            // Section 1: Audio toggles
            c.fill_text(
                "音频设置",
                ox + SYS_MENU_BTN_X,
                oy + 45.0,
                10.0,
                Rgba::new(226, 204, 148, 240),
                TextAlign::Left,
                None,
            );
            let draw_toggle_button =
                |c: &mut Canvas<'_>, rect: MapRect, label: &str, enabled: bool, hovered: bool| {
                    let bg = match (enabled, hovered) {
                        (true, true) => Rgba::new(42, 74, 52, 245),
                        (true, false) => Rgba::new(30, 56, 40, 240),
                        (false, true) => Rgba::new(72, 38, 38, 245),
                        (false, false) => Rgba::new(48, 30, 32, 240),
                    };
                    let border = match (enabled, hovered) {
                        (true, true) => Rgba::new(165, 245, 165, 255),
                        (true, false) => Rgba::new(112, 198, 128, 235),
                        (false, true) => Rgba::new(235, 148, 132, 255),
                        (false, false) => Rgba::new(168, 108, 102, 225),
                    };
                    let dot = if enabled {
                        Rgba::new(124, 244, 138, 255)
                    } else {
                        Rgba::new(214, 104, 96, 255)
                    };
                    let text_col = if enabled {
                        Rgba::new(238, 252, 236, 255)
                    } else {
                        Rgba::new(232, 206, 202, 245)
                    };
                    c.fill_round_rect(rect.x, rect.y, rect.w, rect.h, 3.0, bg);
                    c.stroke_round_rect(rect.x, rect.y, rect.w, rect.h, 3.0, border, 1.3);
                    c.fill_round_rect(rect.x + 12.0, rect.y + 9.0, 10.0, 10.0, 5.0, dot);
                    c.fill_text(
                        label,
                        rect.x + rect.w * 0.5 + 4.0,
                        rect.y + 18.5,
                        11.0,
                        text_col,
                        TextAlign::Center,
                        Some(Rgba::new(0, 0, 0, 220)),
                    );
                };

            if let Some(bgm_rect) = system_menu_button_rect(PanelAction::ToggleBgm) {
                let label = if system_menu.bgm_enabled {
                    "背景音乐: 开启"
                } else {
                    "背景音乐: 关闭"
                };
                draw_toggle_button(
                    c,
                    bgm_rect,
                    label,
                    system_menu.bgm_enabled,
                    is_hovered(bgm_rect.x, bgm_rect.y, bgm_rect.w, bgm_rect.h),
                );
            }
            if let Some(sfx_rect) = system_menu_button_rect(PanelAction::ToggleSfx) {
                let label = if system_menu.sfx_enabled {
                    "游戏音效: 开启"
                } else {
                    "游戏音效: 关闭"
                };
                draw_toggle_button(
                    c,
                    sfx_rect,
                    label,
                    system_menu.sfx_enabled,
                    is_hovered(sfx_rect.x, sfx_rect.y, sfx_rect.w, sfx_rect.h),
                );
            }

            // Section 2: Core keybind quick reference
            c.fill_text(
                "操作键位说明",
                ox + SYS_MENU_BTN_X,
                oy + 136.0,
                10.0,
                Rgba::new(226, 204, 148, 240),
                TextAlign::Left,
                None,
            );
            c.fill_round_rect(
                ox + SYS_MENU_BTN_X,
                oy + 144.0,
                SYS_MENU_BTN_W,
                114.0,
                3.0,
                Rgba::new(11, 13, 19, 242),
            );
            c.stroke_round_rect(
                ox + SYS_MENU_BTN_X,
                oy + 144.0,
                SYS_MENU_BTN_W,
                114.0,
                3.0,
                Rgba::new(98, 84, 56, 205),
                1.0,
            );
            for (idx, line) in SYS_MENU_KEYBIND_LINES.iter().enumerate() {
                c.fill_text(
                    line,
                    ox + GUI_WIN_W * 0.5,
                    oy + 165.0 + idx as f32 * 20.0,
                    9.5,
                    Rgba::new(224, 230, 240, 245),
                    TextAlign::Center,
                    None,
                );
            }

            // Section 3: Return to title & Close buttons
            if let Some(title_rect) = system_menu_button_rect(PanelAction::ReturnToTitle) {
                draw_gui_button(
                    c,
                    title_rect.x,
                    title_rect.y,
                    title_rect.w,
                    title_rect.h,
                    "返回标题画面",
                    is_hovered(title_rect.x, title_rect.y, title_rect.w, title_rect.h),
                );
            }
            if let Some(close_rect) = system_menu_button_rect(PanelAction::Close) {
                draw_gui_button(
                    c,
                    close_rect.x,
                    close_rect.y,
                    close_rect.w,
                    close_rect.h,
                    "关闭",
                    is_hovered(close_rect.x, close_rect.y, close_rect.w, close_rect.h),
                );
            }
        }
        ProgressPanelKind::Mail => {
            let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
            // Solid opaque backing behind `questwindow.img` so scrollbar & footer cutouts never leak background
            c.fill_rect(
                ox + 2.0,
                oy + 2.0,
                GUI_WIN_W - 4.0,
                GUI_QUEST_H - 4.0,
                Rgba::new(22, 20, 17, 255),
            );
            draw_gui_window(c, sprites, GUI_QUEST_RECT, ox, oy);
            // Clean opaque interior plate covering baked Korean labels while keeping authentic 60/70 outer frame
            c.fill_rect(
                ox + 16.0,
                oy + 28.0,
                258.0,
                310.0,
                Rgba::new(22, 20, 18, 252),
            );
            c.stroke_rect(
                ox + 16.0,
                oy + 28.0,
                258.0,
                310.0,
                Rgba::new(112, 94, 58, 210),
                1.0,
            );
            c.fill_text(
                "邮件箱",
                ox + 145.0,
                oy + 20.0,
                11.0,
                Rgba::new(245, 218, 140, 255),
                TextAlign::Center,
                None,
            );

            if progress.mails.is_empty() {
                c.fill_text(
                    "暂无邮件",
                    ox + 145.0,
                    oy + 175.0,
                    12.5,
                    Rgba::new(186, 194, 206, 225),
                    TextAlign::Center,
                    None,
                );
            } else {
                let sel_idx = if mail_selected < progress.mails.len() {
                    mail_selected
                } else {
                    0
                };
                for (i, mail) in progress.mails.iter().take(MAIL_VISIBLE_ROWS).enumerate() {
                    let Some(row_rect) = mail_panel_row_rect(i) else {
                        continue;
                    };
                    let (rx, ry, rw, rh) = (row_rect.x, row_rect.y, row_rect.w, row_rect.h);
                    let selected = i == sel_idx;
                    let hov = is_hovered(rx, ry, rw, rh);
                    if selected {
                        c.fill_rect(rx, ry, rw, rh, Rgba::new(78, 64, 38, 210));
                        c.stroke_rect(rx, ry, rw, rh, Rgba::new(245, 210, 120, 240), 1.0);
                    } else if hov {
                        c.fill_rect(rx, ry, rw, rh, Rgba::new(56, 48, 34, 175));
                        c.stroke_rect(rx, ry, rw, rh, Rgba::new(188, 162, 102, 200), 1.0);
                    } else {
                        c.fill_rect(rx, ry, rw, rh, Rgba::new(32, 29, 25, 220));
                        c.stroke_rect(rx, ry, rw, rh, Rgba::new(76, 68, 52, 180), 1.0);
                    }
                    let (tag, tag_col) = if !mail.read {
                        ("[未读]", Rgba::new(255, 218, 110, 255))
                    } else if mail.has_unclaimed_attachment() {
                        ("[有附件]", Rgba::new(115, 235, 130, 255))
                    } else {
                        ("[已读]", Rgba::new(158, 166, 180, 220))
                    };
                    c.fill_text(
                        tag,
                        rx + 6.0,
                        ry + 13.0,
                        9.5,
                        tag_col,
                        TextAlign::Left,
                        None,
                    );
                    c.fill_text(
                        &mail.subject,
                        rx + 56.0,
                        ry + 13.0,
                        10.0,
                        Rgba::new(240, 244, 250, 250),
                        TextAlign::Left,
                        None,
                    );
                    c.fill_text(
                        &format!("发件人: {}", mail.sender),
                        rx + 6.0,
                        ry + 25.0,
                        9.0,
                        Rgba::new(185, 195, 210, 225),
                        TextAlign::Left,
                        None,
                    );
                }

                // Divider between list and detail view
                c.draw_line(
                    ox + 22.0,
                    oy + 166.0,
                    ox + 268.0,
                    oy + 166.0,
                    Rgba::new(120, 102, 66, 200),
                    1.0,
                );

                if let Some(mail) = progress.mails.get(sel_idx) {
                    c.fill_text(
                        &mail.subject,
                        ox + 24.0,
                        oy + 182.0,
                        11.0,
                        Rgba::new(245, 218, 132, 255),
                        TextAlign::Left,
                        None,
                    );
                    c.fill_text(
                        &format!("发件人: {}", mail.sender),
                        ox + 24.0,
                        oy + 196.0,
                        9.5,
                        Rgba::new(168, 200, 232, 240),
                        TextAlign::Left,
                        None,
                    );

                    // Wrap body text cleanly into lines of at most 20 chars
                    let mut line_y = oy + 214.0;
                    let chars: Vec<char> = mail.body.chars().collect();
                    for chunk in chars.chunks(20).take(3) {
                        let line: String = chunk.iter().collect();
                        c.fill_text(
                            &line,
                            ox + 24.0,
                            line_y,
                            10.0,
                            Rgba::new(228, 232, 240, 245),
                            TextAlign::Left,
                            None,
                        );
                        line_y += 15.0;
                    }

                    // Attachment box
                    c.fill_rect(
                        ox + 22.0,
                        oy + 266.0,
                        246.0,
                        66.0,
                        Rgba::new(16, 18, 24, 235),
                    );
                    c.stroke_rect(
                        ox + 22.0,
                        oy + 266.0,
                        246.0,
                        66.0,
                        Rgba::new(98, 84, 54, 200),
                        1.0,
                    );
                    let attach_header = if mail.has_unclaimed_attachment() {
                        "附件（点击下方领取）"
                    } else if mail.claimed {
                        "附件（已领取）"
                    } else {
                        "附件（无）"
                    };
                    c.fill_text(
                        attach_header,
                        ox + 28.0,
                        oy + 280.0,
                        9.5,
                        Rgba::new(238, 214, 145, 245),
                        TextAlign::Left,
                        None,
                    );
                    let mut ax_cur = ox + 28.0;
                    if mail.gold > 0 {
                        if let Some(gui) = sprites.get("gui") {
                            c.draw_image(
                                gui,
                                GUI_GOLD_RECT[0],
                                GUI_GOLD_RECT[1],
                                GUI_GOLD_RECT[2],
                                GUI_GOLD_RECT[3],
                                ax_cur,
                                oy + 292.0,
                                16.0,
                                19.0,
                                false,
                                1.0,
                                0.0,
                            );
                        }
                        c.fill_text(
                            &format!("{} 金币", mail.gold),
                            ax_cur + 20.0,
                            oy + 306.0,
                            10.0,
                            if mail.claimed {
                                Rgba::new(150, 155, 165, 200)
                            } else {
                                Rgba::new(255, 222, 112, 255)
                            },
                            TextAlign::Left,
                            None,
                        );
                        ax_cur += 78.0;
                    }
                    for (item_id, cnt) in mail.items.iter().take(2) {
                        draw_item_icon(c, sprites, item_id, ax_cur, oy + 289.0, 24.0);
                        let iname = progress_rs::item_spec(item_id)
                            .map(|s| s.name)
                            .unwrap_or(item_id.as_str());
                        c.fill_text(
                            &format!("{iname}x{cnt}"),
                            ax_cur + 27.0,
                            oy + 306.0,
                            9.0,
                            if mail.claimed {
                                Rgba::new(150, 155, 165, 200)
                            } else {
                                Rgba::new(232, 238, 248, 245)
                            },
                            TextAlign::Left,
                            None,
                        );
                        ax_cur += 82.0;
                    }
                }
            }

            for (action, label) in [
                (PanelAction::ClaimMailAttachment, "领取附件"),
                (PanelAction::DeleteSelectedMail, "删除"),
                (PanelAction::Close, "关闭"),
            ] {
                if let Some(r) = mail_panel_button_rect(action) {
                    draw_gui_button(c, r.x, r.y, r.w, r.h, label, is_hovered(r.x, r.y, r.w, r.h));
                }
            }
        }
        ProgressPanelKind::None => {}
    }
}

pub fn draw_loadout_panel(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    loadout: &[Option<String>],
    selected_slot: usize,
    hover_pos: Option<(f32, f32)>,
) {
    let (ox, oy) = panel_origin(GUI_WIN_W, GUI_QUEST_H);
    // Solid opaque backing behind `stackableshopwindow.img` so scrollbar & footer cutouts never leak background
    c.fill_rect(
        ox + 2.0,
        oy + 2.0,
        GUI_WIN_W - 4.0,
        GUI_QUEST_H - 4.0,
        Rgba::new(22, 20, 17, 255),
    );
    draw_gui_window(c, sprites, GUI_SHOP_RECT, ox, oy);
    // Cover unused left footer button cutout from `stackableshopwindow.img`
    c.fill_rect(
        ox + 88.0,
        oy + 328.0,
        48.0,
        28.0,
        Rgba::new(28, 26, 22, 255),
    );
    // Dark backing across top box so 2-row 12-slot quickbar is crisp
    c.fill_rect(
        ox + 26.0,
        oy + 23.0,
        234.0,
        98.0,
        Rgba::new(16, 19, 28, 245),
    );

    let is_hovered = |x: f32, y: f32, w: f32, h: f32| -> bool {
        hover_pos.is_some_and(|(hx, hy)| point_in_rect(hx, hy, x, y, w, h))
    };

    c.fill_text(
        "技能快捷栏配置 (K)",
        ox + 145.0,
        oy + 19.0,
        11.0,
        Rgba::new(245, 218, 140, 255),
        TextAlign::Center,
        None,
    );

    for (i, key_label) in loadout_rs::SLOT_KEYS.iter().enumerate() {
        let r = loadout_panel_slot_rect(ox, oy, i);
        let (sx, sy, sw, sh) = (r[0], r[1], r[2], r[3]);
        let is_sel = i == selected_slot;
        let hov = is_hovered(sx, sy, sw, sh);
        c.fill_rect(sx, sy, sw, sh, Rgba::new(22, 26, 36, 240));
        if let Some(skill_id) = loadout.get(i).and_then(|s| s.as_deref()) {
            if let Some(s_idx) = core_rs::TABLES
                .skill_order
                .iter()
                .position(|id| id == skill_id)
            {
                if let Some(sheet) = sprites.get("skills") {
                    c.draw_image(
                        sheet,
                        (s_idx as u32) * 32,
                        0,
                        32,
                        32,
                        sx + 2.0,
                        sy + 2.0,
                        sw - 4.0,
                        sh - 4.0,
                        false,
                        1.0,
                        0.0,
                    );
                }
            }
        }
        let border = if is_sel {
            Rgba::new(255, 224, 110, 255)
        } else if hov {
            Rgba::new(210, 190, 130, 235)
        } else {
            Rgba::new(110, 96, 70, 200)
        };
        c.stroke_rect(sx, sy, sw, sh, border, if is_sel { 2.0 } else { 1.0 });
        c.fill_text(
            key_label,
            sx + 3.0,
            sy + 10.5,
            9.0,
            Rgba::new(255, 235, 160, 255),
            TextAlign::Left,
            Some(Rgba::new(0, 0, 0, 210)),
        );
    }

    // Cycle buttons + selected slot skill label
    draw_gui_button(
        c,
        ox + 32.0,
        oy + 96.0,
        24.0,
        20.0,
        "<",
        is_hovered(ox + 32.0, oy + 96.0, 24.0, 20.0),
    );
    draw_gui_button(
        c,
        ox + 230.0,
        oy + 96.0,
        24.0,
        20.0,
        ">",
        is_hovered(ox + 230.0, oy + 96.0, 24.0, 20.0),
    );
    let sel_key = loadout_rs::SLOT_KEYS
        .get(selected_slot)
        .copied()
        .unwrap_or("A");
    let sel_skill_id = loadout.get(selected_slot).and_then(|s| s.as_deref());
    let sel_name = sel_skill_id
        .and_then(|id| {
            core_rs::TABLES
                .skills
                .get(id)
                .map(|sk| sk.name.as_str())
                .or(Some(id))
        })
        .unwrap_or("空");
    c.fill_text(
        &format!("[{sel_key}] {sel_name}"),
        ox + 143.0,
        oy + 110.0,
        11.0,
        Rgba::new(255, 230, 145, 255),
        TextAlign::Center,
        None,
    );

    // 7x6 skill library grid using native `skills.png` icons
    let mut hovered_skill: Option<&str> = None;
    for (idx, skill_id) in core_rs::TABLES
        .skill_order
        .iter()
        .take(LOADOUT_GRID_COLS * LOADOUT_GRID_ROWS)
        .enumerate()
    {
        let col = idx % LOADOUT_GRID_COLS;
        let row = idx / LOADOUT_GRID_COLS;
        let gx = ox + LOADOUT_GRID_X + col as f32 * GRID_PITCH;
        let gy = oy + LOADOUT_GRID_Y + row as f32 * GRID_PITCH;
        if let Some(sheet) = sprites.get("skills") {
            c.draw_image(
                sheet,
                (idx as u32) * 32,
                0,
                32,
                32,
                gx,
                gy + 1.0,
                28.0,
                28.0,
                false,
                1.0,
                0.0,
            );
        }
        let is_assigned = sel_skill_id == Some(skill_id.as_str());
        let hov = is_hovered(gx, gy, GRID_CELL_W, GRID_CELL_H);
        if is_assigned {
            c.stroke_rect(
                gx,
                gy,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(255, 215, 90, 255),
                1.8,
            );
        } else if hov {
            c.stroke_rect(
                gx,
                gy,
                GRID_CELL_W,
                GRID_CELL_H,
                Rgba::new(235, 240, 255, 235),
                1.4,
            );
        }
        if hov {
            hovered_skill = core_rs::TABLES
                .skills
                .get(skill_id)
                .map(|sk| sk.name.as_str())
                .or(Some(skill_id.as_str()));
        }
    }

    let hint = hovered_skill.map_or_else(
        || "拖拽技能到快捷槽 · 槽间互换 · 拖出槽外清空".to_string(),
        |name| format!("拖拽或点击装备: {name}"),
    );
    c.fill_text(
        &hint,
        ox + 145.0,
        oy + 324.0,
        9.5,
        Rgba::new(220, 228, 240, 235),
        TextAlign::Center,
        None,
    );

    draw_gui_button(
        c,
        ox + 138.0,
        oy + 331.0,
        46.0,
        22.0,
        "关闭",
        is_hovered(ox + 138.0, oy + 331.0, 46.0, 22.0),
    );
}
