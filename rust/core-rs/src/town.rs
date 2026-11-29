//! Pure simulation for 赫顿玛尔 (Hendon Myre) & 西海岸 (West Coast) town zones.
//!
//! Owns zone geometry, walkable doorway/portal transitions, camera easing, NPC
//! placement & interaction mapping (including Danji / 火罐 3-way menu), and zone
//! BGM lookup. Both `app` (`GameSession`) and `render-rs` depend downward on this
//! module.

use crate::constants::{DOOR_DWELL_DUR, VIEW_WIDTH};

/// Horizontal width of Seria's Room (`赛丽亚的房间`, single-screen interior matching V1 @ 6s).
pub const SERIA_ROOM_WIDTH: f64 = VIEW_WIDTH;
/// Horizontal width of Hendon Myre Alley (`赫顿玛尔小巷`, north zone matching V1 @ 12s–45s).
pub const ALLEY_WIDTH: f64 = 1620.0;
/// Horizontal width of Hendon Myre Plaza (`赫顿玛尔市区`, south red-brick plaza matching V1 @ 13s–47s & V3).
pub const PLAZA_WIDTH: f64 = 1872.0;
/// Horizontal width of Gran Floris West Bridge (`格兰之森西桥`, white stone bridge matching V1 @ 49s–51s).
pub const WEST_BRIDGE_WIDTH: f64 = 1260.0;
/// Horizontal width of West Coast (`西海岸`, white-temple coastal hub east of Plaza).
pub const WEST_COAST_WIDTH: f64 = 1600.0;
/// Horizontal width of West Coast North (`魔导师公会 / 海岸三番街`, north branch where Sharan stands).
pub const WEST_COAST_NORTH_WIDTH: f64 = 1440.0;
/// Total horizontal width of Hendon Myre Plaza (legacy alias).
pub const TOWN_WIDTH: f64 = PLAZA_WIDTH;
pub const TOWN_MIN_X: f64 = 80.0;
pub const TOWN_MAX_X: f64 = PLAZA_WIDTH - 80.0;
pub const TOWN_MIN_Z: f64 = 0.0;
pub const TOWN_MAX_Z: f64 = 100.0;
/// West end of the white stone bridge in `WestBridge` leading directly into Gran Floris Region Select.
pub const TOWN_GATE_X: f64 = 95.0;
/// Town walking speed in logical px/s (measured from `00002` @ 1.5..2.2s).
pub const TOWN_WALK_SPEED: f64 = 220.0;
/// Depth movement speed ratio relative to horizontal walk speed (ADR / town review: 0.56).
pub const TOWN_DEPTH_SPEED_RATIO: f64 = 0.56;
/// Horizontal camera deadzone half-width around viewport center.
pub const TOWN_CAMERA_HALF_WINDOW: f64 = 56.0;
/// Exponential camera easing rate (1/s): `camera_x += (target - camera_x) * (1 - (-k * dt).exp())`.
pub const TOWN_CAMERA_EASE_K: f64 = 8.5;
/// Duration of the smooth black fade when switching between Hendon Myre zones (seconds).
pub const TOWN_ZONE_FADE_DUR: f64 = 0.35;
/// Duration of the fading `赫顿玛尔 / HendonMyre` entry title when exiting Seria's Room (seconds).
pub const TOWN_TITLE_DUR: f64 = 3.5;

/// Walkable doorway centers (in logical x) for vertical (North/South) zone transitions.
pub const SERIA_DOOR_X: f64 = 360.0;
pub const ALLEY_SERIA_ARCH_X: f64 = 672.0;
pub const ALLEY_SOUTH_ARCH_X: f64 = 432.0;
pub const PLAZA_NORTH_ARCH_X: f64 = 508.0;
/// North archway in West Coast main street leading into `WestCoastNorth` (魔导师公会 / 海岸三番街, matching `00003` @ 388s).
pub const WEST_COAST_NORTH_ARCH_X: f64 = 960.0;
/// South return archway in `WestCoastNorth` leading back to West Coast main street.
pub const WEST_COAST_NORTH_SOUTH_ARCH_X: f64 = 480.0;

