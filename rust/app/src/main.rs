//! Native desktop adapter for nano-dnf (`winit` + `softbuffer` + `rodio`).
//!
//! All gameplay & cross-screen orchestration lives in [`session::GameSession`].
//! This file translates OS window/input events into `GameSession` calls, executes
//! returned `SessionEffect`s, and presents rendered frames with FixedUpdate interpolation.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod audio;
mod save;
mod session;
mod training;

use audio::AudioEngine;
use core_rs::constants::{DEFAULT_STAGE, DT, VIEW_LEFT};
use core_rs::TABLES;
use render_rs::{
    render_frame, Canvas, GlyphCache, ModalOverlay, SceneContent, SceneFrame, SpriteStore,
    SystemMenuState, TownView, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH, RENDER_HEIGHT,
    RENDER_WIDTH, VIEW_TO_RENDER_SCALE,
};
use session::{GameSession, ScreenMode, SessionEffect, SessionKey};
use softbuffer::{Context, Surface};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

fn compute_present_rect(
    win_w: usize,
    win_h: usize,
    src_w: usize,
    src_h: usize,
) -> (usize, usize, usize, usize) {
    let win_w = win_w.max(1);
    let win_h = win_h.max(1);
    let src_w = src_w.max(1);
    let src_h = src_h.max(1);
    let scale = (win_w as f64 / src_w as f64).min(win_h as f64 / src_h as f64);
    let dst_w = ((src_w as f64 * scale).round() as usize).clamp(1, win_w);
    let dst_h = ((src_h as f64 * scale).round() as usize).clamp(1, win_h);
    let off_x = (win_w - dst_w) / 2;
    let off_y = (win_h - dst_h) / 2;
    (off_x, off_y, dst_w, dst_h)
}

struct LinearTap {
    low: usize,
    high: usize,
    weight: u32,
}

fn linear_taps(source: usize, target: usize) -> impl Iterator<Item = LinearTap> {
    (0..target).map(move |index| {
        let center = ((index as f64 + 0.5) * source as f64 / target as f64 - 0.5)
            .clamp(0.0, (source - 1) as f64);
        let low = center as usize;
        LinearTap {
            low,
            high: (low + 1).min(source - 1),
            weight: (center.fract() * 256.0).round() as u32,
        }
    })
}

fn blend_rgb(left: u32, right: u32, weight: u32) -> u32 {
    // R and B can share a fixed-point multiply because they are 16 bits apart.
    const RB: u32 = 0x00ff00ff;
    const G: u32 = 0x0000ff00;
    let opposite = 256 - weight;
    let rb = ((left & RB) * opposite + (right & RB) * weight + 0x00800080) >> 8;
    let g = ((left & G) * opposite + (right & G) * weight + 0x00008000) >> 8;
    (rb & RB) | (g & G)
}

fn blit_linear(pixmap: &Pixmap, rows: impl Iterator<Item = impl AsMut<[u32]>>, w: usize, h: usize) {
    let stride = pixmap.width() as usize * 4;
    let taps: Vec<_> = linear_taps(pixmap.width() as usize, w).collect();
    for (mut row, y) in rows.zip(linear_taps(pixmap.height() as usize, h)) {
        let top = &pixmap.data()[y.low * stride..][..stride];
        let bottom = &pixmap.data()[y.high * stride..][..stride];
        let fetch = |row: &[u8], x| u32::from_le_bytes(row[x * 4..x * 4 + 4].try_into().unwrap());
        for (pixel, x) in row.as_mut().iter_mut().zip(&taps) {
            let a = blend_rgb(fetch(top, x.low), fetch(top, x.high), x.weight);
            let b = blend_rgb(fetch(bottom, x.low), fetch(bottom, x.high), x.weight);
            *pixel = blend_rgb(a, b, y.weight).swap_bytes() >> 8;
        }
    }
}

