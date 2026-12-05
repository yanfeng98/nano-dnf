//! Headless gameplay session orchestrator (`GameSession`).
//!
//! Owns all cross-screen state (Title, 赫顿玛尔 Town, 地区地图 Region, 关卡 Dungeon,
//! post-clear reward, progress/loadout/Danji panels, hints, and records) behind a
//! platform-independent interface so both the desktop shell (`main.rs`) and in-process
//! headless tests cross the exact same seam.

use crate::audio::{ambient_for_scene, AmbientMode};
use crate::training::{TrainingRoom, TrainingView};
use attract_rs::{create as create_attract, step_session as step_attract, AttractSession};
use core_rs::constants::*;
use core_rs::town::{
    step_town_motion, town_interact_action, TownMotion, TownNpcAction, TownStepEvent,
};
use core_rs::training::{create_training_arena, TrainingArena};
use core_rs::types::{
    CreateStateOptions, EquipmentLoadout, Input, RunEvent, SoundEvent, StageDifficulty, State,
};
use core_rs::{
    apply_equipment_loadout, create_state, drain_run_events, drain_sounds, step as step_core,
    TABLES,
};
use loadout_rs::Loadout;
use music_rs::{track_for, TrackId};
use progress_rs::{
    note_break, note_gold_collected, note_loot_collected, note_stage_kill, ProgressProfile,
    RunWearTracker,
};
use records_rs::{record_for_difficulty, RecordStore, RunInput};
use render_rs::{
    hit_test_consumable_slot, hit_test_continue, hit_test_hud_bottom_button,
    hit_test_loadout_panel, hit_test_minimap, hit_test_region_select, hit_test_reward_card,
    ContinueAction, HudBottomButton, MapMode, PanelAction, ProgressPanelKind, RegionSelectAction,
};
use reward_rs::{
    create as create_reward, pick as pick_reward, step as step_reward, take_prize, RewardState,
};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenMode {
    Title,
    Region,
    Town,
    Playing,
    Training,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionKey {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Enter,
    NumpadEnter,
    Space,
    Escape,
    Tab,
    Backspace,
    AltLeft,
    AltRight,
    ShiftLeft,
    ShiftRight,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
}

pub(crate) const SKILL_SLOT_KEYS: [SessionKey; loadout_rs::SLOT_COUNT] = [
    // Lower row 0..6: A, S, D, F, G, H
    SessionKey::KeyA,
    SessionKey::KeyS,
    SessionKey::KeyD,
    SessionKey::KeyF,
    SessionKey::KeyG,
    SessionKey::KeyH,
    // Upper row 6..12: Q, W, E, R, T, Y
    SessionKey::KeyQ,
    SessionKey::KeyW,
    SessionKey::KeyE,
    SessionKey::KeyR,
    SessionKey::KeyT,
    SessionKey::KeyY,
];

/// Side-effect commands returned by `GameSession` for the host adapter to execute.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEffect {
    Save,
    PlaySounds(Vec<SoundEvent>),
    SyncTrack(TrackId),
    SilenceMusic,
    SyncBgmFile(&'static str),
    SyncAmbient(AmbientMode),
    ToggleFullscreen,
    ToggleMute,
    SetBgmEnabled(bool),
    SetSfxEnabled(bool),
}

pub fn is_fullscreen_toggle(key: SessionKey, held_keys: &HashSet<SessionKey>) -> bool {
    matches!(key, SessionKey::Enter | SessionKey::NumpadEnter)
        && (held_keys.contains(&SessionKey::AltLeft) || held_keys.contains(&SessionKey::AltRight))
}

pub struct GameSession {
    pub mode: ScreenMode,
    pub state: State,
    pub training: Option<TrainingRoom>,
    pub attract: AttractSession,
    pub records: RecordStore,
    pub progress: ProgressProfile,
    pub loadout: Loadout,
    pub player_name: String,
    pub reward: Option<RewardState>,
    pub paused: bool,
    pub show_help: bool,
    pub loadout_open: bool,
    pub loadout_slot: usize,
    pub town_map_open: bool,
    pub progress_panel: ProgressPanelKind,
    pub character_info_open: bool,
    pub character_info_tab: usize,
    pub character_info_offset: (f32, f32),
    pub bag_tab: usize,
    pub mail_selected: usize,
    pub confirm_repair_all: bool,
    pub shop_kind: render_rs::ShopKind,
    pub shop_mode: render_rs::ShopMode,
    pub shop_buyback: Vec<progress_rs::BuybackEntry>,
    pub bgm_enabled: bool,
    pub sfx_enabled: bool,
    pub map_mode: MapMode,
    pub region_selected: String,
    pub region_difficulty: StageDifficulty,
    pub region_abyss: bool,
    pub test_mode: bool,
    pub town: TownMotion,
    pub town_time: f64,
    held_keys: HashSet<SessionKey>,
    pending_tap_left: u8,
    pending_tap_right: u8,
    seen_hints: HashSet<String>,
    pub active_hint: Option<(String, f64)>,
    recorded_finish: bool,
    wear_tracker: RunWearTracker,
    cmd_upslash_timer: f64,
    pub drag_payload: Option<render_rs::DragPayload>,
    drag_origin: (f32, f32),
    pub panel_offset: (f32, f32),
    panel_drag_anchor: Option<(f32, f32)>,
    panel_drag_is_char_info: bool,
}

impl GameSession {
    pub fn new(
        records: RecordStore,
        progress: ProgressProfile,
        loadout: Loadout,
        player_name: String,
    ) -> Self {
        let mut state = create_state(&CreateStateOptions {
            stage: Some(DEFAULT_STAGE),
            reference_profile: true,
            ..Default::default()
        });
        state.player.name = Some(player_name.clone());
        let attract = create_attract(Some(DEFAULT_SEED));

        let mut session = Self {
            mode: ScreenMode::Title,
            state,
            training: None,
            attract,
            records,
            progress,
            loadout,
            player_name,
            reward: None,
            paused: false,
            show_help: false,
            loadout_open: false,
            loadout_slot: 0,
            town_map_open: false,
            progress_panel: ProgressPanelKind::None,
            character_info_open: false,
            character_info_tab: 0,
            character_info_offset: (0.0, 0.0),
            bag_tab: 0,
            mail_selected: 0,
            confirm_repair_all: false,
            shop_kind: render_rs::ShopKind::Town,
            shop_mode: render_rs::ShopMode::Browse,
            shop_buyback: Vec::new(),
            bgm_enabled: true,
            sfx_enabled: true,
            map_mode: MapMode::Radar,
            region_selected: DEFAULT_STAGE.to_string(),
            region_difficulty: StageDifficulty::Normal,
            region_abyss: false,
            test_mode: false,
            town: TownMotion::enter_seria_room(),
            town_time: 0.0,
            held_keys: HashSet::new(),
            pending_tap_left: 0,
            pending_tap_right: 0,
            seen_hints: HashSet::new(),
            active_hint: None,
            recorded_finish: false,
            wear_tracker: RunWearTracker::default(),
            cmd_upslash_timer: 0.0,
            drag_payload: None,
            drag_origin: (0.0, 0.0),
            panel_offset: (0.0, 0.0),
            panel_drag_anchor: None,
            panel_drag_is_char_info: false,
        };
        session.sync_equipment_to_player();
        session
    }

    #[cfg(test)]
    pub fn default_headless() -> Self {
        let valid_skills: Vec<&str> = TABLES.skill_order.iter().map(String::as_str).collect();
        let loadout = loadout_rs::create(&valid_skills, Some(DEFAULT_STAGE));
        Self::new(
            records_rs::empty_store(),
            progress_rs::defaults(),
            loadout,
            "鬼剑士".to_string(),
        )
    }

    pub fn shop_view(&self) -> render_rs::ShopView<'_> {
        render_rs::ShopView {
            kind: self.shop_kind,
            mode: self.shop_mode,
            buyback: &self.shop_buyback,
        }
    }

    fn shift_held(&self) -> bool {
        self.held_keys.contains(&SessionKey::ShiftLeft)
            || self.held_keys.contains(&SessionKey::ShiftRight)
    }

    fn reset_shop_session(&mut self) {
        self.shop_mode = render_rs::ShopMode::Browse;
        self.confirm_repair_all = false;
        self.shop_buyback.clear();
    }

    fn open_shop(&mut self, kind: render_rs::ShopKind) {
        if self.progress_panel != ProgressPanelKind::Shop || self.shop_kind != kind {
            self.shop_buyback.clear();
        }
        self.loadout_open = false;
        self.town_map_open = false;
        self.character_info_open = false;
        self.panel_drag_anchor = None;
        self.panel_drag_is_char_info = false;
        self.panel_offset = (0.0, 0.0);
        self.shop_kind = kind;
        self.shop_mode = render_rs::ShopMode::Browse;
        self.confirm_repair_all = false;
        self.progress_panel = ProgressPanelKind::Shop;
    }

    pub fn on_focus_lost(&mut self) {
        self.held_keys.clear();
        self.drag_payload = None;
        if let Some(training) = &mut self.training {
            training.clear_input();
        }
    }

    pub fn set_music_hint(&mut self, enabled: bool) {
        self.active_hint = Some((
            if enabled {
                "背景音乐: 开 (F2 切换)".to_string()
            } else {
                "背景音乐: 关 (F2 切换)".to_string()
            },
            2.0,
        ));
    }

    fn toggle_bgm(&mut self, effects: &mut Vec<SessionEffect>) {
        self.bgm_enabled = !self.bgm_enabled;
        self.set_music_hint(self.bgm_enabled);
        effects.push(SessionEffect::SetBgmEnabled(self.bgm_enabled));
    }

    /// Handle left mouse button press in `render_rs` view coordinates `(ax, ay)`.
    pub fn on_mouse_down(&mut self, ax: f32, ay: f32) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        if self.mode == ScreenMode::Training {
            return effects;
        }
        self.drag_payload = None;
        self.drag_origin = (ax, ay);

        let bottom_hud_btn = match self.mode {
            ScreenMode::Town => hit_test_hud_bottom_button(f64::from(ax), f64::from(ay)),
            ScreenMode::Playing
                if !self.show_help
                    && !self.state.defeat
                    && (!self.state.victory || self.state.post_clear) =>
            {
                hit_test_hud_bottom_button(f64::from(ax), f64::from(ay))
                    .filter(|btn| !self.paused || *btn == HudBottomButton::SystemMenu)
            }
            ScreenMode::Playing | ScreenMode::Title | ScreenMode::Region | ScreenMode::Training => {
                None
            }
        };
        if let Some(btn) = bottom_hud_btn {
            self.handle_hud_bottom_button(btn, &mut effects);
            return effects;
        }

        if self.loadout_open {
            if let Some(skill_idx) = render_rs::hit_test_loadout_library(ax, ay) {
                if let Some(skill_id) = TABLES.skill_order.get(skill_idx) {
                    self.drag_payload =
                        Some(render_rs::DragPayload::SkillFromLibrary(skill_id.clone()));
                }
                return effects;
            }
            if let Some(slot_idx) = render_rs::hit_test_loadout_slot(ax, ay) {
                if slot_idx < loadout_rs::SLOT_COUNT {
                    self.loadout_slot = slot_idx;
                    if let Some(skill_id) = self.loadout.get(slot_idx).and_then(|s| s.clone()) {
                        self.drag_payload =
                            Some(render_rs::DragPayload::SkillFromSlot(slot_idx, skill_id));
                    }
                }
                return effects;
            }
            if let Some(action) = hit_test_loadout_panel(ax, ay) {
                self.apply_panel_action(action, &mut effects);
            }
            return effects;
        }
        let side_by_side_bag =
            self.character_info_open && self.progress_panel == ProgressPanelKind::Bag;
        let char_info_visible =
            self.character_info_open || self.progress_panel == ProgressPanelKind::Equip;
        if char_info_visible {
            let char_off = self.character_info_offset;
            if let Some(action) = render_rs::hit_test_character_info_panel(
                self.character_info_tab,
                side_by_side_bag,
                char_off,
                ax,
                ay,
            ) {
                self.apply_panel_action(action, &mut effects);
                return effects;
            }
            if render_rs::hit_test_character_info_title_bar(side_by_side_bag, char_off, ax, ay) {
                self.panel_drag_is_char_info = true;
                self.panel_drag_anchor = Some((ax - char_off.0, ay - char_off.1));
                return effects;
            }
            if render_rs::point_in_character_info_panel(side_by_side_bag, char_off, ax, ay) {
                return effects;
            }
        }
        if self.progress_panel == ProgressPanelKind::Bag
            && render_rs::hit_test_inventory_title_bar_side_by_side(
                side_by_side_bag,
                self.panel_offset,
                ax,
                ay,
            )
        {
            self.panel_drag_is_char_info = false;
            self.panel_drag_anchor = Some((ax - self.panel_offset.0, ay - self.panel_offset.1));
            return effects;
        }
        if self.progress_panel != ProgressPanelKind::None
            && self.progress_panel != ProgressPanelKind::Bag
            && self.progress_panel != ProgressPanelKind::Equip
            && render_rs::hit_test_panel_title_bar(self.progress_panel, self.panel_offset, ax, ay)
        {
            self.panel_drag_is_char_info = false;
            self.panel_drag_anchor = Some((ax - self.panel_offset.0, ay - self.panel_offset.1));
            return effects;
        }
        if matches!(
            self.progress_panel,
            ProgressPanelKind::Bag | ProgressPanelKind::Shop
        ) {
            let bag_side_by_side =
                self.progress_panel == ProgressPanelKind::Shop || side_by_side_bag;
            let off = if self.progress_panel == ProgressPanelKind::Shop {
                (0.0, 0.0)
            } else {
                self.panel_offset
            };
            if let Some(equip_idx) =
                render_rs::hit_test_inventory_equip_slot_side_by_side(bag_side_by_side, off, ax, ay)
            {
                if self.progress_panel == ProgressPanelKind::Shop {
                    match self.shop_mode {
                        render_rs::ShopMode::Sell => {
                            self.active_hint =
                                Some(("已穿戴装备请先卸回背包再出售".to_string(), 2.2));
                            return effects;
                        }
                        render_rs::ShopMode::RepairSingle => {
                            self.repair_equip_slot(equip_idx, &mut effects);
                            return effects;
                        }
                        render_rs::ShopMode::Browse => {}
                    }
                }
                if let Some(&slot_key) = progress_rs::EQUIP_SLOTS.get(equip_idx) {
                    if let Some(item_id) = self
                        .progress
                        .equipment
                        .get(slot_key)
                        .and_then(|v| v.clone())
                    {
                        self.drag_payload =
                            Some(render_rs::DragPayload::EquipSlot(slot_key, item_id));
                    }
                }
                return effects;
            }
            if let Some(bag_idx) = render_rs::hit_test_inventory_bag_slot_side_by_side(
                bag_side_by_side,
                &self.progress,
                self.bag_tab,
                off,
                ax,
                ay,
            ) {
                let entries = render_rs::bag_entries_for_tab(&self.progress, self.bag_tab);
                if let Some(&(id, _)) = entries.get(bag_idx) {
                    let id_str = id.to_string();
                    if self.progress_panel == ProgressPanelKind::Shop {
                        match self.shop_mode {
                            render_rs::ShopMode::Sell => {
                                let is_stackable =
                                    progress_rs::item_spec(&id_str).is_some_and(|sp| {
                                        matches!(
                                            sp.category,
                                            progress_rs::ItemCategory::Consumable
                                                | progress_rs::ItemCategory::Material
                                        )
                                    });
                                let qty = if is_stackable && self.shift_held() {
                                    u32::MAX
                                } else {
                                    1
                                };
                                self.try_sell_bag_item_qty(&id_str, qty, &mut effects);
                                return effects;
                            }
                            render_rs::ShopMode::RepairSingle => {
                                let is_equip = progress_rs::item_spec(&id_str).is_some_and(|sp| {
                                    sp.category == progress_rs::ItemCategory::Equipment
                                });
                                let msg = if is_equip {
                                    "该装备耐久已满，无需修理"
                                } else {
                                    "该物品无需修理"
                                };
                                self.active_hint = Some((msg.to_string(), 1.8));
                                return effects;
                            }
                            render_rs::ShopMode::Browse => {}
                        }
                    }
                    self.drag_payload = Some(render_rs::DragPayload::BagItem(id_str));
                }
                return effects;
            }
            let action = if self.progress_panel == ProgressPanelKind::Bag {
                render_rs::hit_test_inventory_panel_side_by_side(
                    bag_side_by_side,
                    &self.progress,
                    self.bag_tab,
                    off,
                    ax,
                    ay,
                )
            } else {
                render_rs::hit_test_shop_panel(
                    self.shop_view(),
                    &self.progress,
                    self.bag_tab,
                    ax,
                    ay,
                )
            };
            if let Some(action) = action {
                self.apply_panel_action(action, &mut effects);
            }
            return effects;
        }
        if self.progress_panel != ProgressPanelKind::None {
            if let Some(action) = render_rs::hit_test_progress_panel_with_offset(
                self.progress_panel,
                &self.progress,
                self.bag_tab,
                self.panel_offset,
                ax,
                ay,
            ) {
                self.apply_panel_action(action, &mut effects);
            }
            return effects;
        }
        // Allow direct drag-swap / drag-off on the bottom HUD skill quickbar in Town or Playing
        if matches!(self.mode, ScreenMode::Town | ScreenMode::Playing)
            && !self.town_map_open
            && !self.paused
            && !self.show_help
        {
            if let Some(slot_idx) = render_rs::hit_test_hud_skill_slot(ax, ay) {
                if let Some(skill_id) = self.loadout.get(slot_idx).and_then(|s| s.clone()) {
                    self.drag_payload =
                        Some(render_rs::DragPayload::SkillFromSlot(slot_idx, skill_id));
                    return effects;
                }
            }
        }
        match self.mode {
            ScreenMode::Training => {}
            ScreenMode::Title => {
                if let Some(arena) = render_rs::training::training_entry_at(ax, ay) {
                    self.enter_training(arena);
                    return effects;
                }
                if render_rs::hit_test_title_test_mode(ax, ay) {
                    self.test_mode = !self.test_mode;
                    return effects;
                }
                self.restore_player_on_town_return();
                self.town = TownMotion::enter_seria_room();
                self.mode = ScreenMode::Town;
            }
            ScreenMode::Region => {
                if let Some(action) = hit_test_region_select(&self.region_selected, ax, ay) {
                    match action {
                        RegionSelectAction::SelectStage(id) => {
                            self.select_region_stage(id, true);
                        }
                        RegionSelectAction::PrevDifficulty => {
                            self.step_region_difficulty(-1);
                        }
                        RegionSelectAction::NextDifficulty => {
                            self.step_region_difficulty(1);
                        }
                        RegionSelectAction::EnterDungeon => {
                            self.enter_selected_stage();
                        }
                        RegionSelectAction::ReturnTown => {
                            self.restore_player_on_town_return();
                            self.mode = ScreenMode::Town;
                        }
                        RegionSelectAction::ToggleAbyss => {
                            self.region_abyss = !self.region_abyss;
                        }
                    }
                }
            }
            ScreenMode::Playing => {
                if self.state.victory && !self.state.post_clear {
                    if let Some(card_idx) = hit_test_reward_card(ax, ay) {
                        if let Some(ref mut rw) = self.reward {
                            if pick_reward(rw, card_idx) {
                                self.claim_reward_prize(&mut effects);
                            }
                        }
                    }
                } else if self.state.post_clear {
                    if let Some(action) = hit_test_continue(ax, ay) {
                        self.reset_shop_session();
                        match action {
                            ContinueAction::Retry => {
                                let st = self.state.stage_id.clone();
                                let seed = self.state.seed;
                                self.restart_run(&st, seed);
                            }
                            ContinueAction::SelectStage => {
                                self.mode = ScreenMode::Region;
                            }
                            ContinueAction::ReturnTown => {
                                self.restore_player_on_town_return();
                                self.town = TownMotion::return_from_dungeon();
                                self.mode = ScreenMode::Town;
                            }
                        }
                    } else if render_rs::hit_test_post_clear_delilah(&self.state, ax, ay) {
                        self.open_shop(render_rs::ShopKind::Delilah);
                    }
                } else if !self.paused && !self.show_help {
                    if let Some(slot_idx) = hit_test_consumable_slot(ax, ay) {
                        if try_use_consumable_slot(&mut self.state, &mut self.progress, slot_idx) {
                            effects.push(SessionEffect::Save);
                        }
                        return effects;
                    }
                    if !self.state.defeat {
                        if let Some(ref dun) = self.state.dungeon {
                            if hit_test_minimap(ax, ay, self.map_mode, dun.cols, dun.rows) {
                                self.map_mode = self.map_mode.toggle();
                            }
                        }
                    }
                }
            }
            ScreenMode::Town => {
                if render_rs::hit_test_town_map_button(ax, ay) {
                    if self.town_map_open {
                        self.town_map_open = false;
                    } else {
                        self.loadout_open = false;
                        self.progress_panel = ProgressPanelKind::None;
                        self.reset_shop_session();
                        self.town_map_open = true;
                    }
                } else if !self.town_map_open {
                    if let Some(action) =
                        render_rs::hit_test_town_npc(self.town.zone, self.town.camera_x, ax, ay)
                    {
                        self.apply_town_npc_action(action, &mut effects);
                    }
                }
            }
        }
        effects
    }

    /// Handle pointer movement (updates draggable window position when title bar is held).
    pub fn on_mouse_move(&mut self, ax: f32, ay: f32) {
        if let Some((anchor_x, anchor_y)) = self.panel_drag_anchor {
            let proposed = (ax - anchor_x, ay - anchor_y);
            let side_by_side_bag =
                self.character_info_open && self.progress_panel == ProgressPanelKind::Bag;
            if self.panel_drag_is_char_info {
                let clamped = render_rs::clamp_character_info_offset(side_by_side_bag, proposed);
                self.character_info_offset = clamped;
                if !side_by_side_bag {
                    self.panel_offset = clamped;
                }
            } else if self.progress_panel == ProgressPanelKind::Bag {
                self.panel_offset =
                    render_rs::clamp_inventory_offset_side_by_side(side_by_side_bag, proposed);
            } else {
                self.panel_offset = render_rs::clamp_panel_offset(self.progress_panel, proposed);
            }
        }
    }

    /// Handle left mouse button release (completes skill / inventory drag-and-drop).
    pub fn on_mouse_up(&mut self, ax: f32, ay: f32) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        self.panel_drag_anchor = None;
        self.panel_drag_is_char_info = false;
        let Some(payload) = self.drag_payload.take() else {
            return effects;
        };
        let dist = (ax - self.drag_origin.0).hypot(ay - self.drag_origin.1);
        match payload {
            render_rs::DragPayload::SkillFromLibrary(skill_id) => {
                if let Some(target_slot) = render_rs::hit_test_loadout_slot(ax, ay) {
                    self.loadout_slot = target_slot;
                    self.loadout =
                        loadout_rs::assign(&self.loadout, target_slot, Some(skill_id.as_str()));
                    effects.push(SessionEffect::Save);
                } else if dist < 6.0 && self.loadout_open {
                    // Simple click on library skill still assigns to currently selected slot
                    self.loadout = loadout_rs::assign(
                        &self.loadout,
                        self.loadout_slot,
                        Some(skill_id.as_str()),
                    );
                    effects.push(SessionEffect::Save);
                }
            }
            render_rs::DragPayload::SkillFromSlot(src_slot, _skill_id) => {
                let target_slot = if self.loadout_open {
                    render_rs::hit_test_loadout_slot(ax, ay)
                } else {
                    render_rs::hit_test_hud_skill_slot(ax, ay)
                };
                if let Some(dst_slot) = target_slot {
                    if dst_slot != src_slot {
                        self.loadout = loadout_rs::swap(&self.loadout, src_slot, dst_slot);
                        self.loadout_slot = dst_slot;
                        effects.push(SessionEffect::Save);
                    }
                } else if dist >= 12.0 {
                    // Dragged outside all quickbar slots -> clear slot
                    self.loadout = loadout_rs::clear_slot(&self.loadout, src_slot);
                    effects.push(SessionEffect::Save);
                }
            }
            render_rs::DragPayload::BagItem(item_id) => {
                let bag_side_by_side = self.progress_panel == ProgressPanelKind::Shop
                    || (self.character_info_open && self.progress_panel == ProgressPanelKind::Bag);
                let off = if self.progress_panel == ProgressPanelKind::Shop {
                    (0.0, 0.0)
                } else {
                    self.panel_offset
                };
                if self.progress_panel == ProgressPanelKind::Shop
                    && dist >= 6.0
                    && render_rs::point_in_shop_drop_area(ax, ay)
                {
                    self.try_sell_bag_item(&item_id, &mut effects);
                } else if dist < 6.0
                    || render_rs::point_in_inventory_equip_area_side_by_side(
                        bag_side_by_side,
                        off,
                        ax,
                        ay,
                    )
                {
                    self.use_or_equip_bag_item(&item_id, &mut effects);
                    self.sync_equipment_to_player();
                }
            }
            render_rs::DragPayload::EquipSlot(slot_key, _item_id) => {
                let bag_side_by_side = self.progress_panel == ProgressPanelKind::Shop
                    || (self.character_info_open && self.progress_panel == ProgressPanelKind::Bag);
                let off = if self.progress_panel == ProgressPanelKind::Shop {
                    (0.0, 0.0)
                } else {
                    self.panel_offset
                };
                if self.progress_panel == ProgressPanelKind::Shop
                    && dist >= 6.0
                    && render_rs::point_in_shop_drop_area(ax, ay)
                {
                    self.active_hint = Some(("已穿戴装备请先卸回背包再出售".to_string(), 2.2));
                } else if (dist < 6.0
                    || render_rs::point_in_inventory_bag_grid_side_by_side(
                        bag_side_by_side,
                        off,
                        ax,
                        ay,
                    ))
                    && progress_rs::unequip(&mut self.progress, slot_key)
                {
                    self.sync_equipment_to_player();
                    effects.push(SessionEffect::Save);
                }
            }
        }
        effects
    }

    /// Handle right mouse button click (exit shop sell/repair mode, quick equip/unequip/use in inventory, clear slot in loadout).
    pub fn on_right_click(&mut self, ax: f32, ay: f32) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        self.drag_payload = None;
        if self.progress_panel == ProgressPanelKind::Shop
            && self.shop_mode != render_rs::ShopMode::Browse
        {
            self.shop_mode = render_rs::ShopMode::Browse;
            self.active_hint = Some(("已退出当前模式".to_string(), 1.5));
            return effects;
        }
        if self.loadout_open {
            if let Some(slot_idx) = render_rs::hit_test_loadout_slot(ax, ay) {
                self.loadout = loadout_rs::clear_slot(&self.loadout, slot_idx);
                effects.push(SessionEffect::Save);
            }
            return effects;
        }
        let side_by_side_bag =
            self.character_info_open && self.progress_panel == ProgressPanelKind::Bag;
        if self.character_info_open || self.progress_panel == ProgressPanelKind::Equip {
            if let Some(equip_idx) = render_rs::hit_test_character_info_equip_slot(
                self.character_info_tab,
                side_by_side_bag,
                self.character_info_offset,
                ax,
                ay,
            ) {
                if let Some(&slot_key) = progress_rs::EQUIP_SLOTS.get(equip_idx) {
                    if progress_rs::unequip(&mut self.progress, slot_key) {
                        self.sync_equipment_to_player();
                        effects.push(SessionEffect::Save);
                    }
                }
                return effects;
            }
        }
        if matches!(
            self.progress_panel,
            ProgressPanelKind::Bag | ProgressPanelKind::Shop
        ) {
            let bag_side_by_side =
                self.progress_panel == ProgressPanelKind::Shop || side_by_side_bag;
            let off = if self.progress_panel == ProgressPanelKind::Shop {
                (0.0, 0.0)
            } else {
                self.panel_offset
            };
            if let Some(equip_idx) =
                render_rs::hit_test_inventory_equip_slot_side_by_side(bag_side_by_side, off, ax, ay)
            {
                if let Some(&slot_key) = progress_rs::EQUIP_SLOTS.get(equip_idx) {
                    if progress_rs::unequip(&mut self.progress, slot_key) {
                        self.sync_equipment_to_player();
                        effects.push(SessionEffect::Save);
                    }
                }
                return effects;
            }
            if let Some(bag_idx) = render_rs::hit_test_inventory_bag_slot_side_by_side(
                bag_side_by_side,
                &self.progress,
                self.bag_tab,
                off,
                ax,
                ay,
            ) {
                let item_id = render_rs::bag_entries_for_tab(&self.progress, self.bag_tab)
                    .get(bag_idx)
                    .map(|&(id, _)| id.to_string());
                if let Some(id) = item_id {
                    self.use_or_equip_bag_item(&id, &mut effects);
                    self.sync_equipment_to_player();
                }
            }
        }
        effects
    }

    /// Handle a platform-independent key press or release.
    pub fn on_key(&mut self, key: SessionKey, pressed: bool) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        if !pressed {
            self.held_keys.remove(&key);
            if let Some(training) = &mut self.training {
                training.release_key(key);
            }
            return effects;
        }
        if self
            .training
            .as_ref()
            .is_some_and(|room| room.suppresses_key(key))
        {
            return effects;
        }
        let newly_pressed = self.held_keys.insert(key);
        let forest_training = self
            .training
            .as_ref()
            .is_some_and(|room| room.arena == TrainingArena::Forest);
        let classic_training = forest_training
            || self
                .training
                .as_ref()
                .is_some_and(|room| room.view == TrainingView::TwoD);

        if is_fullscreen_toggle(key, &self.held_keys) {
            effects.push(SessionEffect::ToggleFullscreen);
            return effects;
        }

        if key == SessionKey::F3 {
            effects.push(SessionEffect::ToggleMute);
            return effects;
        }
        if key == SessionKey::F2 {
            self.toggle_bgm(&mut effects);
            return effects;
        }

        if let Some(training) = &mut self.training {
            if training.inspection.is_some() {
                if newly_pressed && matches!(key, SessionKey::KeyI | SessionKey::Escape) {
                    training.inspection = None;
                    self.held_keys.retain(|held| *held == key);
                } else if newly_pressed {
                    training.frame_inspection(key);
                }
                return effects;
            }
            if newly_pressed
                && !forest_training
                && training.view == TrainingView::ThreeD
                && key == SessionKey::KeyI
            {
                training.inspection = Some(Default::default());
                self.held_keys.retain(|held| *held == key);
                return effects;
            }
            if newly_pressed && !(forest_training && self.paused) {
                training.queue_jump(key);
            }
        }

        if newly_pressed
            && (self.mode == ScreenMode::Playing || classic_training)
            && !(forest_training && self.paused)
        {
            match key {
                SessionKey::ArrowLeft => {
                    self.pending_tap_left = self.pending_tap_left.saturating_add(1);
                }
                SessionKey::ArrowRight => {
                    self.pending_tap_right = self.pending_tap_right.saturating_add(1);
                }
                _ => {}
            }
        }

        match self.mode {
            ScreenMode::Title if key == SessionKey::F5 => {
                self.enter_training(TrainingArena::Graylamp)
            }
            ScreenMode::Title if key == SessionKey::F6 => {
                self.enter_training(TrainingArena::Forest)
            }
            ScreenMode::Training => match key {
                SessionKey::Escape if newly_pressed => self.leave_training(),
                SessionKey::F6 if newly_pressed && forest_training => {
                    self.restart_forest_training()
                }
                SessionKey::KeyP if newly_pressed && forest_training => {
                    self.paused = !self.paused;
                    self.reset_classic_inputs();
                }
                SessionKey::KeyR if newly_pressed && !classic_training => {
                    if let Some(room) = &mut self.training {
                        room.toggle_target_lock(&self.state);
                    }
                }
                SessionKey::Tab if newly_pressed && !forest_training => {
                    if let Some(room) = &mut self.training {
                        room.switch_view(&self.state, &self.loadout, &mut self.held_keys);
                    }
                    self.reset_classic_inputs();
                }
                SessionKey::KeyX
                    if classic_training
                        && !self.paused
                        && self.held_keys.contains(&SessionKey::ArrowUp) =>
                {
                    self.cmd_upslash_timer = 0.08;
                }
                _ => {}
            },
            ScreenMode::Title => {
                self.restore_player_on_town_return();
                self.town = TownMotion::enter_seria_room();
                self.mode = ScreenMode::Town;
            }
            ScreenMode::Region => match key {
                SessionKey::ArrowUp => self.step_region_stage(-1),
                SessionKey::ArrowDown => self.step_region_stage(1),
                SessionKey::ArrowLeft => self.step_region_difficulty(-1),
                SessionKey::ArrowRight => self.step_region_difficulty(1),
                SessionKey::Enter | SessionKey::Space => self.enter_selected_stage(),
                SessionKey::Escape => {
                    self.restore_player_on_town_return();
                    self.mode = ScreenMode::Town;
                }
                _ => {}
            },
            ScreenMode::Town => match key {
                SessionKey::Enter | SessionKey::Space => {
                    if !self.town_map_open
                        && !self.loadout_open
                        && self.progress_panel == ProgressPanelKind::None
                    {
                        if let Some(action) =
                            town_interact_action(self.town.zone, self.town.x, self.town.z)
                        {
                            self.apply_town_npc_action(action, &mut effects);
                        }
                    }
                }
                SessionKey::KeyI => self.toggle_progress_panel(ProgressPanelKind::Bag),
                SessionKey::KeyM => self.toggle_character_info_panel(),
                SessionKey::KeyK => self.toggle_loadout_panel(),
                SessionKey::KeyL => self.toggle_progress_panel(ProgressPanelKind::Quest),
                SessionKey::KeyU => {
                    if self.progress_panel == ProgressPanelKind::Shop {
                        self.progress_panel = ProgressPanelKind::None;
                        self.reset_shop_session();
                    } else {
                        self.open_shop(render_rs::ShopKind::Town);
                    }
                }
                SessionKey::KeyN => {
                    self.loadout_open = false;
                    self.progress_panel = ProgressPanelKind::None;
                    self.character_info_open = false;
                    self.reset_shop_session();
                    self.town_map_open = !self.town_map_open;
                }
                SessionKey::Backspace => self.salvage_first_equipment(&mut effects),
                SessionKey::ArrowLeft if self.loadout_open => {
                    self.cycle_loadout_skill(-1, &mut effects)
                }
                SessionKey::ArrowRight if self.loadout_open => {
                    self.cycle_loadout_skill(1, &mut effects)
                }
                SessionKey::Digit1 => self.handle_digit(0, &mut effects),
                SessionKey::Digit2 => self.handle_digit(1, &mut effects),
                SessionKey::Digit3 => self.handle_digit(2, &mut effects),
                SessionKey::Digit4 => self.handle_digit(3, &mut effects),
                SessionKey::Digit5 => self.handle_digit(4, &mut effects),
                SessionKey::Digit6 => self.handle_digit(5, &mut effects),
                SessionKey::Digit7 => self.handle_digit(6, &mut effects),
                SessionKey::Digit8 => self.handle_digit(7, &mut effects),
                SessionKey::Digit9 => self.handle_digit(8, &mut effects),
                SessionKey::Escape => {
                    if self.progress_panel == ProgressPanelKind::Shop
                        && self.shop_mode != render_rs::ShopMode::Browse
                    {
                        self.shop_mode = render_rs::ShopMode::Browse;
                        self.active_hint = Some(("已退出当前模式".to_string(), 1.5));
                    } else if self.town_map_open {
                        self.town_map_open = false;
                    } else if self.loadout_open {
                        self.loadout_open = false;
                    } else if self.progress_panel != ProgressPanelKind::None
                        || self.character_info_open
                    {
                        self.progress_panel = ProgressPanelKind::None;
                        self.character_info_open = false;
                        self.reset_shop_session();
                    }
                }
                _ => {}
            },
            ScreenMode::Playing => match key {
                SessionKey::KeyX | SessionKey::Space | SessionKey::Digit6
                    if self.state.defeat
                        && !self.paused
                        && !self.show_help
                        && !self.loadout_open
                        && self.progress_panel == ProgressPanelKind::None =>
                {
                    if try_resurrect_on_defeat(&mut self.state, &mut self.progress) {
                        effects.push(SessionEffect::Save);
                    }
                }
                SessionKey::KeyX
                    if !self.paused
                        && !self.show_help
                        && !self.loadout_open
                        && self.held_keys.contains(&SessionKey::ArrowUp) =>
                {
                    self.cmd_upslash_timer = 0.08;
                }
                SessionKey::Tab
                    if !self.paused
                        && !self.show_help
                        && !self.state.victory
                        && !self.state.defeat
                        && !self.state.post_clear =>
                {
                    self.map_mode = self.map_mode.toggle();
                }
                SessionKey::KeyP => self.paused = !self.paused,
                SessionKey::F1 => self.show_help = !self.show_help,
                SessionKey::Escape => {
                    if self.progress_panel == ProgressPanelKind::Shop
                        && self.shop_mode != render_rs::ShopMode::Browse
                    {
                        self.shop_mode = render_rs::ShopMode::Browse;
                        self.active_hint = Some(("已退出当前模式".to_string(), 1.5));
                    } else {
                        self.show_help = false;
                        self.loadout_open = false;
                        self.progress_panel = ProgressPanelKind::None;
                        self.character_info_open = false;
                        self.reset_shop_session();
                    }
                }
                SessionKey::F4 => {
                    self.loadout_open = false;
                    self.progress_panel = ProgressPanelKind::None;
                    self.character_info_open = false;
                    self.reset_shop_session();
                    self.restore_player_on_town_return();
                    self.town = TownMotion::return_from_dungeon();
                    self.mode = ScreenMode::Town;
                }
                SessionKey::KeyN => {
                    let st = self.state.stage_id.clone();
                    let next_seed = self.state.seed.wrapping_add(1);
                    self.restart_run(&st, next_seed);
                }
                SessionKey::Digit1 => self.handle_digit(0, &mut effects),
                SessionKey::Digit2 => self.handle_digit(1, &mut effects),
                SessionKey::Digit3 => self.handle_digit(2, &mut effects),
                SessionKey::Digit4 => self.handle_digit(3, &mut effects),
                SessionKey::Digit5 => self.handle_digit(4, &mut effects),
                SessionKey::Digit6 => self.handle_digit(5, &mut effects),
                SessionKey::Digit7 => self.handle_digit(6, &mut effects),
                SessionKey::Digit8 => self.handle_digit(7, &mut effects),
                SessionKey::Digit9 => self.handle_digit(8, &mut effects),
                SessionKey::KeyI => self.toggle_progress_panel(ProgressPanelKind::Bag),
                SessionKey::KeyM => self.toggle_character_info_panel(),
                SessionKey::KeyK => self.toggle_loadout_panel(),
                SessionKey::KeyL => self.toggle_progress_panel(ProgressPanelKind::Quest),
                SessionKey::KeyU if self.state.post_clear => {
                    if self.progress_panel == ProgressPanelKind::Shop {
                        self.progress_panel = ProgressPanelKind::None;
                        self.reset_shop_session();
                    } else {
                        self.open_shop(render_rs::ShopKind::Delilah);
                    }
                }
                SessionKey::Backspace => self.salvage_first_equipment(&mut effects),
                SessionKey::ArrowLeft if self.loadout_open => {
                    self.cycle_loadout_skill(-1, &mut effects)
                }
                SessionKey::ArrowRight if self.loadout_open => {
                    self.cycle_loadout_skill(1, &mut effects)
                }
                SessionKey::Enter | SessionKey::Space
                    if self.state.victory && !self.state.post_clear =>
                {
                    if let Some(ref mut rw) = self.reward {
                        reward_rs::fast_forward_stats(rw);
                    }
                }
                _ => {}
            },
        }
        effects
    }

    /// Advance one deterministic logic tick (`dt` seconds).
    pub fn tick(&mut self, dt: f64) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        effects.push(SessionEffect::SyncAmbient(ambient_for_scene(
            self.mode == ScreenMode::Playing,
            &self.state.stage_id,
        )));

        match self.mode {
            ScreenMode::Title => {
                step_attract(&mut self.attract, Some(dt));
                effects.push(SessionEffect::SyncTrack(track_for(None, None, None, true)));
            }
            ScreenMode::Region => {
                effects.push(SessionEffect::SyncTrack(track_for(None, None, None, true)));
            }
            ScreenMode::Training => {
                if let Some(training) = &mut self.training {
                    let forest = training.arena == TrainingArena::Forest;
                    effects.push(if forest {
                        SessionEffect::SilenceMusic
                    } else {
                        SessionEffect::SyncTrack(TrackId::Room)
                    });
                    if forest && self.paused {
                        return effects;
                    }
                    if training.update_inspection(&self.held_keys, dt) {
                        return effects;
                    }
                    let mut input = match training.view {
                        TrainingView::ThreeD if !forest => {
                            training.update_camera(&self.held_keys, dt);
                            training.input(&self.held_keys, &self.state)
                        }
                        TrainingView::ThreeD | TrainingView::TwoD => {
                            let queued_jump = training.take_jump();
                            let mut input = self.take_classic_input(dt);
                            input.jump |= queued_jump;
                            if forest {
                                let axis = |positive, negative| {
                                    f64::from(i32::from(positive) - i32::from(negative))
                                };
                                input.ground_move = Some([
                                    axis(input.right, input.left),
                                    axis(input.up, input.down),
                                ]);
                            }
                            input
                        }
                    };
                    if let Some(training) = &mut self.training {
                        training.apply_held_channel(&self.state, &mut input);
                    }
                    step_core(&mut self.state, &input, Some(dt));
                    let sounds = drain_sounds(&mut self.state);
                    if !forest && self.sfx_enabled && !sounds.is_empty() {
                        effects.push(SessionEffect::PlaySounds(sounds));
                    }
                    drain_run_events(&mut self.state);
                    if let Some(training) = &mut self.training {
                        training.clear_invalid_lock(&self.state);
                    }
                }
            }
            ScreenMode::Town => {
                effects.push(SessionEffect::SyncBgmFile(self.town.zone.bgm_path()));
                self.town_time += dt;
                if let Some((_, ref mut ttl)) = self.active_hint {
                    *ttl -= dt;
                    if *ttl <= 0.0 {
                        self.active_hint = None;
                    }
                }
                if self.loadout_open || self.progress_panel != ProgressPanelKind::None {
                    self.town.moving = false;
                    self.town.walk = 0.0;
                    return effects;
                }
                let dx = i32::from(self.held_keys.contains(&SessionKey::ArrowRight))
                    - i32::from(self.held_keys.contains(&SessionKey::ArrowLeft));
                let dz = i32::from(self.held_keys.contains(&SessionKey::ArrowUp))
                    - i32::from(self.held_keys.contains(&SessionKey::ArrowDown));
                match step_town_motion(&mut self.town, dx, dz, dt) {
                    TownStepEvent::OpenRegion => {
                        self.town_map_open = false;
                        self.reset_shop_session();
                        self.mode = ScreenMode::Region;
                    }
                    TownStepEvent::BlockedUnopened(msg) => {
                        self.active_hint = Some((msg.to_string(), 2.2));
                    }
                    TownStepEvent::ZoneSwitched(_) => {
                        self.reset_shop_session();
                    }
                    TownStepEvent::None => {}
                }
                self.state.door_dwell_dir = self.town.door_dwell_dir;
                self.state.door_dwell_timer = self.town.door_dwell_timer;
            }
            ScreenMode::Playing => {
                let boss_cell = self.state.dungeon.as_ref().map(|d| d.boss);
                effects.push(SessionEffect::SyncTrack(track_for(
                    Some(self.state.cell),
                    boss_cell,
                    Some(&self.state.stage_id),
                    false,
                )));
                if !self.paused && !self.show_help && !self.loadout_open {
                    let input = self.take_classic_input(dt);
                    step_core(&mut self.state, &input, Some(dt));
                    let sounds = drain_sounds(&mut self.state);
                    if self.sfx_enabled && !sounds.is_empty() {
                        effects.push(SessionEffect::PlaySounds(sounds));
                    }

                    self.drain_and_apply_run_events();

                    if let Some((_, ref mut ttl)) = self.active_hint {
                        *ttl -= dt;
                        if *ttl <= 0.0 {
                            self.active_hint = None;
                        }
                    }
                    if self.active_hint.is_none() {
                        if let Some(sel) = hints_rs::select(&self.state, &self.seen_hints) {
                            self.seen_hints.insert(sel.id.to_string());
                            self.active_hint = Some((sel.text.to_string(), sel.life));
                        }
                    }

                    if self.state.victory && !self.recorded_finish {
                        self.recorded_finish = true;
                        let res = record_for_difficulty(
                            &self.records,
                            &RunInput {
                                stage: Some(&self.state.stage_id),
                                seed: Some(self.state.seed),
                                seconds: self.state.time,
                                level: self.state.player.level,
                                updated_at: None,
                            },
                            self.state.difficulty.as_u8(),
                        );
                        self.records = res.store;
                        progress_rs::record_stage_difficulty_clear(
                            &mut self.progress,
                            &self.state.stage_id,
                            self.state.difficulty.as_u8(),
                        );
                        self.reward =
                            create_reward(Some(self.state.seed), Some(&self.state.stage_id));
                        effects.push(SessionEffect::Save);
                    }

                    let mut chest_opened = false;
                    if let Some(ref mut rw) = self.reward {
                        let prev_phase = rw.phase;
                        step_reward(rw, dt);
                        chest_opened = should_play_chest_open_sfx(prev_phase, rw.phase);
                    }
                    if chest_opened {
                        self.push_reward_open_sfx(&mut effects);
                    }
                    self.claim_reward_prize(&mut effects);
                    if self.reward.as_ref().is_some_and(|rw| {
                        reward_rs::snapshot(rw).phase == reward_rs::RewardPhase::Done
                    }) && self.state.victory
                        && !self.state.post_clear
                    {
                        core_rs::resume_after_clear(&mut self.state);
                    }
                }
            }
        }
        effects
    }

    pub fn sync_equipment_to_player(&mut self) {
        let eq = progress_rs::effective_equipment_stats(&self.progress);
        apply_equipment_loadout(
            &mut self.state.player,
            &EquipmentLoadout {
                phys_atk: eq.phys_atk,
                mag_atk: eq.mag_atk,
                phys_def: eq.phys_def,
                atk_speed_mult: eq.atk_speed_mult,
                bonus_hp: eq.bonus_hp,
                bonus_mp: eq.bonus_mp,
                weapon_kind: eq.weapon_kind.as_str(),
            },
        );
    }

    fn drain_and_apply_run_events(&mut self) {
        let stage_id = self.state.stage_id.clone();
        let events = drain_run_events(&mut self.state);
        let mut need_sync_equip = false;
        for ev in events {
            match ev {
                RunEvent::EnemyKilled { enemy_type } => {
                    note_stage_kill(&mut self.progress, &stage_id, &enemy_type, 1);
                }
                RunEvent::LootCollected { item_name, gold } => {
                    note_loot_collected(&mut self.progress, &item_name, gold);
                }
                RunEvent::GoldCollected { gold } => {
                    note_gold_collected(&mut self.progress, gold);
                }
                RunEvent::BreakableDestroyed => {
                    note_break(&mut self.progress, 1);
                }
                RunEvent::SwingLanded => {
                    if self.wear_tracker.note_swing_landed(&mut self.progress) {
                        need_sync_equip = true;
                        self.active_hint = Some((
                            "武器耐久归 0，属性暂时失效，请找德利拉或火罐修理！".to_string(),
                            3.0,
                        ));
                    }
                }
                RunEvent::PlayerHitTaken => {
                    if self.wear_tracker.note_hit_taken(&mut self.progress) {
                        need_sync_equip = true;
                        self.active_hint = Some((
                            "防具耐久归 0，属性暂时失效，请找德利拉或火罐修理！".to_string(),
                            3.0,
                        ));
                    }
                }
            }
        }
        if need_sync_equip {
            self.sync_equipment_to_player();
        }
    }

    fn clamp_region_difficulty(&mut self) {
        let max_d = progress_rs::max_unlocked_difficulty(&self.progress, &self.region_selected);
        if self.region_difficulty.as_u8() > max_d {
            self.region_difficulty = StageDifficulty::from_u8(max_d);
        }
    }

    /// Select a stage on 地区地图, clamping 四档难度 to its unlocked tier (ADR-0075).
    /// When `enter_if_already_selected` is true (mouse click), clicking the active stage enters it.
    pub fn select_region_stage(&mut self, stage_id: &str, enter_if_already_selected: bool) {
        if !progress_rs::is_stage_unlocked(&self.progress, stage_id, self.test_mode) {
            self.active_hint = Some((
                "需先通关前置关卡普通级解锁，或在标题页勾选测试版本".to_string(),
                2.4,
            ));
            return;
        }
        if enter_if_already_selected && self.region_selected == stage_id {
            self.restart_run(stage_id, DEFAULT_SEED);
        } else {
            self.region_selected = stage_id.to_string();
            self.clamp_region_difficulty();
        }
    }

    fn step_region_stage(&mut self, delta: isize) {
        let unlocked: Vec<&str> = progress_rs::PLAYABLE_STAGES
            .iter()
            .copied()
            .filter(|id| progress_rs::is_stage_unlocked(&self.progress, id, self.test_mode))
            .collect();
        if unlocked.is_empty() {
            return;
        }
        let cur = unlocked
            .iter()
            .position(|&s| s == self.region_selected)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(unlocked.len() as isize) as usize;
        self.region_selected = unlocked[next].to_string();
        self.clamp_region_difficulty();
    }

    fn step_region_difficulty(&mut self, delta: i8) {
        if delta < 0 {
            self.region_difficulty = self.region_difficulty.prev();
            return;
        }
        let max_d = progress_rs::max_unlocked_difficulty(&self.progress, &self.region_selected);
        let next = self.region_difficulty.next();
        if next.as_u8() <= max_d {
            self.region_difficulty = next;
        } else {
            self.active_hint = Some((
                format!(
                    "需先通关{}解锁{}",
                    self.region_difficulty.label_zh(),
                    next.label_zh()
                ),
                2.0,
            ));
        }
    }

    fn enter_selected_stage(&mut self) {
        let st = self.region_selected.clone();
        if progress_rs::is_stage_unlocked(&self.progress, &st, self.test_mode) {
            self.restart_run(&st, DEFAULT_SEED);
        }
    }

    pub fn restart_run(&mut self, stage_id: &str, seed: u32) {
        let max_d = progress_rs::max_unlocked_difficulty(&self.progress, stage_id);
        let diff = StageDifficulty::from_u8(self.region_difficulty.as_u8().min(max_d));
        self.region_difficulty = diff;
        self.state = create_state(&CreateStateOptions {
            seed: Some(seed),
            stage: Some(stage_id),
            difficulty: diff,
            reference_profile: true,
            ..Default::default()
        });
        self.state.player.name = Some(self.player_name.clone());
        self.sync_equipment_to_player();
        self.reward = None;
        self.paused = false;
        self.show_help = false;
        self.loadout_open = false;
        self.progress_panel = ProgressPanelKind::None;
        self.character_info_open = false;
        self.reset_shop_session();
        self.map_mode = MapMode::Radar;
        self.seen_hints.clear();
        self.active_hint = None;
        self.recorded_finish = false;
        self.wear_tracker.reset();
        self.mode = ScreenMode::Playing;
    }

    fn enter_training(&mut self, arena: TrainingArena) {
        let previous_state = std::mem::replace(&mut self.state, create_training_arena(arena));
        self.training = Some(TrainingRoom::new(previous_state, arena));
        self.mode = ScreenMode::Training;
        self.paused = false;
        self.held_keys.clear();
        self.reset_classic_inputs();
    }

    fn restart_forest_training(&mut self) {
        self.state = create_training_arena(TrainingArena::Forest);
        self.paused = false;
        self.held_keys.retain(|key| *key == SessionKey::F6);
        self.reset_classic_inputs();
        if let Some(room) = &mut self.training {
            room.clear_input();
        }
    }

    fn leave_training(&mut self) {
        if let Some(training) = self.training.take() {
            self.state = training.previous_state;
            self.mode = ScreenMode::Title;
            self.paused = false;
            self.held_keys.clear();
            self.reset_classic_inputs();
        }
    }

    fn restore_player_on_town_return(&mut self) {
        self.state.player.reset_for_town_return();
        self.state.defeat = false;
    }

    fn toggle_character_info_panel(&mut self) {
        self.loadout_open = false;
        self.town_map_open = false;
        if self.progress_panel == ProgressPanelKind::Shop {
            self.reset_shop_session();
        } else {
            self.confirm_repair_all = false;
        }
        self.panel_drag_anchor = None;
        self.panel_drag_is_char_info = false;
        if self.character_info_open {
            self.character_info_open = false;
            if self.progress_panel == ProgressPanelKind::Equip {
                self.progress_panel = ProgressPanelKind::None;
            }
        } else {
            self.character_info_open = true;
            self.character_info_offset = (0.0, 0.0);
            if self.progress_panel != ProgressPanelKind::Bag {
                self.progress_panel = ProgressPanelKind::Equip;
                self.panel_offset = (0.0, 0.0);
            }
        }
    }

    fn toggle_progress_panel(&mut self, kind: ProgressPanelKind) {
        if kind == ProgressPanelKind::Equip {
            self.toggle_character_info_panel();
            return;
        }
        self.loadout_open = false;
        self.town_map_open = false;
        if self.progress_panel == ProgressPanelKind::Shop {
            self.reset_shop_session();
        } else {
            self.confirm_repair_all = false;
        }
        self.panel_drag_anchor = None;
        self.panel_drag_is_char_info = false;
        if kind == ProgressPanelKind::Bag {
            if self.progress_panel == ProgressPanelKind::Bag {
                self.progress_panel = if self.character_info_open {
                    ProgressPanelKind::Equip
                } else {
                    ProgressPanelKind::None
                };
            } else {
                self.panel_offset = (0.0, 0.0);
                self.progress_panel = ProgressPanelKind::Bag;
            }
            return;
        }
        self.character_info_open = false;
        if self.progress_panel != kind {
            self.panel_offset = (0.0, 0.0);
        }
        self.progress_panel = if self.progress_panel == kind {
            ProgressPanelKind::None
        } else {
            kind
        };
    }

    fn toggle_loadout_panel(&mut self) {
        self.progress_panel = ProgressPanelKind::None;
        self.character_info_open = false;
        self.town_map_open = false;
        self.reset_shop_session();
        self.loadout_open = !self.loadout_open;
    }

    fn open_mail_panel(&mut self, effects: &mut Vec<SessionEffect>) {
        self.loadout_open = false;
        self.character_info_open = false;
        self.town_map_open = false;
        self.reset_shop_session();
        self.progress_panel = ProgressPanelKind::Mail;
        if self.mail_selected >= self.progress.mails.len() {
            self.mail_selected = 0;
        }
        if progress_rs::mark_mail_read(&mut self.progress, self.mail_selected) {
            effects.push(SessionEffect::Save);
        }
    }

    fn handle_hud_bottom_button(
        &mut self,
        button: HudBottomButton,
        effects: &mut Vec<SessionEffect>,
    ) {
        match button {
            HudBottomButton::Bag => self.toggle_progress_panel(ProgressPanelKind::Bag),
            HudBottomButton::Skill => self.toggle_loadout_panel(),
            HudBottomButton::Quest => self.toggle_progress_panel(ProgressPanelKind::Quest),
            HudBottomButton::CharacterInfo => self.toggle_progress_panel(ProgressPanelKind::Equip),
            HudBottomButton::CashShop => {
                self.active_hint = Some(("单机版暂不开放商城".to_string(), 2.2));
            }
            HudBottomButton::Mail => {
                if self.mode == ScreenMode::Town {
                    if self.progress_panel == ProgressPanelKind::Mail {
                        self.progress_panel = ProgressPanelKind::None;
                    } else {
                        self.open_mail_panel(effects);
                    }
                } else {
                    self.active_hint = Some(("返回城镇后可查看邮件".to_string(), 2.2));
                }
            }
            HudBottomButton::SystemMenu => {
                self.toggle_progress_panel(ProgressPanelKind::SystemMenu);
            }
        }
    }

    fn apply_town_npc_action(&mut self, action: TownNpcAction, effects: &mut Vec<SessionEffect>) {
        self.panel_offset = (0.0, 0.0);
        self.confirm_repair_all = false;
        if action != TownNpcAction::Shop {
            self.reset_shop_session();
        }
        match action {
            TownNpcAction::Quest => {
                self.progress_panel = ProgressPanelKind::Quest;
            }
            TownNpcAction::Loadout => {
                self.loadout_open = true;
            }
            TownNpcAction::Shop => {
                self.open_shop(render_rs::ShopKind::Town);
            }
            TownNpcAction::DanjiMenu => {
                self.progress_panel = ProgressPanelKind::DanjiMenu;
            }
            TownNpcAction::Bag => {
                self.progress_panel = ProgressPanelKind::Bag;
            }
            TownNpcAction::Mail => {
                self.open_mail_panel(effects);
            }
            TownNpcAction::Region => {
                self.mode = ScreenMode::Region;
            }
            TownNpcAction::Dialogue(npc_id) => {
                self.progress_panel = ProgressPanelKind::NpcDialogue(npc_id);
            }
        }
    }

    fn apply_panel_action(&mut self, action: PanelAction, effects: &mut Vec<SessionEffect>) {
        match action {
            PanelAction::Close => {
                if self.progress_panel == ProgressPanelKind::Bag && self.character_info_open {
                    self.progress_panel = ProgressPanelKind::Equip;
                } else {
                    self.loadout_open = false;
                    self.progress_panel = ProgressPanelKind::None;
                    self.character_info_open = false;
                }
                self.reset_shop_session();
            }
            PanelAction::CloseCharacterInfo => {
                self.character_info_open = false;
                if self.progress_panel == ProgressPanelKind::Equip {
                    self.progress_panel = ProgressPanelKind::None;
                }
            }
            PanelAction::SelectCharacterInfoTab(tab) => {
                self.character_info_tab = tab.min(2);
            }
            PanelAction::InteractSlot(idx) => {
                self.confirm_repair_all = false;
                if self.progress_panel == ProgressPanelKind::Shop
                    && (self.shop_mode != render_rs::ShopMode::Browse
                        || self.shop_kind != render_rs::ShopKind::Town)
                {
                    return;
                }
                self.interact_panel_slot(idx, effects);
                self.sync_equipment_to_player();
            }
            PanelAction::ToggleShopSellMode => {
                self.confirm_repair_all = false;
                if self.shop_mode == render_rs::ShopMode::Sell {
                    self.shop_mode = render_rs::ShopMode::Browse;
                    self.active_hint = Some(("已退出出售模式".to_string(), 1.5));
                } else {
                    self.shop_mode = render_rs::ShopMode::Sell;
                    self.active_hint = Some((
                        "出售模式：左键点击背包物品出售（Shift+左键整组），右键/Esc退出"
                            .to_string(),
                        2.8,
                    ));
                }
            }
            PanelAction::ShopBuy => {
                self.confirm_repair_all = false;
                if self.shop_mode != render_rs::ShopMode::Browse {
                    self.shop_mode = render_rs::ShopMode::Browse;
                    self.active_hint = Some(("已切换至购买模式".to_string(), 1.8));
                } else if !self.shop_buyback.is_empty() {
                    let last = self.shop_buyback.len() - 1;
                    self.try_buyback_slot(last, effects);
                } else {
                    self.active_hint = Some(("点击商品或已出售物品进行购买/回购".to_string(), 1.8));
                }
            }
            PanelAction::ToggleShopRepairMode => {
                self.confirm_repair_all = false;
                if self.shop_mode == render_rs::ShopMode::RepairSingle {
                    self.shop_mode = render_rs::ShopMode::Browse;
                    self.active_hint = Some(("已退出修理模式".to_string(), 1.5));
                } else {
                    self.shop_mode = render_rs::ShopMode::RepairSingle;
                    self.active_hint = Some((
                        "单件修理模式：左键点击受损装备修理，右键/Esc退出".to_string(),
                        2.5,
                    ));
                }
            }
            PanelAction::BuybackSlot(idx) => {
                self.confirm_repair_all = false;
                if self.shop_mode == render_rs::ShopMode::Browse {
                    self.try_buyback_slot(idx, effects);
                }
            }
            PanelAction::InteractBagSlot(idx) => {
                self.confirm_repair_all = false;
                let item_id = render_rs::bag_entries_for_tab(&self.progress, self.bag_tab)
                    .get(idx)
                    .map(|&(id, _)| id.to_string());
                if let Some(id) = item_id {
                    self.use_or_equip_bag_item(&id, effects);
                    self.sync_equipment_to_player();
                }
            }
            PanelAction::InteractEquipSlot(idx) => {
                self.confirm_repair_all = false;
                if let Some(&slot_key) = progress_rs::EQUIP_SLOTS.get(idx) {
                    if progress_rs::unequip(&mut self.progress, slot_key) {
                        self.sync_equipment_to_player();
                        effects.push(SessionEffect::Save);
                    }
                }
            }
            PanelAction::SalvageFirst => {
                self.confirm_repair_all = false;
                self.salvage_first_equipment(effects);
            }
            PanelAction::SelectBagTab(tab) => {
                self.bag_tab = tab.min(render_rs::BAG_TAB_LABELS.len() - 1);
                self.confirm_repair_all = false;
            }
            PanelAction::SortBag => {
                self.confirm_repair_all = false;
                let changed = self.progress.sort_inventory();
                if changed {
                    effects.push(SessionEffect::Save);
                }
                self.active_hint = Some(("物品栏已整理".to_string(), 1.6));
            }
            PanelAction::RepairAll => {
                self.shop_mode = render_rs::ShopMode::Browse;
                let needed = progress_rs::repair_all_cost(&self.progress);
                if needed == 0 {
                    self.confirm_repair_all = false;
                    self.active_hint = Some(("缺少需要修理的装备".to_string(), 2.0));
                } else if self.progress.gold < needed {
                    self.confirm_repair_all = false;
                    self.active_hint = Some((format!("金币不足，全部修理需要 {needed} 金币"), 2.0));
                } else if !self.confirm_repair_all {
                    self.confirm_repair_all = true;
                    self.active_hint = Some((
                        format!("再次点击[确认修?]花费 {needed} 金币修理全部装备"),
                        3.0,
                    ));
                } else {
                    self.confirm_repair_all = false;
                    if let Some(cost) = progress_rs::repair_all(&mut self.progress) {
                        self.sync_equipment_to_player();
                        self.active_hint = Some((format!("全部装备已修理，花费 {cost} 金币"), 2.2));
                        effects.push(SessionEffect::Save);
                    }
                }
            }
            PanelAction::SellBagSlot(idx) => {
                self.confirm_repair_all = false;
                if let Some(id) = render_rs::resolve_sell_bag_slot(&self.progress, idx) {
                    self.try_sell_bag_item(&id, effects);
                }
            }
            PanelAction::RepairEquipSlot(idx) => {
                self.confirm_repair_all = false;
                self.repair_equip_slot(idx, effects);
            }
            PanelAction::BuyDanjiPot => {
                self.confirm_repair_all = false;
                let pot_seed = self
                    .state
                    .seed
                    .wrapping_add(self.progress.gold)
                    .wrapping_add(self.records.runs);
                if let Some(item_id) = progress_rs::buy_danji_pot(&mut self.progress, pot_seed) {
                    let name = progress_rs::item_spec(item_id)
                        .map(|s| s.name)
                        .unwrap_or(item_id);
                    self.active_hint = Some((format!("火罐开出装备：{name}！"), 2.5));
                    effects.push(SessionEffect::Save);
                } else {
                    self.active_hint = Some((
                        format!(
                            "金币不足，购买罐子需要 {} 金币",
                            progress_rs::DANJI_POT_PRICE
                        ),
                        2.0,
                    ));
                }
            }
            PanelAction::DanjiDialog => {
                self.confirm_repair_all = false;
                self.progress_panel = ProgressPanelKind::None;
                self.active_hint = Some((format!("火罐：「{}」", render_rs::DANJI_GREETING), 3.0));
            }
            PanelAction::DanjiOpenShop => {
                self.open_shop(render_rs::ShopKind::Town);
            }
            PanelAction::DanjiOpenQuest => {
                self.confirm_repair_all = false;
                self.progress_panel = ProgressPanelKind::Quest;
            }
            PanelAction::SelectLoadoutSlot(slot) => {
                if slot < loadout_rs::SLOT_COUNT {
                    self.loadout_slot = slot;
                }
            }
            PanelAction::AssignLoadoutSkill(skill_idx) => {
                if let Some(skill_id) = TABLES.skill_order.get(skill_idx) {
                    self.loadout = loadout_rs::assign(
                        &self.loadout,
                        self.loadout_slot,
                        Some(skill_id.as_str()),
                    );
                    effects.push(SessionEffect::Save);
                }
            }
            PanelAction::CycleLoadoutSkill(delta) => self.cycle_loadout_skill(delta, effects),
            PanelAction::ToggleBgm => self.toggle_bgm(effects),
            PanelAction::ToggleSfx => {
                self.sfx_enabled = !self.sfx_enabled;
                self.active_hint = Some((
                    if self.sfx_enabled {
                        "游戏音效: 开启".to_string()
                    } else {
                        "游戏音效: 关闭".to_string()
                    },
                    2.0,
                ));
                effects.push(SessionEffect::SetSfxEnabled(self.sfx_enabled));
            }
            PanelAction::ReturnToTitle => {
                self.progress_panel = ProgressPanelKind::None;
                self.loadout_open = false;
                self.town_map_open = false;
                self.confirm_repair_all = false;
                self.paused = false;
                self.show_help = false;
                self.reward = None;
                self.drag_payload = None;
                self.held_keys.clear();
                self.restore_player_on_town_return();
                self.mode = ScreenMode::Title;
            }
            PanelAction::SelectMail(idx) => {
                if idx < self.progress.mails.len() {
                    self.mail_selected = idx;
                    if progress_rs::mark_mail_read(&mut self.progress, idx) {
                        effects.push(SessionEffect::Save);
                    }
                }
            }
            PanelAction::ClaimMailAttachment => {
                if let Some(claimed) =
                    progress_rs::claim_mail_attachment(&mut self.progress, self.mail_selected)
                {
                    let mut parts = Vec::new();
                    if claimed.gold > 0 {
                        parts.push(format!("{} 金币", claimed.gold));
                    }
                    for (id, cnt) in &claimed.items {
                        let name = progress_rs::item_spec(id).map(|s| s.name).unwrap_or(id);
                        parts.push(format!("{name} x{cnt}"));
                    }
                    self.active_hint = Some((format!("已领取邮件附件：{}", parts.join("、")), 2.6));
                    effects.push(SessionEffect::Save);
                } else if !self.progress.mails.is_empty() {
                    self.active_hint = Some(("该邮件没有可领取的附件".to_string(), 2.0));
                }
            }
            PanelAction::DeleteSelectedMail => {
                if progress_rs::delete_mail(&mut self.progress, self.mail_selected) {
                    if self.mail_selected >= self.progress.mails.len() {
                        self.mail_selected = self.progress.mails.len().saturating_sub(1);
                    }
                    if !self.progress.mails.is_empty() {
                        let _ = progress_rs::mark_mail_read(&mut self.progress, self.mail_selected);
                    }
                    self.active_hint = Some(("已删除邮件".to_string(), 1.8));
                    effects.push(SessionEffect::Save);
                } else if self
                    .progress
                    .mails
                    .get(self.mail_selected)
                    .is_some_and(|m| m.has_unclaimed_attachment())
                {
                    self.active_hint = Some(("请先领取附件后再删除邮件".to_string(), 2.2));
                }
            }
        }
    }

    fn cycle_loadout_skill(&mut self, delta: isize, effects: &mut Vec<SessionEffect>) {
        let order = &TABLES.skill_order;
        if order.is_empty() {
            return;
        }
        let cur = self
            .loadout
            .get(self.loadout_slot)
            .and_then(|s| s.as_deref());
        let cur_idx = cur
            .and_then(|id| order.iter().position(|s| s == id))
            .unwrap_or(0) as isize;
        let len = order.len() as isize;
        let next_idx = (cur_idx + delta).rem_euclid(len) as usize;
        let next_id = order[next_idx].as_str();
        self.loadout = loadout_rs::assign(&self.loadout, self.loadout_slot, Some(next_id));
        effects.push(SessionEffect::Save);
    }

    fn salvage_first_equipment(&mut self, effects: &mut Vec<SessionEffect>) {
        if !matches!(
            self.progress_panel,
            ProgressPanelKind::Bag | ProgressPanelKind::Equip | ProgressPanelKind::Shop
        ) {
            return;
        }
        let target_id = self
            .progress
            .items
            .iter()
            .find(|(id, &cnt)| {
                cnt > 0
                    && progress_rs::item_spec(id)
                        .is_some_and(|sp| sp.category == progress_rs::ItemCategory::Equipment)
            })
            .map(|(id, _)| id.clone());
        if let Some(id) = target_id {
            if progress_rs::salvage(&mut self.progress, &id).is_some() {
                effects.push(SessionEffect::Save);
            }
        }
    }

    fn try_sell_bag_item(&mut self, item_id: &str, effects: &mut Vec<SessionEffect>) {
        self.try_sell_bag_item_qty(item_id, 1, effects);
    }

    fn try_sell_bag_item_qty(&mut self, item_id: &str, qty: u32, effects: &mut Vec<SessionEffect>) {
        let name = progress_rs::item_spec(item_id)
            .map(|s| s.name)
            .unwrap_or(item_id);
        match progress_rs::try_sell_item_qty(&mut self.progress, item_id, qty) {
            Ok((sold_qty, total_gold)) => {
                self.shop_buyback.push(progress_rs::BuybackEntry {
                    item_id: item_id.to_string(),
                    count: sold_qty,
                    total_gold,
                });
                let msg = if sold_qty > 1 {
                    format!("已出售 {name} x{sold_qty}，获得 {total_gold} 金币")
                } else {
                    format!("已出售 {name}，获得 {total_gold} 金币")
                };
                self.active_hint = Some((msg, 2.2));
                effects.push(SessionEffect::Save);
            }
            Err(progress_rs::SellError::UnsellableResurrectCoin) => {
                self.active_hint = Some(("复活币不可出售".to_string(), 2.2));
            }
            Err(progress_rs::SellError::UnsellableQuestItem) => {
                self.active_hint = Some((format!("任务物品 {name} 不可出售"), 2.2));
            }
            Err(progress_rs::SellError::UnknownItem | progress_rs::SellError::NotInBag) => {}
        }
    }

    fn try_buyback_slot(&mut self, idx: usize, effects: &mut Vec<SessionEffect>) {
        let Some(entry) = self.shop_buyback.get(idx).cloned() else {
            return;
        };
        let name = progress_rs::item_spec(&entry.item_id)
            .map(|s| s.name)
            .unwrap_or(entry.item_id.as_str());
        if progress_rs::try_buyback(&mut self.progress, &entry) {
            self.shop_buyback.remove(idx);
            let msg = if entry.count > 1 {
                format!(
                    "已回购 {name} x{}，花费 {} 金币",
                    entry.count, entry.total_gold
                )
            } else {
                format!("已回购 {name}，花费 {} 金币", entry.total_gold)
            };
            self.active_hint = Some((msg, 2.2));
            effects.push(SessionEffect::Save);
        } else {
            self.active_hint = Some((
                format!("金币不足，回购 {name} 需要 {} 金币", entry.total_gold),
                2.0,
            ));
        }
    }

    fn repair_equip_slot(&mut self, idx: usize, effects: &mut Vec<SessionEffect>) {
        if let Some(&slot) = progress_rs::EQUIP_SLOTS.get(idx) {
            let cost = progress_rs::repair_cost_slot(&self.progress, slot);
            if cost == 0 {
                self.active_hint = Some(("该部位耐久已满，无需修理".to_string(), 1.8));
            } else if let Some(paid) = progress_rs::repair_slot(&mut self.progress, slot) {
                self.sync_equipment_to_player();
                self.active_hint = Some((format!("单件修理完成，花费 {paid} 金币"), 2.2));
                effects.push(SessionEffect::Save);
            } else {
                self.active_hint = Some((format!("金币不足，单件修理需要 {cost} 金币"), 2.0));
            }
        }
    }

    fn push_reward_open_sfx(&self, effects: &mut Vec<SessionEffect>) {
        if !self.sfx_enabled {
            return;
        }
        effects.push(SessionEffect::PlaySounds(vec![SoundEvent {
            kind: "rewardOpen".to_string(),
            x: self.state.player.x,
            z: self.state.player.z,
            t: self.state.time,
            enemy_type: None,
            attack_kind: None,
            skill_id: None,
            stage: None,
            native_object: None,
            enemy_id: None,
        }]));
    }

    fn claim_reward_prize(&mut self, effects: &mut Vec<SessionEffect>) {
        let prize = self.reward.as_mut().and_then(take_prize);
        if let Some(prize) = prize {
            self.push_reward_open_sfx(effects);
            progress_rs::add_item(&mut self.progress, &prize.item_id, 1);
            progress_rs::add_gold(&mut self.progress, i64::from(prize.gold));
            effects.push(SessionEffect::Save);
        }
    }

    fn handle_digit(&mut self, idx: usize, effects: &mut Vec<SessionEffect>) {
        if self.mode == ScreenMode::Playing && self.state.victory && !self.state.post_clear {
            if let Some(ref mut rw) = self.reward {
                if idx < 4 && pick_reward(rw, idx) {
                    self.claim_reward_prize(effects);
                }
                return;
            }
        }
        if self.loadout_open {
            if idx < loadout_rs::SLOT_COUNT {
                self.loadout_slot = idx;
            }
            return;
        }
        if self.mode == ScreenMode::Playing
            && self.progress_panel == ProgressPanelKind::None
            && !self.paused
            && !self.show_help
            && idx < 6
        {
            if try_use_consumable_slot(&mut self.state, &mut self.progress, idx) {
                effects.push(SessionEffect::Save);
            }
            return;
        }
        self.interact_panel_slot(idx, effects);
        self.sync_equipment_to_player();
    }

    fn use_or_equip_bag_item(&mut self, id: &str, effects: &mut Vec<SessionEffect>) {
        if id == "resurrectCoin" {
            return;
        }
        if let Some(eff) = progress_rs::use_item(&mut self.progress, id) {
            if self.mode == ScreenMode::Playing && !self.state.defeat {
                self.state.player.hp =
                    (self.state.player.hp + f64::from(eff.hp)).min(self.state.player.max_hp);
                self.state.player.mp =
                    (self.state.player.mp + f64::from(eff.mp)).min(self.state.player.max_mp);
            }
            effects.push(SessionEffect::Save);
        } else {
            match progress_rs::try_equip(
                &mut self.progress,
                id,
                "berserker",
                self.state.player.level.max(1),
            ) {
                Ok(()) => effects.push(SessionEffect::Save),
                Err(err) => {
                    if progress_rs::item_spec(id)
                        .is_some_and(|s| s.category == progress_rs::ItemCategory::Equipment)
                    {
                        self.active_hint = Some((progress_rs::format_equip_error(id, &err), 2.8));
                    }
                }
            }
        }
    }

    fn interact_panel_slot(&mut self, slot_idx: usize, effects: &mut Vec<SessionEffect>) {
        let Some(target) = render_rs::resolve_panel_slot(
            self.progress_panel,
            &self.progress,
            self.bag_tab,
            slot_idx,
        ) else {
            return;
        };
        match target {
            render_rs::PanelSlotTarget::BagItem(id) => {
                self.use_or_equip_bag_item(&id, effects);
            }
            render_rs::PanelSlotTarget::Quest(quest_id) => {
                let Some(q) = progress_rs::quest_spec(quest_id) else {
                    return;
                };
                if progress_rs::accept(&mut self.progress, q.id) {
                    progress_rs::sync_collect_quests(&mut self.progress);
                    self.active_hint = Some((format!("已接受任务：{}", q.title), 2.2));
                    effects.push(SessionEffect::Save);
                } else {
                    let reward = if q.id == "repairMagicCircle" {
                        progress_rs::turn_in_sharan_quest(&mut self.progress)
                    } else {
                        progress_rs::turn_in(&mut self.progress, q.id)
                    };
                    if let Some(rw) = reward {
                        let leveled = core_rs::combat::grant_xp(&mut self.state, rw.xp);
                        if leveled > 0 {
                            self.sync_equipment_to_player();
                        }
                        self.active_hint = Some((
                            format!("完成[{}]！获得 {} 经验 / {} 金币", q.title, rw.xp, rw.gold),
                            2.8,
                        ));
                        effects.push(SessionEffect::Save);
                    }
                }
            }
            render_rs::PanelSlotTarget::EquipSlot(slot) => {
                if progress_rs::unequip(&mut self.progress, slot) {
                    effects.push(SessionEffect::Save);
                }
            }
            render_rs::PanelSlotTarget::ShopItem(item_id) => {
                let Some(it) = progress_rs::item_spec(item_id) else {
                    return;
                };
                if self.progress.gold >= it.price {
                    progress_rs::add_gold(&mut self.progress, -i64::from(it.price));
                    progress_rs::add_item(&mut self.progress, it.id, 1);
                    effects.push(SessionEffect::Save);
                }
            }
        }
    }

    fn reset_classic_inputs(&mut self) {
        self.pending_tap_left = 0;
        self.pending_tap_right = 0;
        self.cmd_upslash_timer = 0.0;
    }

    fn take_classic_input(&mut self, dt: f64) -> Input {
        self.cmd_upslash_timer = (self.cmd_upslash_timer - dt).max(0.0);
        let mut inp = Input {
            left: self.held_keys.contains(&SessionKey::ArrowLeft),
            right: self.held_keys.contains(&SessionKey::ArrowRight),
            up: self.held_keys.contains(&SessionKey::ArrowUp),
            down: self.held_keys.contains(&SessionKey::ArrowDown),
            jump: self.held_keys.contains(&SessionKey::KeyC)
                || self.held_keys.contains(&SessionKey::Space),
            attack: self.held_keys.contains(&SessionKey::KeyX),
            command_z: self.held_keys.contains(&SessionKey::KeyZ),
            tap_left: std::mem::take(&mut self.pending_tap_left),
            tap_right: std::mem::take(&mut self.pending_tap_right),
            ..Input::default()
        };
        for (i, key) in SKILL_SLOT_KEYS.iter().enumerate() {
            if self.held_keys.contains(key) {
                if let Some(Some(sid)) = self.loadout.get(i) {
                    inp.set_skill(sid, true);
                }
            }
        }
        if self.held_keys.contains(&SessionKey::KeyZ) || self.cmd_upslash_timer > 0.0 {
            inp.set_skill("upSlash", true);
            if self.cmd_upslash_timer > 0.0 {
                inp.attack = false;
            }
        }
        if self.held_keys.contains(&SessionKey::KeyV) {
            inp.set_skill("hellbenter", true);
        }
        inp
    }
}