/// The connected zones of 赫顿玛尔 & 西海岸 (`赛丽亚的房间` ↔ `赫顿玛尔小巷` ↔ `赫顿玛尔市区` ↔ `格兰之森西桥` / `西海岸` ↔ `魔导师公会 / 海岸三番街`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownZone {
    /// `赛丽亚的房间` (spawn interior: Seria, golden storage chest, mailbox, south purple carpet exit).
    SeriaRoom,
    /// `赫顿玛尔小巷` (north street: 4-plaque signpost, Oran, tree, knight-statue archway to Seria's Room, Sinda, G.S.D, south archway).
    Alley,
    /// `赫顿玛尔市区` (south red-brick plaza: west diagonal curb, red banner, Fire Pot, north colorful archway, 5-plaque signpost, Kanna, Feng Zhen).
    Plaza,
    /// `格兰之森西桥` (white stone bridge with red banner: east end returns to Plaza, west end enters Gran Floris Region Select).
    WestBridge,
    /// `西海岸` (coastal main street east of Plaza: west end returns to Plaza, north archway enters `WestCoastNorth`, east end borders unopened harbor regions).
    WestCoast,
    /// `魔导师公会 / 海岸三番街` (north branch of West Coast: blue-domed Mage Guild basilica, Sharan quest NPC, south archway returns to `WestCoast`).
    WestCoastNorth,
}

impl TownZone {
    pub fn width(self) -> f64 {
        match self {
            Self::SeriaRoom => SERIA_ROOM_WIDTH,
            Self::Alley => ALLEY_WIDTH,
            Self::Plaza => PLAZA_WIDTH,
            Self::WestBridge => WEST_BRIDGE_WIDTH,
            Self::WestCoast => WEST_COAST_WIDTH,
            Self::WestCoastNorth => WEST_COAST_NORTH_WIDTH,
        }
    }

    pub fn min_x(self) -> f64 {
        match self {
            Self::SeriaRoom => 90.0,
            Self::Alley
            | Self::Plaza
            | Self::WestBridge
            | Self::WestCoast
            | Self::WestCoastNorth => TOWN_MIN_X,
        }
    }

    pub fn max_x(self) -> f64 {
        match self {
            Self::SeriaRoom => SERIA_ROOM_WIDTH - 90.0,
            Self::Alley
            | Self::Plaza
            | Self::WestBridge
            | Self::WestCoast
            | Self::WestCoastNorth => self.width() - 80.0,
        }
    }

    pub fn max_z(self) -> f64 {
        match self {
            Self::SeriaRoom => 112.0,
            Self::Alley
            | Self::Plaza
            | Self::WestBridge
            | Self::WestCoast
            | Self::WestCoastNorth => TOWN_MAX_Z,
        }
    }

    /// Relative BGM asset path for this town zone.
    pub fn bgm_path(self) -> &'static str {
        match self {
            Self::SeriaRoom => "assets/music/gate_new.ogg",
            Self::Alley | Self::Plaza | Self::WestBridge => "assets/music/hendonmyre_new.ogg",
            Self::WestCoast | Self::WestCoastNorth => "assets/music/westcoast_new.ogg",
        }
    }
}

/// Destination spawn specification for a smooth black-fade zone transition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingTownSpawn {
    zone: TownZone,
    x: f64,
    z: f64,
    facing: i32,
    show_title: bool,
}

/// High-level transition event returned by [`step_town_motion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownStepEvent {
    None,
    ZoneSwitched(TownZone),
    OpenRegion,
    BlockedUnopened(&'static str),
}

/// Pure simulation state for player movement, zone fades & camera easing in 赫顿玛尔.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TownMotion {
    pub zone: TownZone,
    pub x: f64,
    pub z: f64,
    pub facing: i32,
    pub camera_x: f64,
    pub walk: f64,
    pub moving: bool,
    pub zone_fade_timer: f64,
    pending_spawn: Option<PendingTownSpawn>,
    pub title_timer: f64,
    pub door_dwell_dir: Option<&'static str>,
    pub door_dwell_timer: f64,
}