fn map_window_to_render(win_w: f64, win_h: f64, wx: f64, wy: f64) -> Option<(f32, f32)> {
    let win_w = win_w.max(1.0);
    let win_h = win_h.max(1.0);
    let rw = f64::from(RENDER_WIDTH);
    let rh = f64::from(RENDER_HEIGHT);
    let scale = (win_w / rw).min(win_h / rh);
    let dst_w = rw * scale;
    let dst_h = rh * scale;
    let off_x = (win_w - dst_w) * 0.5;
    let off_y = (win_h - dst_h) * 0.5;
    let rx = ((wx - off_x) / scale) as f32;
    let ry = ((wy - off_y) / scale) as f32;
    if (0.0..=RENDER_WIDTH as f32).contains(&rx) && (0.0..=RENDER_HEIGHT as f32).contains(&ry) {
        Some((rx, ry))
    } else {
        None
    }
}

fn render_to_view_coords(rx: f32, ry: f32) -> (f32, f32) {
    (
        VIEW_LEFT as f32 + rx / VIEW_TO_RENDER_SCALE,
        ry / VIEW_TO_RENDER_SCALE,
    )
}

fn map_winit_key(code: KeyCode) -> Option<SessionKey> {
    Some(match code {
        KeyCode::ArrowLeft => SessionKey::ArrowLeft,
        KeyCode::ArrowRight => SessionKey::ArrowRight,
        KeyCode::ArrowUp => SessionKey::ArrowUp,
        KeyCode::ArrowDown => SessionKey::ArrowDown,
        KeyCode::Enter => SessionKey::Enter,
        KeyCode::NumpadEnter => SessionKey::NumpadEnter,
        KeyCode::Space => SessionKey::Space,
        KeyCode::Escape => SessionKey::Escape,
        KeyCode::Tab => SessionKey::Tab,
        KeyCode::Backspace => SessionKey::Backspace,
        KeyCode::AltLeft => SessionKey::AltLeft,
        KeyCode::AltRight => SessionKey::AltRight,
        KeyCode::ShiftLeft => SessionKey::ShiftLeft,
        KeyCode::ShiftRight => SessionKey::ShiftRight,
        KeyCode::F1 => SessionKey::F1,
        KeyCode::F2 => SessionKey::F2,
        KeyCode::F3 => SessionKey::F3,
        KeyCode::F4 => SessionKey::F4,
        KeyCode::F6 => SessionKey::F6,
        KeyCode::F7 => SessionKey::F7,
        KeyCode::KeyA => SessionKey::KeyA,
        KeyCode::KeyB => SessionKey::KeyB,
        KeyCode::KeyC => SessionKey::KeyC,
        KeyCode::KeyD => SessionKey::KeyD,
        KeyCode::KeyE => SessionKey::KeyE,
        KeyCode::KeyF => SessionKey::KeyF,
        KeyCode::KeyG => SessionKey::KeyG,
        KeyCode::KeyH => SessionKey::KeyH,
        KeyCode::KeyI => SessionKey::KeyI,
        KeyCode::KeyK => SessionKey::KeyK,
        KeyCode::KeyL => SessionKey::KeyL,
        KeyCode::KeyM => SessionKey::KeyM,
        KeyCode::KeyN => SessionKey::KeyN,
        KeyCode::KeyP => SessionKey::KeyP,
        KeyCode::KeyQ => SessionKey::KeyQ,
        KeyCode::KeyR => SessionKey::KeyR,
        KeyCode::KeyS => SessionKey::KeyS,
        KeyCode::KeyT => SessionKey::KeyT,
        KeyCode::KeyU => SessionKey::KeyU,
        KeyCode::KeyV => SessionKey::KeyV,
        KeyCode::KeyW => SessionKey::KeyW,
        KeyCode::KeyX => SessionKey::KeyX,
        KeyCode::KeyY => SessionKey::KeyY,
        KeyCode::KeyZ => SessionKey::KeyZ,
        KeyCode::Digit1 => SessionKey::Digit1,
        KeyCode::Digit2 => SessionKey::Digit2,
        KeyCode::Digit3 => SessionKey::Digit3,
        KeyCode::Digit4 => SessionKey::Digit4,
        KeyCode::Digit5 => SessionKey::Digit5,
        KeyCode::Digit6 => SessionKey::Digit6,
        KeyCode::Digit7 => SessionKey::Digit7,
        KeyCode::Digit8 => SessionKey::Digit8,
        KeyCode::Digit9 => SessionKey::Digit9,
        _ => return None,
    })
}

