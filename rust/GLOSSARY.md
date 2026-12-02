# Domain Glossary (nano-dnf -> Rust)

| Original Term (JS / GLOSSARY.md) | Meaning | Rust Name (Module / Type / Fn) |
| --- | --- | --- |
| `ARENA` / 地面带 | Playable 960x540 viewport & ground band (`minY`, `maxY`, `width`, `height`) | `core::ARENA`, `Arena` |
| `VIEW` / 世界窗口 | Centered 4:3 world window (`left: 120, width: 720`) inside 960x540 canvas | `core::VIEW`, `ViewWindow` |
| `DEPTH` / 深度 | Z-axis / ground depth foreshortening (`scale`, `depthLift`) | `core::DEPTH` |
| `CAMERA` / 镜头 | Camera zoom & deadzone (`zoom`, `deadzoneShare`, `figure`) | `core::CAMERA` |
| `STAGES` / 关卡 | Playable Gran Floris dungeon stages (`mirkwood` 幽暗密林 Lv.1~4, `mirkwooddeep` 幽暗密林深处 Lv.6~9, `sunderland` 雷鸣废墟 Lv.6~9, `sunderlandpoison` 猛毒雷鸣废墟 Lv.8~11). Unlock chain follows playable order (`sunderland` -> `sunderlandpoison`, skipping unimplemented `mirkwoodfrost`) | `core::STAGES`, `StageDef`, `progress_rs::PLAYABLE_STAGES` |
| `dungeon` / 副本图 | Seeded room grid per stage (e.g. `sunderland` 5×3 11 rooms; `sunderlandpoison` 4×3 10-room spiral with entry `(0,0)`, boss `(2,0)`, main 7 rooms `(0,0)->(1,0)->(1,1)->(2,1)->(3,1)->(3,0)->(2,0)` + row-2 off-route rooms `(1,2),(2,2),(3,2)`) | `core::Dungeon`, `DungeonDef` |
| `cell` / 格 | Grid cell index in a seeded dungeon map | `State::cell` (`usize`) |
| `bossRoom` / Boss 房 | Room index vs `dungeon.boss` cell index | `Dungeon::boss` |
| `poison swamp` / 毒潭 | Non-blocking purple ground hazard in `sunderlandpoison` that slows grounded players and inflicts `poison`; local dungeon monsters are immune | `poisonSwampLarge` / `poisonSwampMedium` / `poisonSwampSmall`, `dungeon::player_in_poison_swamp` |
| `poison` / 中毒 | Player status ailment with purple-green tint and rising bubbles that deals periodic lethal damage for ~6s and refreshes on re-application | `Player::poison_timer`, `combat::apply_poison` |
| `loadout` / 技能配置 | Classic 2-row 12-slot quickbar (lower `A,S,D,F,G,H` + upper `Q,W,E,R,T,Y`) + skill rank & cooldowns | `loadout` crate |
| `records` / 战绩 | Per-stage & per-seed best clear time & run count | `records` crate |
| `progress` / 进度与背包 | Persistent XP, level, gold, inventory, equipped weapon | `progress` crate |
| `summary` / 结算汇总 | Run summary table, pace comparison, share URL | `summary` crate |
| `reward` / 通关翻牌 | Post-clear 4-card reward sequence (`战绩 -> 宝箱 -> 四张牌 -> 领奖`) | `reward` crate |
| `attract` / 标题演示 | Deterministic title screen attract-mode demo | `attract` crate |
| `hints` / 提示条 | Contextual gameplay hints | `hints` crate |
| `music` / 音乐调度 | Procedural note scheduler + `TRACKS` / `trackFor` selector | `music` crate |
| `render` / 渲染器 | Pure state-to-frame 2D renderer (sprites, HUD, town, dungeon, effects) | `render` crate |
| `main` / 主壳 | Desktop window, input mapping, fixed-step 60Hz loop, audio, save I/O | `app` (`rust/app`) |
| `curse` / 诅咒 | Dark Lugaru player debuff displaying the overhead purple-black curse sigil for 5s and reducing player outgoing attack damage by 15% (refreshes on re-application, clears on expiry/death/retry/return to town) | `Player::curse_timer`, `combat::try_curse_player` |
| `character info` / 个人信息 | 4-tab character profile window (`角色 / 装扮/宠物 / 好感度 / 竞技大赛`) toggled by `M` (global mute moved to `F3`) or the bottom HUD button; coexists side-by-side with `装备栏(I)`, displays 10 interactive equip slots (hover tooltip + right-click unequip), live character preview, 16 live-calculated stats, and 4 read-only bottom profile rows | `progress_rs::compute_character_stats`, `render_rs::draw_character_info_panel_full`, `GameSession::character_info_open` |
| `waveWheelSlasher` / 裂波斩 | Slayer grab skill bound to default quickbar `Q` (`DEFAULT_SLOTS[6]`, client `vaneslash`): forward slash grabs 1 grabbable enemy, grants full player invincibility (`无敌`) during the hold-spin-launch sequence, deals multi-hit rotating wave wheel AoE damage and launches nearby enemies; falls back to forward slash only against grab-immune targets or on whiff | `TABLES.skills["waveWheelSlasher"]`, `player::step_wave_wheel_slasher`, `Player::wave_wheel_phase` |
| `crossSlash` / 十字斩 | Slayer blood skill bound to default quickbar `R` (`DEFAULT_SLOTS[9]`, client `gorecross`): 2-slash opener (horizontal + vertical slash carving a crisp bright red blood cross, ~0.48s duration) with smooth ~0.54 body-width (~45.5px) forward advance carrying the hitbox along (anchored to `cast_origin_x`, constrained by solid props and room bounds), plus optional 2nd press during the cross window to smoothly press forward (~22px) and launch the `血十字波` projectile; inflicts `EnemyBleed` | `TABLES.skills["crossSlash"]`, `player::step_cross_slash`, `Player::cross_slash_stage` |
| `silverFall` / 银光落刃 | Air-only Slayer downward sword plunge in `SKILL_ORDER` & default quickbar `E` (`DEFAULT_SLOTS[8]`, also castable mid-air via `upSlash`/`Z`, client `jumpattackhold` + `shockwavearea`): strictly vertical plunge (`vx = 0`) that triggers a height-scaled circular silver shockwave centered on landing, knocking down & bouncing surrounding enemies | `TABLES.skills["silverFall"]`, `player::step_silver_fall`, `Player::silver_fall_cast_height` |
| `sell mode & buyback` / 出售模式与回购 | Shop 4-button interaction loop (`出售` / `购买` / `修理` / `全部修理`) shared by post-clear `修理商德利拉` (clickable NPC or `U`) and town shops: `ShopMode::Sell` supports click-to-sell (1 unit or `Shift+Click` full stack, right-click/`Esc` to exit, drag-sell preserved, unsellable guards enforced), sold items enter a session `BuybackEntry` list repurchasable at exact sell gold until shop close or room/dungeon exit, and `ShopMode::RepairSingle` / `RepairAll` repair single or all equipped gear | `progress_rs::BuybackEntry`, `progress_rs::try_sell_item_qty`, `progress_rs::try_buyback`, `render_rs::ShopMode`, `render_rs::ShopKind`, `render_rs::hit_test_post_clear_delilah`, `GameSession::shop_buyback` |