impl Default for TownMotion {
    fn default() -> Self {
        Self::enter_seria_room()
    }
}

impl TownMotion {
    /// First town entry: spawns inside `赛丽亚的房间` on the purple carpet facing Seria (matching V1 @ 6s).
    pub fn enter_seria_room() -> Self {
        Self {
            zone: TownZone::SeriaRoom,
            x: SERIA_DOOR_X,
            z: 36.0,
            facing: 1,
            camera_x: 0.0,
            walk: 0.0,
            moving: false,
            zone_fade_timer: 0.0,
            pending_spawn: None,
            title_timer: 0.0,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
        }
    }

    /// Direct spawn into `赫顿玛尔小巷` in front of Seria's Inn archway with the fading `赫顿玛尔 / HendonMyre` title.
    pub fn enter_alley() -> Self {
        let x = ALLEY_SERIA_ARCH_X;
        let camera_x = (x - VIEW_WIDTH * 0.5).clamp(0.0, ALLEY_WIDTH - VIEW_WIDTH);
        Self {
            zone: TownZone::Alley,
            x,
            z: 66.0,
            facing: -1,
            camera_x,
            walk: 0.0,
            moving: false,
            zone_fade_timer: 0.0,
            pending_spawn: None,
            title_timer: TOWN_TITLE_DUR,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
        }
    }

    /// Returning from a dungeon (`返回城镇` / Continue): spawns on `格兰之森西桥` facing right.
    pub fn return_from_dungeon() -> Self {
        let x = 320.0;
        let camera_x = (x - VIEW_WIDTH * 0.5).clamp(0.0, WEST_BRIDGE_WIDTH - VIEW_WIDTH);
        Self {
            zone: TownZone::WestBridge,
            x,
            z: 30.0,
            facing: 1,
            camera_x,
            walk: 0.0,
            moving: false,
            zone_fade_timer: 0.0,
            pending_spawn: None,
            title_timer: 0.0,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
        }
    }

    /// Opacity (`0.0..=1.0`) of the smooth black zone-switch fade overlay.
    pub fn zone_fade_alpha(&self) -> f32 {
        if self.zone_fade_timer <= 0.0 || TOWN_ZONE_FADE_DUR <= 0.0 {
            return 0.0;
        }
        let half = TOWN_ZONE_FADE_DUR * 0.5;
        let elapsed = (TOWN_ZONE_FADE_DUR - self.zone_fade_timer).clamp(0.0, TOWN_ZONE_FADE_DUR);
        let a = if elapsed <= half {
            elapsed / half
        } else {
            (TOWN_ZONE_FADE_DUR - elapsed) / half
        };
        a.clamp(0.0, 1.0) as f32
    }

    /// Opacity (`0.0..=1.0`) of the fading `赫顿玛尔 / HendonMyre` entry title.
    pub fn title_alpha(&self) -> f32 {
        if self.title_timer <= 0.0 || TOWN_TITLE_DUR <= 0.0 {
            return 0.0;
        }
        let elapsed = (TOWN_TITLE_DUR - self.title_timer).clamp(0.0, TOWN_TITLE_DUR);
        let fade_in = 0.35;
        let fade_out = 0.85;
        let a = if elapsed < fade_in {
            elapsed / fade_in
        } else if self.title_timer < fade_out {
            self.title_timer / fade_out
        } else {
            1.0
        };
        a.clamp(0.0, 1.0) as f32
    }
}

