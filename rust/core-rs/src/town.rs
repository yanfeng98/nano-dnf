//! Pure simulation for 赫顿玛尔 (Hendon Myre) & 西海岸 (West Coast) town zones.
//!
//! Owns zone geometry, walkable doorway/portal transitions, camera easing, NPC
//! placement & interaction mapping (including Danji / 火罐 3-way menu), and zone
//! BGM lookup. Both `app` (`GameSession`) and `render-rs` depend downward on this
//! module.

use crate::constants::{DOOR_DWELL_DUR, VIEW_WIDTH};

/// Horizontal width of Seria's Room (`赛丽亚的房间`, single-screen interior matching V1 @ 6s).
pub const SERIA_ROOM_WIDTH: f64 = VIEW_WIDTH;
/// Horizontal width of Hendon Myre Alley (`赫顿玛尔小巷`, upper street matching `00003-过去的城镇1.mp4`).
pub const ALLEY_WIDTH: f64 = 2020.0;
/// Horizontal width of Gran Floris Entrance (`格兰之森入口`, 4-tile `D_Hendon.map` west of Plaza).
pub const GRAN_FLORIS_ENTRANCE_WIDTH: f64 = 896.0;
/// Horizontal width of Hendon Myre Center Street (`赫顿玛尔中心街道`, 16-tile `(r)hendon.map` with Colosseum & Moonlight Tavern).
pub const PLAZA_WIDTH: f64 = 3560.0;
/// Horizontal width of Hendon Myre South Plaza (`赫顿玛尔广场`, lower street with Grandis/Bucken/Albert matching `00003-过去的城镇1.mp4`).
pub const SOUTH_PLAZA_WIDTH: f64 = 2160.0;
/// Horizontal width of West Coast (`西海岸`, coastal hub east of Plaza matching `(r)westcoast.map`).
pub const WEST_COAST_WIDTH: f64 = 2720.0;
/// Horizontal width of West Coast North (`魔导师公会 / 海岸三番街`, north/west branch matching `(r)westcoast_magic.map`).
pub const WEST_COAST_NORTH_WIDTH: f64 = 1760.0;
/// Total horizontal width of Hendon Myre Center Street (legacy alias).
pub const TOWN_WIDTH: f64 = PLAZA_WIDTH;
pub const TOWN_MIN_X: f64 = 80.0;
pub const TOWN_MAX_X: f64 = PLAZA_WIDTH - 80.0;
pub const TOWN_MIN_Z: f64 = 0.0;
pub const TOWN_MAX_Z: f64 = 100.0;
/// West end of `Plaza` (`赫顿玛尔中心街道`) leading directly into Gran Floris Region Select (`00003-过去的城镇1.mp4` @ 07:55).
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
/// Duration of the cross-district illustrated cutscene banner (seconds).
pub const TOWN_CUTSCENE_DUR: f64 = 1.4;
/// Duration of the fading `赫顿玛尔 / HendonMyre` entry title when exiting Seria's Room (seconds).
pub const TOWN_TITLE_DUR: f64 = 3.5;

/// Walkable doorway centers (in logical x) for vertical (North/South) zone transitions.
pub const SERIA_DOOR_X: f64 = 360.0;
/// North archway on `Alley` between Kanna and Signpost (`▲ 后街`, unopened boundary).
pub const ALLEY_NORTH_ARCH_X: f64 = 955.0;
/// South archway on `Alley` beneath the signpost between Kanna and Sinda (`00003-过去的城镇1.mp4`).
pub const ALLEY_SOUTH_ARCH_X: f64 = 1170.0;
/// North archway on `Plaza` to the right of the signpost between Norton and Seria's Gate (`00003-过去的城镇1.mp4`).
pub const PLAZA_NORTH_ARCH_X: f64 = 1445.0;
/// Glowing blue tree portal to Seria's Room on `Plaza` (`赫顿玛尔中心街道`, between North Arch and Kiri).
pub const PLAZA_SERIA_ARCH_X: f64 = 1755.0;
/// South archway on `Plaza` leading down to `SouthPlaza` (`赫顿玛尔广场`, aligned with north archway).
pub const PLAZA_SOUTH_ARCH_X: f64 = 1445.0;
/// Colosseum (`热血斗兽场`) colonnade portal center on `Plaza` east of Kiri (`(r)hendon.map` `hmplaza.img`).
pub const PLAZA_ARENA_DOOR_X: f64 = 2640.0;
/// Moonlight Tavern (`月光酒馆`) exterior portal center on `Plaza` east of Colosseum (`(r)hendon.map` `pub1.img`).
pub const PLAZA_PUB_DOOR_X: f64 = 3232.0;
/// North return archway on `SouthPlaza` between Grandis's basilica and Bucken's city hall.
pub const SOUTH_PLAZA_NORTH_ARCH_X: f64 = 840.0;
/// North archway in West Coast west section leading into `WestCoastNorth` (`(r)westcoast.map` `gate02.ani` @ x=375).
pub const WEST_COAST_NORTH_ARCH_X: f64 = 375.0;
/// Glowing blue tree portal to Seria's Room on `WestCoast` (`(r)westcoast.map` `gate00.ani` @ x=784, east of north arch).
pub const WEST_COAST_SERIA_ARCH_X: f64 = 784.0;
/// South return archway in `WestCoastNorth` leading back to West Coast main street (`(r)westcoast_magic.map` @ x=375).
pub const WEST_COAST_NORTH_SOUTH_ARCH_X: f64 = 375.0;