fn find_asset_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("assets").is_dir() {
                return dir.to_path_buf();
            }
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("assets").is_dir() {
        return cwd;
    }
    if let Some(parent) = cwd.parent() {
        if parent.join("assets").is_dir() {
            return parent.to_path_buf();
        }
    }
    cwd
}

fn load_font_blobs(root: &Path) -> Vec<Vec<u8>> {
    let candidates = [
        root.join("assets/font.ttf"),
        PathBuf::from("C:\\Windows\\Fonts\\msyh.ttc"),
        PathBuf::from("C:\\Windows\\Fonts\\simhei.ttf"),
        PathBuf::from("C:\\Windows\\Fonts\\simsun.ttc"),
        PathBuf::from("C:\\Windows\\Fonts\\segoeui.ttf"),
        PathBuf::from("C:\\Windows\\Fonts\\arial.ttf"),
        PathBuf::from("C:\\Windows\\Fonts\\tahoma.ttf"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/arphic/uming.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"),
    ];
    candidates
        .into_iter()
        .filter_map(|p| std::fs::read(&p).ok())
        .collect()
}

struct AppState {
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    pixmap: Pixmap,
    fonts: GlyphCache,
    sprites: SpriteStore,
    audio: AudioEngine,
    asset_root: PathBuf,
    session: GameSession,
    last_tick: Instant,
    accumulator: f64,
    prev_render_x: f64,
    prev_render_z: f64,
    prev_camera_x: f64,
    prev_town_x: f64,
    prev_town_z: f64,
    prev_town_camera_x: f64,
    cursor_pos: (f32, f32),
    cursor_in_view: bool,
    window_focused: bool,
    os_cursor_visible: bool,
}

impl AppState {
    fn new() -> Self {
        let asset_root = find_asset_root();
        let font_blobs = load_font_blobs(&asset_root);
        let blob_refs: Vec<&[u8]> = font_blobs.iter().map(Vec::as_slice).collect();
        let fonts = GlyphCache::from_font_blobs(&blob_refs);
        let sprites = SpriteStore::load_from_root(&asset_root);
        let audio = AudioEngine::new(&asset_root);
        let valid_skills: Vec<&str> = TABLES.skill_order.iter().map(String::as_str).collect();
        let (records, progress, loadout, player_name) =
            save::load_all(&asset_root, &valid_skills, DEFAULT_STAGE);
        let session = GameSession::new(records, progress, loadout, player_name);
        // INFALLIBLE: RENDER_WIDTH=800, RENDER_HEIGHT=600
        let pixmap =
            Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("INFALLIBLE: valid 800x600 pixmap");

        Self {
            window: None,
            surface: None,
            pixmap,
            fonts,
            sprites,
            audio,
            asset_root,
            prev_render_x: session.state.player.x,
            prev_render_z: session.state.player.z,
            prev_camera_x: session.state.camera_x,
            prev_town_x: session.town.x,
            prev_town_z: session.town.z,
            prev_town_camera_x: session.town.camera_x,
            session,
            last_tick: Instant::now(),
            accumulator: 0.0,
            cursor_pos: (0.0, 0.0),
            cursor_in_view: false,
            window_focused: true,
            os_cursor_visible: true,
        }
    }

    fn sync_os_cursor(&mut self) {
        let custom_cursor_active = self.window_focused
            && self.cursor_in_view
            && self.session.progress_panel == render_rs::ProgressPanelKind::Shop;
        let want_visible = !custom_cursor_active;
        if want_visible != self.os_cursor_visible {
            if let Some(ref win) = self.window {
                win.set_cursor_visible(want_visible);
            }
            self.os_cursor_visible = want_visible;
        }
    }

    fn map_window_cursor(&self, wx: f64, wy: f64) -> Option<(f32, f32)> {
        let win = self.window.as_ref()?;
        let size = win.inner_size();
        map_window_to_render(
            f64::from(size.width.max(1)),
            f64::from(size.height.max(1)),
            wx,
            wy,
        )
    }

    fn toggle_fullscreen(&self) {
        if let Some(ref win) = self.window {
            if win.fullscreen().is_some() {
                win.set_fullscreen(None);
            } else {
                win.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
    }

    fn persist_save(&self) {
        save::save_all(
            &self.asset_root,
            &self.session.records,
            &self.session.progress,
            &self.session.loadout,
            &self.session.player_name,
        );
    }

    fn apply_effects(&mut self, effects: Vec<SessionEffect>) {
        for eff in effects {
            match eff {
                SessionEffect::Save => self.persist_save(),
                SessionEffect::PlaySounds(sounds) => self.audio.play_events(&sounds),
                SessionEffect::SyncTrack(track) => self.audio.sync_track(track),
                SessionEffect::SilenceMusic => self.audio.silence_music(),
                SessionEffect::SyncBgmFile(path) => self.audio.sync_bgm_file(path),
                SessionEffect::SyncAmbient(mode) => self.audio.sync_ambient(mode),
                SessionEffect::ToggleFullscreen => self.toggle_fullscreen(),
                SessionEffect::ToggleMute => self.audio.toggle_mute(),
                SessionEffect::SetBgmEnabled(enabled) => self.audio.set_bgm_enabled(enabled),
                SessionEffect::SetSfxEnabled(enabled) => self.audio.set_sfx_enabled(enabled),
            }
        }
    }

    fn draw_and_present(&mut self) {
        self.sync_os_cursor();
        let hover_view = self
            .cursor_in_view
            .then(|| render_to_view_coords(self.cursor_pos.0, self.cursor_pos.1));
        {
            let mut canvas = Canvas::new(&mut self.pixmap, &mut self.fonts);
            let s = &mut self.session;
            // Bevy-style FixedUpdate render interpolation: smooths player & camera between
            // 60Hz logic ticks without altering deterministic `core-rs` simulation state.
            let saved_pos = if s.mode == ScreenMode::Playing && !s.paused {
                let alpha = (self.accumulator / DT).clamp(0.0, 1.0);
                let dx = (s.state.player.x - self.prev_render_x).abs();
                let dz = (s.state.player.z - self.prev_render_z).abs();
                let dcam = (s.state.camera_x - self.prev_camera_x).abs();
                if dx < 80.0 && dz < 80.0 && dcam < 120.0 {
                    let orig = (s.state.player.x, s.state.player.z, s.state.camera_x);
                    s.state.player.x = self.prev_render_x + (orig.0 - self.prev_render_x) * alpha;
                    s.state.player.z = self.prev_render_z + (orig.1 - self.prev_render_z) * alpha;
                    s.state.camera_x = self.prev_camera_x + (orig.2 - self.prev_camera_x) * alpha;
                    Some(orig)
                } else {
                    None
                }
            } else {
                None
            };

            let pname = s.state.player.name.as_deref().unwrap_or(&s.player_name);
            let scene = match s.mode {
                ScreenMode::Title => SceneContent::Title {
                    attract_state: &s.attract.state,
                    test_mode: s.test_mode,
                },
                ScreenMode::Town => {
                    let alpha = (self.accumulator / DT).clamp(0.0, 1.0);
                    let dx = (s.town.x - self.prev_town_x).abs();
                    let dz = (s.town.z - self.prev_town_z).abs();
                    let dcam = (s.town.camera_x - self.prev_town_camera_x).abs();
                    let (interp_x, interp_z, interp_cam) =
                        if dx < 120.0 && dz < 120.0 && dcam < 160.0 {
                            (
                                self.prev_town_x + (s.town.x - self.prev_town_x) * alpha,
                                self.prev_town_z + (s.town.z - self.prev_town_z) * alpha,
                                self.prev_town_camera_x
                                    + (s.town.camera_x - self.prev_town_camera_x) * alpha,
                            )
                        } else {
                            (s.town.x, s.town.z, s.town.camera_x)
                        };
                    SceneContent::Town {
                        view: TownView {
                            zone: s.town.zone,
                            player_x: interp_x,
                            player_z: interp_z,
                            facing: s.town.facing,
                            camera_x: interp_cam,
                            time: s.town_time,
                            moving: s.town.moving,
                            walk: s.town.walk,
                            player_level: s.state.player.level.max(1),
                            player_name: pname,
                            zone_fade_alpha: s.town.zone_fade_alpha(),
                            active_cutscene: s.town.active_cutscene,
                            title_alpha: s.town.title_alpha(),
                        },
                        state: &s.state,
                    }
                }
                ScreenMode::Region => SceneContent::Region {
                    selected_stage: &s.region_selected,
                    difficulty: s.region_difficulty,
                    max_unlocked_difficulty: progress_rs::max_unlocked_difficulty(
                        &s.progress,
                        &s.region_selected,
                    ),
                    test_mode: s.test_mode,
                    abyss: s.region_abyss,
                },
                ScreenMode::Training => {
                    let room = s.training.as_ref().expect("active training room");
                    SceneContent::Training {
                        state: &s.state,
                        motion: room.motion,
                        camera: room.camera,
                        paused: s.paused,
                    }
                }
                ScreenMode::Playing => SceneContent::Dungeon {
                    state: &s.state,
                    paused: s.paused,
                    show_help: s.show_help,
                    reward: s.reward.as_ref(),
                },
            };
            let frame = SceneFrame {
                scene,
                progress: &s.progress,
                records: &s.records,
                loadout: &s.loadout,
                map_mode: s.map_mode,
                region_selected: &s.region_selected,
                overlay: ModalOverlay {
                    progress_panel: s.progress_panel,
                    character_info_open: s.character_info_open,
                    character_info_tab: s.character_info_tab,
                    character_info_offset: s.character_info_offset,
                    bag_tab: s.bag_tab,
                    mail_selected: s.mail_selected,
                    quest_scroll: s.quest_scroll,
                    confirm_repair_all: s.confirm_repair_all,
                    shop_view: s.shop_view(),
                    loadout_open: s.loadout_open,
                    loadout_slot: s.loadout_slot,
                    town_map_open: s.town_map_open,
                    system_menu: SystemMenuState {
                        bgm_enabled: s.bgm_enabled,
                        sfx_enabled: s.sfx_enabled,
                    },
                    hint: s.active_hint.as_ref().map(|(t, _)| t.as_str()),
                    hover_view,
                    drag_payload: s.drag_payload.as_ref(),
                    panel_offset: s.panel_offset,
                },
            };
            render_frame(&mut canvas, &self.sprites, &frame);

            if let Some((ox, oz, ocam)) = saved_pos {
                s.state.player.x = ox;
                s.state.player.z = oz;
                s.state.camera_x = ocam;
            }
        }

        let Some(ref mut surface) = self.surface else {
            return;
        };
        let Some(ref window) = self.window else {
            return;
        };
        let size = window.inner_size();
        let (win_w, win_h) = (size.width.max(1), size.height.max(1));
        if let (Some(nz_w), Some(nz_h)) = (NonZeroU32::new(win_w), NonZeroU32::new(win_h)) {
            let _ = surface.resize(nz_w, nz_h);
        }
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        let src = self.pixmap.data();
        let sw = self.pixmap.width() as usize;
        let sh = self.pixmap.height() as usize;
        let (off_x, off_y, dst_w, dst_h) =
            compute_present_rect(win_w as usize, win_h as usize, sw, sh);
        buffer.fill(0);
        let rows = buffer
            .chunks_exact_mut(win_w as usize)
            .skip(off_y)
            .take(dst_h)
            .map(|row| &mut row[off_x..off_x + dst_w]);
        if self.session.mode == ScreenMode::Training && (dst_w != sw || dst_h != sh) {
            blit_linear(&self.pixmap, rows, dst_w, dst_h);
        } else {
            for (dy, row) in rows.enumerate() {
                let src_row = (dy * sh / dst_h) * sw;
                for (dx, pixel) in row.iter_mut().enumerate() {
                    let p = (src_row + dx * sw / dst_w) * 4;
                    let r = u32::from(src[p]);
                    let g = u32::from(src[p + 1]);
                    let b = u32::from(src[p + 2]);
                    *pixel = (r << 16) | (g << 8) | b;
                }
            }
        }
        let _ = buffer.present();
    }
}

impl ApplicationHandler for AppState {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("nano-dnf · 鬼剑士的地下城 (Rust)")
            .with_inner_size(LogicalSize::new(
                f64::from(DEFAULT_WINDOW_WIDTH),
                f64::from(DEFAULT_WINDOW_HEIGHT),
            ));
        if let Ok(win) = event_loop.create_window(attrs) {
            let win_rc = Rc::new(win);
            if let Ok(ctx) = Context::new(win_rc.clone()) {
                if let Ok(surf) = Surface::new(&ctx, win_rc.clone()) {
                    self.surface = Some(surf);
                }
            }
            self.window = Some(win_rc);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.persist_save();
                event_loop.exit();
            }
            WindowEvent::Focused(focused) => {
                self.window_focused = focused;
                if !focused {
                    self.session.on_focus_lost();
                }
                self.sync_os_cursor();
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some((rx, ry)) = self.map_window_cursor(position.x, position.y) {
                    self.cursor_in_view = true;
                    self.cursor_pos = (rx, ry);
                    let (ax, ay) = render_to_view_coords(rx, ry);
                    self.session.on_mouse_move(ax, ay);
                } else {
                    self.cursor_in_view = false;
                    self.session.on_right_release();
                }
                self.sync_os_cursor();
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_in_view = false;
                self.session.on_right_release();
                self.sync_os_cursor();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Left,
                ..
            } => {
                let (ax, ay) = render_to_view_coords(self.cursor_pos.0, self.cursor_pos.1);
                let effects = self.session.on_mouse_down(ax, ay);
                self.apply_effects(effects);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: winit::event::MouseButton::Left,
                ..
            } => {
                let (ax, ay) = render_to_view_coords(self.cursor_pos.0, self.cursor_pos.1);
                let effects = self.session.on_mouse_up(ax, ay);
                self.apply_effects(effects);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Right,
                ..
            } => {
                if self.session.mode == ScreenMode::Training && !self.cursor_in_view {
                    return;
                }
                let (ax, ay) = render_to_view_coords(self.cursor_pos.0, self.cursor_pos.1);
                let effects = self.session.on_right_click(ax, ay);
                self.apply_effects(effects);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: winit::event::MouseButton::Right,
                ..
            } => self.session.on_right_release(),
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(delta) => {
                        let scale = self
                            .window
                            .as_ref()
                            .map_or(1.0, |window| window.scale_factor());
                        (delta.y / (40.0 * scale)) as f32
                    }
                };
                self.session.on_mouse_wheel(steps);
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => {
                // Ignore OS key-repeat Pressed events so holding a direction key never triggers a fake double-tap
                if state == ElementState::Pressed && repeat {
                    return;
                }
                if let Some(key) = map_winit_key(code) {
                    let effects = self.session.on_key(key, state == ElementState::Pressed);
                    self.apply_effects(effects);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let elapsed = (now - self.last_tick).as_secs_f64().min(0.1);
                self.last_tick = now;
                self.accumulator += elapsed;
                while self.accumulator >= DT {
                    self.prev_render_x = self.session.state.player.x;
                    self.prev_render_z = self.session.state.player.z;
                    self.prev_camera_x = self.session.state.camera_x;
                    self.prev_town_x = self.session.town.x;
                    self.prev_town_z = self.session.town.z;
                    self.prev_town_camera_x = self.session.town.camera_x;
                    let effects = self.session.tick(DT);
                    self.apply_effects(effects);
                    self.accumulator -= DT;
                }
                self.draw_and_present();
                if let Some(ref win) = self.window {
                    win.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_micros(16_667),
        ));
        if let Some(ref win) = self.window {
            win.request_redraw();
        }
    }
}

fn main() {
    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(err) => {
            eprintln!("Failed to initialize event loop: {err}");
            return;
        }
    };
    let mut app = AppState::new();
    let _ = event_loop.run_app(&mut app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forest_is_the_only_training_entry_on_the_title_screen() {
        assert_eq!(map_winit_key(KeyCode::F5), None);
        assert_eq!(map_winit_key(KeyCode::F6), Some(SessionKey::F6));
        assert_eq!(map_winit_key(KeyCode::F7), Some(SessionKey::F7));
        assert!(render_rs::training::hit_test_training_entry(740.0, 480.0));
        assert!(!render_rs::training::hit_test_training_entry(740.0, 520.0));
    }

    #[test]
    fn forest_upscaling_blends_neighboring_pixels_and_keeps_image_edges() {
        let mut source = Pixmap::new(2, 1).unwrap();
        source
            .data_mut()
            .copy_from_slice(&[255, 10, 0, 255, 0, 30, 255, 255]);
        let mut target = [0; 3];
        blit_linear(&source, target.chunks_exact_mut(3), 3, 1);
        assert_eq!(target, [0xff0a00, 0x801480, 0x001eff]);
    }

    #[test]
    fn test_present_rect_preserves_4_3_aspect_ratio() {
        // Default 1200x900 window fills edge-to-edge at 1.5x
        assert_eq!(
            compute_present_rect(1200, 900, RENDER_WIDTH as usize, RENDER_HEIGHT as usize),
            (0, 0, 1200, 900)
        );
        // 1920x1080 widescreen fullscreen pillarboxes to centered 1440x1080
        assert_eq!(
            compute_present_rect(1920, 1080, RENDER_WIDTH as usize, RENDER_HEIGHT as usize),
            (240, 0, 1440, 1080)
        );
        // 800x1000 tall window letterboxes to centered 800x600
        assert_eq!(
            compute_present_rect(800, 1000, RENDER_WIDTH as usize, RENDER_HEIGHT as usize),
            (0, 200, 800, 600)
        );
    }

    #[test]
    fn test_mouse_mapping_to_800x600_and_view_coords() {
        // Default 1200x900 window: center (600, 450) -> (400, 300) in 800x600 -> (480, 270) in view
        let (rx, ry) = map_window_to_render(1200.0, 900.0, 600.0, 450.0).expect("inside");
        assert!((rx - 400.0).abs() < 1e-3);
        assert!((ry - 300.0).abs() < 1e-3);
        let (lx, ly) = render_to_view_coords(rx, ry);
        assert!((lx - 480.0).abs() < 1e-3);
        assert!((ly - 270.0).abs() < 1e-3);

        // 1920x1080 widescreen: pillarbox click returns None; content top-left (240, 0) -> (0, 0)
        assert!(map_window_to_render(1920.0, 1080.0, 100.0, 540.0).is_none());
        let (rx0, ry0) = map_window_to_render(1920.0, 1080.0, 240.0, 0.0).expect("top-left");
        assert!(rx0.abs() < 1e-3);
        assert!(ry0.abs() < 1e-3);
        let (lx0, ly0) = render_to_view_coords(rx0, ry0);
        assert!((lx0 - VIEW_LEFT as f32).abs() < 1e-3);
        assert!(ly0.abs() < 1e-3);
    }
}