/// Proximity notice when standing near an unopened outer-continent boundary.
pub fn town_unopened_boundary_hint(zone: TownZone, x: f64, _z: f64) -> Option<&'static str> {
    match zone {
        TownZone::Alley if x <= zone.min_x() + 60.0 => Some("万年雪山 / 诺斯玛尔：暂未开放"),
        TownZone::WestCoast if x >= zone.max_x() - 60.0 => Some("亡者峡谷 / 天帷巨兽：暂未开放"),
        TownZone::WestCoastNorth if x >= zone.max_x() - 60.0 => {
            Some("天空之城 / 天帷巨兽：暂未开放")
        }
        _ => None,
    }
}

fn queue_zone_switch(m: &mut TownMotion, dest: PendingTownSpawn) {
    m.zone_fade_timer = TOWN_ZONE_FADE_DUR;
    m.pending_spawn = Some(dest);
    m.moving = false;
    m.walk = 0.0;
    m.door_dwell_dir = None;
    m.door_dwell_timer = 0.0;
}

enum TownDoorTarget {
    Zone(PendingTownSpawn),
    OpenRegion,
}

/// Step 赫顿玛尔 town movement, walkable doorway fades, and camera follow by `dt` seconds.
pub fn step_town_motion(m: &mut TownMotion, dx: i32, dz: i32, dt: f64) -> TownStepEvent {
    let dx = dx.clamp(-1, 1);
    let dz = dz.clamp(-1, 1);
    let dt = dt.max(0.0);

    if m.title_timer > 0.0 {
        m.title_timer = (m.title_timer - dt).max(0.0);
    }

    if m.zone_fade_timer > 0.0 {
        m.moving = false;
        m.walk = 0.0;
        m.zone_fade_timer = (m.zone_fade_timer - dt).max(0.0);
        if m.zone_fade_timer <= TOWN_ZONE_FADE_DUR * 0.5 {
            if let Some(dest) = m.pending_spawn.take() {
                m.zone = dest.zone;
                m.x = dest.x;
                m.z = dest.z;
                m.facing = dest.facing;
                let max_cam = (dest.zone.width() - VIEW_WIDTH).max(0.0);
                m.camera_x = (dest.x - VIEW_WIDTH * 0.5).clamp(0.0, max_cam);
                if dest.show_title {
                    m.title_timer = TOWN_TITLE_DUR;
                }
                return TownStepEvent::ZoneSwitched(dest.zone);
            }
        }
        return TownStepEvent::None;
    }

    if dx != 0 {
        m.facing = dx;
    }
    m.moving = dx != 0 || dz != 0;
    if m.moving {
        m.walk += dt;
    } else {
        m.walk = 0.0;
    }

    let mut vx = f64::from(dx);
    let mut vz = f64::from(dz);
    if dx != 0 && dz != 0 {
        vx *= std::f64::consts::FRAC_1_SQRT_2;
        vz *= std::f64::consts::FRAC_1_SQRT_2;
    }

    let min_x = m.zone.min_x();
    let max_x = m.zone.max_x();
    let max_z = m.zone.max_z();
    let zone_w = m.zone.width();

    m.x = (m.x + vx * TOWN_WALK_SPEED * dt).clamp(min_x, max_x);
    m.z = (m.z + vz * TOWN_WALK_SPEED * TOWN_DEPTH_SPEED_RATIO * dt).clamp(TOWN_MIN_Z, max_z);

    let max_cam = (zone_w - VIEW_WIDTH).max(0.0);
    let center = m.camera_x + VIEW_WIDTH * 0.5;
    let mut target = m.camera_x;
    if m.x < center - TOWN_CAMERA_HALF_WINDOW {
        target = m.x + TOWN_CAMERA_HALF_WINDOW - VIEW_WIDTH * 0.5;
    } else if m.x > center + TOWN_CAMERA_HALF_WINDOW {
        target = m.x - TOWN_CAMERA_HALF_WINDOW - VIEW_WIDTH * 0.5;
    }
    target = target.clamp(0.0, max_cam);
    let alpha = 1.0 - (-TOWN_CAMERA_EASE_K * dt).exp();
    m.camera_x = (m.camera_x + (target - m.camera_x) * alpha).clamp(0.0, max_cam);

    // Authentic walkable doorway & west-bridge transitions (with cancelable 0.35s dwell)
    let mut pending_door: Option<(&'static str, TownDoorTarget)> = None;
    match m.zone {
        TownZone::SeriaRoom => {
            if dz < 0 && m.z <= 4.0 && (m.x - SERIA_DOOR_X).abs() <= 105.0 {
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Alley,
                        x: ALLEY_SERIA_ARCH_X,
                        z: 66.0,
                        facing: -1,
                        show_title: true,
                    }),
                ));
            }
        }
        TownZone::Alley => {
            if dz > 0 && m.z >= max_z - 6.0 && (m.x - ALLEY_SERIA_ARCH_X).abs() <= 72.0 {
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::SeriaRoom,
                        x: SERIA_DOOR_X,
                        z: 24.0,
                        facing: 1,
                        show_title: false,
                    }),
                ));
            } else if dz < 0 && m.z <= 4.0 && (m.x - ALLEY_SOUTH_ARCH_X).abs() <= 84.0 {
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: PLAZA_NORTH_ARCH_X,
                        z: 74.0,
                        facing: -1,
                        show_title: false,
                    }),
                ));
            } else if dx < 0 && m.x <= min_x + 4.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                if let Some(msg) = town_unopened_boundary_hint(m.zone, m.x, m.z) {
                    return TownStepEvent::BlockedUnopened(msg);
                }
            }
        }
        TownZone::Plaza => {
            if dz > 0 && m.z >= max_z - 6.0 && (m.x - PLAZA_NORTH_ARCH_X).abs() <= 78.0 {
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Alley,
                        x: ALLEY_SOUTH_ARCH_X,
                        z: 24.0,
                        facing: 1,
                        show_title: false,
                    }),
                ));
            } else if dx < 0 && m.x <= min_x + 10.0 {
                pending_door = Some((
                    "W",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::WestBridge,
                        x: WEST_BRIDGE_WIDTH - 140.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: -1,
                        show_title: false,
                    }),
                ));
            } else if dx > 0 && m.x >= max_x - 10.0 {
                pending_door = Some((
                    "E",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::WestCoast,
                        x: 150.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: 1,
                        show_title: true,
                    }),
                ));
            }
        }
        TownZone::WestBridge => {
            if dx > 0 && m.x >= max_x - 10.0 {
                pending_door = Some((
                    "E",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: 150.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: 1,
                        show_title: false,
                    }),
                ));
            } else if dx < 0 && m.x <= min_x + 10.0 {
                pending_door = Some(("W", TownDoorTarget::OpenRegion));
            }
        }
        TownZone::WestCoast => {
            if dx < 0 && m.x <= min_x + 10.0 {
                pending_door = Some((
                    "W",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: PLAZA_WIDTH - 150.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: -1,
                        show_title: true,
                    }),
                ));
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - WEST_COAST_NORTH_ARCH_X).abs() <= 78.0
            {
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::WestCoastNorth,
                        x: WEST_COAST_NORTH_SOUTH_ARCH_X,
                        z: 24.0,
                        facing: 1,
                        show_title: true,
                    }),
                ));
            } else if dx > 0 && m.x >= max_x - 4.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                if let Some(msg) = town_unopened_boundary_hint(m.zone, m.x, m.z) {
                    return TownStepEvent::BlockedUnopened(msg);
                }
            }
        }
        TownZone::WestCoastNorth => {
            if dz < 0 && m.z <= 4.0 && (m.x - WEST_COAST_NORTH_SOUTH_ARCH_X).abs() <= 84.0 {
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::WestCoast,
                        x: WEST_COAST_NORTH_ARCH_X,
                        z: 74.0,
                        facing: -1,
                        show_title: false,
                    }),
                ));
            } else if dx > 0 && m.x >= max_x - 4.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                if let Some(msg) = town_unopened_boundary_hint(m.zone, m.x, m.z) {
                    return TownStepEvent::BlockedUnopened(msg);
                }
            }
        }
    }

    if let Some((dir, target)) = pending_door {
        if m.door_dwell_dir == Some(dir) {
            m.door_dwell_timer += dt;
        } else {
            m.door_dwell_dir = Some(dir);
            m.door_dwell_timer = dt;
        }
        if m.door_dwell_timer >= DOOR_DWELL_DUR {
            m.door_dwell_dir = None;
            m.door_dwell_timer = 0.0;
            match target {
                TownDoorTarget::Zone(dest) => queue_zone_switch(m, dest),
                TownDoorTarget::OpenRegion => {
                    m.x = min_x + 42.0;
                    m.moving = false;
                    m.walk = 0.0;
                    return TownStepEvent::OpenRegion;
                }
            }
        }
    } else {
        m.door_dwell_dir = None;
        m.door_dwell_timer = 0.0;
    }

    TownStepEvent::None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownNpcAction {
    Quest,
    Loadout,
    Shop,
    DanjiMenu,
    Bag,
    Mail,
    Region,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TownNpcPlacement {
    pub id: &'static str,
    pub x: f64,
    pub z: f64,
    pub label: &'static str,
    pub action: TownNpcAction,
}

const SERIA_ROOM_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "storage",
        x: 185.0,
        z: 92.0,
        label: "闪耀的黄金金库",
        action: TownNpcAction::Bag,
    },
    TownNpcPlacement {
        id: "seria",
        x: 360.0,
        z: 102.0,
        label: "赛丽亚",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "mailbox",
        x: 575.0,
        z: 82.0,
        label: "邮件箱",
        action: TownNpcAction::Mail,
    },
];