pub fn try_resurrect_on_defeat(state: &mut State, progress: &mut ProgressProfile) -> bool {
    if !state.defeat && !state.player.dead {
        return false;
    }
    if progress_rs::consumable_count(progress, "resurrectCoin") == 0 {
        return false;
    }
    if core_rs::combat::resurrect_player(state) {
        progress_rs::consume_resurrect_coin(progress);
        return true;
    }
    false
}

pub fn try_use_consumable_slot(
    state: &mut State,
    progress: &mut ProgressProfile,
    slot_idx: usize,
) -> bool {
    let Some(&Some(item_id)) = progress_rs::CONSUMABLE_QUICKBAR_SLOTS.get(slot_idx) else {
        return false;
    };
    if item_id == "resurrectCoin" {
        return try_resurrect_on_defeat(state, progress);
    }
    if state.defeat || state.player.dead {
        return false;
    }
    if state.player.consumable_cooldowns[slot_idx] > 0.0 {
        return false;
    }
    if progress_rs::consumable_count(progress, item_id) == 0 {
        return false;
    }
    let Some(spec) = progress_rs::item_spec(item_id) else {
        return false;
    };
    if core_rs::combat::apply_consumable_effect(
        state,
        slot_idx,
        spec.name,
        f64::from(spec.hp),
        f64::from(spec.mp),
    ) {
        progress_rs::use_item(progress, item_id);
        return true;
    }
    false
}