/// The connected zones of 赫顿玛尔 & 西海岸 unified to `00003-过去的城镇1.mp4`
/// (`赛丽亚的房间` ↔ `赫顿玛尔中心街道` / `西海岸`; `赫顿玛尔小巷` ↔ `赫顿玛尔中心街道` ↔ `赫顿玛尔广场`; `赫顿玛尔中心街道` ↔ `西海岸` ↔ `魔导师公会`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownZone {
    /// `赛丽亚的房间` (spawn interior: Seria, golden storage chest, mailbox, south purple carpet exit).
    SeriaRoom,
    /// `赫顿玛尔小巷` (upper street: Oran, Kanna, Sinda, G.S.D; south archway to `Plaza`).
    Alley,
    /// `格兰之森入口` (west transition `D_Hendon.map` between `Plaza` and Gran Floris Region Select: grass, stone fence, carriage, Envoy Woo).
    GranFlorisEntrance,
    /// `赫顿玛尔中心街道` (middle avenue: Fire Pot, Feng Zhen, Norton, Seria tree portal, Kiri; west to Gran Floris Entrance, east to West Coast, north to Alley, south to SouthPlaza).
    Plaza,
    /// `赫顿玛尔广场` (lower plaza: Grandis, Bucken, Albert; north archway to `Plaza`).
    SouthPlaza,
    /// `西海岸` (coastal main street east of Plaza: Seria tree portal, Lorianne, Kagon, Roger, Daphne, Wood Pot).
    WestCoast,
    /// `魔导师公会 / 西海岸西段` (north/west branch of West Coast: Sharan, Iris, Water Pot).
    WestCoastNorth,
}

impl TownZone {
    pub fn width(self) -> f64 {
        match self {
            Self::SeriaRoom => SERIA_ROOM_WIDTH,
            Self::Alley => ALLEY_WIDTH,
            Self::GranFlorisEntrance => GRAN_FLORIS_ENTRANCE_WIDTH,
            Self::Plaza => PLAZA_WIDTH,
            Self::SouthPlaza => SOUTH_PLAZA_WIDTH,
            Self::WestCoast => WEST_COAST_WIDTH,
            Self::WestCoastNorth => WEST_COAST_NORTH_WIDTH,
        }
    }

    pub fn min_x(self) -> f64 {
        match self {
            Self::SeriaRoom => 90.0,
            Self::Alley
            | Self::GranFlorisEntrance
            | Self::Plaza
            | Self::SouthPlaza
            | Self::WestCoast
            | Self::WestCoastNorth => TOWN_MIN_X,
        }
    }

    pub fn max_x(self) -> f64 {
        match self {
            Self::SeriaRoom => SERIA_ROOM_WIDTH - 90.0,
            Self::Alley
            | Self::GranFlorisEntrance
            | Self::Plaza
            | Self::SouthPlaza
            | Self::WestCoast
            | Self::WestCoastNorth => self.width() - 80.0,
        }
    }

    pub fn max_z(self) -> f64 {
        match self {
            Self::SeriaRoom => 112.0,
            Self::Alley
            | Self::GranFlorisEntrance
            | Self::Plaza
            | Self::SouthPlaza
            | Self::WestCoast
            | Self::WestCoastNorth => TOWN_MAX_Z,
        }
    }

    /// Relative BGM asset path for this town zone.
    pub fn bgm_path(self) -> &'static str {
        match self {
            Self::SeriaRoom => "assets/music/gate_new.ogg",
            Self::Alley | Self::GranFlorisEntrance | Self::Plaza | Self::SouthPlaza => {
                "assets/music/hendonmyre_new.ogg"
            }
            Self::WestCoast | Self::WestCoastNorth => "assets/music/westcoast_new.ogg",
        }
    }
}

/// Cross-district full-screen illustrated cutscene played only when crossing between Hendon Myre and West Coast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownCutscene {
    WestCoast,
    HendonMyre,
}