const ALLEY_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "oran",
        x: 365.0,
        z: 74.0,
        label: "奥兰",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "sinda",
        x: 1075.0,
        z: 74.0,
        label: "辛达",
        action: TownNpcAction::Bag,
    },
    TownNpcPlacement {
        id: "gsd",
        x: 1385.0,
        z: 74.0,
        label: "G.S.D",
        action: TownNpcAction::Loadout,
    },
];

const PLAZA_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "firepot",
        x: 344.0,
        z: 74.0,
        label: "火罐",
        action: TownNpcAction::DanjiMenu,
    },
    TownNpcPlacement {
        id: "kanna",
        x: 1227.0,
        z: 74.0,
        label: "卡妮娜",
        action: TownNpcAction::Shop,
    },
    TownNpcPlacement {
        id: "fengzhen",
        x: 1627.0,
        z: 74.0,
        label: "风振",
        action: TownNpcAction::Quest,
    },
];

const WEST_COAST_NORTH_NPCS: [TownNpcPlacement; 1] = [TownNpcPlacement {
    id: "sharan",
    x: 760.0,
    z: 74.0,
    label: "莎兰",
    action: TownNpcAction::Quest,
}];

pub fn town_npcs_for_zone(zone: TownZone) -> &'static [TownNpcPlacement] {
    match zone {
        TownZone::SeriaRoom => &SERIA_ROOM_NPCS,
        TownZone::Alley => &ALLEY_NPCS,
        TownZone::Plaza => &PLAZA_NPCS,
        TownZone::WestBridge => &[],
        TownZone::WestCoast => &[],
        TownZone::WestCoastNorth => &WEST_COAST_NORTH_NPCS,
    }
}