pub fn should_play_chest_open_sfx(
    prev: reward_rs::RewardPhase,
    next: reward_rs::RewardPhase,
) -> bool {
    prev == reward_rs::RewardPhase::Chest && next == reward_rs::RewardPhase::Cards
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_rs::town::TownZone;

    #[test]
    fn test_alt_enter_fullscreen_toggle_detection() {
        let mut held = HashSet::new();
        assert!(!is_fullscreen_toggle(SessionKey::Enter, &held));

        held.insert(SessionKey::AltLeft);
        assert!(is_fullscreen_toggle(SessionKey::Enter, &held));
        assert!(is_fullscreen_toggle(SessionKey::NumpadEnter, &held));
        assert!(!is_fullscreen_toggle(SessionKey::Space, &held));

        held.clear();
        held.insert(SessionKey::AltRight);
        assert!(is_fullscreen_toggle(SessionKey::Enter, &held));
    }

    #[test]
    fn training_title_button_opens_a_room_with_one_enemy_and_escape_returns_to_title() {
        let mut session = GameSession::default_headless();
        session.on_mouse_down(740.0, 520.0);
        assert_eq!(session.state.room.as_ref().unwrap().name, "灰灯训练房");
        assert_eq!(session.state.enemies.len(), 1);
        assert!(session.state.dungeon.is_none());
        assert!(session.state.player.on_ground);

        session.on_key(SessionKey::Escape, true);
        assert_eq!(session.mode, ScreenMode::Title);

        session.on_key(SessionKey::Enter, true);
        assert_eq!(session.mode, ScreenMode::Town);
    }

    #[test]
    fn training_view_switch_preserves_ground_positions_and_changes_controls() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        let player_at = |s: &GameSession| (s.state.player.x, s.state.player.z);
        let enemy_at = |s: &GameSession| (s.state.enemies[0].x, s.state.enemies[0].z);
        let start = player_at(&session);
        let guard = enemy_at(&session);
        let elapsed = session.state.time;

        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, true); // OS repeat is still the same press.
        session.on_key(SessionKey::Tab, false);
        assert_eq!(player_at(&session), start);
        assert_eq!(enemy_at(&session), guard);
        assert_eq!(session.state.time, elapsed);

        session.on_key(SessionKey::ArrowUp, true);
        for _ in 0..15 {
            session.tick(DT);
        }
        session.on_key(SessionKey::ArrowUp, false);
        let deeper = player_at(&session);
        assert_eq!(deeper.0, start.0);
        assert!(deeper.1 > start.1);

        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(player_at(&session), deeper);
        assert_eq!(enemy_at(&session), guard);
        session.on_key(SessionKey::KeyW, true);
        for _ in 0..15 {
            session.tick(DT);
        }
        assert!(session.state.player.x > deeper.0 && session.state.player.z > deeper.1);
        assert_eq!(enemy_at(&session), guard);
    }

    #[test]
    fn training_switch_consumes_held_3d_movement_until_repressed_in_2d() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        session.loadout = loadout_rs::assign(&session.loadout, 0, Some("upSlash"));
        session.on_key(SessionKey::KeyA, true);
        session.tick(DT);

        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        session.on_key(SessionKey::KeyA, true); // OS repeat must stay consumed.
        session.tick(DT);
        assert!(session.state.player.skill_id.is_none());

        session.on_key(SessionKey::KeyA, false);
        session.on_key(SessionKey::KeyA, true);
        session.tick(DT);
        assert_eq!(session.state.player.skill_id.as_deref(), Some("upSlash"));
    }

    #[test]
    fn training_switch_consumes_held_2d_arrows_until_repressed_in_3d() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        let saved_camera = session.training.as_ref().unwrap().camera;
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);

        session.on_key(SessionKey::ArrowRight, true);
        session.tick(DT);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        session.on_key(SessionKey::ArrowRight, true);
        session.tick(DT);
        assert_eq!(session.training.as_ref().unwrap().camera, saved_camera);

        session.on_key(SessionKey::ArrowRight, false);
        session.on_key(SessionKey::ArrowRight, true);
        session.tick(DT);
        assert!(session.training.as_ref().unwrap().camera.yaw > saved_camera.yaw);
    }

    #[test]
    fn training_switch_keeps_queued_space_and_consumes_queued_classic_jump() {
        for shared_jump in [false, true] {
            let mut session = GameSession::default_headless();
            session.on_key(SessionKey::F5, true);
            session.on_key(SessionKey::Tab, true);
            session.on_key(SessionKey::Tab, false);
            if shared_jump {
                session.on_key(SessionKey::Space, true);
                session.on_key(SessionKey::Space, false);
            }
            session.on_key(SessionKey::KeyC, true);
            session.on_key(SessionKey::Tab, true);
            session.on_key(SessionKey::Tab, false);
            session.tick(DT);
            assert_eq!(session.state.player.on_ground, !shared_jump);
        }
    }

    #[test]
    fn training_switch_keeps_an_active_channel_until_its_slot_key_is_released() {
        let mut switched = GameSession::default_headless();
        let mut control = GameSession::default_headless();
        for session in [&mut switched, &mut control] {
            session.on_key(SessionKey::F5, true);
            session.on_key(SessionKey::Tab, true);
            session.on_key(SessionKey::Tab, false);
            session.loadout = loadout_rs::assign(&session.loadout, 0, Some("bloodyRave"));
            session.on_key(SessionKey::KeyA, true);
            session.tick(DT);
            assert_eq!(session.state.player.skill_id.as_deref(), Some("bloodyRave"));
        }

        for frame in 0..100 {
            if matches!(frame, 0 | 65 | 75) {
                switched.on_key(SessionKey::Tab, true);
                switched.on_key(SessionKey::Tab, false);
            }
            switched.tick(DT);
            control.tick(DT);
            assert_eq!(
                switched.state.player.skill_timer,
                control.state.player.skill_timer
            );
            assert_eq!(switched.state.player.channel_released_at, None);
        }

        for session in [&mut switched, &mut control] {
            session.on_key(SessionKey::KeyA, false);
        }
        // Once lifted, the old channel key cannot be reattached in 3D.
        switched.on_key(SessionKey::KeyA, true);
        switched.tick(DT);
        control.tick(DT);
        assert!(switched.state.player.channel_released_at.is_some());
        assert_eq!(
            switched.state.player.channel_released_at,
            control.state.player.channel_released_at
        );
        assert_eq!(
            switched.state.player.skill_timer,
            control.state.player.skill_timer
        );
    }

    #[test]
    fn training_switch_in_midair_follows_the_same_trajectory_and_landing() {
        let mut switching = GameSession::default_headless();
        let mut control = GameSession::default_headless();
        for session in [&mut switching, &mut control] {
            session.on_key(SessionKey::F5, true);
            session.on_key(SessionKey::Tab, true);
            session.on_key(SessionKey::Tab, false);
            session.on_key(SessionKey::KeyC, true);
            session.on_key(SessionKey::KeyC, false);
        }
        let landing = (
            control.state.player.x,
            ARENA_GROUND_Y,
            control.state.player.z,
        );

        for frame in 0..70 {
            if frame == 8 || frame == 34 {
                assert!(!switching.state.player.on_ground);
                switching.on_key(SessionKey::Tab, true);
                switching.on_key(SessionKey::Tab, false);
                assert_eq!(switching.state.player.y, control.state.player.y);
            }
            switching.tick(DT);
            control.tick(DT);
            assert_eq!(switching.state.player.y, control.state.player.y);
        }
        assert!(switching.state.player.on_ground);
        let player = &switching.state.player;
        assert_eq!((player.x, player.y, player.z), landing);
    }

    #[test]
    fn training_classic_slash_requires_depth_alignment_and_switch_preserves_the_hit() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        let hp_before = session.state.enemies[0].hp;

        let hold = |s: &mut GameSession, key, frames| {
            s.on_key(key, true);
            for _ in 0..frames {
                s.tick(DT);
            }
            s.on_key(key, false);
        };
        hold(&mut session, SessionKey::ArrowRight, 53);
        hold(&mut session, SessionKey::KeyX, 1);
        assert!(session.state.stats.swings > 0);
        for _ in 0..42 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, hp_before);

        hold(&mut session, SessionKey::ArrowUp, 30);
        hold(&mut session, SessionKey::KeyX, 1);
        for _ in 0..30 {
            session.tick(DT);
            if session.state.enemies[0].hp < hp_before {
                break;
            }
        }
        let outcome = |s: &GameSession| {
            (
                s.state.player.hp,
                s.state.enemies[0].hp,
                s.state.enemies[0].hurt_timer,
                s.state.player.combo_timer,
                s.state.stats.combo_hits,
            )
        };
        let hit = outcome(&session);
        assert!(hit.1 < hp_before && hit.2 > 0.0 && hit.3 > 0.0);
        assert_eq!(hit.4, 1);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(outcome(&session), hit);

        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, hit.1);
        assert!(session.state.enemies[0].hurt_timer < hit.2);

        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        hold(&mut session, SessionKey::KeyZ, 2);
        let cooldown = session.state.player.skill_cooldowns["upSlash"];
        assert!(cooldown > 0.0);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(session.state.player.skill_cooldowns["upSlash"], cooldown);
        session.tick(DT);
        assert!(session.state.player.skill_cooldowns["upSlash"] < cooldown);
    }

    #[test]
    fn training_switch_keeps_a_ground_drop_and_the_room_clear() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        session.on_key(SessionKey::ArrowUp, true);
        for _ in 0..30 {
            session.tick(DT);
        }
        session.on_key(SessionKey::ArrowUp, false);

        for _ in 0..1_800 {
            if session.state.room.as_ref().unwrap().cleared {
                break;
            }
            let guard = &session.state.enemies[0];
            let alive = guard.hp > 0.0;
            let approach = alive && guard.x - session.state.player.x > 64.0;
            session.on_key(SessionKey::ArrowRight, approach);
            session.on_key(SessionKey::KeyX, alive && !approach);
            session.tick(DT);
        }
        session.on_key(SessionKey::ArrowRight, false);
        session.on_key(SessionKey::KeyX, false);
        assert!(session.state.room.as_ref().unwrap().cleared);
        assert_eq!(session.state.stats.rooms, 1);
        let ground_drop = |s: &GameSession| {
            let loot = s
                .state
                .pickups
                .iter()
                .find(|drop| drop.kind == "loot")
                .unwrap();
            (loot.name.clone(), loot.x, loot.y, loot.z, loot.life)
        };
        let drop_before = ground_drop(&session);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(ground_drop(&session), drop_before);
        assert!(session.state.room.as_ref().unwrap().cleared);

        for _ in 0..20 {
            session.tick(DT);
        }
        let drop_after = ground_drop(&session);
        assert_eq!(
            (&drop_after.0, drop_after.1, drop_after.2, drop_after.3),
            (&drop_before.0, drop_before.1, drop_before.2, drop_before.3)
        );
        assert!(drop_after.4 < drop_before.4);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(ground_drop(&session), drop_after);
        assert!(session.state.room.as_ref().unwrap().cleared);
        assert_eq!(session.state.stats.rooms, 1);
    }

    #[test]
    fn training_ground_movement_can_circle_from_front_to_behind_enemy() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        let enemy_x = session.state.enemies[0].x;
        let enemy_z = session.state.enemies[0].z;
        assert!(session.state.player.x < enemy_x);
        assert!(session.state.player.z < enemy_z);

        for (key, ticks) in [
            (SessionKey::KeyD, 90),
            (SessionKey::KeyW, 123),
            (SessionKey::KeyA, 55),
        ] {
            session.on_key(key, true);
            for _ in 0..ticks {
                session.tick(DT);
            }
            session.on_key(key, false);
        }
        assert!(session.state.player.x > enemy_x);
        assert!(session.state.player.z > enemy_z);
        assert_eq!(session.state.enemies[0].x, enemy_x);
        assert_eq!(session.state.enemies[0].z, enemy_z);
    }

    #[test]
    fn training_jump_survives_a_quick_key_tap_and_lands_on_the_same_ground_band() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        let landing_spot = (session.state.player.x, session.state.player.z);
        session.on_key(SessionKey::Space, true);
        session.on_key(SessionKey::Space, false);
        for _ in 0..12 {
            session.tick(DT);
        }
        assert!(!session.state.player.on_ground);
        assert!(session.state.player.y < ARENA_GROUND_Y - 50.0);
        for _ in 0..60 {
            session.tick(DT);
        }
        assert!(session.state.player.on_ground);
        assert_eq!(session.state.player.y, ARENA_GROUND_Y);
        assert_eq!(
            (session.state.player.x, session.state.player.z),
            landing_spot
        );
    }

    #[test]
    fn character_inspection_freezes_an_airborne_fight_and_escape_resumes_it() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        session.on_key(SessionKey::KeyI, true);
        session.on_key(SessionKey::KeyI, false);
        let training = session.training.as_ref().unwrap();
        assert_eq!(training.view, TrainingView::TwoD);
        assert!(training.inspection.is_none());
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        session.on_key(SessionKey::Space, true);
        session.on_key(SessionKey::Space, false);
        for _ in 0..8 {
            session.tick(DT);
        }
        assert!(!session.state.player.on_ground);
        let frozen = (session.state.time, session.state.player.y);

        session.on_key(SessionKey::KeyI, true);
        session.on_key(SessionKey::KeyI, false);
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
        assert_eq!(
            session.training.as_ref().unwrap().view,
            TrainingView::ThreeD
        );
        session.on_key(SessionKey::KeyW, true);
        session.on_key(SessionKey::Space, true);
        session.on_key(SessionKey::Space, false);
        for _ in 0..120 {
            session.tick(DT);
        }
        assert_eq!((session.state.time, session.state.player.y), frozen);

        session.on_key(SessionKey::Escape, true);
        session.on_key(SessionKey::Escape, true);
        session.on_key(SessionKey::Escape, false);
        assert!(session.training.as_ref().unwrap().inspection.is_none());
        session.tick(DT);
        assert_eq!(session.mode, ScreenMode::Training);
        assert!(session.state.time > frozen.0);
        assert!(session.state.player.y < frozen.1);
        for _ in 0..64 {
            session.tick(DT);
        }
        assert!(session.state.player.on_ground);
    }

    #[test]
    fn character_inspection_frames_each_part_and_orbits_without_changing_the_battle_camera() {
        use render_rs::training::InspectionFocus;

        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        session.on_key(SessionKey::ArrowRight, true);
        session.tick(DT);
        session.on_key(SessionKey::ArrowRight, false);
        let battle_camera = session.training.as_ref().unwrap().camera;
        session.on_key(SessionKey::KeyI, true);
        session.on_key(SessionKey::KeyI, false);
        let current_view =
            |session: &GameSession| session.training.as_ref().unwrap().inspection.unwrap();
        for (key, focus) in [
            (SessionKey::Digit2, InspectionFocus::Face),
            (SessionKey::Digit3, InspectionFocus::FreeHand),
            (SessionKey::Digit3, InspectionFocus::WeaponHand),
            (SessionKey::Digit4, InspectionFocus::Weapon),
            (SessionKey::Digit5, InspectionFocus::Armor),
            (SessionKey::Digit6, InspectionFocus::Boots),
            (SessionKey::Digit1, InspectionFocus::Whole),
        ] {
            session.on_key(key, true);
            session.on_key(key, false);
            assert_eq!(current_view(&session).focus, focus);
        }

        let initial = current_view(&session);
        for key in [
            SessionKey::ArrowRight,
            SessionKey::ArrowUp,
            SessionKey::KeyQ,
            SessionKey::KeyD,
        ] {
            session.on_key(key, true);
        }
        // At 1.65 radians per second this crosses the front, side and back.
        for _ in 0..173 {
            session.tick(DT);
        }
        let orbited = current_view(&session);
        assert!(orbited.camera.yaw < initial.camera.yaw);
        assert!(orbited.camera.pitch > initial.camera.pitch);
        assert!(orbited.camera.distance < 1.0);
        assert_ne!(orbited.pan, [0.0; 3]);
        session.on_key(SessionKey::KeyI, true);
        session.on_key(SessionKey::KeyI, false);
        session.tick(DT);
        assert!(session.training.as_ref().unwrap().inspection.is_none());
        assert_eq!(session.training.as_ref().unwrap().camera, battle_camera);
    }

    #[test]
    fn training_camera_orbits_and_zooms_without_moving_the_player() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        let origin = (session.state.player.x, session.state.player.z);
        let initial = session.training.as_ref().unwrap().camera;
        for key in [
            SessionKey::ArrowRight,
            SessionKey::ArrowUp,
            SessionKey::KeyQ,
        ] {
            session.on_key(key, true);
        }
        session.tick(DT);
        let first = session.training.as_ref().unwrap().camera;
        for _ in 0..25 {
            session.tick(DT);
        }
        let later = session.training.as_ref().unwrap().camera;
        assert!(initial.yaw < first.yaw && first.yaw < later.yaw);
        assert!(initial.pitch < first.pitch && first.pitch < later.pitch);
        assert!(initial.distance > first.distance && first.distance > later.distance);
        assert_eq!((session.state.player.x, session.state.player.z), origin);

        for key in [
            SessionKey::ArrowRight,
            SessionKey::ArrowUp,
            SessionKey::KeyQ,
        ] {
            session.on_key(key, false);
        }
        session.tick(DT);
        assert_eq!(session.training.as_ref().unwrap().camera, later);
    }

    #[test]
    fn test_title_to_town_to_region_to_dungeon_flow() {
        let mut session = GameSession::default_headless();
        assert_eq!(session.mode, ScreenMode::Title);

        // Press Space on title -> enters 赫顿玛尔 SeriaRoom
        let _ = session.on_key(SessionKey::Space, true);
        assert_eq!(session.mode, ScreenMode::Town);
        let effs = session.tick(DT);
        assert!(effs
            .iter()
            .any(|e| matches!(e, SessionEffect::SyncBgmFile("assets/music/gate_new.ogg"))));

        // Press N in town -> toggles 城镇地图, Escape closes it before leaving town
        let _ = session.on_key(SessionKey::KeyN, true);
        assert!(session.town_map_open);
        let _ = session.on_key(SessionKey::Escape, true);
        assert!(!session.town_map_open);
        assert_eq!(session.mode, ScreenMode::Town);

        // Escape in town (with no modal open) -> stays in Town (no accidental Region jump)
        let _ = session.on_key(SessionKey::Escape, true);
        assert_eq!(session.mode, ScreenMode::Town);

        // Stand at Gran Floris west gate in Plaza and press Space -> opens 地区地图
        session.town.zone = TownZone::Plaza;
        session.town.x = 100.0;
        session.town.z = 30.0;
        let _ = session.on_key(SessionKey::Space, true);
        assert_eq!(session.mode, ScreenMode::Region);

        // Enter in region -> starts default 关卡
        let _ = session.on_key(SessionKey::Enter, true);
        assert_eq!(session.mode, ScreenMode::Playing);
        assert_eq!(session.state.stage_id, DEFAULT_STAGE);
    }

    #[test]
    fn test_quest_turn_in_grants_xp_and_triggers_level_up() {
        let mut session = GameSession::default_headless();
        session.mode = ScreenMode::Town;
        session.state.player.level = 1;
        session.state.player.xp = 0;

        // Open quest panel and accept quest 0 ("cleanMirkwood", reward 60 XP)
        let _ = session.on_key(SessionKey::KeyL, true);
        assert_eq!(session.progress_panel, ProgressPanelKind::Quest);
        let effs = session.on_key(SessionKey::Digit1, true);
        assert!(effs.contains(&SessionEffect::Save));

        // Fulfill quest goal (QUESTS[0] = "main", clear "mirkwooddeep") and turn in via Digit1
        progress_rs::note_clear(&mut session.progress, "mirkwooddeep");
        let before_level = session.state.player.level;
        // Ensure XP threshold will be crossed by quest reward
        session.state.player.xp = session.state.player.xp_to_next.saturating_sub(1);
        let effs = session.on_key(SessionKey::Digit1, true);
        assert!(effs.contains(&SessionEffect::Save));
        assert!(
            session.state.player.level > before_level,
            "quest turn-in must route through grant_xp and trigger level-up"
        );
    }

    #[test]
    fn test_keyboard_digit_equip_and_unequip_syncs_player_stats() {
        let mut session = GameSession::default_headless();
        session.mode = ScreenMode::Town;
        session.state.player.level = 10;
        progress_rs::add_item(&mut session.progress, "ironGreatsword", 1);

        // Open bag (tab 0 = Equipment), find ironGreatsword slot index
        let _ = session.on_key(SessionKey::KeyI, true);
        assert_eq!(session.progress_panel, ProgressPanelKind::Bag);
        let entries = render_rs::bag_entries_for_tab(&session.progress, 0);
        let slot_idx = entries
            .iter()
            .position(|(id, _)| *id == "ironGreatsword")
            .expect("ironGreatsword in equipment tab");
        assert!(slot_idx < 9);

        let digit_keys = [
            SessionKey::Digit1,
            SessionKey::Digit2,
            SessionKey::Digit3,
            SessionKey::Digit4,
            SessionKey::Digit5,
            SessionKey::Digit6,
            SessionKey::Digit7,
            SessionKey::Digit8,
            SessionKey::Digit9,
        ];
        let effs = session.on_key(digit_keys[slot_idx], true);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(
            session.state.player.weapon_kind, "greatsword",
            "keyboard digit equip must sync weapon_kind onto player"
        );
        assert!(session.state.player.equip_attack_bonus > 0.0);

        // Unequip weapon via equipment slot interaction (slot 0)
        session.progress_panel = ProgressPanelKind::Equip;
        let effs = session.on_key(SessionKey::Digit1, true);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(
            session.state.player.weapon_kind, "none",
            "unequipping weapon must set weapon_kind to barehand none"
        );
    }

    #[test]
    fn test_k_opens_loadout_town_map_allows_movement_and_return_heals_full() {
        let mut session = GameSession::default_headless();
        session.mode = ScreenMode::Town;

        // K opens skill loadout panel; B is unbound
        let _ = session.on_key(SessionKey::KeyB, true);
        assert!(!session.loadout_open, "B must no longer open loadout panel");
        let _ = session.on_key(SessionKey::KeyK, true);
        assert!(session.loadout_open, "K must open skill loadout panel");

        // Opening town map (N) closes loadout and allows town walking
        let _ = session.on_key(SessionKey::KeyN, true);
        assert!(session.town_map_open);
        assert!(!session.loadout_open);
        let start_x = session.town.x;
        let _ = session.on_key(SessionKey::ArrowRight, true);
        let _ = session.tick(0.2);
        assert!(
            session.town.x > start_x,
            "town map open must allow town walking (expected x > {start_x}, got {})",
            session.town.x
        );
        assert!(session.town.moving);
        assert!(
            session.town_map_open,
            "walking in town must keep town map open"
        );
        let _ = session.on_key(SessionKey::ArrowRight, false);

        // Opening bag (I) closes town map (mutual exclusion)
        let _ = session.on_key(SessionKey::KeyI, true);
        assert!(!session.town_map_open);
        assert_eq!(session.progress_panel, ProgressPanelKind::Bag);

        // Returning from dungeon (alive or dead) restores full HP & MP
        session.mode = ScreenMode::Playing;
        session.state.player.hp = 12.0;
        session.state.player.mp = 5.0;
        session.state.player.dead = false;
        let _ = session.on_key(SessionKey::F4, true);
        assert_eq!(session.mode, ScreenMode::Town);
        assert_eq!(session.state.player.hp, session.state.player.max_hp);
        assert_eq!(session.state.player.mp, session.state.player.max_mp);
    }

    #[test]
    fn test_region_stage_unlock_and_difficulty_clamping_unified() {
        let mut session = GameSession::default_headless();
        session.mode = ScreenMode::Region;
        assert_eq!(session.region_selected, "mirkwood");
        assert_eq!(session.region_difficulty, StageDifficulty::Normal);

        // Locked stage rejects selection with hint
        session.select_region_stage("sunderland", true);
        assert_eq!(session.region_selected, "mirkwood");
        assert!(session.active_hint.is_some());

        // Stepping difficulty right while only Normal is unlocked stays clamped & shows hint
        let _ = session.on_key(SessionKey::ArrowRight, true);
        assert_eq!(session.region_difficulty, StageDifficulty::Normal);
        assert!(session.active_hint.is_some());

        // Clear mirkwood Normal -> unlocks mirkwood Expert AND mirkwooddeep Normal
        progress_rs::record_stage_difficulty_clear(&mut session.progress, "mirkwood", 1);
        let _ = session.on_key(SessionKey::ArrowRight, true);
        assert_eq!(session.region_difficulty, StageDifficulty::Expert);

        // Switching to mirkwooddeep (only Normal unlocked) clamps Expert -> Normal
        let _ = session.on_key(SessionKey::ArrowDown, true);
        assert_eq!(session.region_selected, "mirkwooddeep");
        assert_eq!(session.region_difficulty, StageDifficulty::Normal);
    }

    #[test]
    fn test_victory_records_single_difficulty_key_without_double_runs() {
        let mut session = GameSession::default_headless();
        // Unlock Master (tier 2) on mirkwood so restart_run keeps it
        progress_rs::record_stage_difficulty_clear(&mut session.progress, "mirkwood", 1);
        session.region_difficulty = StageDifficulty::Expert;
        session.restart_run("mirkwood", 777);
        assert_eq!(session.state.difficulty, StageDifficulty::Expert);

        let prev_runs = session.records.runs;
        session.state.time = 42.5;
        session.state.victory = true;

        let effs = session.tick(DT);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(
            session.records.runs,
            prev_runs + 1,
            "victory must increment runs exactly once"
        );
        let expected_key =
            records_rs::key_for_difficulty(Some("mirkwood"), StageDifficulty::Expert.as_u8(), 777);
        assert!(
            session.records.seeds.contains_key(&expected_key),
            "victory must write canonical record_for_difficulty key: {expected_key}"
        );
        assert!(
            !session
                .records
                .seeds
                .keys()
                .any(|k| k.contains("mirkwoodd2")),
            "must not fabricate legacy 'stage+d+tier' keys"
        );
        assert!(session.reward.is_some());
    }

    #[test]
    fn test_run_events_apply_loot_and_gold_without_regranting_previous_item() {
        let mut session = GameSession::default_headless();
        session.restart_run(DEFAULT_STAGE, DEFAULT_SEED);
        let initial_gold = session.progress.gold;
        let initial_mat = session.progress.items.get("material").copied().unwrap_or(0);
        let initial_hp = session.progress.items.get("hpPotion").copied().unwrap_or(0);

        let drop1 = core_rs::types::Pickup {
            kind: "loot".to_string(),
            name: "生锈的铁片".to_string(),
            tone: "white".to_string(),
            gold: 44,
            exp: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            radius: 0.0,
            value: 0.0,
            life: 10.0,
            from_x: 0.0,
            from_y: 0.0,
            from_z: 0.0,
            progress: 0.0,
            trail: Vec::new(),
        };
        let drop2 = core_rs::types::Pickup {
            kind: "loot".to_string(),
            name: "诺顿的新手HP药剂".to_string(),
            tone: "cyan".to_string(),
            gold: 65,
            exp: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            radius: 0.0,
            value: 0.0,
            life: 10.0,
            from_x: 0.0,
            from_y: 0.0,
            from_z: 0.0,
            progress: 0.0,
            trail: Vec::new(),
        };
        let gold_drop = core_rs::types::Pickup {
            kind: "gold".to_string(),
            name: "金币".to_string(),
            tone: "gold".to_string(),
            gold: 35,
            exp: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            radius: 0.0,
            value: 0.0,
            life: 10.0,
            from_x: 0.0,
            from_y: 0.0,
            from_z: 0.0,
            progress: 0.0,
            trail: Vec::new(),
        };
        core_rs::combat::collect_loot(&mut session.state, &drop1);
        core_rs::combat::collect_loot(&mut session.state, &drop2);
        core_rs::combat::collect_gold(&mut session.state, &gold_drop);

        session.drain_and_apply_run_events();

        assert_eq!(session.progress.gold, initial_gold + 144);
        assert_eq!(
            session.progress.items.get("material").copied().unwrap_or(0),
            initial_mat + 1
        );
        assert_eq!(
            session.progress.items.get("hpPotion").copied().unwrap_or(0),
            initial_hp + 1,
            "collect_gold must never re-grant the previous loot item"
        );
        // Draining again with no new events is a no-op
        session.drain_and_apply_run_events();
        assert_eq!(session.progress.gold, initial_gold + 144);
    }

    #[test]
    fn test_consumable_quickbar_usage_stack_decrement_and_cooldown() {
        let mut progress = progress_rs::defaults();
        let mut state = create_state(&CreateStateOptions {
            stage: Some(DEFAULT_STAGE),
            reference_profile: true,
            ..Default::default()
        });
        state.player.hp = (state.player.max_hp - 60.0).max(1.0);
        state.player.mp = (state.player.max_mp - 50.0).max(0.0);
        let hp0 = state.player.hp;
        let mp0 = state.player.mp;

        assert!(try_use_consumable_slot(&mut state, &mut progress, 0));
        assert_eq!(progress_rs::consumable_count(&progress, "hpPotion"), 4);
        assert!((state.player.hp - (hp0 + 40.0).min(state.player.max_hp)).abs() < 1e-6);

        assert!(!try_use_consumable_slot(&mut state, &mut progress, 0));
        assert_eq!(progress_rs::consumable_count(&progress, "hpPotion"), 4);

        assert!(try_use_consumable_slot(&mut state, &mut progress, 1));
        assert_eq!(progress_rs::consumable_count(&progress, "mpPotion"), 4);
        assert!((state.player.mp - (mp0 + 40.0).min(state.player.max_mp)).abs() < 1e-6);

        assert!(!try_use_consumable_slot(&mut state, &mut progress, 2));

        progress.items.insert("hpPotion".to_string(), 0);
        state.player.consumable_cooldowns[0] = 0.0;
        assert!(!try_use_consumable_slot(&mut state, &mut progress, 0));
    }

    #[test]
    fn test_resurrect_coin_revives_defeated_player_and_stops_at_zero() {
        let mut progress = progress_rs::defaults();
        let mut state = create_state(&CreateStateOptions {
            stage: Some(DEFAULT_STAGE),
            reference_profile: true,
            ..Default::default()
        });
        assert_eq!(progress_rs::consumable_count(&progress, "resurrectCoin"), 3);

        assert!(!try_resurrect_on_defeat(&mut state, &mut progress));
        assert!(!try_use_consumable_slot(&mut state, &mut progress, 5));
        assert_eq!(progress_rs::consumable_count(&progress, "resurrectCoin"), 3);

        let max_hp = state.player.max_hp;
        core_rs::combat::spend_player_hp(&mut state, max_hp + 10.0);
        assert!(state.defeat);
        assert!(try_use_consumable_slot(&mut state, &mut progress, 5));
        assert!(!state.defeat);
        assert!(!state.player.dead);
        assert!((state.player.hp - state.player.max_hp).abs() < 1e-6);
        assert!((state.player.mp - state.player.max_mp).abs() < 1e-6);
        assert!(state.player.invuln > 0.0);
        assert_eq!(progress_rs::consumable_count(&progress, "resurrectCoin"), 2);

        progress.items.insert("resurrectCoin".to_string(), 0);
        core_rs::combat::spend_player_hp(&mut state, max_hp + 10.0);
        assert!(state.defeat);
        assert!(!try_resurrect_on_defeat(&mut state, &mut progress));
        assert!(state.defeat);
    }

    #[test]
    fn test_chest_open_sfx_fires_only_on_chest_to_cards_transition() {
        use reward_rs::RewardPhase;
        assert!(should_play_chest_open_sfx(
            RewardPhase::Chest,
            RewardPhase::Cards
        ));
        assert!(!should_play_chest_open_sfx(
            RewardPhase::Stats,
            RewardPhase::Chest
        ));
        assert!(!should_play_chest_open_sfx(
            RewardPhase::Cards,
            RewardPhase::Cards
        ));
        assert!(!should_play_chest_open_sfx(
            RewardPhase::Cards,
            RewardPhase::Reveal
        ));
    }

    #[test]
    fn test_skill_drag_assign_swap_and_clear() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.loadout_open = true;

        // Compute panel origin for loadout panel (291x380 centered in 960x540 -> ox=334, oy=80)
        let ox = 334.0f32;
        let oy = 80.0f32;

        // 1. Drag skill_order[0] from library onto lower-row slot 2 (D)
        let lib0_x = ox + 27.0 + 10.0;
        let lib0_y = oy + 134.0 + 10.0;
        let slot2_x = ox + 32.0 + 2.0 * 38.0 + 15.0;
        let slot2_y = oy + 60.0 + 15.0;
        let expected_skill = TABLES.skill_order[0].clone();

        s.on_mouse_down(lib0_x, lib0_y);
        assert!(matches!(
            s.drag_payload,
            Some(render_rs::DragPayload::SkillFromLibrary(_))
        ));
        s.on_mouse_up(slot2_x, slot2_y);
        assert!(s.drag_payload.is_none());
        assert_eq!(s.loadout[2].as_deref(), Some(expected_skill.as_str()));

        // 2. Drag slot 2 onto slot 4 (G) -> swaps them
        let slot4_x = ox + 32.0 + 4.0 * 38.0 + 16.0;
        let prev_slot4 = s.loadout[4].clone();
        s.on_mouse_down(slot2_x, slot2_y);
        s.on_mouse_up(slot4_x, slot2_y);
        assert_eq!(s.loadout[4].as_deref(), Some(expected_skill.as_str()));
        assert_eq!(s.loadout[2], prev_slot4);

        // 3. Drag slot 4 far outside the bar -> clears slot 4
        s.on_mouse_down(slot4_x, slot2_y);
        s.on_mouse_up(ox + 20.0, oy + 300.0);
        assert!(s.loadout[4].is_none());
    }

    #[test]
    fn test_unified_inventory_right_click_equip_and_unequip() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.state.player.level = 10;
        progress_rs::add_item(&mut s.progress, "ironGreatsword", 1);
        s.progress_panel = ProgressPanelKind::Bag;
        s.bag_tab = 0; // Equipment tab

        // Inventory panel origin (291x410 centered in 960x540 -> ox=334, oy=65)
        let ox = 334.0f32;
        let oy = 65.0f32;

        // Right-click ironGreatsword in bag grid to equip
        let entries = render_rs::bag_entries_for_tab(&s.progress, 0);
        let gs_idx = entries
            .iter()
            .position(|&(id, _)| id == "ironGreatsword")
            .expect("ironGreatsword in equipment tab");
        let col = gs_idx % 8;
        let row = gs_idx / 8;
        let gx = ox + 19.0 + col as f32 * 32.0 + 14.0;
        let gy = oy + 176.0 + row as f32 * 32.0 + 14.0;
        s.on_right_click(gx, gy);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("ironGreatsword")
        );

        // Right-click top weapon slot (210, 78) while STILL in Bag mode -> unequips!
        s.on_right_click(ox + 210.0 + 14.0, oy + 78.0 + 14.0);
        assert!(s
            .progress
            .equipment
            .get("weapon")
            .and_then(|v| v.as_deref())
            .is_none());
    }

    #[test]
    fn test_sunderland_boss_room_session_clear_triggers_settlement() {
        let mut session = GameSession::default_headless();
        session.mode = ScreenMode::Playing;
        session.state = core_rs::create_state(&CreateStateOptions {
            seed: Some(11),
            stage: Some("sunderland"),
            difficulty: StageDifficulty::Normal,
            cell: Some(10),
            ..Default::default()
        });

        assert!(
            session
                .state
                .enemies
                .iter()
                .any(|e| e.kind == "kinolBoss" && e.behavior == "boss"),
            "sunderland boss room must spawn kinolBoss"
        );
        assert!(
            session
                .state
                .enemies
                .iter()
                .any(|e| e.kind == "tauVanguard"),
            "sunderland boss room must spawn tauVanguard guard"
        );
        assert!(
            session
                .state
                .enemies
                .iter()
                .any(|e| e.kind == "throwerElite")
                && session
                    .state
                    .enemies
                    .iter()
                    .any(|e| e.kind == "frostGoblin" || e.kind == "goblinBlue")
                && session.state.enemies.iter().any(|e| e.kind == "coward"),
            "sunderland boss room must spawn calibrated goblin lineup"
        );

        // Defeat all enemies in the boss room
        for i in 0..session.state.enemies.len() {
            let lethal = session.state.enemies[i].max_hp + 50.0;
            core_rs::combat::damage_enemy(
                &mut session.state,
                i,
                lethal,
                0.0,
                0.0,
                &core_rs::combat::DamageEnemyOptions::default(),
            );
        }

        let mut saw_save = false;
        for _ in 0..150 {
            let effs = session.tick(DT);
            if effs.contains(&SessionEffect::Save) {
                saw_save = true;
            }
            if session.state.victory && saw_save {
                break;
            }
        }
        assert!(
            session.state.victory,
            "clearing sunderland boss room in session must trigger victory"
        );
        assert!(
            saw_save,
            "clearing sunderland boss room must emit SessionEffect::Save for settlement"
        );
    }

    #[test]
    fn test_sunderlandpoison_region_select_entry_bgm_and_boss_clear() {
        let mut session = GameSession::default_headless();
        session.test_mode = false;
        session.mode = ScreenMode::Region;

        // Locked before clearing sunderland
        session.select_region_stage("sunderlandpoison", true);
        assert_eq!(session.mode, ScreenMode::Region);

        // Clearing sunderland Normal unlocks sunderlandpoison directly (skipping mirkwoodfrost)
        progress_rs::record_stage_difficulty_clear(&mut session.progress, "sunderland", 1);
        session.select_region_stage("sunderlandpoison", true);
        assert_eq!(session.region_selected, "sunderlandpoison");
        // Second click enters dungeon
        session.select_region_stage("sunderlandpoison", true);
        assert_eq!(session.mode, ScreenMode::Playing);
        assert_eq!(session.state.stage_id, "sunderlandpoison");

        let effs_normal = session.tick(DT);
        assert!(
            effs_normal.contains(&SessionEffect::SyncTrack(TrackId::Sunderland)),
            "sunderlandpoison normal room must play Sunderland BGM"
        );

        // Move to boss cell (2,0) (entry intro already completed in real play) and verify Boss BGM + victory settlement
        session.state.intro_t = None;
        let boss_cell = session.state.dungeon.as_ref().expect("dungeon").boss;
        core_rs::dungeon::go_to_cell(&mut session.state, boss_cell);
        let effs_boss = session.tick(DT);
        assert!(
            effs_boss.contains(&SessionEffect::SyncTrack(TrackId::SunderlandBoss)),
            "sunderlandpoison boss room must play SunderlandBoss BGM"
        );

        for i in 0..session.state.enemies.len() {
            let lethal = session.state.enemies[i].max_hp * 2.0 + 999.0;
            for _ in 0..10 {
                if session.state.enemies[i].dead {
                    break;
                }
                core_rs::combat::damage_enemy(
                    &mut session.state,
                    i,
                    lethal,
                    0.0,
                    0.0,
                    &core_rs::combat::DamageEnemyOptions::default(),
                );
            }
        }
        let mut saw_save = false;
        for _ in 0..420 {
            let effs = session.tick(DT);
            if effs.contains(&SessionEffect::Save) {
                saw_save = true;
            }
            if session.state.victory && saw_save {
                break;
            }
        }
        assert!(
            session.state.victory,
            "expected victory: cell={} boss={} alive={} victory_delay={:?} defeat={} paused={}",
            session.state.cell,
            boss_cell,
            session.state.enemies.iter().filter(|e| !e.dead).count(),
            session.state.victory_delay,
            session.state.defeat,
            session.paused,
        );
        assert!(saw_save);
        assert!(session.reward.is_some());
    }

    #[test]
    fn test_town_west_coast_north_sharan_path_and_unopened_notice() {
        use core_rs::town::{
            TownZone, PLAZA_WIDTH, TOWN_MAX_Z, WEST_COAST_NORTH_ARCH_X,
            WEST_COAST_NORTH_SOUTH_ARCH_X,
        };

        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.town.zone = TownZone::Plaza;
        s.town.x = PLAZA_WIDTH - 92.0;
        s.town.z = 40.0;

        // 1. Walk east from Plaza -> WestCoast main street, verifying West Coast BGM
        s.on_key(SessionKey::ArrowRight, true);
        let mut last_bgm = "";
        for _ in 0..45 {
            for eff in s.tick(1.0 / 60.0) {
                if let SessionEffect::SyncBgmFile(path) = eff {
                    last_bgm = path;
                }
            }
        }
        s.on_key(SessionKey::ArrowRight, false);
        assert_eq!(s.town.zone, TownZone::WestCoast);
        assert_eq!(last_bgm, "assets/music/westcoast_new.ogg");
        for _ in 0..30 {
            s.tick(1.0 / 60.0);
        }

        // 2. Walk north through WestCoast north archway -> WestCoastNorth (Sharan)
        s.town.x = WEST_COAST_NORTH_ARCH_X;
        s.town.z = TOWN_MAX_Z - 4.0;
        s.on_key(SessionKey::ArrowUp, true);
        for _ in 0..45 {
            for eff in s.tick(1.0 / 60.0) {
                if let SessionEffect::SyncBgmFile(path) = eff {
                    last_bgm = path;
                }
            }
        }
        s.on_key(SessionKey::ArrowUp, false);
        assert_eq!(s.town.zone, TownZone::WestCoastNorth);
        assert_eq!(last_bgm, "assets/music/westcoast_new.ogg");
        for _ in 0..30 {
            s.tick(1.0 / 60.0);
        }

        // 3. Interact with Sharan -> opens Quest panel
        s.town.x = 760.0;
        s.town.z = 74.0;
        s.on_key(SessionKey::Space, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.progress_panel = ProgressPanelKind::None;

        // 4. Approach unopened east exit of WestCoastNorth -> stays in zone & displays "暂未开放"
        s.town.x = TownZone::WestCoastNorth.max_x() - 2.0;
        s.on_key(SessionKey::ArrowRight, true);
        s.tick(0.1);
        s.on_key(SessionKey::ArrowRight, false);
        assert_eq!(s.town.zone, TownZone::WestCoastNorth);
        let hint_text = s
            .active_hint
            .as_ref()
            .map(|(t, _)| t.as_str())
            .unwrap_or("");
        assert!(
            hint_text.contains("暂未开放"),
            "expected unopened boundary hint, got {hint_text:?}"
        );

        // 5. Walk south through WestCoastNorth archway -> returns to WestCoast
        s.town.x = WEST_COAST_NORTH_SOUTH_ARCH_X;
        s.town.z = 2.0;
        s.on_key(SessionKey::ArrowDown, true);
        for _ in 0..45 {
            s.tick(1.0 / 60.0);
        }
        s.on_key(SessionKey::ArrowDown, false);
        assert_eq!(s.town.zone, TownZone::WestCoast);
    }

    #[test]
    fn test_hendonmyre_added_npcs_left_click_dialogue_and_functional_npcs_intact() {
        use core_rs::constants::VIEW_LEFT;
        use core_rs::town::TownZone;

        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // 1. Plaza (Center Street): left-click Kiri -> opens flavor dialogue; click Close -> closes
        s.town.zone = TownZone::Plaza;
        s.town.camera_x = 1100.0;
        let kiri_ax = VIEW_LEFT as f32 + (1480.0 - 1100.0);
        let npc_ay = 425.0 - 74.0 - 45.0;
        s.on_mouse_down(kiri_ax, npc_ay);
        assert_eq!(s.progress_panel, ProgressPanelKind::NpcDialogue("kiri"));
        s.on_mouse_down(480.0, 326.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 2. Plaza: Firepot DanjiMenu stays intact
        s.town.camera_x = 0.0;
        let firepot_ax = VIEW_LEFT as f32 + 340.0;
        s.on_mouse_down(firepot_ax, npc_ay);
        assert_eq!(s.progress_panel, ProgressPanelKind::DanjiMenu);
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 3. WestCoast: left-click Lorian -> opens flavor dialogue; Esc closes
        s.town.zone = TownZone::WestCoast;
        s.town.camera_x = 300.0;
        let lorian_ax = VIEW_LEFT as f32 + (640.0 - 300.0);
        s.on_mouse_down(lorian_ax, npc_ay);
        assert_eq!(s.progress_panel, ProgressPanelKind::NpcDialogue("lorian"));
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 4. SouthPlaza: left-click Birken -> flavor dialogue
        s.town.zone = TownZone::SouthPlaza;
        s.town.camera_x = 520.0;
        let birken_ax = VIEW_LEFT as f32 + (880.0 - 520.0);
        s.on_mouse_down(birken_ax, npc_ay);
        assert_eq!(s.progress_panel, ProgressPanelKind::NpcDialogue("birken"));
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 5. Alley: Kanna Shop & Space at G.S.D -> Loadout
        s.town.zone = TownZone::Alley;
        s.town.camera_x = 360.0;
        let kanna_ax = VIEW_LEFT as f32 + (680.0 - 360.0);
        s.on_mouse_down(kanna_ax, npc_ay);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        s.town.x = 1360.0;
        s.town.z = 74.0;
        s.on_key(SessionKey::Space, true);
        assert!(s.loadout_open, "G.S.D must still open skill loadout");
    }

    #[test]
    fn test_sunderland_clear_card_flip_fast_forward_and_key_selection() {
        use reward_rs::{RewardPhase, TIME_CHEST, TIME_FADE, TIME_FLIP, TIME_REVEAL};

        let mut s = GameSession::default_headless();
        s.restart_run("sunderland", 2026);
        let gold_before = s.progress.gold;

        // Trigger victory and record clear on first tick
        s.state.victory = true;
        s.tick(DT);

        let rw = s
            .reward
            .as_ref()
            .expect("sunderland clear must create a card-flip reward");
        let reward_item_id = rw.item_id.clone();
        let reward_gold = rw.gold;
        let item_count_before = s.progress.items.get(&reward_item_id).copied().unwrap_or(0);
        assert_eq!(rw.phase, RewardPhase::Stats);
        assert!(!s.state.post_clear);
        assert!(reward_gold > 0);
        assert!(progress_rs::item_spec(&reward_item_id).is_some());

        // Space on Stats fast-forwards to Chest without skipping into post_clear
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Chest);
        assert!(!s.state.post_clear);

        // Space / Enter during Chest must NOT skip card flip
        s.on_key(SessionKey::Enter, true);
        s.on_key(SessionKey::Enter, false);
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Chest);
        assert!(!s.state.post_clear);

        // Advance through Chest into Cards and flip face-up
        s.tick(TIME_CHEST + 0.05);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Cards);
        s.tick(TIME_FLIP + 0.05);
        assert!(s.reward.as_ref().unwrap().face_up);

        // Space / Enter during Cards must NOT skip card flip
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        s.on_key(SessionKey::Enter, true);
        s.on_key(SessionKey::Enter, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Cards);
        assert_eq!(s.reward.as_ref().unwrap().picked, None);
        assert!(!s.state.post_clear);

        // Press Digit3 (key '3') to pick card index 2 and claim prize
        let effs = s.on_key(SessionKey::Digit3, true);
        s.on_key(SessionKey::Digit3, false);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(s.reward.as_ref().unwrap().picked, Some(2));
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Reveal);
        assert_eq!(s.progress.gold, gold_before + reward_gold);
        assert_eq!(
            s.progress.items.get(&reward_item_id).copied().unwrap_or(0),
            item_count_before + 1
        );

        // Space during Reveal must NOT skip early
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Reveal);
        assert!(!s.state.post_clear);

        // Complete Reveal + Fade -> Done -> enters post_clear
        s.tick(TIME_REVEAL + TIME_FADE + 0.1);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Done);
        assert!(s.state.post_clear);
    }

    #[test]
    fn test_card_flip_enter_fast_forward_mouse_click_and_timeout_auto_pick() {
        use reward_rs::{
            RewardPhase, TIME_CHEST, TIME_COUNTDOWN, TIME_COUNTDOWN_AT, TIME_FADE, TIME_FLIP,
            TIME_REVEAL,
        };

        // 1. Enter fast-forwards Stats -> Chest, then mouse click picks card 1
        let mut s = GameSession::default_headless();
        s.restart_run("sunderland", 77);
        let gold_before = s.progress.gold;
        s.state.victory = true;
        s.tick(DT);
        let rw_item = s.reward.as_ref().unwrap().item_id.clone();
        let rw_gold = s.reward.as_ref().unwrap().gold;
        let item_before = s.progress.items.get(&rw_item).copied().unwrap_or(0);

        s.on_key(SessionKey::Enter, true);
        s.on_key(SessionKey::Enter, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Chest);
        assert!(!s.state.post_clear);

        s.tick(TIME_CHEST + TIME_FLIP + 0.1);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Cards);
        assert!(s.reward.as_ref().unwrap().face_up);

        let (click_x, click_y) = (0..960)
            .step_by(8)
            .find_map(|x| {
                (0..540).step_by(8).find_map(|y| {
                    (hit_test_reward_card(x as f32, y as f32) == Some(1))
                        .then_some((x as f32, y as f32))
                })
            })
            .expect("card 1 hit area");
        let effs = s.on_mouse_down(click_x, click_y);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(s.reward.as_ref().unwrap().picked, Some(1));
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Reveal);
        assert_eq!(s.progress.gold, gold_before + rw_gold);
        assert_eq!(
            s.progress.items.get(&rw_item).copied().unwrap_or(0),
            item_before + 1
        );

        // 2. Timeout auto-picks card 0 on mirkwood (reference prize: ancientStaff + 3526 gold)
        let mut s2 = GameSession::default_headless();
        s2.restart_run("mirkwood", 42);
        let gold_before2 = s2.progress.gold;
        let staff_before = s2.progress.items.get("ancientStaff").copied().unwrap_or(0);
        s2.state.victory = true;
        s2.tick(DT);
        s2.on_key(SessionKey::Space, true);
        s2.on_key(SessionKey::Space, false);
        assert_eq!(s2.reward.as_ref().unwrap().phase, RewardPhase::Chest);

        // Let Chest + Cards countdown expire without clicking or pressing 1-4
        s2.tick(TIME_CHEST + TIME_COUNTDOWN_AT + TIME_COUNTDOWN + 0.05);
        assert_eq!(s2.reward.as_ref().unwrap().picked, Some(0));
        assert_eq!(s2.reward.as_ref().unwrap().phase, RewardPhase::Reveal);
        assert_eq!(s2.progress.gold, gold_before2 + 3526);
        assert_eq!(
            s2.progress.items.get("ancientStaff").copied().unwrap_or(0),
            staff_before + 1
        );

        s2.tick(TIME_REVEAL + TIME_FADE + 0.1);
        assert!(s2.state.post_clear);
    }

    #[test]
    fn test_town_empty_ground_space_enter_and_esc_stay_in_town() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // Empty ground spots far from NPCs and Gran Floris gate across every town zone
        let empty_spots = [
            (TownZone::SeriaRoom, 520.0, 20.0),
            (TownZone::Alley, 700.0, 20.0),
            (TownZone::Plaza, 820.0, 20.0),
            (TownZone::SouthPlaza, 650.0, 20.0),
            (TownZone::WestCoast, 300.0, 20.0),
        ];

        for (zone, x, z) in empty_spots {
            s.town.zone = zone;
            s.town.x = x;
            s.town.z = z;
            s.progress_panel = ProgressPanelKind::None;
            s.loadout_open = false;
            s.town_map_open = false;

            for key in [SessionKey::Space, SessionKey::Enter, SessionKey::Escape] {
                let _ = s.on_key(key, true);
                assert_eq!(
                    s.mode,
                    ScreenMode::Town,
                    "pressing {key:?} on empty ground in {zone:?} ({x},{z}) must stay in Town"
                );
                assert_eq!(
                    s.progress_panel,
                    ProgressPanelKind::None,
                    "pressing {key:?} on empty ground in {zone:?} must not open any panel"
                );
                assert!(!s.loadout_open);
                assert!(!s.town_map_open);
            }
        }
    }

    #[test]
    fn test_town_near_npc_or_west_bridge_gate_space_enter_interacts_and_esc_only_closes_modals() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // Near Seria in SeriaRoom -> Space opens Quest panel, Esc closes it and stays in Town
        s.town.zone = TownZone::SeriaRoom;
        s.town.x = 360.0;
        s.town.z = 95.0;
        let _ = s.on_key(SessionKey::Space, true);
        assert_eq!(s.mode, ScreenMode::Town);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);

        let _ = s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert_eq!(s.mode, ScreenMode::Town);

        // Pressing Esc again with no modal open stays in Town
        let _ = s.on_key(SessionKey::Escape, true);
        assert_eq!(s.mode, ScreenMode::Town);

        // Open town map via N -> Esc closes town map and stays in Town
        let _ = s.on_key(SessionKey::KeyN, true);
        assert!(s.town_map_open);
        let _ = s.on_key(SessionKey::Escape, true);
        assert!(!s.town_map_open);
        assert_eq!(s.mode, ScreenMode::Town);

        // Near Kanna in Alley -> Enter opens Shop
        s.town.zone = TownZone::Alley;
        s.town.x = 680.0;
        s.town.z = 74.0;
        let _ = s.on_key(SessionKey::Enter, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        let _ = s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert_eq!(s.mode, ScreenMode::Town);

        // Near Gran Floris west gate in Plaza -> Space opens Region Select
        s.town.zone = TownZone::Plaza;
        s.town.x = 100.0;
        s.town.z = 30.0;
        let _ = s.on_key(SessionKey::Space, true);
        assert_eq!(s.mode, ScreenMode::Region);
    }

    #[test]
    fn test_town_map_button_click_toggles_town_map() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        assert!(!s.town_map_open);

        let btn_ax = core_rs::constants::VIEW_LEFT as f32 + 742.0 / render_rs::VIEW_TO_RENDER_SCALE;
        let btn_ay = 26.0 / render_rs::VIEW_TO_RENDER_SCALE;

        let _ = s.on_mouse_down(btn_ax, btn_ay);
        assert!(
            s.town_map_open,
            "clicking top-right 城镇地图(N) button must open town map"
        );
        assert_eq!(s.mode, ScreenMode::Town);

        let _ = s.on_mouse_down(btn_ax, btn_ay);
        assert!(
            !s.town_map_open,
            "clicking again while town map is open must close town map"
        );
        assert_eq!(s.mode, ScreenMode::Town);
    }

    #[test]
    fn test_town_map_allows_cross_zone_transitions_and_auto_closes_on_region_select() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        let _ = s.on_key(SessionKey::KeyN, true);
        assert!(s.town_map_open);

        let walk_until =
            |s: &mut GameSession, key: SessionKey, pred: &dyn Fn(&GameSession) -> bool| {
                let _ = s.on_key(key, true);
                for _ in 0..240 {
                    let _ = s.tick(0.05);
                    if pred(s) {
                        break;
                    }
                }
                let _ = s.on_key(key, false);
                // Finish any in-flight doorway fade so subsequent movement is immediate
                for _ in 0..20 {
                    let _ = s.tick(0.05);
                }
            };

        // 1. SeriaRoom -> Plaza (walk south through Seria's door)
        assert_eq!(s.town.zone, TownZone::SeriaRoom);
        walk_until(&mut s, SessionKey::ArrowDown, &|s| {
            s.town.zone == TownZone::Plaza
        });
        assert_eq!(s.town.zone, TownZone::Plaza);
        assert!(
            s.town_map_open,
            "town map must stay open after SeriaRoom -> Plaza transition"
        );

        // 2. Plaza -> Alley (walk to Plaza north arch, then north)
        s.town.x = core_rs::town::PLAZA_NORTH_ARCH_X;
        walk_until(&mut s, SessionKey::ArrowUp, &|s| {
            s.town.zone == TownZone::Alley
        });
        assert_eq!(s.town.zone, TownZone::Alley);
        assert!(
            s.town_map_open,
            "town map must stay open after Plaza -> Alley transition"
        );

        // 3. Alley -> Plaza (walk south through Alley south arch)
        s.town.x = core_rs::town::ALLEY_SOUTH_ARCH_X;
        walk_until(&mut s, SessionKey::ArrowDown, &|s| {
            s.town.zone == TownZone::Plaza
        });
        assert_eq!(s.town.zone, TownZone::Plaza);
        assert!(
            s.town_map_open,
            "town map must stay open after Alley -> Plaza transition"
        );

        // 4. Plaza -> SouthPlaza -> Plaza (walk south through Plaza south arch, then north back)
        s.town.x = core_rs::town::PLAZA_SOUTH_ARCH_X;
        walk_until(&mut s, SessionKey::ArrowDown, &|s| {
            s.town.zone == TownZone::SouthPlaza
        });
        assert_eq!(s.town.zone, TownZone::SouthPlaza);
        assert!(
            s.town_map_open,
            "town map must stay open after Plaza -> SouthPlaza transition"
        );
        s.town.x = core_rs::town::SOUTH_PLAZA_NORTH_ARCH_X;
        walk_until(&mut s, SessionKey::ArrowUp, &|s| {
            s.town.zone == TownZone::Plaza
        });
        assert_eq!(s.town.zone, TownZone::Plaza);

        // 5. Plaza -> WestCoast -> Plaza
        s.town.x = s.town.zone.max_x() - 60.0;
        walk_until(&mut s, SessionKey::ArrowRight, &|s| {
            s.town.zone == TownZone::WestCoast
        });
        assert_eq!(s.town.zone, TownZone::WestCoast);
        assert!(
            s.town_map_open,
            "town map must stay open after Plaza -> WestCoast transition"
        );
        s.town.x = s.town.zone.min_x() + 60.0;
        walk_until(&mut s, SessionKey::ArrowLeft, &|s| {
            s.town.zone == TownZone::Plaza
        });
        assert_eq!(s.town.zone, TownZone::Plaza);

        // 6. Plaza far-west -> Region Select (must auto-close town map)
        s.town.x = s.town.zone.min_x() + 60.0;
        walk_until(&mut s, SessionKey::ArrowLeft, &|s| {
            s.mode == ScreenMode::Region
        });
        assert_eq!(s.mode, ScreenMode::Region);
        assert!(
            !s.town_map_open,
            "entering Region Select from Plaza must auto-close town map"
        );
    }

    #[test]
    fn test_town_map_blank_click_does_not_close_and_explicit_controls_close() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        let btn_ax = core_rs::constants::VIEW_LEFT as f32 + 742.0 / render_rs::VIEW_TO_RENDER_SCALE;
        let btn_ay = 26.0 / render_rs::VIEW_TO_RENDER_SCALE;
        let blank_spots = [
            (
                core_rs::constants::VIEW_LEFT as f32 + 400.0 / render_rs::VIEW_TO_RENDER_SCALE,
                300.0 / render_rs::VIEW_TO_RENDER_SCALE,
            ),
            (
                core_rs::constants::VIEW_LEFT as f32 + 120.0 / render_rs::VIEW_TO_RENDER_SCALE,
                220.0 / render_rs::VIEW_TO_RENDER_SCALE,
            ),
            (
                core_rs::constants::VIEW_LEFT as f32 + 620.0 / render_rs::VIEW_TO_RENDER_SCALE,
                420.0 / render_rs::VIEW_TO_RENDER_SCALE,
            ),
        ];

        // Open via top-right button -> blank clicks do NOT close -> top-right button closes
        let _ = s.on_mouse_down(btn_ax, btn_ay);
        assert!(s.town_map_open);
        for (bx, by) in blank_spots {
            let _ = s.on_mouse_down(bx, by);
            assert!(
                s.town_map_open,
                "clicking blank town map area ({bx:.1},{by:.1}) must NOT close town map"
            );
        }
        let _ = s.on_mouse_down(btn_ax, btn_ay);
        assert!(
            !s.town_map_open,
            "clicking top-right 城镇地图(N) button must close town map"
        );

        // Open via N -> blank click does NOT close -> N closes
        let _ = s.on_key(SessionKey::KeyN, true);
        assert!(s.town_map_open);
        let _ = s.on_mouse_down(blank_spots[0].0, blank_spots[0].1);
        assert!(s.town_map_open);
        let _ = s.on_key(SessionKey::KeyN, true);
        assert!(!s.town_map_open, "pressing N must close town map");

        // Open via N -> blank click does NOT close -> Esc closes
        let _ = s.on_key(SessionKey::KeyN, true);
        assert!(s.town_map_open);
        let _ = s.on_mouse_down(blank_spots[1].0, blank_spots[1].1);
        assert!(s.town_map_open);
        let _ = s.on_key(SessionKey::Escape, true);
        assert!(!s.town_map_open, "pressing Esc must close town map");
        assert_eq!(s.mode, ScreenMode::Town);
    }

    #[test]
    fn test_inventory_drag_equip_unequip_and_safe_outside_drop() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.state.player.level = 10;
        s.progress.gold = 200;
        progress_rs::add_item(&mut s.progress, "ironGreatsword", 1);
        s.progress_panel = ProgressPanelKind::Bag;
        s.bag_tab = 0; // Equipment tab

        let (ox, oy) = render_rs::inventory_panel_origin(false);
        let bag0_x = ox + 19.0 + 14.0;
        let bag0_y = oy + 176.0 + 14.0;
        let equip_x = ox + 210.0 + 14.0;
        let equip_y = oy + 78.0 + 14.0;

        // 1. Drag outside inventory window while NO shop is open -> must NOT drop or delete item
        s.on_mouse_down(bag0_x, bag0_y);
        assert!(matches!(
            s.drag_payload,
            Some(render_rs::DragPayload::BagItem(ref id)) if id == "ironGreatsword"
        ));
        s.on_mouse_up(ox - 80.0, oy + 200.0);
        assert_eq!(s.progress.items.get("ironGreatsword").copied(), Some(1));
        assert_eq!(s.progress.gold, 200);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("rustyBlade")
        );

        // 2. Drag equipment from bag grid to equipment area -> equips
        s.on_mouse_down(bag0_x, bag0_y);
        s.on_mouse_up(equip_x, equip_y);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("ironGreatsword")
        );
        assert_eq!(
            s.progress.items.get("ironGreatsword").copied().unwrap_or(0),
            0
        );

        // 3. Drag equipped weapon back to bag grid -> unequips
        s.on_mouse_down(equip_x, equip_y);
        assert!(matches!(
            s.drag_payload,
            Some(render_rs::DragPayload::EquipSlot("weapon", _))
        ));
        s.on_mouse_up(bag0_x, bag0_y);
        assert!(s
            .progress
            .equipment
            .get("weapon")
            .and_then(|v| v.as_deref())
            .is_none());
        assert_eq!(s.progress.items.get("ironGreatsword").copied(), Some(1));

        // 4. Attempting to equip wrong-job or under-level weapon emits explicit active_hint
        s.state.player.level = 4;
        progress_rs::add_item(&mut s.progress, "ancientStaff", 1);
        let mut effects = Vec::new();
        s.use_or_equip_bag_item("ancientStaff", &mut effects);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("职业不符") && msg.contains("古老的法杖")),
            "wrong-job equip must emit explicit Chinese hint: {:?}",
            s.active_hint
        );
        s.use_or_equip_bag_item("ironGreatsword", &mut effects);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("等级不足") && msg.contains("Lv.5")),
            "under-level equip must emit explicit Chinese hint: {:?}",
            s.active_hint
        );
    }

    #[test]
    fn test_shop_side_by_side_drag_sell_and_boundary_rules() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.state.player.level = 10;
        s.progress.gold = 100;
        progress_rs::add_item(&mut s.progress, "starterBlade", 1);
        assert!(progress_rs::equip(
            &mut s.progress,
            "starterBlade",
            "swordman",
            10
        ));
        progress_rs::add_item(&mut s.progress, "ironGreatsword", 1);
        progress_rs::add_item(&mut s.progress, "material", 4);
        progress_rs::add_item(&mut s.progress, "frostCrystal", 2);
        s.progress_panel = ProgressPanelKind::Shop;

        let (shop_ox, shop_oy) = render_rs::shop_panel_origin();
        let (inv_ox, inv_oy) = render_rs::inventory_panel_origin(true);
        let shop_drop_x = shop_ox + 120.0;
        let shop_drop_y = shop_oy + 200.0;

        let bag_cell_pos = |s: &GameSession, item_id: &str| -> (f32, f32) {
            let entries = render_rs::bag_entries_for_tab(&s.progress, s.bag_tab);
            let idx = entries
                .iter()
                .position(|&(id, _)| id == item_id)
                .expect("item in active bag tab");
            let col = idx % 8;
            let row = idx / 8;
            (
                inv_ox + 19.0 + col as f32 * 32.0 + 14.0,
                inv_oy + 176.0 + row as f32 * 32.0 + 14.0,
            )
        };

        // 1. Single equipment dragged from bag to shop -> sold immediately
        s.bag_tab = 0; // Equipment
        let (gx, gy) = bag_cell_pos(&s, "ironGreatsword");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(
            s.progress.items.get("ironGreatsword").copied().unwrap_or(0),
            0
        );
        let expected_after_sword =
            100 + progress_rs::item_spec("ironGreatsword").unwrap().price / 2;
        assert_eq!(s.progress.gold, expected_after_sword);

        // 2. Stacked consumable dragged to shop -> sells 1 unit
        s.bag_tab = 1; // Consumable
        let (gx, gy) = bag_cell_pos(&s, "hpPotion");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(s.progress.items.get("hpPotion").copied(), Some(4));
        let expected_after_pot =
            expected_after_sword + progress_rs::item_spec("hpPotion").unwrap().price / 2;
        assert_eq!(s.progress.gold, expected_after_pot);

        // 3. Stacked material dragged to shop -> sells 1 unit
        s.bag_tab = 2; // Material
        let (gx, gy) = bag_cell_pos(&s, "material");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(s.progress.items.get("material").copied(), Some(3));
        let expected_after_mat =
            expected_after_pot + progress_rs::item_spec("material").unwrap().price / 2;
        assert_eq!(s.progress.gold, expected_after_mat);

        // 4. Resurrect coin dragged to shop -> rejected with notice
        s.bag_tab = 1; // Consumable
        let (gx, gy) = bag_cell_pos(&s, "resurrectCoin");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(s.progress.items.get("resurrectCoin").copied(), Some(3));
        assert_eq!(s.progress.gold, expected_after_mat);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("不可出售")),
            "expected unsellable notice for resurrect coin, got {:?}",
            s.active_hint
        );

        // 5. Quest item dragged to shop -> rejected with notice
        s.bag_tab = 4; // Quest
        let (gx, gy) = bag_cell_pos(&s, "frostCrystal");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(s.progress.items.get("frostCrystal").copied(), Some(2));
        assert_eq!(s.progress.gold, expected_after_mat);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("不可出售")),
            "expected unsellable notice for quest item, got {:?}",
            s.active_hint
        );

        // 6. Equipped item dragged directly from equipment slot to shop -> rejected until unequipped
        let equip_x = inv_ox + 210.0 + 14.0;
        let equip_y = inv_oy + 78.0 + 14.0;
        s.on_mouse_down(equip_x, equip_y);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("starterBlade")
        );
        assert_eq!(s.progress.gold, expected_after_mat);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("卸")),
            "expected unequip-first notice when dragging equipped gear to shop, got {:?}",
            s.active_hint
        );

        // 7. Delilah post-clear shop (`KeyU` in post_clear) also supports side-by-side drag-sell
        s.mode = ScreenMode::Playing;
        s.state.post_clear = true;
        s.progress_panel = ProgressPanelKind::None;
        s.on_key(SessionKey::KeyU, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        s.bag_tab = 2; // Material (3 left)
        let (gx, gy) = bag_cell_pos(&s, "material");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(shop_drop_x, shop_drop_y);
        assert_eq!(s.progress.items.get("material").copied(), Some(2));
    }

    fn seed_active_combat_cooldowns_and_gauges(session: &mut GameSession) {
        // Trigger real consumable cooldown on slot 0 (HP potion) via headless input
        session.state.player.hp = session.state.player.max_hp * 0.5;
        let _ = session.on_key(SessionKey::Digit1, true);
        let _ = session.on_key(SessionKey::Digit1, false);
        assert!(
            session.state.player.consumable_cooldowns[0] > 0.0,
            "using HP potion in dungeon must start consumable slot 0 cooldown"
        );
        // Also populate additional consumable slots, skill cooldowns, and combat gauges
        session.state.player.consumable_cooldowns[1] = 2.5;
        session.state.player.consumable_cooldowns[5] = 4.0;
        for cd in session.state.player.skill_cooldowns.values_mut() {
            *cd = 6.5;
        }
        session.state.player.hellbenter_tier = 4;
        session.state.player.hellbenter_charge = 3;
        session.state.player.stance_drain_timer = 1.25;
        session.state.player.buff_icon_timer = 9.0;
        session.state.player.buff_icon_id = Some("frenzy".to_string());
        session
            .state
            .player
            .buffs
            .insert("frenzy".to_string(), 15.0);
        session.state.player.freeze_timer = 2.0;
        session.state.player.poison_timer = 5.5;
        session.state.player.poison_tick_timer = 0.4;
        session.state.player.curse_timer = 4.5;
        session.state.player.grabbed_timer = 1.1;
        session.state.player.grabber_id = Some(99);
        session.state.player.grab_tick_timer = 0.25;
    }

    fn assert_all_cooldowns_and_combat_gauges_cleared(session: &GameSession, ctx: &str) {
        assert!(
            !session.state.player.skill_cooldowns.is_empty(),
            "{ctx}: skill_cooldowns map should retain castable skill entries"
        );
        for (skill_id, &cd) in &session.state.player.skill_cooldowns {
            assert_eq!(
                cd, 0.0,
                "{ctx}: skill cooldown for `{skill_id}` must reset to 0.0, got {cd}"
            );
        }
        assert_eq!(
            session.state.player.consumable_cooldowns, [0.0; 6],
            "{ctx}: all 6 consumable cooldown slots must reset to 0.0"
        );
        assert_eq!(
            session.state.player.hellbenter_tier, 0,
            "{ctx}: hellbenter_tier must reset to 0"
        );
        assert_eq!(
            session.state.player.hellbenter_charge, 0,
            "{ctx}: hellbenter_charge must reset to 0"
        );
        assert_eq!(
            session.state.player.stance_drain_timer, 0.0,
            "{ctx}: stance_drain_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.buff_icon_timer, 0.0,
            "{ctx}: buff_icon_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.buff_icon_id, None,
            "{ctx}: buff_icon_id must reset to None"
        );
        assert!(
            session.state.player.buffs.is_empty(),
            "{ctx}: active buffs must be cleared"
        );
        assert_eq!(
            session.state.player.freeze_timer, 0.0,
            "{ctx}: freeze_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.poison_timer, 0.0,
            "{ctx}: poison_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.poison_tick_timer, 0.0,
            "{ctx}: poison_tick_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.curse_timer, 0.0,
            "{ctx}: curse_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.grabbed_timer, 0.0,
            "{ctx}: grabbed_timer must reset to 0.0"
        );
        assert_eq!(
            session.state.player.grabber_id, None,
            "{ctx}: grabber_id must reset to None"
        );
        assert_eq!(
            session.state.player.grab_tick_timer, 0.0,
            "{ctx}: grab_tick_timer must reset to 0.0"
        );
    }

    #[test]
    fn test_f4_return_to_town_clears_all_cooldowns_and_combat_gauges() {
        let mut session = GameSession::default_headless();
        session.restart_run("mirkwood", 123);
        seed_active_combat_cooldowns_and_gauges(&mut session);

        let _ = session.on_key(SessionKey::F4, true);
        assert_eq!(session.mode, ScreenMode::Town);
        assert_all_cooldowns_and_combat_gauges_cleared(&session, "F4 return to town");
    }

    #[test]
    fn test_post_clear_continue_return_town_region_return_and_retry_clear_cooldowns() {
        // 1. Post-clear Continue menu -> ReturnTown (mouse click)
        let mut session = GameSession::default_headless();
        session.restart_run("mirkwood", 321);
        seed_active_combat_cooldowns_and_gauges(&mut session);
        session.state.victory = true;
        session.state.post_clear = true;
        let _ = session.on_mouse_down(650.0, 145.0);
        assert_eq!(session.mode, ScreenMode::Town);
        assert_all_cooldowns_and_combat_gauges_cleared(&session, "Continue ReturnTown");

        // 2. Post-clear Continue menu -> SelectStage -> Region Select -> Escape
        session.restart_run("mirkwood", 322);
        seed_active_combat_cooldowns_and_gauges(&mut session);
        session.state.victory = true;
        session.state.post_clear = true;
        let _ = session.on_mouse_down(650.0, 110.0);
        assert_eq!(session.mode, ScreenMode::Region);
        let _ = session.on_key(SessionKey::Escape, true);
        assert_eq!(session.mode, ScreenMode::Town);
        assert_all_cooldowns_and_combat_gauges_cleared(&session, "Region Select Escape");

        // 3. Post-clear Continue menu -> SelectStage -> Region Select -> ReturnTown button click
        session.restart_run("mirkwood", 323);
        seed_active_combat_cooldowns_and_gauges(&mut session);
        session.state.victory = true;
        session.state.post_clear = true;
        let _ = session.on_mouse_down(650.0, 110.0);
        assert_eq!(session.mode, ScreenMode::Region);
        let (rx, ry) = crate::render_to_view_coords(600.0, 530.0);
        assert_eq!(
            hit_test_region_select(&session.region_selected, rx, ry),
            Some(RegionSelectAction::ReturnTown)
        );
        let _ = session.on_mouse_down(rx, ry);
        assert_eq!(session.mode, ScreenMode::Town);
        assert_all_cooldowns_and_combat_gauges_cleared(&session, "Region Select ReturnTown click");

        // 4. Post-clear Continue menu -> Retry ("再次挑战")
        session.restart_run("mirkwood", 324);
        seed_active_combat_cooldowns_and_gauges(&mut session);
        session.state.victory = true;
        session.state.post_clear = true;
        let _ = session.on_mouse_down(650.0, 75.0);
        assert_eq!(session.mode, ScreenMode::Playing);
        assert_all_cooldowns_and_combat_gauges_cleared(&session, "Continue Retry");
    }

    #[test]
    fn test_real_skill_and_consumable_cast_then_town_return_hud_has_no_cooldown_overlay() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let sprites = render_rs::SpriteStore::load_from_root(&root);
        let mut fonts = render_rs::GlyphCache::new(None);

        let render_town_pixmap = |session: &GameSession, fonts: &mut render_rs::GlyphCache| {
            let mut pix = tiny_skia::Pixmap::new(render_rs::RENDER_WIDTH, render_rs::RENDER_HEIGHT)
                .expect("800x600");
            let mut c = render_rs::Canvas::new(&mut pix, fonts);
            let pname = session
                .state
                .player
                .name
                .as_deref()
                .unwrap_or(&session.player_name);
            let frame = render_rs::SceneFrame {
                scene: render_rs::SceneContent::Town {
                    view: render_rs::TownView {
                        zone: session.town.zone,
                        player_x: session.town.x,
                        player_z: session.town.z,
                        facing: session.town.facing,
                        camera_x: session.town.camera_x,
                        time: session.town_time,
                        moving: session.town.moving,
                        walk: session.town.walk,
                        player_level: session.state.player.level.max(1),
                        player_name: pname,
                        zone_fade_alpha: session.town.zone_fade_alpha(),
                        title_alpha: session.town.title_alpha(),
                    },
                    state: &session.state,
                },
                progress: &session.progress,
                records: &session.records,
                loadout: &session.loadout,
                map_mode: session.map_mode,
                region_selected: &session.region_selected,
                overlay: render_rs::ModalOverlay {
                    progress_panel: session.progress_panel,
                    character_info_open: session.character_info_open,
                    character_info_tab: session.character_info_tab,
                    character_info_offset: session.character_info_offset,
                    bag_tab: session.bag_tab,
                    mail_selected: session.mail_selected,
                    confirm_repair_all: session.confirm_repair_all,
                    shop_view: session.shop_view(),
                    loadout_open: session.loadout_open,
                    loadout_slot: session.loadout_slot,
                    town_map_open: session.town_map_open,
                    system_menu: render_rs::SystemMenuState {
                        bgm_enabled: session.bgm_enabled,
                        sfx_enabled: session.sfx_enabled,
                    },
                    hint: None,
                    hover_view: None,
                    drag_payload: None,
                    panel_offset: (0.0, 0.0),
                },
            };
            render_rs::render_frame(&mut c, &sprites, &frame);
            pix
        };

        // Baseline clean town session at exact same town pose
        let mut baseline = GameSession::default_headless();
        baseline.town = TownMotion::return_from_dungeon();
        baseline.mode = ScreenMode::Town;
        baseline.town_time = 0.0;

        // Dungeon session: cast a real skill (slot A) + use consumable (slot 1)
        let mut session = GameSession::default_headless();
        session.restart_run("mirkwood", 555);
        // Step past room entry transition so input is active
        for _ in 0..30 {
            let _ = session.tick(DT);
        }
        let first_skill = session.loadout[0]
            .clone()
            .expect("slot 0 must have a bound skill");
        let _ = session.on_key(SessionKey::KeyA, true);
        let _ = session.tick(DT);
        let _ = session.on_key(SessionKey::KeyA, false);
        for _ in 0..45 {
            let _ = session.tick(DT);
        }
        assert!(
            session
                .state
                .player
                .skill_cooldowns
                .get(&first_skill)
                .copied()
                .unwrap_or(0.0)
                > 0.0,
            "casting `{first_skill}` via KeyA must put it on cooldown"
        );
        session.state.player.hp = session.state.player.max_hp * 0.5;
        let _ = session.on_key(SessionKey::Digit1, true);
        let _ = session.on_key(SessionKey::Digit1, false);
        assert!(
            session.state.player.consumable_cooldowns[0] > 0.0,
            "using HP potion via Digit1 must put consumable slot 0 on cooldown"
        );
        // Match baseline consumable stack count so HUD badges are identical
        baseline.progress = session.progress.clone();
        baseline.state.player.level = session.state.player.level;

        // Return to town via F4
        let _ = session.on_key(SessionKey::F4, true);
        assert_eq!(session.mode, ScreenMode::Town);
        session.town_time = 0.0;

        let pix_clean = render_town_pixmap(&baseline, &mut fonts);
        let pix_after_return = render_town_pixmap(&session, &mut fonts);

        // Compare pixels inside both skill slot 0 and consumable slot 0: must match clean town 1:1
        let check_slot_identical = |rect: [f32; 4], label: &str| {
            let x0 = rect[0].floor() as u32;
            let y0 = rect[1].floor() as u32;
            let x1 = (rect[0] + rect[2]).ceil() as u32;
            let y1 = (rect[1] + rect[3]).ceil() as u32;
            let mut diff_pixels = 0usize;
            for py in y0..y1 {
                for px in x0..x1 {
                    let idx = ((py * render_rs::RENDER_WIDTH + px) * 4) as usize;
                    if pix_clean.data()[idx..idx + 4] != pix_after_return.data()[idx..idx + 4] {
                        diff_pixels += 1;
                    }
                }
            }
            assert_eq!(
                diff_pixels, 0,
                "{label} must have zero cooldown overlay or countdown text pixels in town (diff={diff_pixels})"
            );
        };

        check_slot_identical(render_rs::hud_classic::SKILL_SLOT_RECTS[0], "skill slot 0");
        check_slot_identical(
            render_rs::hud_classic::CONSUMABLE_SLOT_RECTS[0],
            "consumable slot 0",
        );
    }

    #[test]
    fn test_bottom_hud_buttons_toggle_panels_in_town_and_dungeon() {
        let pt = |nx: f32, ny: f32| -> (f32, f32) {
            (
                render_rs::hud_classic::native_x(nx),
                render_rs::hud_classic::native_y(ny),
            )
        };
        let bag_pt = pt(430.0, 555.0);
        let skill_pt = pt(370.0, 555.0);
        let quest_pt = pt(346.0, 522.0);
        let char_info_pt = pt(358.0, 585.0);
        let cash_shop_pt = pt(400.0, 544.0);
        let mail_pt = pt(454.0, 522.0);
        let sys_menu_pt = pt(442.0, 585.0);

        // --- Town mode ---
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // Bag toggle
        s.on_mouse_down(bag_pt.0, bag_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        s.on_mouse_down(bag_pt.0, bag_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // Skill toggle
        s.on_mouse_down(skill_pt.0, skill_pt.1);
        assert!(s.loadout_open);
        s.on_mouse_down(skill_pt.0, skill_pt.1);
        assert!(!s.loadout_open);

        // Quest toggle via center-cluster Quest button + Esc close
        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // Quest toggle off by clicking the same Quest button again
        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // CharacterInfo toggle
        s.on_mouse_down(char_info_pt.0, char_info_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Equip);
        s.on_mouse_down(char_info_pt.0, char_info_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // Mutual exclusion across panels
        s.on_mouse_down(bag_pt.0, bag_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        s.on_mouse_down(skill_pt.0, skill_pt.1);
        assert!(s.loadout_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert!(!s.loadout_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // Clicking any panel button while town_map_open is true closes town_map_open
        for (btn, expected_panel, expected_loadout) in [
            (bag_pt, ProgressPanelKind::Bag, false),
            (skill_pt, ProgressPanelKind::None, true),
            (quest_pt, ProgressPanelKind::Quest, false),
            (char_info_pt, ProgressPanelKind::Equip, false),
        ] {
            s.progress_panel = ProgressPanelKind::None;
            s.loadout_open = false;
            s.town_map_open = true;
            s.on_mouse_down(btn.0, btn.1);
            assert!(
                !s.town_map_open,
                "town_map_open must close when clicking bottom HUD panel button"
            );
            assert_eq!(s.progress_panel, expected_panel);
            assert_eq!(s.loadout_open, expected_loadout);
        }

        // CashShop pushes non-intrusive offline notice without opening any modal
        s.progress_panel = ProgressPanelKind::None;
        s.loadout_open = false;
        s.active_hint = None;
        s.on_mouse_down(cash_shop_pt.0, cash_shop_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert!(!s.loadout_open);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("单机版暂不开放商城")),
            "expected offline cash-shop notice, got {:?}",
            s.active_hint
        );

        // Mail toggles Mail panel in Town; SystemMenu gear toggles SystemMenu
        s.on_mouse_down(mail_pt.0, mail_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Mail);
        assert!(!s.loadout_open);
        s.on_mouse_down(mail_pt.0, mail_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        s.on_mouse_down(sys_menu_pt.0, sys_menu_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::SystemMenu);
        assert!(!s.loadout_open);
        s.on_mouse_down(sys_menu_pt.0, sys_menu_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // --- Playing (Dungeon) mode ---
        s.restart_run(DEFAULT_STAGE, DEFAULT_SEED);
        assert_eq!(s.mode, ScreenMode::Playing);

        s.on_mouse_down(bag_pt.0, bag_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        s.on_mouse_down(bag_pt.0, bag_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        s.on_mouse_down(skill_pt.0, skill_pt.1);
        assert!(s.loadout_open);
        s.on_mouse_down(skill_pt.0, skill_pt.1);
        assert!(!s.loadout_open);

        s.on_mouse_down(quest_pt.0, quest_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        s.on_mouse_down(char_info_pt.0, char_info_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Equip);
        s.on_mouse_down(char_info_pt.0, char_info_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        s.active_hint = None;
        s.on_mouse_down(cash_shop_pt.0, cash_shop_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert!(!s.loadout_open);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("单机版暂不开放商城")),
            "expected offline cash-shop notice in dungeon, got {:?}",
            s.active_hint
        );
    }

    #[test]
    fn test_system_menu_gear_audio_toggles_return_to_title_and_close() {
        let gear_pt = (
            render_rs::hud_classic::native_x(442.0),
            render_rs::hud_classic::native_y(585.0),
        );
        let btn_center = |action: PanelAction| -> (f32, f32) {
            let r = render_rs::system_menu_button_rect(action).expect("system menu button rect");
            (r.x + r.w * 0.5, r.y + r.h * 0.5)
        };
        let bgm_pt = btn_center(PanelAction::ToggleBgm);
        let sfx_pt = btn_center(PanelAction::ToggleSfx);
        let title_pt = btn_center(PanelAction::ReturnToTitle);
        let close_pt = btn_center(PanelAction::Close);

        // --- Town mode: open via gear closes town_map_open & loadout_open ---
        let mut s = GameSession::default_headless();
        assert!(s.bgm_enabled);
        assert!(s.sfx_enabled);
        s.mode = ScreenMode::Town;
        s.town_map_open = true;
        s.loadout_open = true;

        s.on_mouse_down(gear_pt.0, gear_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::SystemMenu);
        assert!(!s.town_map_open);
        assert!(!s.loadout_open);

        // Toggle BGM off -> on
        let eff = s.on_mouse_down(bgm_pt.0, bgm_pt.1);
        assert!(!s.bgm_enabled);
        assert!(eff.contains(&SessionEffect::SetBgmEnabled(false)));
        let eff = s.on_mouse_down(bgm_pt.0, bgm_pt.1);
        assert!(s.bgm_enabled);
        assert!(eff.contains(&SessionEffect::SetBgmEnabled(true)));

        // Toggle SFX off -> on
        let eff = s.on_mouse_down(sfx_pt.0, sfx_pt.1);
        assert!(!s.sfx_enabled);
        assert!(eff.contains(&SessionEffect::SetSfxEnabled(false)));
        let eff = s.on_mouse_down(sfx_pt.0, sfx_pt.1);
        assert!(s.sfx_enabled);
        assert!(eff.contains(&SessionEffect::SetSfxEnabled(true)));

        // Close via "关闭" button
        s.on_mouse_down(close_pt.0, close_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // Re-open and close via Esc
        s.on_mouse_down(gear_pt.0, gear_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::SystemMenu);
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // --- Playing (Dungeon) mode: paused dungeon still allows clicking gear to open & use SystemMenu ---
        s.restart_run(DEFAULT_STAGE, DEFAULT_SEED);
        assert_eq!(s.mode, ScreenMode::Playing);
        s.on_key(SessionKey::KeyP, true);
        assert!(s.paused);
        s.on_mouse_down(gear_pt.0, gear_pt.1);
        assert_eq!(
            s.progress_panel,
            ProgressPanelKind::SystemMenu,
            "Paused dungeon must allow opening SystemMenu via bottom HUD gear button"
        );
        let eff = s.on_mouse_down(bgm_pt.0, bgm_pt.1);
        assert!(!s.bgm_enabled);
        assert!(eff.contains(&SessionEffect::SetBgmEnabled(false)));
        let eff = s.on_mouse_down(bgm_pt.0, bgm_pt.1);
        assert!(s.bgm_enabled);
        assert!(eff.contains(&SessionEffect::SetBgmEnabled(true)));
        s.on_mouse_down(close_pt.0, close_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        s.on_key(SessionKey::KeyP, true);
        assert!(!s.paused);

        // --- Playing (Dungeon) mode: gear opens SystemMenu, SFX mute suppresses PlaySounds,
        // and "返回标题画面" returns cleanly to Title and stops combat ---

        s.on_mouse_down(gear_pt.0, gear_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::SystemMenu);

        // Turn SFX off and verify combat tick emits no PlaySounds
        let eff = s.on_mouse_down(sfx_pt.0, sfx_pt.1);
        assert!(!s.sfx_enabled);
        assert!(eff.contains(&SessionEffect::SetSfxEnabled(false)));
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        s.on_key(SessionKey::KeyX, true);
        let tick_eff = s.tick(0.05);
        assert!(
            !tick_eff
                .iter()
                .any(|e| matches!(e, SessionEffect::PlaySounds(_))),
            "PlaySounds must be suppressed when sfx_enabled is false"
        );
        s.on_key(SessionKey::KeyX, false);

        // Open SystemMenu in dungeon and click "返回标题画面"
        s.on_mouse_down(gear_pt.0, gear_pt.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::SystemMenu);
        let combat_time_before = s.state.time;
        s.on_mouse_down(title_pt.0, title_pt.1);
        assert_eq!(s.mode, ScreenMode::Title);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert!(!s.loadout_open);
        assert!(!s.town_map_open);
        assert!(!s.paused);
        assert!(s.reward.is_none());

        // Subsequent tick runs Title mode without advancing dungeon combat state
        let title_eff = s.tick(0.05);
        assert_eq!(s.state.time, combat_time_before);
        assert!(title_eff
            .iter()
            .any(|e| matches!(e, SessionEffect::SyncTrack(_))));
    }

    #[test]
    fn test_singleplayer_mail_hud_button_seria_mailbox_claim_delete_and_dungeon_notice() {
        let to_view = |nx: f32, ny: f32| -> (f32, f32) { (VIEW_LEFT as f32 + nx * 0.9, ny * 0.9) };
        let mail_btn = to_view(454.0, 522.0);
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.town = TownMotion::enter_seria_room();

        // 1. Clicking bottom HUD Mail button in Town closes town_map/loadout, opens Mail panel, marks mail 0 read
        s.town_map_open = true;
        s.loadout_open = true;
        let effs = s.on_mouse_down(mail_btn.0, mail_btn.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::Mail);
        assert!(!s.town_map_open);
        assert!(!s.loadout_open);
        assert!(
            s.progress.mails[0].read,
            "opening mail panel marks selected mail read"
        );
        assert!(effs.contains(&SessionEffect::Save));

        // Clicking Mail button again toggles it closed
        let _ = s.on_mouse_down(mail_btn.0, mail_btn.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 2. Interacting with Seria's Room right-side mailbox opens the exact same Mail panel
        s.town.x = 575.0;
        s.town.z = 82.0;
        let _ = s.on_key(SessionKey::Space, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Mail);

        // 3. Delete before claim is rejected; claim adds gold+items once; delete then removes mail
        let gold_before = s.progress.gold;
        let hp_before = progress_rs::consumable_count(&s.progress, "hpPotion");
        let mp_before = progress_rs::consumable_count(&s.progress, "mpPotion");
        let expected_gold = s.progress.mails[0].gold;

        // Click Delete ("删除") at (477, 433) before claiming
        let effs = s.on_mouse_down(477.0, 433.0);
        assert!(!effs.contains(&SessionEffect::Save));
        assert_eq!(s.progress.mails.len(), 1);

        // Click Claim ("领取附件") at (397, 433)
        let effs = s.on_mouse_down(397.0, 433.0);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(s.progress.gold, gold_before + expected_gold);
        assert!(progress_rs::consumable_count(&s.progress, "hpPotion") > hp_before);
        assert!(progress_rs::consumable_count(&s.progress, "mpPotion") > mp_before);
        assert!(s.progress.mails[0].claimed);

        // Second click on Claim must not double-claim
        let effs = s.on_mouse_down(397.0, 433.0);
        assert!(!effs.contains(&SessionEffect::Save));
        assert_eq!(s.progress.gold, gold_before + expected_gold);

        // Now Delete ("删除") removes the read, claimed mail
        let effs = s.on_mouse_down(477.0, 433.0);
        assert!(effs.contains(&SessionEffect::Save));
        assert!(s.progress.mails.is_empty());

        // Close ("关闭") at (574, 433) closes Mail panel
        let _ = s.on_mouse_down(574.0, 433.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 4. In dungeon (Playing), clicking Mail button shows notice without opening panel or pausing
        s.restart_run(DEFAULT_STAGE, DEFAULT_SEED);
        assert_eq!(s.mode, ScreenMode::Playing);
        s.active_hint = None;
        let _ = s.on_mouse_down(mail_btn.0, mail_btn.1);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert!(!s.paused);
        assert!(
            s.active_hint
                .as_ref()
                .is_some_and(|(msg, _)| msg.contains("返回城镇后可查看邮件")),
            "expected dungeon mail notice, got {:?}",
            s.active_hint
        );
    }

    #[test]
    fn test_inventory_and_character_info_window_dragging_and_hit_testing() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // 1. Open Bag (物品栏), drag its title bar right+down by (+80, +40), verify offset & close at new pos
        let _ = s.on_key(SessionKey::KeyI, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        let (ox0, oy0) = render_rs::inventory_panel_origin_with_offset(false, s.panel_offset);
        let title_x = ox0 + 210.0;
        let title_y = oy0 + 16.0;
        let _ = s.on_mouse_down(title_x, title_y);
        s.on_mouse_move(title_x + 80.0, title_y + 40.0);
        let _ = s.on_mouse_up(title_x + 80.0, title_y + 40.0);
        assert!(
            s.panel_offset.0 > 40.0 && s.panel_offset.1 > 10.0,
            "bag window should move when dragged by title bar, got {:?}",
            s.panel_offset
        );
        let (ox1, oy1) = render_rs::inventory_panel_origin_with_offset(false, s.panel_offset);
        // Clicking Close at the dragged position closes the Bag
        let _ = s.on_mouse_down(ox1 + 230.0, oy1 + 354.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);

        // 2. Open independent CharacterInfo (个人信息) via bottom HUD button, drag its title bar, close at dragged pos
        let _ = s.on_mouse_down(
            render_rs::hud_classic::native_x(358.0),
            render_rs::hud_classic::native_y(585.0),
        );
        assert_eq!(s.progress_panel, ProgressPanelKind::Equip);
        assert_eq!(s.panel_offset, (0.0, 0.0));
        let (sox0, soy0) = render_rs::status_panel_origin_with_offset(s.panel_offset);
        let _ = s.on_mouse_down(sox0 + 140.0, soy0 + 10.0);
        s.on_mouse_move(sox0 + 80.0, soy0 + 40.0);
        let _ = s.on_mouse_up(sox0 + 80.0, soy0 + 40.0);
        assert!(
            s.panel_offset.0 < -20.0 && s.panel_offset.1 > 10.0,
            "character info window should move when dragged by title bar, got {:?}",
            s.panel_offset
        );
        let (cx, cy, cw, ch) = render_rs::character_info_close_rect(false, s.character_info_offset);
        let _ = s.on_mouse_down(cx + cw * 0.5, cy + ch * 0.5);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
    }

    #[test]
    fn test_town_npc_left_click_opens_seria_mailbox_storage_seria_and_outdoor_npcs() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.town = TownMotion::enter_seria_room();
        // Stand on the far left of Seria's Room (far from the right-side mailbox).
        s.town.x = 120.0;
        s.town.z = 20.0;

        // 1. Clicking right-side mailbox (x=575, z=82 -> arena center ~695, 318) opens Mail directly.
        let _ = s.on_mouse_down(695.0, 318.0);
        assert_eq!(
            s.progress_panel,
            ProgressPanelKind::Mail,
            "left-clicking Seria's Room right-side mailbox must open Mail panel from anywhere on screen"
        );
        s.progress_panel = ProgressPanelKind::None;

        // 2. Clicking golden storage chest (x=185, z=92 -> arena center ~305, 316) opens Bag.
        let _ = s.on_mouse_down(305.0, 316.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        s.progress_panel = ProgressPanelKind::None;

        // 3. Clicking Seria (x=360, z=102 -> arena center ~480, 280) opens Quest.
        let _ = s.on_mouse_down(480.0, 280.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::Quest);
        s.progress_panel = ProgressPanelKind::None;

        // 4. While town map is open, clicking the mailbox behind the map must NOT open Mail.
        s.town_map_open = true;
        let _ = s.on_mouse_down(695.0, 318.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        s.town_map_open = false;

        // 5. Outdoor NPC click: Alley Kanna (x=680, z=74) with camera_x=353 -> sx=327 -> ax=447.
        s.town.zone = TownZone::Alley;
        s.town.camera_x = 353.0;
        let _ = s.on_mouse_down(447.0, 315.0);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
    }

    #[test]
    fn test_sunderlandpoison_end_to_end_headless_loop_rewards_and_reset() {
        use reward_rs::{RewardPhase, TIME_CHEST, TIME_FADE, TIME_FLIP, TIME_REVEAL};

        // 1. Region select unlock chain: clearing sunderland unlocks sunderlandpoison directly
        let mut s = GameSession::default_headless();
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "mirkwood", 1);
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "mirkwooddeep", 1);
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "sunderland", 1);
        assert!(progress_rs::is_stage_unlocked(
            &s.progress,
            "sunderlandpoison",
            false
        ));

        let card = render_rs::region_select::REGION_CARDS
            .iter()
            .find(|c| c.id == "sunderlandpoison")
            .expect("sunderlandpoison card exists");
        assert!(card.playable);
        assert_eq!(card.level_text, "推荐等级：Lv.8~11");

        // Enter sunderlandpoison from Region Select
        s.mode = ScreenMode::Region;
        s.region_selected = "sunderlandpoison".to_string();
        let _ = s.on_key(SessionKey::Enter, true);
        let _ = s.on_key(SessionKey::Enter, false);
        assert_eq!(s.mode, ScreenMode::Playing);
        assert_eq!(s.state.stage_id, "sunderlandpoison");

        // 2. Verify 4x3 10-room spiral topology & main 7-room route (0,0)->(1,0)->(1,1)->(2,1)->(3,1)->(3,0)->(2,0)
        let dun = s
            .state
            .dungeon
            .clone()
            .expect("sunderlandpoison must have a 4x3 dungeon");
        assert_eq!(dun.cols, 4);
        assert_eq!(dun.rows, 3);
        assert_eq!(dun.cells.len(), 10);
        let cell_at = |gx: usize, gy: usize| -> usize {
            dun.cells
                .iter()
                .position(|c| c.col == gx && c.row == gy)
                .unwrap_or_else(|| panic!("missing cell ({gx},{gy})"))
        };
        let c00 = cell_at(0, 0);
        let c10 = cell_at(1, 0);
        let c11 = cell_at(1, 1);
        let c21 = cell_at(2, 1);
        let c31 = cell_at(3, 1);
        let c30 = cell_at(3, 0);
        let c20 = cell_at(2, 0);
        assert_eq!(dun.entry, c00);
        assert_eq!(dun.boss, c20);
        assert!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c10], "E").is_none(),
            "(1,0) must NOT connect East directly to Boss (2,0)"
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c00], "E"),
            Some(c10)
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c10], "S"),
            Some(c11)
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c11], "E"),
            Some(c21)
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c21], "E"),
            Some(c31)
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c31], "N"),
            Some(c30)
        );
        assert_eq!(
            core_rs::dungeon::door_neighbour(&dun, &dun.cells[c30], "W"),
            Some(c20)
        );

        // 3. Poison swamp slow + poison in room (3,1), and green-named champion + curse in room (2,1)
        let mut r30_state = core_rs::create_state(&core_rs::types::CreateStateOptions {
            seed: Some(1),
            stage: Some("sunderlandpoison"),
            cell: Some(c31),
            ..Default::default()
        });
        let swamp = r30_state
            .props
            .iter()
            .find(|p| p.piece.starts_with("poisonSwamp"))
            .expect("room (3,1) must have a poisonSwamp hazard")
            .clone();
        r30_state.player.x = swamp.x;
        r30_state.player.z = swamp.z;
        r30_state.player.y = 0.0;
        r30_state.enemies.clear();
        assert!(core_rs::dungeon::player_in_poison_swamp(&r30_state));
        let mut r30_in = core_rs::types::Input::default();
        for _ in 0..45 {
            core_rs::step(&mut r30_state, &r30_in, Some(DT));
        }
        assert!(
            r30_state.player.poison_timer > 0.0,
            "standing in poison swamp must inflict poison within 0.75s"
        );
        r30_in.right = true;
        let x0 = r30_state.player.x;
        core_rs::step(&mut r30_state, &r30_in, Some(DT));
        assert!(r30_state.player.x > x0);

        let r21_state = core_rs::create_state(&core_rs::types::CreateStateOptions {
            seed: Some(1),
            stage: Some("sunderlandpoison"),
            cell: Some(c21),
            ..Default::default()
        });
        assert!(
            r21_state
                .enemies
                .iter()
                .any(|e| e.kind == "kurogaruChampion" && e.champion.is_some()),
            "room (2,1) must spawn green-named champion 诅咒之暗咒猫妖"
        );

        // 4. Boss room (2,0): pick a deterministic seed that rolls 归泉之铃 (guiquanBell)
        let bell_seed = (1..=64u32)
            .find(|&seed| {
                reward_rs::create(Some(seed), Some("sunderlandpoison"))
                    .is_some_and(|rw| rw.item_id == "guiquanBell")
            })
            .expect("a seed in 1..=64 must roll guiquanBell for sunderlandpoison");

        s.restart_run("sunderlandpoison", bell_seed);
        // Jump session into Boss room (2,0) with Penril
        s.state = core_rs::create_state(&core_rs::types::CreateStateOptions {
            seed: Some(bell_seed),
            stage: Some("sunderlandpoison"),
            cell: Some(c20),
            ..Default::default()
        });
        s.state.transition = 0.0;
        s.state.intro_t = None;
        let penril = s
            .state
            .enemies
            .iter()
            .find(|e| e.kind == "penrilBoss")
            .expect("boss room (2,0) must spawn penrilBoss");
        assert_eq!(penril.behavior, "boss");
        assert_eq!(penril.level, 11);

        // Defeat all enemies in boss room via real combat damage to trigger authentic boss death + clear
        let gold_before = s.progress.gold;
        let bell_before = s.progress.items.get("guiquanBell").copied().unwrap_or(0);
        for i in 0..s.state.enemies.len() {
            let lethal = s.state.enemies[i].max_hp + 999.0;
            core_rs::combat::damage_enemy(
                &mut s.state,
                i,
                lethal,
                0.0,
                0.0,
                &core_rs::combat::DamageEnemyOptions::default(),
            );
        }
        for _ in 0..360 {
            s.tick(DT);
            if s.state.victory && s.reward.is_some() {
                break;
            }
        }
        assert!(s.state.victory, "clearing boss room must trigger victory");
        assert!(
            !s.state.post_clear,
            "sunderlandpoison clear must enter card flip before post_clear"
        );

        // 5. Full 4-card flip flow (cannot skip with Space/Enter)
        let rw = s
            .reward
            .as_ref()
            .expect("sunderlandpoison clear must create card-flip reward");
        assert_eq!(rw.phase, RewardPhase::Stats);
        assert_eq!(rw.item_id, "guiquanBell");
        assert_eq!(rw.item, "归泉之铃");
        assert!((700..=1600).contains(&rw.gold));
        let reward_gold = rw.gold;

        // Space fast-forwards Stats -> Chest, never skips into post_clear
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Chest);
        assert!(!s.state.post_clear);
        s.on_key(SessionKey::Enter, true);
        s.on_key(SessionKey::Enter, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Chest);
        assert!(!s.state.post_clear);

        // Advance to face-up Cards, verify Space/Enter cannot skip, pick card 1
        s.tick(TIME_CHEST + TIME_FLIP + 0.05);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Cards);
        assert!(s.reward.as_ref().unwrap().face_up);
        s.on_key(SessionKey::Space, true);
        s.on_key(SessionKey::Space, false);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Cards);

        let effs = s.on_key(SessionKey::Digit2, true);
        s.on_key(SessionKey::Digit2, false);
        assert!(effs.contains(&SessionEffect::Save));
        assert_eq!(s.reward.as_ref().unwrap().picked, Some(1));
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Reveal);
        assert_eq!(s.progress.gold, gold_before + reward_gold);
        assert_eq!(
            s.progress.items.get("guiquanBell").copied().unwrap_or(0),
            bell_before + 1
        );

        // Double-claiming does not grant a second time
        assert!(reward_rs::take_prize(s.reward.as_mut().unwrap()).is_none());

        // Complete Reveal + Fade -> Done -> enters post_clear with Continue? menu
        s.tick(TIME_REVEAL + TIME_FADE + 0.1);
        assert_eq!(s.reward.as_ref().unwrap().phase, RewardPhase::Done);
        assert!(s.state.post_clear);

        // 6. 归泉之铃 cannot be equipped by Slayer, and CAN be sold at NPC shop
        assert!(matches!(
            progress_rs::try_equip(&mut s.progress, "guiquanBell", "swordman", 12),
            Err(progress_rs::EquipError::WrongJob(_))
        ));
        let gold_before_sell = s.progress.gold;
        let sold = progress_rs::sell_item(&mut s.progress, "guiquanBell")
            .expect("guiquanBell must be sellable");
        assert!(sold > 0);
        assert_eq!(s.progress.gold, gold_before_sell + sold);

        // 7. Continue? menu -> Retry ("再次挑战") & ReturnTown ("返回城镇") cleanly reset all statuses & cooldowns
        seed_active_combat_cooldowns_and_gauges(&mut s);
        let _ = s.on_mouse_down(650.0, 75.0); // ContinueAction::Retry
        assert_eq!(s.mode, ScreenMode::Playing);
        assert_eq!(s.state.stage_id, "sunderlandpoison");
        assert!(!s.state.post_clear);
        assert_all_cooldowns_and_combat_gauges_cleared(&s, "sunderlandpoison Continue Retry");

        seed_active_combat_cooldowns_and_gauges(&mut s);
        s.state.victory = true;
        s.state.post_clear = true;
        let _ = s.on_mouse_down(650.0, 145.0); // ContinueAction::ReturnTown
        assert_eq!(s.mode, ScreenMode::Town);
        assert_all_cooldowns_and_combat_gauges_cleared(&s, "sunderlandpoison Continue ReturnTown");
    }

    #[test]
    fn test_sunderlandpoison_end_to_end_offscreen_render_frames() {
        use reward_rs::RewardPhase;

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let sprites = render_rs::SpriteStore::load_from_root(&root);
        let mut fonts = render_rs::canvas::GlyphCache::new(None);
        let mut pm = tiny_skia::Pixmap::new(render_rs::RENDER_WIDTH, render_rs::RENDER_HEIGHT)
            .expect("offscreen pixmap");

        let mut s = GameSession::default_headless();
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "mirkwood", 1);
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "mirkwooddeep", 1);
        progress_rs::record_stage_difficulty_clear(&mut s.progress, "sunderland", 1);

        let non_black_pixels = |buf: &tiny_skia::Pixmap| -> usize {
            buf.data()
                .chunks_exact(4)
                .filter(|px| px[0] > 4 || px[1] > 4 || px[2] > 4)
                .count()
        };

        let render_session_frame =
            |session: &GameSession,
             pm: &mut tiny_skia::Pixmap,
             fonts: &mut render_rs::canvas::GlyphCache| {
                let mut c = render_rs::Canvas::new(pm, fonts);
                let scene = match session.mode {
                    ScreenMode::Region => render_rs::SceneContent::Region {
                        selected_stage: &session.region_selected,
                        difficulty: core_rs::types::StageDifficulty::Normal,
                        max_unlocked_difficulty: progress_rs::max_unlocked_difficulty(
                            &session.progress,
                            &session.region_selected,
                        ),
                        test_mode: session.test_mode,
                        abyss: false,
                    },
                    _ => render_rs::SceneContent::Dungeon {
                        state: &session.state,
                        paused: session.paused,
                        show_help: session.show_help,
                        reward: session.reward.as_ref(),
                    },
                };
                let frame = render_rs::SceneFrame {
                    scene,
                    progress: &session.progress,
                    records: &session.records,
                    loadout: &session.loadout,
                    map_mode: session.map_mode,
                    region_selected: &session.region_selected,
                    overlay: render_rs::ModalOverlay {
                        progress_panel: session.progress_panel,
                        character_info_open: session.character_info_open,
                        character_info_tab: session.character_info_tab,
                        character_info_offset: session.character_info_offset,
                        bag_tab: session.bag_tab,
                        mail_selected: session.mail_selected,
                        confirm_repair_all: session.confirm_repair_all,
                        shop_view: session.shop_view(),
                        loadout_open: session.loadout_open,
                        loadout_slot: session.loadout_slot,
                        town_map_open: session.town_map_open,
                        system_menu: render_rs::SystemMenuState {
                            bgm_enabled: session.bgm_enabled,
                            sfx_enabled: session.sfx_enabled,
                        },
                        hint: None,
                        hover_view: None,
                        drag_payload: None,
                        panel_offset: (0.0, 0.0),
                    },
                };
                render_rs::render_frame(&mut c, &sprites, &frame);
            };

        // 1. Region Select with sunderlandpoison selected
        s.mode = ScreenMode::Region;
        s.region_selected = "sunderlandpoison".to_string();
        render_session_frame(&s, &mut pm, &mut fonts);
        assert!(non_black_pixels(&pm) > 50_000);

        // 2. In-dungeon room with poison + curse active
        s.restart_run("sunderlandpoison", 7);
        s.state.transition = 0.0;
        s.state.intro_t = None;
        s.state.player.poison_timer = 4.0;
        s.state.player.curse_timer = 4.0;
        render_session_frame(&s, &mut pm, &mut fonts);
        let dungeon_frame = pm.data().to_vec();
        assert!(non_black_pixels(&pm) > 50_000);

        // 3. Reward card reveal showing 归泉之铃
        s.state.victory = true;
        s.state.post_clear = false;
        let mut rw = reward_rs::create(Some(1), Some("sunderlandpoison")).expect("reward");
        rw.item_id = "guiquanBell".to_string();
        rw.item = "归泉之铃".to_string();
        rw.gold = 786;
        rw.phase = RewardPhase::Reveal;
        rw.picked = Some(1);
        rw.face_up = true;
        rw.t = 1.0;
        rw.elapsed = 18.0;
        s.reward = Some(rw);
        render_session_frame(&s, &mut pm, &mut fonts);
        assert!(non_black_pixels(&pm) > 50_000);
        assert_ne!(
            pm.data(),
            dungeon_frame.as_slice(),
            "reward reveal frame must differ from active dungeon frame"
        );

        // 4. Post-clear play with Continue? menu
        s.state.post_clear = true;
        s.reward.as_mut().unwrap().phase = RewardPhase::Done;
        render_session_frame(&s, &mut pm, &mut fonts);
        assert!(non_black_pixels(&pm) > 50_000);
    }

    #[test]
    fn test_character_info_key_m_f3_mute_tabs_right_click_unequip_and_side_by_side_bag() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;

        // 1. Global F3 emits ToggleMute; KeyM opens 个人信息(M) instead of muting
        let fx_f3 = s.on_key(SessionKey::F3, true);
        assert!(
            fx_f3.contains(&SessionEffect::ToggleMute),
            "F3 must emit global ToggleMute"
        );
        let fx_m = s.on_key(SessionKey::KeyM, true);
        assert!(
            !fx_m.contains(&SessionEffect::ToggleMute),
            "KeyM must no longer emit ToggleMute"
        );
        assert!(s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Equip);

        // 2. Pressing KeyI while 个人信息(M) is open keeps BOTH open side-by-side
        let _ = s.on_key(SessionKey::KeyI, true);
        assert!(s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);

        // 3. Clicking each of the 3 single-player tabs switches character_info_tab (0..3)
        for tab in [1, 2, 0] {
            let (tx, ty, tw, th) =
                render_rs::character_info_tab_rect(tab, true, s.character_info_offset)
                    .expect("tab rect");
            let _ = s.on_mouse_down(tx + tw * 0.5, ty + th * 0.5);
            assert_eq!(s.character_info_tab, tab);
        }

        // 4. Right-clicking weapon slot on 个人信息(M) unequips it and live-recalculates stats
        assert!(s
            .progress
            .equipment
            .get("weapon")
            .and_then(|v| v.as_ref())
            .is_some());
        let patk_before =
            progress_rs::compute_character_stats(&s.progress, s.state.player.level).phys_atk;
        let (wx, wy, ww, wh) =
            render_rs::character_info_equip_slot_rect(0, true, s.character_info_offset)
                .expect("weapon slot");
        let fx_unequip = s.on_right_click(wx + ww * 0.5, wy + wh * 0.5);
        assert!(fx_unequip.contains(&SessionEffect::Save));
        assert!(s
            .progress
            .equipment
            .get("weapon")
            .and_then(|v| v.as_ref())
            .is_none());
        let patk_after =
            progress_rs::compute_character_stats(&s.progress, s.state.player.level).phys_atk;
        assert!(
            patk_after < patk_before,
            "unequipping weapon via right-click on 个人信息(M) must reduce live phys_atk"
        );

        // 5. Clicking the weapon back in side-by-side 装备栏(I) re-equips it live
        let (iox, ioy) = render_rs::inventory_panel_origin_with_offset(true, s.panel_offset);
        let _ = s.on_right_click(iox + 24.0, ioy + 186.0);
        assert!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_ref())
                .is_some(),
            "right-clicking bag weapon in side-by-side 装备栏(I) must re-equip it"
        );

        // 6. Clicking [X] on 个人信息(M) closes ONLY 个人信息(M) and keeps 装备栏(I) open
        let (cx, cy, cw, ch) = render_rs::character_info_close_rect(true, s.character_info_offset);
        let _ = s.on_mouse_down(cx + cw * 0.5, cy + ch * 0.5);
        assert!(!s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);

        // 7. KeyM re-opens 个人信息(M) side-by-side with open 装备栏(I), and KeyM again closes it
        let _ = s.on_key(SessionKey::KeyM, true);
        assert!(s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);
        let _ = s.on_key(SessionKey::KeyM, true);
        assert!(!s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Bag);

        // 8. Also works in Playing mode
        s.mode = ScreenMode::Playing;
        s.progress_panel = ProgressPanelKind::None;
        let _ = s.on_key(SessionKey::KeyM, true);
        assert!(s.character_info_open);
        assert_eq!(s.progress_panel, ProgressPanelKind::Equip);
        let fx_play_f3 = s.on_key(SessionKey::F3, true);
        assert!(fx_play_f3.contains(&SessionEffect::ToggleMute));
    }

    #[test]
    fn test_twelve_slot_quickbar_casting_empty_guard_and_panel_drag_drop() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 42);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        assert_eq!(s.loadout.len(), loadout_rs::SLOT_COUNT);
        assert_eq!(s.loadout[0].as_deref(), Some("tripleSlash")); // A
        assert_eq!(s.loadout[1].as_deref(), Some("upSlash")); // S
        assert_eq!(s.loadout[2].as_deref(), Some("ghostSlash")); // D
        assert_eq!(s.loadout[9].as_deref(), Some("crossSlash")); // R

        // 1. Empty slots (W=7, F=3) must not misfire or spend MP
        let mp_before_empty = s.state.player.mp;
        for empty_key in [SessionKey::KeyW, SessionKey::KeyF] {
            let _ = s.on_key(empty_key, true);
            let _ = s.tick(DT);
            let _ = s.on_key(empty_key, false);
            let _ = s.tick(DT);
        }
        assert_eq!(
            s.state.player.mp, mp_before_empty,
            "pressing empty quickbar slots must not spend MP"
        );
        assert!(
            s.state.player.skill_cooldowns.values().all(|&cd| cd <= 0.0),
            "pressing empty quickbar slots must not trigger any skill cooldown"
        );

        // 2. Upper-row key R (slot 9 = crossSlash) casts and puts crossSlash on cooldown
        let _ = s.on_key(SessionKey::KeyR, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyR, false);
        for _ in 0..10 {
            let _ = s.tick(DT);
        }
        assert!(
            s.state
                .player
                .skill_cooldowns
                .get("crossSlash")
                .copied()
                .unwrap_or(0.0)
                > 0.0,
            "KeyR must trigger upper-row slot 9 (crossSlash)"
        );

        // 3. Verify all upper-row keys Q/W/E/T/Y can cast bound skills
        let upper_tests = [
            (6usize, SessionKey::KeyQ, "normalWave"),
            (7usize, SessionKey::KeyW, "kazan"),
            (8usize, SessionKey::KeyE, "mountainBreaker"),
            (10usize, SessionKey::KeyT, "bloodSword"),
            (11usize, SessionKey::KeyY, "backstep"),
        ];
        for (slot_idx, key, skill_id) in upper_tests {
            s.restart_run("sunderlandpoison", 42);
            for _ in 0..30 {
                let _ = s.tick(DT);
            }
            s.state.player.mp = s.state.player.max_mp;
            s.loadout = loadout_rs::assign(&s.loadout, slot_idx, Some(skill_id));
            let _ = s.on_key(key, true);
            let _ = s.tick(DT);
            let _ = s.on_key(key, false);
            for _ in 0..6 {
                let _ = s.tick(DT);
            }
            assert!(
                s.state
                    .player
                    .skill_cooldowns
                    .get(skill_id)
                    .copied()
                    .unwrap_or(0.0)
                    > 0.0,
                "pressing {key:?} on upper-row slot {slot_idx} must cast `{skill_id}`"
            );
        }

        // 4. Open K loadout panel, select upper-row slot Q (6), click library skill 0, then
        // close panel and drag-swap Q (6) -> F (3) directly on the bottom HUD, then drag off to clear.
        let _ = s.on_key(SessionKey::KeyK, true);
        let _ = s.on_key(SessionKey::KeyK, false);
        assert!(s.loadout_open);

        // Click Q slot (idx 6) in K panel: ox=334, oy=80 -> (334+32+15, 80+26+15) = (381, 121)
        let _ = s.on_mouse_down(381.0, 121.0);
        let _ = s.on_mouse_up(381.0, 121.0);
        assert_eq!(s.loadout_slot, 6);

        // Click library skill 0 (`upSlash`) at (370, 224) -> assigns to slot 6 (swapping from S=1)
        let _ = s.on_mouse_down(370.0, 224.0);
        let fx = s.on_mouse_up(370.0, 224.0);
        assert!(fx.contains(&SessionEffect::Save));
        assert_eq!(s.loadout[6].as_deref(), Some("upSlash"));

        // Close panel and drag-swap directly on the bottom HUD from Q (6) to F (3)
        let _ = s.on_key(SessionKey::KeyK, true);
        let _ = s.on_key(SessionKey::KeyK, false);
        assert!(!s.loadout_open);

        let q_r = render_rs::hud_classic::SKILL_SLOT_RECTS[6];
        let f_r = render_rs::hud_classic::SKILL_SLOT_RECTS[3];
        let qx = render_rs::hud_classic::native_x(q_r[0] + q_r[2] * 0.5);
        let qy = render_rs::hud_classic::native_y(q_r[1] + q_r[3] * 0.5);
        let fx_x = render_rs::hud_classic::native_x(f_r[0] + f_r[2] * 0.5);
        let fx_y = render_rs::hud_classic::native_y(f_r[1] + f_r[3] * 0.5);

        let _ = s.on_mouse_down(qx, qy);
        let swap_fx = s.on_mouse_up(fx_x, fx_y);
        assert!(swap_fx.contains(&SessionEffect::Save));
        assert_eq!(s.loadout[3].as_deref(), Some("upSlash"));
        assert_eq!(s.loadout[6], None);

        // Drag F (3) off the HUD to clear it
        let _ = s.on_mouse_down(fx_x, fx_y);
        let clear_fx = s.on_mouse_up(300.0, 200.0);
        assert!(clear_fx.contains(&SessionEffect::Save));
        assert_eq!(s.loadout[3], None);
    }

    #[test]
    fn test_wave_wheel_slasher_key_q_default_slot_and_grab_flow() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 42);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        assert_eq!(
            s.loadout[6].as_deref(),
            Some("waveWheelSlasher"),
            "Q slot (index 6) must default to waveWheelSlasher (`裂波斩`)"
        );

        s.state.enemies.clear();
        s.state.player.x = 320.0;
        s.state.player.y = core_rs::ARENA_GROUND_Y;
        s.state.player.z = 0.0;
        s.state.player.facing = 1;
        s.state.player.on_ground = true;
        s.state.player.mp = s.state.player.max_mp;

        let mut target =
            core_rs::enemy::create_enemy(&mut s.state, "grunt", 370.0, 0.0, None, None);
        target.max_hp = 500.0;
        target.hp = 500.0;
        let target_id = target.id;
        s.state.enemies.push(target);

        let _ = s.on_key(SessionKey::KeyQ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyQ, false);

        let mut entered_grab = false;
        for _ in 0..75 {
            let _ = s.tick(DT);
            if s.state.player.wave_wheel_phase == 1 {
                entered_grab = true;
                assert!(s.state.player.invuln > 0.0);
                assert_eq!(s.state.player.wave_wheel_grabbed_id, Some(target_id));
            }
        }
        assert!(
            entered_grab,
            "pressing KeyQ must cast waveWheelSlasher and grab target"
        );
        assert!(
            s.state
                .player
                .skill_cooldowns
                .get("waveWheelSlasher")
                .copied()
                .unwrap_or(0.0)
                > 0.0,
            "waveWheelSlasher must enter independent cooldown after casting via KeyQ"
        );
    }

    #[test]
    fn test_delilah_click_sell_mode_buyback_single_and_all_repair() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Playing;
        s.state.post_clear = true;
        s.state.post_clear_camp_pos = Some((320.0, 40.0));
        s.progress.gold = 500;
        progress_rs::add_item(&mut s.progress, "ironGreatsword", 1);
        progress_rs::add_item(&mut s.progress, "material", 4);
        progress_rs::add_item(&mut s.progress, "frostCrystal", 2);
        progress_rs::add_item(&mut s.progress, "clothArmor", 1);
        assert!(progress_rs::equip(
            &mut s.progress,
            "clothArmor",
            "swordman",
            11
        ));
        progress_rs::degrade_weapon_durability(&mut s.progress, 8);
        progress_rs::degrade_armor_durability(&mut s.progress, 1, 6);

        let click_btn = |s: &mut GameSession, action: PanelAction| {
            let r = render_rs::shop_button_rect(action).expect("shop button rect");
            s.on_mouse_down(r.x + r.w * 0.5, r.y + r.h * 0.5);
            s.on_mouse_up(r.x + r.w * 0.5, r.y + r.h * 0.5);
        };
        let (inv_ox, inv_oy) = render_rs::inventory_panel_origin(true);
        let bag_cell_pos = |s: &GameSession, item_id: &str| -> (f32, f32) {
            let entries = render_rs::bag_entries_for_tab(&s.progress, s.bag_tab);
            let idx = entries
                .iter()
                .position(|&(id, _)| id == item_id)
                .expect("item in active bag tab");
            let col = idx % 8;
            let row = idx / 8;
            (
                inv_ox + 19.0 + col as f32 * 32.0 + 14.0,
                inv_oy + 176.0 + row as f32 * 32.0 + 14.0,
            )
        };

        // 1. Clicking Delilah NPC sprite directly in post_clear opens Delilah shop side-by-side
        let delilah_r = render_rs::post_clear_delilah_screen_rect(&s.state).expect("delilah rect");
        s.on_mouse_down(
            delilah_r.x + delilah_r.w * 0.5,
            delilah_r.y + delilah_r.h * 0.5,
        );
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        assert_eq!(s.shop_kind, render_rs::ShopKind::Delilah);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Browse);

        // 2. Toggle 出售 mode: single equip sells immediately, stackable left-click sells 1, Shift+left-click sells full stack
        click_btn(&mut s, PanelAction::ToggleShopSellMode);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Sell);

        // 2a. Single equipment
        s.bag_tab = 0;
        let (gx, gy) = bag_cell_pos(&s, "ironGreatsword");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(gx, gy);
        assert_eq!(
            s.progress.items.get("ironGreatsword").copied().unwrap_or(0),
            0
        );
        assert_eq!(s.shop_buyback.len(), 1);
        let sword_sell_gold = s.shop_buyback[0].total_gold;
        assert_eq!(s.progress.gold, 500 + sword_sell_gold);

        // 2b. Stackable material: plain left-click sells 1 unit
        s.bag_tab = 2;
        let (gx, gy) = bag_cell_pos(&s, "material");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(gx, gy);
        assert_eq!(s.progress.items.get("material").copied(), Some(3));
        assert_eq!(s.shop_buyback.len(), 2);
        assert_eq!(s.shop_buyback[1].count, 1);

        // 2c. Stackable material: Shift + left-click sells remaining full stack (3 units)
        s.on_key(SessionKey::ShiftLeft, true);
        let (gx, gy) = bag_cell_pos(&s, "material");
        s.on_mouse_down(gx, gy);
        s.on_mouse_up(gx, gy);
        s.on_key(SessionKey::ShiftLeft, false);
        assert_eq!(s.progress.items.get("material").copied().unwrap_or(0), 0);
        assert_eq!(s.shop_buyback.len(), 3);
        assert_eq!(s.shop_buyback[2].count, 3);

        // 2d. Unsellable guards in Sell mode: resurrectCoin, quest item, equipped weapon
        s.bag_tab = 1;
        let (gx, gy) = bag_cell_pos(&s, "resurrectCoin");
        s.on_mouse_down(gx, gy);
        assert_eq!(s.progress.items.get("resurrectCoin").copied(), Some(3));
        assert!(s
            .active_hint
            .as_ref()
            .is_some_and(|(m, _)| m.contains("不可出售")));

        s.bag_tab = 4;
        let (gx, gy) = bag_cell_pos(&s, "frostCrystal");
        s.on_mouse_down(gx, gy);
        assert_eq!(s.progress.items.get("frostCrystal").copied(), Some(2));
        assert!(s
            .active_hint
            .as_ref()
            .is_some_and(|(m, _)| m.contains("不可出售")));

        let weapon_x = inv_ox + 210.0 + 14.0;
        let weapon_y = inv_oy + 78.0 + 14.0;
        s.on_mouse_down(weapon_x, weapon_y);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("rustyBlade")
        );
        assert!(s
            .active_hint
            .as_ref()
            .is_some_and(|(m, _)| m.contains("卸")));

        // 3. Right-click exits Sell mode without closing shop or unequipping
        s.on_right_click(weapon_x, weapon_y);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Browse);
        assert_eq!(
            s.progress
                .equipment
                .get("weapon")
                .and_then(|v| v.as_deref()),
            Some("rustyBlade")
        );

        // 4. Session buyback: clicking buyback slot 0 buys back ironGreatsword at exact sell price
        let gold_before_buyback = s.progress.gold;
        let bb0 = render_rs::shop_buyback_slot_rect(render_rs::ShopKind::Delilah, 0).unwrap();
        s.on_mouse_down(bb0.x + bb0.w * 0.5, bb0.y + bb0.h * 0.5);
        assert_eq!(s.progress.items.get("ironGreatsword").copied(), Some(1));
        assert_eq!(s.progress.gold, gold_before_buyback - sword_sell_gold);
        assert_eq!(s.shop_buyback.len(), 2);

        // 4b. Clicking 购买 button in Browse mode buys back the latest remaining entry (3x material)
        let mat3_gold = s.shop_buyback.last().unwrap().total_gold;
        let gold_before_btn_bb = s.progress.gold;
        click_btn(&mut s, PanelAction::ShopBuy);
        assert_eq!(s.progress.items.get("material").copied(), Some(3));
        assert_eq!(s.progress.gold, gold_before_btn_bb - mat3_gold);
        assert_eq!(s.shop_buyback.len(), 1);

        // 5. Single-item repair (`修理` mode): repairs ONLY the clicked weapon slot, leaving armor damaged
        let weapon_cost = progress_rs::repair_cost_slot(&s.progress, "weapon");
        let armor_cost_before = progress_rs::repair_cost_slot(&s.progress, "top");
        assert!(weapon_cost > 0 && armor_cost_before > 0);
        click_btn(&mut s, PanelAction::ToggleShopRepairMode);
        assert_eq!(s.shop_mode, render_rs::ShopMode::RepairSingle);
        let gold_before_single_repair = s.progress.gold;
        s.on_mouse_down(weapon_x, weapon_y);
        assert_eq!(progress_rs::repair_cost_slot(&s.progress, "weapon"), 0);
        assert_eq!(s.progress.gold, gold_before_single_repair - weapon_cost);
        assert_eq!(
            progress_rs::repair_cost_slot(&s.progress, "top"),
            armor_cost_before,
            "single-item repair must leave other damaged slots untouched"
        );

        // 5b. Esc exits RepairSingle mode without closing shop
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Browse);

        // 6. 全部修理 repairs remaining damaged armor (confirm + click)
        click_btn(&mut s, PanelAction::RepairAll);
        assert!(s.confirm_repair_all);
        click_btn(&mut s, PanelAction::RepairAll);
        assert!(!s.confirm_repair_all);
        assert_eq!(progress_rs::repair_all_cost(&s.progress), 0);

        // 7. Closing shop clears session buyback list
        assert!(!s.shop_buyback.is_empty());
        s.on_key(SessionKey::Escape, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::None);
        assert!(
            s.shop_buyback.is_empty(),
            "closing shop must clear session buyback list"
        );
    }

    #[test]
    fn test_town_shop_reuses_sell_mode_and_session_buyback() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.progress.gold = 200;
        progress_rs::add_item(&mut s.progress, "ironGreatsword", 1);

        // Open town shop via KeyU (same path as 卡妮娜 / 火罐商店)
        s.on_key(SessionKey::KeyU, true);
        assert_eq!(s.progress_panel, ProgressPanelKind::Shop);
        assert_eq!(s.shop_kind, render_rs::ShopKind::Town);

        // Enter 出售 mode and click ironGreatsword
        let sell_btn = render_rs::shop_button_rect(PanelAction::ToggleShopSellMode).unwrap();
        s.on_mouse_down(sell_btn.x + sell_btn.w * 0.5, sell_btn.y + sell_btn.h * 0.5);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Sell);

        let (inv_ox, inv_oy) = render_rs::inventory_panel_origin(true);
        s.bag_tab = 0;
        let entries = render_rs::bag_entries_for_tab(&s.progress, 0);
        let idx = entries
            .iter()
            .position(|&(id, _)| id == "ironGreatsword")
            .unwrap();
        let gx = inv_ox + 19.0 + (idx % 8) as f32 * 32.0 + 14.0;
        let gy = inv_oy + 176.0 + (idx / 8) as f32 * 32.0 + 14.0;
        s.on_mouse_down(gx, gy);
        assert_eq!(s.shop_buyback.len(), 1);
        let sold_gold = s.shop_buyback[0].total_gold;
        assert_eq!(s.progress.gold, 200 + sold_gold);

        // Exit Sell mode via right-click, then click town shop buyback slot 0 (row 3)
        s.on_right_click(gx, gy);
        assert_eq!(s.shop_mode, render_rs::ShopMode::Browse);
        let bb0 = render_rs::shop_buyback_slot_rect(render_rs::ShopKind::Town, 0).unwrap();
        s.on_mouse_down(bb0.x + bb0.w * 0.5, bb0.y + bb0.h * 0.5);
        assert_eq!(s.progress.items.get("ironGreatsword").copied(), Some(1));
        assert_eq!(s.progress.gold, 200);
        assert!(s.shop_buyback.is_empty());
    }

    #[test]
    fn test_cross_slash_and_silver_fall_session_controls() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 99);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        assert_eq!(s.loadout[8].as_deref(), Some("silverFall")); // E
        assert_eq!(s.loadout[9].as_deref(), Some("crossSlash")); // R

        // 1. Single press R casts fast crossSlash opener without launching a wave projectile
        s.state.enemies.clear();
        s.state.player.mp = s.state.player.max_mp;
        let _ = s.on_key(SessionKey::KeyR, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyR, false);
        let mut saw_wave_single = false;
        for _ in 0..36 {
            let _ = s.tick(DT);
            if s.state.shots.iter().any(|sh| sh.skill_id == "crossSlash") {
                saw_wave_single = true;
            }
        }
        assert!(
            !saw_wave_single,
            "single KeyR press must not launch crossSlash wave projectile"
        );
        assert_eq!(
            s.state.player.skill_id, None,
            "single KeyR press must recover quickly within 0.6s"
        );

        // 2. Double press R launches the blood-cross wave projectile
        s.state
            .player
            .skill_cooldowns
            .insert("crossSlash".to_string(), 0.0);
        s.state.player.mp = s.state.player.max_mp;
        let _ = s.on_key(SessionKey::KeyR, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyR, false);
        for _ in 0..10 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyR, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyR, false);
        let mut saw_wave_double = false;
        for _ in 0..30 {
            let _ = s.tick(DT);
            if s.state.shots.iter().any(|sh| sh.skill_id == "crossSlash") {
                saw_wave_double = true;
            }
        }
        assert!(
            saw_wave_double,
            "2nd KeyR press during crossSlash window must launch blood-cross wave"
        );

        // 3. Jump (KeyC) + KeyE casts silverFall vertically and lands with silverShockwave
        s.state.player.skill_id = None;
        s.state.player.skill_timer = 0.0;
        s.state
            .player
            .skill_cooldowns
            .insert("silverFall".to_string(), 0.0);
        s.state.player.mp = s.state.player.max_mp;
        let start_x = s.state.player.x;
        let _ = s.on_key(SessionKey::KeyC, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyC, false);
        for _ in 0..10 {
            let _ = s.tick(DT);
        }
        assert!(
            !s.state.player.on_ground,
            "player must be airborne after KeyC"
        );
        let _ = s.on_key(SessionKey::KeyE, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyE, false);
        assert_eq!(
            s.state.player.skill_id.as_deref(),
            Some("silverFall"),
            "KeyE mid-air must cast silverFall"
        );
        let mut saw_shockwave = false;
        for _ in 0..30 {
            let _ = s.tick(DT);
            if s.state.effects.iter().any(|e| e.kind == "silverShockwave") {
                saw_shockwave = true;
            }
        }
        assert!(
            saw_shockwave,
            "silverFall landing must spawn silverShockwave"
        );
        assert!(
            (s.state.player.x - start_x).abs() < 2.0,
            "silverFall via KeyE must plunge vertically without horizontal drift"
        );
    }

    #[test]
    fn test_triple_slash_command_input_right_and_left_without_quickbar_slot() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 99);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        s.state.enemies.clear();

        // Unequip tripleSlash from every quickbar slot to prove command input is independent.
        for slot in 0..s.loadout.len() {
            if s.loadout[slot].as_deref() == Some("tripleSlash") {
                s.loadout = loadout_rs::assign(&s.loadout, slot, None);
            }
        }
        assert!(
            !s.loadout
                .iter()
                .any(|id| id.as_deref() == Some("tripleSlash")),
            "tripleSlash must not be equipped on quickbar for this test"
        );

        // 1. Face left first, then input → → Z within 0.25s: must trigger tripleSlash facing right (+1).
        s.state.player.facing = -1;
        s.state.player.mp = s.state.player.max_mp;
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, false);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, true);
        // Wait 0.10s (6 ticks, well inside 0.25s window) before pressing Z.
        for _ in 0..6 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        let _ = s.on_key(SessionKey::ArrowRight, false);

        assert_eq!(
            s.state.player.skill_id.as_deref(),
            Some("tripleSlash"),
            "→→Z within 0.25s must cast tripleSlash even when unequipped"
        );
        assert_eq!(
            s.state.player.triple_slash_stage, 1,
            "→→Z must start tripleSlash at stage 1"
        );
        assert_eq!(s.state.player.facing, 1, "→→Z must face right (+1)");

        // Reset skill state and cooldown to test ← ← Z.
        s.state.player.skill_id = None;
        s.state.player.skill_timer = 0.0;
        s.state.player.triple_slash_stage = 0;
        s.state.player.triple_slash_window = 0.0;
        s.state
            .player
            .skill_cooldowns
            .insert("tripleSlash".to_string(), 0.0);
        s.state.player.mp = s.state.player.max_mp;
        s.state.player.facing = 1;
        // Let previous movement settle.
        for _ in 0..20 {
            let _ = s.tick(DT);
        }

        // 2. Face right first, then input ← ← Z within 0.25s: must trigger tripleSlash facing left (-1).
        let _ = s.on_key(SessionKey::ArrowLeft, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowLeft, false);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowLeft, true);
        for _ in 0..6 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        let _ = s.on_key(SessionKey::ArrowLeft, false);

        assert_eq!(
            s.state.player.skill_id.as_deref(),
            Some("tripleSlash"),
            "←←Z within 0.25s must cast tripleSlash even when unequipped"
        );
        assert_eq!(
            s.state.player.triple_slash_stage, 1,
            "←←Z must start tripleSlash at stage 1"
        );
        assert_eq!(s.state.player.facing, -1, "←←Z must face left (-1)");
    }

    #[test]
    fn test_triple_slash_z_chaining_and_shared_cooldown_and_mp() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 99);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        s.state.enemies.clear();
        // Ensure tripleSlash is bound to KeyD (slot 2) so we can verify shared cooldown & mixed chaining.
        s.loadout = loadout_rs::assign(&s.loadout, 2, Some("tripleSlash"));
        s.state.player.mp = s.state.player.max_mp;
        let mp_before = s.state.player.mp;
        let expected_mp_cost = core_rs::tables::TABLES
            .skills
            .get("tripleSlash")
            .expect("tripleSlash spec")
            .mp;

        // Stage 1 via →→Z
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, false);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        let _ = s.on_key(SessionKey::ArrowRight, false);

        assert_eq!(s.state.player.skill_id.as_deref(), Some("tripleSlash"));
        assert_eq!(s.state.player.triple_slash_stage, 1);
        assert!(
            (mp_before - s.state.player.mp - expected_mp_cost).abs() < 1.0,
            "stage 1 must deduct tripleSlash MP once"
        );
        let mp_after_stage1 = s.state.player.mp;

        // Advance into follow-up window (12 ticks = 0.20s, skill_timer <= 0.18), then press Z for stage 2
        for _ in 0..12 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);

        assert_eq!(s.state.player.skill_id.as_deref(), Some("tripleSlash"));
        assert_eq!(
            s.state.player.triple_slash_stage, 2,
            "pressing Z during tripleSlash chain window must continue to stage 2"
        );
        assert!(
            s.state.player.mp >= mp_after_stage1 - 0.5,
            "stage 2 follow-up must not spend extra MP"
        );

        // Advance into stage 3 window, then press Z for stage 3
        for _ in 0..12 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);

        assert_eq!(s.state.player.skill_id.as_deref(), Some("tripleSlash"));
        assert_eq!(
            s.state.player.triple_slash_stage, 3,
            "pressing Z during stage 2 chain window must continue to stage 3"
        );
        assert!(
            s.state
                .player
                .skill_cooldowns
                .get("tripleSlash")
                .copied()
                .unwrap_or(0.0)
                > 3.0,
            "completing stage 3 via Z must put tripleSlash on shared cooldown"
        );

        // Wait for stage 3 animation to finish (0.36s -> 24 ticks), cooldown is still active (> 3s)
        for _ in 0..24 {
            let _ = s.tick(DT);
        }
        assert_eq!(s.state.player.skill_id, None);

        // Quickbar KeyD must be blocked by the shared cooldown
        let _ = s.on_key(SessionKey::KeyD, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyD, false);
        assert_ne!(
            s.state.player.skill_id.as_deref(),
            Some("tripleSlash"),
            "quickbar KeyD must respect cooldown started by command input"
        );

        // Command input →→Z must also be blocked from casting tripleSlash while on cooldown
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, false);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        let _ = s.on_key(SessionKey::ArrowRight, false);
        assert_ne!(
            s.state.player.skill_id.as_deref(),
            Some("tripleSlash"),
            "→→Z must respect cooldown and not cast tripleSlash while on cooldown"
        );

        // Mixed chaining: start via quickbar KeyD, continue stage 2 via Z, continue stage 3 via KeyD
        s.state.player.skill_id = None;
        s.state.player.skill_timer = 0.0;
        s.state.player.triple_slash_stage = 0;
        s.state.player.triple_slash_window = 0.0;
        s.state
            .player
            .skill_cooldowns
            .insert("tripleSlash".to_string(), 0.0);
        s.state.player.mp = s.state.player.max_mp;

        let _ = s.on_key(SessionKey::KeyD, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyD, false);
        assert_eq!(s.state.player.triple_slash_stage, 1);

        for _ in 0..12 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        assert_eq!(
            s.state.player.triple_slash_stage, 2,
            "quickbar stage 1 must chain into stage 2 via Z"
        );

        for _ in 0..12 {
            let _ = s.tick(DT);
        }
        let _ = s.on_key(SessionKey::KeyD, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyD, false);
        assert_eq!(
            s.state.player.triple_slash_stage, 3,
            "stage 2 via Z must chain into stage 3 via quickbar KeyD"
        );
    }

    #[test]
    fn test_dash_longer_than_command_window_plus_z_still_casts_triple_slash() {
        let mut s = GameSession::default_headless();
        s.restart_run("sunderlandpoison", 99);
        for _ in 0..30 {
            let _ = s.tick(DT);
        }
        s.state.enemies.clear();
        s.state.player.mp = s.state.player.max_mp;

        // Start a dash right (→→) and keep dashing for > 0.35s (24 ticks = 0.40s).
        let _ = s.on_key(SessionKey::ArrowRight, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, false);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::ArrowRight, true);
        for _ in 0..24 {
            let _ = s.tick(DT);
        }
        assert!(
            s.state.player.dashing,
            "player must still be dashing after 0.40s of holding →"
        );

        // Now press Z while dashing: must cast tripleSlash (not upSlash).
        let _ = s.on_key(SessionKey::KeyZ, true);
        let _ = s.tick(DT);
        let _ = s.on_key(SessionKey::KeyZ, false);
        let _ = s.on_key(SessionKey::ArrowRight, false);

        assert_eq!(
            s.state.player.skill_id.as_deref(),
            Some("tripleSlash"),
            "pressing Z at any time during dash must cast tripleSlash"
        );
        assert_eq!(
            s.state.player.triple_slash_stage, 1,
            "dash + Z must start tripleSlash at stage 1"
        );
    }

    #[test]
    fn test_sort_bag_button_compacts_orders_and_saves() {
        let mut s = GameSession::default_headless();
        s.mode = ScreenMode::Town;
        s.progress.items.clear();
        s.progress.items.insert("rustyBlade".to_string(), 1);
        s.progress.items.insert("staleZero".to_string(), 0);
        s.progress.items.insert("ironGreatsword".to_string(), 1);
        s.progress.items.insert("hpPotion".to_string(), 5);
        s.progress.items.insert("resurrectCoin".to_string(), 2);

        // Open inventory panel and click the native `整理` button
        let _ = s.on_key(SessionKey::KeyI, true);
        let (ox, oy) = render_rs::inventory_panel_origin_with_offset(false, s.panel_offset);
        let effects = s.on_mouse_down(ox + 250.0, oy + 320.0);

        assert!(
            effects.iter().any(|e| matches!(e, SessionEffect::Save)),
            "SortBag must persist reordered inventory via SessionEffect::Save"
        );
        let keys: Vec<&str> = s.progress.items.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec!["ironGreatsword", "rustyBlade", "resurrectCoin", "hpPotion"]
        );
        assert!(s
            .active_hint
            .as_ref()
            .is_some_and(|(msg, _)| msg == "物品栏已整理"));
    }
}