/// Destination spawn specification for a smooth black-fade zone transition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingTownSpawn {
    zone: TownZone,
    x: f64,
    z: f64,
    facing: i32,
    show_title: bool,
    cutscene: Option<TownCutscene>,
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
    pub zone_fade_dur: f64,
    pub active_cutscene: Option<TownCutscene>,
    pending_spawn: Option<PendingTownSpawn>,
    pub title_timer: f64,
    pub door_dwell_dir: Option<&'static str>,
    pub door_dwell_timer: f64,
    /// Remembered town zone whose tree portal entered Seria's Room (defaults to `Plaza`).
    pub seria_return_zone: TownZone,
}

impl Default for TownMotion {
    fn default() -> Self {
        Self::enter_seria_room()
    }
}

impl TownMotion {
    /// First town entry: spawns inside `赛丽亚的房间` on the purple carpet facing Seria.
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
            zone_fade_dur: TOWN_ZONE_FADE_DUR,
            active_cutscene: None,
            pending_spawn: None,
            title_timer: 0.0,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
            seria_return_zone: TownZone::Plaza,
        }
    }

    /// Direct spawn into `赫顿玛尔小巷` (upper Hendon Myre street).
    pub fn enter_alley() -> Self {
        let x = ALLEY_SOUTH_ARCH_X;
        let camera_x = (x - VIEW_WIDTH * 0.5).clamp(0.0, ALLEY_WIDTH - VIEW_WIDTH);
        Self {
            zone: TownZone::Alley,
            x,
            z: 46.0,
            facing: -1,
            camera_x,
            walk: 0.0,
            moving: false,
            zone_fade_timer: 0.0,
            zone_fade_dur: TOWN_ZONE_FADE_DUR,
            active_cutscene: None,
            pending_spawn: None,
            title_timer: TOWN_TITLE_DUR,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
            seria_return_zone: TownZone::Plaza,
        }
    }

    /// Returning from a dungeon (`返回城镇` / Continue): spawns at west end of `格兰之森入口` facing right.
    pub fn return_from_dungeon() -> Self {
        let x = 160.0;
        let camera_x = (x - VIEW_WIDTH * 0.5).clamp(0.0, GRAN_FLORIS_ENTRANCE_WIDTH - VIEW_WIDTH);
        Self {
            zone: TownZone::GranFlorisEntrance,
            x,
            z: 36.0,
            facing: 1,
            camera_x,
            walk: 0.0,
            moving: false,
            zone_fade_timer: 0.0,
            zone_fade_dur: TOWN_ZONE_FADE_DUR,
            active_cutscene: None,
            pending_spawn: None,
            title_timer: 0.0,
            door_dwell_dir: None,
            door_dwell_timer: 0.0,
            seria_return_zone: TownZone::Plaza,
        }
    }

    /// Opacity (`0.0..=1.0`) of the smooth black zone-switch fade or cross-district cutscene overlay.
    pub fn zone_fade_alpha(&self) -> f32 {
        let dur = self.zone_fade_dur;
        if self.zone_fade_timer <= 0.0 || dur <= 0.0 {
            return 0.0;
        }
        let elapsed = (dur - self.zone_fade_timer).clamp(0.0, dur);
        let a = if self.active_cutscene.is_some() {
            let ramp = (dur * 0.2).min(0.25);
            if elapsed < ramp {
                elapsed / ramp
            } else if self.zone_fade_timer < ramp {
                self.zone_fade_timer / ramp
            } else {
                1.0
            }
        } else {
            let half = dur * 0.5;
            if elapsed <= half {
                elapsed / half
            } else {
                (dur - elapsed) / half
            }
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
pub fn town_unopened_boundary_hint(zone: TownZone, x: f64, z: f64) -> Option<&'static str> {
    match zone {
        TownZone::Alley if x <= zone.min_x() + 60.0 => Some("斯顿雪域 / 万年雪山：暂未开放"),
        TownZone::Alley if z >= zone.max_z() - 18.0 && (x - ALLEY_NORTH_ARCH_X).abs() <= 78.0 => {
            Some("后街：暂未开放")
        }
        TownZone::Plaza if z >= zone.max_z() - 18.0 && (x - PLAZA_ARENA_DOOR_X).abs() <= 68.0 => {
            Some("热血斗兽场：暂未开放")
        }
        TownZone::Plaza if z >= zone.max_z() - 18.0 && (x - PLAZA_PUB_DOOR_X).abs() <= 64.0 => {
            Some("月光酒馆：暂未开放")
        }
        TownZone::SouthPlaza if x <= zone.min_x() + 60.0 => Some("格兰之森山麓：暂未开放"),
        TownZone::SouthPlaza if x >= zone.max_x() - 60.0 => Some("艾尔文防线：暂未开放"),
        TownZone::WestCoast if x >= zone.max_x() - 60.0 => Some("天空之城：暂未开放"),
        TownZone::WestCoastNorth if x >= zone.max_x() - 60.0 => {
            Some("天帷巨兽 / 海岸三番街：暂未开放")
        }
        _ => None,
    }
}

fn queue_zone_switch(m: &mut TownMotion, dest: PendingTownSpawn) {
    let dur = if dest.cutscene.is_some() {
        TOWN_CUTSCENE_DUR
    } else {
        TOWN_ZONE_FADE_DUR
    };
    m.zone_fade_dur = dur;
    m.zone_fade_timer = dur;
    m.active_cutscene = dest.cutscene;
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
        if m.zone_fade_timer <= 0.0 {
            m.active_cutscene = None;
        }
        if m.zone_fade_timer <= m.zone_fade_dur * 0.5 {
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

    // Authentic walkable doorway & region transitions matching `00003-过去的城镇1.mp4`
    let mut pending_door: Option<(&'static str, TownDoorTarget)> = None;
    match m.zone {
        TownZone::SeriaRoom => {
            if dz < 0 && m.z <= 4.0 && (m.x - SERIA_DOOR_X).abs() <= 105.0 {
                let (dest_zone, dest_x) = match m.seria_return_zone {
                    TownZone::WestCoast => (TownZone::WestCoast, WEST_COAST_SERIA_ARCH_X),
                    _ => (TownZone::Plaza, PLAZA_SERIA_ARCH_X),
                };
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: dest_zone,
                        x: dest_x,
                        z: 66.0,
                        facing: -1,
                        show_title: true,
                        cutscene: None,
                    }),
                ));
            }
        }
        TownZone::Alley => {
            if dz < 0 && m.z <= 4.0 && (m.x - ALLEY_SOUTH_ARCH_X).abs() <= 84.0 {
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: PLAZA_NORTH_ARCH_X,
                        z: 74.0,
                        facing: -1,
                        show_title: false,
                        cutscene: None,
                    }),
                ));
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - ALLEY_NORTH_ARCH_X).abs() <= 78.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                return TownStepEvent::BlockedUnopened("后街：暂未开放");
            } else if dx < 0 && m.x <= min_x + 4.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                if let Some(msg) = town_unopened_boundary_hint(m.zone, m.x, m.z) {
                    return TownStepEvent::BlockedUnopened(msg);
                }
            }
        }
        TownZone::GranFlorisEntrance => {
            if dx < 0 && m.x <= min_x + 10.0 {
                pending_door = Some(("W", TownDoorTarget::OpenRegion));
            } else if dx > 0 && m.x >= max_x - 10.0 {
                pending_door = Some((
                    "E",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: 140.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: 1,
                        show_title: false,
                        cutscene: None,
                    }),
                ));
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
                        cutscene: None,
                    }),
                ));
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - PLAZA_SERIA_ARCH_X).abs() <= 72.0 {
                m.seria_return_zone = TownZone::Plaza;
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::SeriaRoom,
                        x: SERIA_DOOR_X,
                        z: 24.0,
                        facing: 1,
                        show_title: false,
                        cutscene: None,
                    }),
                ));
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - PLAZA_ARENA_DOOR_X).abs() <= 68.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                return TownStepEvent::BlockedUnopened("热血斗兽场：暂未开放");
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - PLAZA_PUB_DOOR_X).abs() <= 64.0 {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                return TownStepEvent::BlockedUnopened("月光酒馆：暂未开放");
            } else if dz < 0 && m.z <= 4.0 && (m.x - PLAZA_SOUTH_ARCH_X).abs() <= 84.0 {
                pending_door = Some((
                    "S",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::SouthPlaza,
                        x: SOUTH_PLAZA_NORTH_ARCH_X,
                        z: 74.0,
                        facing: -1,
                        show_title: false,
                        cutscene: None,
                    }),
                ));
            } else if dx < 0 && m.x <= min_x + 10.0 {
                pending_door = Some((
                    "W",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::GranFlorisEntrance,
                        x: GRAN_FLORIS_ENTRANCE_WIDTH - 140.0,
                        z: m.z.clamp(20.0, 75.0),
                        facing: -1,
                        show_title: false,
                        cutscene: None,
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
                        cutscene: Some(TownCutscene::WestCoast),
                    }),
                ));
            }
        }
        TownZone::SouthPlaza => {
            if dz > 0 && m.z >= max_z - 6.0 && (m.x - SOUTH_PLAZA_NORTH_ARCH_X).abs() <= 78.0 {
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::Plaza,
                        x: PLAZA_SOUTH_ARCH_X,
                        z: 24.0,
                        facing: 1,
                        show_title: false,
                        cutscene: None,
                    }),
                ));
            } else if (dx < 0 && m.x <= min_x + 4.0) || (dx > 0 && m.x >= max_x - 4.0) {
                m.door_dwell_dir = None;
                m.door_dwell_timer = 0.0;
                if let Some(msg) = town_unopened_boundary_hint(m.zone, m.x, m.z) {
                    return TownStepEvent::BlockedUnopened(msg);
                }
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
                        cutscene: Some(TownCutscene::HendonMyre),
                    }),
                ));
            } else if dz > 0 && m.z >= max_z - 6.0 && (m.x - WEST_COAST_SERIA_ARCH_X).abs() <= 72.0
            {
                m.seria_return_zone = TownZone::WestCoast;
                pending_door = Some((
                    "N",
                    TownDoorTarget::Zone(PendingTownSpawn {
                        zone: TownZone::SeriaRoom,
                        x: SERIA_DOOR_X,
                        z: 24.0,
                        facing: 1,
                        show_title: false,
                        cutscene: None,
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
                        cutscene: None,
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
                        cutscene: None,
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
    /// Open an authentic flavor dialogue popup for a classic town NPC.
    Dialogue(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TownNpcFlavor {
    pub id: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub greeting: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TownNpcPlacement {
    pub id: &'static str,
    pub x: f64,
    pub z: f64,
    pub facing: i32,
    pub label: &'static str,
    pub action: TownNpcAction,
}

const SERIA_ROOM_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "storage",
        x: 185.0,
        z: 92.0,
        facing: -1,
        label: "闪耀的黄金金库",
        action: TownNpcAction::Bag,
    },
    TownNpcPlacement {
        id: "seria",
        x: 360.0,
        z: 102.0,
        facing: -1,
        label: "赛丽亚",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "mailbox",
        x: 575.0,
        z: 82.0,
        facing: 1,
        label: "邮件箱",
        action: TownNpcAction::Mail,
    },
];

const GRAN_FLORIS_ENTRANCE_NPCS: [TownNpcPlacement; 1] = [TownNpcPlacement {
    id: "woo",
    x: 370.0,
    z: 74.0,
    facing: -1,
    label: "外交使节 诺羽",
    action: TownNpcAction::Dialogue("woo"),
}];

const ALLEY_NPCS: [TownNpcPlacement; 4] = [
    TownNpcPlacement {
        id: "oran",
        x: 260.0,
        z: 74.0,
        facing: -1,
        label: "奥兰",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "kanna",
        x: 600.0,
        z: 74.0,
        facing: -1,
        label: "卡妮娜",
        action: TownNpcAction::Shop,
    },
    TownNpcPlacement {
        id: "sinda",
        x: 1455.0,
        z: 74.0,
        facing: -1,
        label: "辛达",
        action: TownNpcAction::Bag,
    },
    TownNpcPlacement {
        id: "gsd",
        x: 1835.0,
        z: 74.0,
        facing: -1,
        label: "G.S.D",
        action: TownNpcAction::Loadout,
    },
];

const PLAZA_NPCS: [TownNpcPlacement; 6] = [
    TownNpcPlacement {
        id: "firepot",
        x: 306.0,
        z: 74.0,
        facing: -1,
        label: "火罐",
        action: TownNpcAction::DanjiMenu,
    },
    TownNpcPlacement {
        id: "fengzhen",
        x: 656.0,
        z: 74.0,
        facing: -1,
        label: "风振",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "norton",
        x: 940.0,
        z: 74.0,
        facing: -1,
        label: "诺顿",
        action: TownNpcAction::Dialogue("norton"),
    },
    TownNpcPlacement {
        id: "kiri",
        x: 2110.0,
        z: 74.0,
        facing: -1,
        label: "凯丽",
        action: TownNpcAction::Dialogue("kiri"),
    },
    TownNpcPlacement {
        id: "bead",
        x: 2640.0,
        z: 82.0,
        facing: -1,
        label: "热血斗兽场",
        action: TownNpcAction::Dialogue("bead"),
    },
    TownNpcPlacement {
        id: "aisha",
        x: 2810.0,
        z: 78.0,
        facing: -1,
        label: "爱莎",
        action: TownNpcAction::Dialogue("aisha"),
    },
];

const SOUTH_PLAZA_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "grandis",
        x: 420.0,
        z: 74.0,
        facing: -1,
        label: "歌兰蒂斯",
        action: TownNpcAction::Dialogue("grandis"),
    },
    TownNpcPlacement {
        id: "birken",
        x: 1320.0,
        z: 74.0,
        facing: -1,
        label: "博肯",
        action: TownNpcAction::Dialogue("birken"),
    },
    TownNpcPlacement {
        id: "albert",
        x: 1880.0,
        z: 74.0,
        facing: -1,
        label: "阿尔伯特",
        action: TownNpcAction::Dialogue("albert"),
    },
];

const WEST_COAST_NPCS: [TownNpcPlacement; 5] = [
    TownNpcPlacement {
        id: "lorian",
        x: 1206.0,
        z: 74.0,
        facing: 1,
        label: "罗莉安",
        action: TownNpcAction::Dialogue("lorian"),
    },
    TownNpcPlacement {
        id: "kagon",
        x: 1876.0,
        z: 74.0,
        facing: -1,
        label: "卡坤",
        action: TownNpcAction::Dialogue("kagon"),
    },
    TownNpcPlacement {
        id: "roger",
        x: 2195.0,
        z: 74.0,
        facing: -1,
        label: "罗杰",
        action: TownNpcAction::Dialogue("roger"),
    },
    TownNpcPlacement {
        id: "daphne",
        x: 2308.0,
        z: 74.0,
        facing: 1,
        label: "达芙妮",
        action: TownNpcAction::Dialogue("daphne"),
    },
    TownNpcPlacement {
        id: "woodpot",
        x: 2492.0,
        z: 74.0,
        facing: -1,
        label: "木罐",
        action: TownNpcAction::Dialogue("woodpot"),
    },
];

const WEST_COAST_NORTH_NPCS: [TownNpcPlacement; 3] = [
    TownNpcPlacement {
        id: "sharan",
        x: 630.0,
        z: 74.0,
        facing: 1,
        label: "莎兰",
        action: TownNpcAction::Quest,
    },
    TownNpcPlacement {
        id: "iris",
        x: 1059.0,
        z: 74.0,
        facing: -1,
        label: "艾丽丝",
        action: TownNpcAction::Dialogue("iris"),
    },
    TownNpcPlacement {
        id: "waterpot",
        x: 1527.0,
        z: 74.0,
        facing: -1,
        label: "水罐",
        action: TownNpcAction::Dialogue("waterpot"),
    },
];

pub fn town_npc_flavor(id: &str) -> Option<TownNpcFlavor> {
    match id {
        "shylock" => Some(TownNpcFlavor {
            id: "shylock",
            name: "夏洛克",
            title: "后街哥布林商人",
            greeting: "嘿嘿，冒险家！想要便宜又稀奇的宝贝吗？后街的生意可从来不会让你吃亏！",
        }),
        "birken" => Some(TownNpcFlavor {
            id: "birken",
            name: "博肯",
            title: "贝尔玛尔公国情报官",
            greeting: "公国境内的异变越来越频繁了……如果发现可疑的情报，请立刻向我汇报。",
        }),
        "shusia" => Some(TownNpcFlavor {
            id: "shusia",
            name: "索西雅",
            title: "月光酒馆老板娘",
            greeting: "欢迎来到赫顿玛尔，疲惫的旅人。月光酒馆永远为你留着一杯温暖的精灵美酒。",
        }),
        "norton" => Some(TownNpcFlavor {
            id: "norton",
            name: "诺顿",
            title: "赫顿玛尔炼金术师",
            greeting: "万物皆可分解与重组。带上不需要的装备，让我们一起探索炼金术的奥秘吧！",
        }),
        "kiri" => Some(TownNpcFlavor {
            id: "kiri",
            name: "凯丽",
            title: "天界神枪手 · 装备强化师",
            greeting: "哟，这不是很有干劲的冒险家嘛！想不想试试把武器强化到闪闪发光？",
        }),
        "grandis" => Some(TownNpcFlavor {
            id: "grandis",
            name: "歌兰蒂斯",
            title: "雷米迪亚大圣堂圣职者",
            greeting: "愿圣光庇佑你，冒险家。若你在暗影中迷失方向，圣堂的钟声会指引你的归途。",
        }),
        "albert" => Some(TownNpcFlavor {
            id: "albert",
            name: "阿尔伯特",
            title: "赫顿玛尔武道天才",
            greeting: "哼，看起来身手还不错嘛。想要向我请教偷师技能，可先得展现出你的实力！",
        }),
        "lorian" => Some(TownNpcFlavor {
            id: "lorian",
            name: "罗莉安",
            title: "西海岸魔法师",
            greeting: "哎呀，你也是来西海岸逛街的吗？这里的海风和精致的饰品最让人心情愉快了！",
        }),
        "kagon" => Some(TownNpcFlavor {
            id: "kagon",
            name: "卡坤",
            title: "西海岸暗精灵铁匠",
            greeting: "……别老盯着我看，我可不是在偷看赛丽亚！要挑趁手的武器就快点选。",
        }),
        "roger" => Some(TownNpcFlavor {
            id: "roger",
            name: "罗杰",
            title: "西海岸工艺大师",
            greeting:
                "好的材料必须配上顶级的工艺！把粗糙的布片和矿石交给我，我能把它们化腐朽为神奇。",
        }),
        "daphne" => Some(TownNpcFlavor {
            id: "daphne",
            name: "达芙妮",
            title: "西海岸徽章匠人",
            greeting: "每一枚闪亮的徽章都寄宿着冒险家的心愿。今天也要元气满满地出发哦！",
        }),
        "waterpot" => Some(TownNpcFlavor {
            id: "waterpot",
            name: "水罐",
            title: "袖珍罐五兄弟 · 水罐",
            greeting: "咕噜咕噜！西海岸的海水真清凉呀，要不要来试试手气，看看罐子里藏着什么？",
        }),
        "iris" => Some(TownNpcFlavor {
            id: "iris",
            name: "艾丽丝",
            title: "吟游诗人 · 占卜师",
            greeting: "命运的琴弦正在轻颤……冒险家，你在格兰之森听见风的低语了吗？",
        }),
        "woodpot" => Some(TownNpcFlavor {
            id: "woodpot",
            name: "木罐",
            title: "袖珍罐五兄弟 · 木罐",
            greeting: "魔导师公会这边真是安静呢！兄弟们都在各处摆摊，我也不能偷懒呀。",
        }),
        "robato" => Some(TownNpcFlavor {
            id: "robato",
            name: "洛巴赫",
            title: "赫顿玛尔废墟卫士 · 洛巴赫",
            greeting: "为了贝尔玛尔与阿拉德的安宁，请时刻保持警惕，年轻的剑士。",
        }),
        "woo" => Some(TownNpcFlavor {
            id: "woo",
            name: "诺羽",
            title: "虚祖外交使节",
            greeting: "你好，冒险家。前往素喃的马车目前正在整备中，虚祖地区暂未开放，请先在格兰之森与赫顿玛尔历练吧。",
        }),
        "aisha" => Some(TownNpcFlavor {
            id: "aisha",
            name: "爱莎",
            title: "热血斗兽场主持",
            greeting: "你看，有那么多人为了格斗如痴如狂……但是真要用三言两语来形容格斗的魅力……还真是很难形容……唉。",
        }),
        "bead" => Some(TownNpcFlavor {
            id: "bead",
            name: "热血斗兽场",
            title: "预言水晶球 · 斗兽场入口",
            greeting: "热血斗兽场正在筹备赛事，暂未开放入场，请先在赫顿玛尔与格兰之森磨砺身手吧。",
        }),
        _ => None,
    }
}

pub fn town_npcs_for_zone(zone: TownZone) -> &'static [TownNpcPlacement] {
    match zone {
        TownZone::SeriaRoom => &SERIA_ROOM_NPCS,
        TownZone::Alley => &ALLEY_NPCS,
        TownZone::GranFlorisEntrance => &GRAN_FLORIS_ENTRANCE_NPCS,
        TownZone::Plaza => &PLAZA_NPCS,
        TownZone::SouthPlaza => &SOUTH_PLAZA_NPCS,
        TownZone::WestCoast => &WEST_COAST_NPCS,
        TownZone::WestCoastNorth => &WEST_COAST_NORTH_NPCS,
    }
}

/// Resolve which town interaction occurs when the player presses Enter/Space at `(zone, player_x, player_z)`.
/// Returns `None` when standing on empty ground away from NPCs and the Gran Floris west gate.
pub fn town_interact_action(zone: TownZone, player_x: f64, player_z: f64) -> Option<TownNpcAction> {
    if zone == TownZone::GranFlorisEntrance && (player_x - TOWN_GATE_X).abs() < 110.0 {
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
            town_interact_action(TownZone::Plaza, 306.0, 74.0),
            Some(TownNpcAction::DanjiMenu)
        );
        assert_eq!(
            town_interact_action(TownZone::GranFlorisEntrance, 370.0, 74.0),
            Some(TownNpcAction::Dialogue("woo"))
        );
        assert_eq!(
            town_interact_action(TownZone::GranFlorisEntrance, 95.0, 36.0),
            Some(TownNpcAction::Region)
        );
        assert_eq!(
            TownMotion::return_from_dungeon().zone,
            TownZone::GranFlorisEntrance
        );
        assert_eq!(
            town_unopened_boundary_hint(TownZone::Alley, ALLEY_NORTH_ARCH_X, TOWN_MAX_Z),
            Some("后街：暂未开放")
        );
        assert_eq!(town_interact_action(TownZone::Plaza, 820.0, 20.0), None);
        assert_eq!(
            town_interact_action(TownZone::SouthPlaza, 650.0, 30.0),
            None
        );
        assert_eq!(TownZone::SeriaRoom.bgm_path(), "assets/music/gate_new.ogg");
        assert_eq!(
            TownZone::Plaza.bgm_path(),
            "assets/music/hendonmyre_new.ogg"
        );
        assert_eq!(
            TownZone::SouthPlaza.bgm_path(),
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
        let mut saw_wc_cutscene = false;
        for _ in 0..100 {
            if step_town_motion(&mut m, 1, 0, 1.0 / 60.0)
                == TownStepEvent::ZoneSwitched(TownZone::WestCoast)
            {
                entered_wc = true;
            }
            if m.active_cutscene == Some(TownCutscene::WestCoast) {
                saw_wc_cutscene = true;
            }
        }
        assert!(entered_wc, "walking east off Plaza must enter WestCoast");
        assert!(
            saw_wc_cutscene,
            "crossing Plaza -> WestCoast must trigger WestCoast cutscene"
        );
        assert_eq!(m.zone, TownZone::WestCoast);
        assert_eq!(m.facing, 1);
        for _ in 0..90 {
            step_town_motion(&mut m, 0, 0, 1.0 / 60.0);
        }
        assert_eq!(m.active_cutscene, None);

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
            assert_eq!(
                m.active_cutscene, None,
                "internal WestCoast -> WestCoastNorth must NOT trigger district cutscene"
            );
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
            Some("斯顿雪域 / 万年雪山：暂未开放")
        );
        assert_eq!(
            town_unopened_boundary_hint(TownZone::Alley, 500.0, 40.0),
            None
        );
        assert_eq!(
            town_unopened_boundary_hint(
                TownZone::SouthPlaza,
                TownZone::SouthPlaza.max_x() - 10.0,
                40.0
            ),
            Some("艾尔文防线：暂未开放")
        );
        assert_eq!(
            town_unopened_boundary_hint(
                TownZone::WestCoast,
                TownZone::WestCoast.max_x() - 10.0,
                40.0
            ),
            Some("天空之城：暂未开放")
        );
        assert_eq!(
            town_unopened_boundary_hint(
                TownZone::WestCoastNorth,
                TownZone::WestCoastNorth.max_x() - 10.0,
                40.0
            ),
            Some("天帷巨兽 / 海岸三番街：暂未开放")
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

    #[test]
    fn test_hendonmyre_and_westcoast_classic_npc_roster_spacing_facing_and_dialogue() {
        type ExpectedNpc = (&'static str, &'static str, i32);
        // Every outdoor street includes its verified Script_70.pvf classic NPCs
        let expected: &[(TownZone, &[ExpectedNpc])] = &[
            (
                TownZone::Alley,
                &[
                    ("oran", "奥兰", -1),
                    ("kanna", "卡妮娜", -1),
                    ("sinda", "辛达", -1),
                    ("gsd", "G.S.D", -1),
                ],
            ),
            (
                TownZone::Plaza,
                &[
                    ("firepot", "火罐", -1),
                    ("fengzhen", "风振", -1),
                    ("norton", "诺顿", -1),
                    ("kiri", "凯丽", -1),
                    ("bead", "热血斗兽场", -1),
                    ("aisha", "爱莎", -1),
                ],
            ),
            (
                TownZone::SouthPlaza,
                &[
                    ("grandis", "歌兰蒂斯", -1),
                    ("birken", "博肯", -1),
                    ("albert", "阿尔伯特", -1),
                ],
            ),
            (
                TownZone::WestCoast,
                &[
                    ("lorian", "罗莉安", 1),
                    ("kagon", "卡坤", -1),
                    ("roger", "罗杰", -1),
                    ("daphne", "达芙妮", 1),
                    ("woodpot", "木罐", -1),
                ],
            ),
            (
                TownZone::WestCoastNorth,
                &[
                    ("sharan", "莎兰", 1),
                    ("iris", "艾丽丝", -1),
                    ("waterpot", "水罐", -1),
                ],
            ),
        ];

        for &(zone, roster) in expected {
            let npcs = town_npcs_for_zone(zone);
            for &(id, label, facing) in roster {
                let npc = npcs
                    .iter()
                    .find(|n| n.id == id)
                    .unwrap_or_else(|| panic!("zone {zone:?} missing classic NPC {id}"));
                assert_eq!(npc.label, label, "label mismatch for {id}");
                assert_eq!(npc.facing, facing, "facing mismatch for {id}");
                assert!(
                    npc.x >= zone.min_x() && npc.x <= zone.max_x(),
                    "NPC {id} x={} out of walkable range for {zone:?}",
                    npc.x
                );
                assert_eq!(
                    town_interact_action(zone, npc.x, npc.z),
                    Some(npc.action),
                    "interacting directly in front of {id} must resolve to its action"
                );
                if let TownNpcAction::Dialogue(dlg_id) = npc.action {
                    assert_eq!(dlg_id, id);
                    let flavor = town_npc_flavor(dlg_id)
                        .unwrap_or_else(|| panic!("missing flavor dialogue for {dlg_id}"));
                    assert_eq!(flavor.name, label);
                    assert!(!flavor.title.is_empty());
                    assert!(!flavor.greeting.is_empty());
                }
            }

            // No two NPCs in the same zone overlap within 100px horizontally
            for i in 0..npcs.len() {
                for j in (i + 1)..npcs.len() {
                    let dx = (npcs[i].x - npcs[j].x).abs();
                    assert!(
                        dx >= 100.0,
                        "NPCs {} and {} in {zone:?} are too close (dx={dx})",
                        npcs[i].id,
                        npcs[j].id
                    );
                }
            }
        }
    }
}