/// Resolve which town interaction occurs when the player presses Enter/Space at `(zone, player_x, player_z)`.
/// Returns `None` when standing on empty ground away from NPCs and the West Bridge dungeon gate.
pub fn town_interact_action(zone: TownZone, player_x: f64, player_z: f64) -> Option<TownNpcAction> {
    if zone == TownZone::WestBridge && (player_x - TOWN_GATE_X).abs() < 110.0 {
        return Some(TownNpcAction::Region);
    }
    let mut best: Option<(f64, &TownNpcPlacement)> = None;
    for npc in town_npcs_for_zone(zone) {
        let dx = (npc.x - player_x).abs();
        let dz = (npc.z - player_z).abs();
        if dx < 72.0 && dz < 52.0 {
            let dist = dx * dx + dz * dz;
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, npc));
            }
        }
    }
    best.map(|(_, n)| n.action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_danji_firepot_resolves_directly_to_danji_menu_and_zone_bgms() {
        assert_eq!(
            town_interact_action(TownZone::Plaza, 344.0, 74.0),
            Some(TownNpcAction::DanjiMenu)
        );
        assert_eq!(town_interact_action(TownZone::Plaza, 800.0, 20.0), None);
        assert_eq!(
            town_interact_action(TownZone::WestBridge, 600.0, 30.0),
            None
        );
        assert_eq!(TownZone::SeriaRoom.bgm_path(), "assets/music/gate_new.ogg");
        assert_eq!(
            TownZone::Plaza.bgm_path(),
            "assets/music/hendonmyre_new.ogg"
        );
        assert_eq!(
            TownZone::WestCoast.bgm_path(),
            "assets/music/westcoast_new.ogg"
        );
        assert_eq!(
            TownZone::WestCoastNorth.bgm_path(),
            "assets/music/westcoast_new.ogg"
        );
    }

    #[test]
    fn test_plaza_to_west_coast_to_sharan_north_branch_round_trip() {
        // 1. Walk east from Plaza -> WestCoast main street
        let mut m = TownMotion::enter_alley();
        m.zone = TownZone::Plaza;
        m.x = PLAZA_WIDTH - 92.0;
        m.z = 40.0;
        let mut entered_wc = false;
        for _ in 0..45 {
            if step_town_motion(&mut m, 1, 0, 1.0 / 60.0)
                == TownStepEvent::ZoneSwitched(TownZone::WestCoast)
            {
                entered_wc = true;
            }
        }
        assert!(entered_wc, "walking east off Plaza must enter WestCoast");
        assert_eq!(m.zone, TownZone::WestCoast);
        assert_eq!(m.facing, 1);
        for _ in 0..30 {
            step_town_motion(&mut m, 0, 0, 1.0 / 60.0);
        }

        // 2. Walk north through WestCoast north archway -> WestCoastNorth (Mage Guild / 海岸三番街)
        m.x = WEST_COAST_NORTH_ARCH_X;
        m.z = TOWN_MAX_Z - 4.0;
        let mut entered_north = false;
        for _ in 0..45 {
            if step_town_motion(&mut m, 0, 1, 1.0 / 60.0)
                == TownStepEvent::ZoneSwitched(TownZone::WestCoastNorth)
            {
                entered_north = true;
            }
        }
        assert!(
            entered_north,
            "walking north through WestCoast archway must enter WestCoastNorth"
        );
        assert_eq!(m.zone, TownZone::WestCoastNorth);
        assert!((m.x - WEST_COAST_NORTH_SOUTH_ARCH_X).abs() < 1e-6);
        assert_eq!(m.facing, 1);
        for _ in 0..30 {
            step_town_motion(&mut m, 0, 0, 1.0 / 60.0);
        }

        // Sharan stands in WestCoastNorth (not on WestCoast main street)
        let sharan = town_npcs_for_zone(TownZone::WestCoastNorth)
            .iter()
            .find(|n| n.id == "sharan")
            .expect("Sharan must stand in WestCoastNorth");
        assert_eq!(
            town_interact_action(TownZone::WestCoastNorth, sharan.x, sharan.z),
            Some(TownNpcAction::Quest)
        );
        assert!(
            town_npcs_for_zone(TownZone::WestCoast)
                .iter()
                .all(|n| n.id != "sharan"),
            "Sharan should be in WestCoastNorth, not WestCoast main street"
        );

        // 3. Walk south from WestCoastNorth archway -> back to WestCoast main street
        m.x = WEST_COAST_NORTH_SOUTH_ARCH_X;
        m.z = 2.0;
        let mut returned_wc = false;
        for _ in 0..45 {
            if step_town_motion(&mut m, 0, -1, 1.0 / 60.0)
                == TownStepEvent::ZoneSwitched(TownZone::WestCoast)
            {
                returned_wc = true;
            }
        }
        assert!(
            returned_wc,
            "walking south through WestCoastNorth archway must return to WestCoast"
        );
        assert_eq!(m.zone, TownZone::WestCoast);
        assert!((m.x - WEST_COAST_NORTH_ARCH_X).abs() < 1e-6);
        assert_eq!(m.facing, -1);
    }

    #[test]
    fn test_unopened_outer_region_boundaries_block_and_notify() {
        // WestCoast east boundary -> 亡者峡谷 / 天帷巨兽
        let mut wc = TownMotion::enter_alley();
        wc.zone = TownZone::WestCoast;
        wc.x = TownZone::WestCoast.max_x() - 2.0;
        wc.z = 40.0;
        let ev_wc = step_town_motion(&mut wc, 1, 0, 0.1);
        assert!(
            matches!(ev_wc, TownStepEvent::BlockedUnopened(msg) if msg.contains("暂未开放")),
            "expected BlockedUnopened at WestCoast east exit, got {ev_wc:?}"
        );
        assert!(wc.x <= TownZone::WestCoast.max_x());

        // WestCoastNorth east boundary -> 天空之城 / 天帷巨兽
        let mut wcn = TownMotion::enter_alley();
        wcn.zone = TownZone::WestCoastNorth;
        wcn.x = TownZone::WestCoastNorth.max_x() - 2.0;
        wcn.z = 40.0;
        let ev_wcn = step_town_motion(&mut wcn, 1, 0, 0.1);
        assert!(
            matches!(ev_wcn, TownStepEvent::BlockedUnopened(msg) if msg.contains("暂未开放")),
            "expected BlockedUnopened at WestCoastNorth east exit, got {ev_wcn:?}"
        );
        assert!(wcn.x <= TownZone::WestCoastNorth.max_x());

        // Alley west boundary -> 万年雪山 / 诺斯玛尔
        let mut alley = TownMotion::enter_alley();
        alley.x = TownZone::Alley.min_x() + 2.0;
        alley.z = 40.0;
        let ev_alley = step_town_motion(&mut alley, -1, 0, 0.1);
        assert!(
            matches!(ev_alley, TownStepEvent::BlockedUnopened(msg) if msg.contains("暂未开放")),
            "expected BlockedUnopened at Alley west exit, got {ev_alley:?}"
        );
        assert!(alley.x >= TownZone::Alley.min_x());

        // Shared proximity helper matches the exact notices and returns None in zone interiors
        assert_eq!(
            town_unopened_boundary_hint(TownZone::Alley, TownZone::Alley.min_x() + 10.0, 40.0),
            Some("万年雪山 / 诺斯玛尔：暂未开放")
        );
        assert_eq!(
            town_unopened_boundary_hint(TownZone::Alley, 500.0, 40.0),
            None
        );
        assert_eq!(
            town_unopened_boundary_hint(
                TownZone::WestCoast,
                TownZone::WestCoast.max_x() - 10.0,
                40.0
            ),
            Some("亡者峡谷 / 天帷巨兽：暂未开放")
        );
        assert_eq!(
            town_unopened_boundary_hint(
                TownZone::WestCoastNorth,
                TownZone::WestCoastNorth.max_x() - 10.0,
                40.0
            ),
            Some("天空之城 / 天帷巨兽：暂未开放")
        );
    }

    #[test]
    fn test_seria_room_mailbox_resolves_to_mail_action() {
        let mailbox = town_npcs_for_zone(TownZone::SeriaRoom)
            .iter()
            .find(|n| n.id == "mailbox")
            .expect("SeriaRoom must include right-side mailbox");
        assert_eq!(mailbox.label, "邮件箱");
        assert_eq!(mailbox.action, TownNpcAction::Mail);
        assert_eq!(
            town_interact_action(TownZone::SeriaRoom, mailbox.x, mailbox.z),
            Some(TownNpcAction::Mail)
        );
    }
}
