# Spec 0007：鬼剑士统一本体与全武器 `.NPK` 外观、城镇地图自由移动、底部 HUD 全单机入口（含邮件与系统菜单）及回城冷却清零

- **状态**：`in_progress`（集成分支 `feat/spec-0007-weapons-hud-map-cooldown`）
- **关联术语与决策**：`CONTEXT.md`、`ADR-0074`、`ADR-0076`

---

## Problem Statement

玩家在实玩验收当前版本时反馈了六个直接影响还原度与交互完整性的问题：

1. **鬼剑士初始空手**：新号初始未装备武器时，角色在城镇与副本中呈现完全空手，且使用旧版蓝衣头带狂战士本体，而非 DNF 60/70 鬼剑士空槽时仍默认持握一把基础武器的表现。
2. **打开城镇地图无法移动**：按 `N` 或点击右上角打开 60/70 阿拉德羊皮纸城镇地图后，方向键移动被彻底锁死，无法边看地图边跑图切区。
3. **底部 HUD 功能按钮点不开界面**：底部 HUD 中央圆盘（背包、技能、个人信息、系统菜单）及右侧（任务按钮/任务追踪图标、邮件信封）均未接入点击事件，且缺少单机「邮件」与「系统菜单」面板。
4. **太刀穿戴外观错误**：装备太刀（`生锈的铁剑`，背包图标为细长银刃紫柄太刀）后，角色手里显示的却是棕色粗刃短剑（类似木棒/钝器）。
5. **返回城镇后技能仍处冷却状态**：从副本返回城镇（F4、结算返回城镇、地区界面返回城镇）后，底部快捷槽上的技能与消耗品冷却倒计时停留在原值不再递减。
6. **巨剑穿戴外观与本体错乱**：装备巨剑（`精炼的铁剑`，背包图标为宽厚棕铜巨剑）后，角色本体突然从 60/70 白刺头参考鬼剑士跳变为旧版蓝衣头带狂战士，且手里武器造型偏细暗灰、与宽刃巨剑不符。

---

## Solution

以 `CONTEXT.md` 领域术语与本地客户端 `.NPK` 原件为唯一事实源，交付六个独立可验收的垂直改进：

1. **鬼剑士统一参考本体与全武器 `.NPK` 换装重烘**：无武器、太刀、短剑、巨剑（含血之狂暴红染态）全部统一到 60/70 参考鬼剑士本体；无武器时保持装备槽为空、属性加成为 0，但手持客户端 `.NPK` 基础短剑（`sswd0000`）；太刀、短剑、巨剑各自匹配对应 `.NPK` 品类与背包图标造型重新烘焙。
2. **城镇地图开启时自由移动与跨区**：解除打开城镇地图对城镇步行的锁死，玩家可边开图边移动与跨城镇分区切换，蓝点实时更新；进入格兰之森西桥最西端触发地区选关时自动关闭城镇地图；统一由 `N` / `Esc` / 右上角地图按钮关闭，不再点空白处误关。
3. **底部 HUD 全部单机按钮可点击**：统一底部 HUD 图标命中测试与点击分发，接通背包、技能、任务（含旁边任务追踪图标）、个人信息、邮件、系统菜单 6 个单机按钮开关（绿色 `C` 商城轻提示单机未开放；打开面板自动关城镇地图）。
4. **轻量单机「邮件」与「系统菜单」面板**：新增跨局存档的邮件箱（新号自带一封欢迎补给邮件，支持查正文、领附件、删空邮件，底部信封与赛丽亚房间邮箱共用数据；副本中点信封提示回城查看）；新增系统菜单（BGM/音效开关、操作说明、返回标题画面）。
5. **返回城镇与再次挑战彻底清零冷却**：所有返回城镇路径与「再次挑战」一律清零全部技能冷却、消耗品冷却以及一觉铸剑进度等战斗残留状态。

---

## User Stories

### 一、鬼剑士统一本体与武器外观（问题 1 / 4 / 6）
1. As a Slayer player starting a new character with no weapon equipped, I want my character to still hold a default basic `.NPK` short sword in hand while my weapon slot remains empty with zero equipment bonus, so that my character matches original DNF 60/70 instead of fighting bare-handed.
2. As a Slayer player equipping different weapons (none, katana, short sword, greatsword), I want my character's hair, face, and outfit to always remain the unified 60/70 reference Slayer avatar, so that swapping weapons never morphs my character into a different body.
3. As a Slayer player equipping a katana (`生锈的铁剑`), I want my character to visibly wield a slender curved silver `.NPK` katana matching its inventory icon instead of a thick brown club-like short sword.
4. As a Slayer player equipping a greatsword (`精炼的铁剑`), I want my character to visibly wield a broad `.NPK` greatsword matching its heavy greatsword icon on the unified reference Slayer body.
5. As a Slayer player equipping a short sword (`锈蚀短剑`), I want my character to visibly wield a matching `.NPK` short sword on the unified reference Slayer body.
6. As a Berserker player activating Blood Rage (`血之狂暴`) with any equipped weapon or default weapon, I want the red-tinted rage visuals to match my current weapon and unified avatar cleanly.

### 二、城镇地图自由移动与跨区（问题 2）
7. As a player in town with the Arad parchment 城镇地图 open, I want to walk normally with arrow keys while watching my blue location marker move in real time.
8. As a player walking across a town zone exit (Seria's Room, Hendon Myre Alley, Plaza, West Coast, West Bridge) while the 城镇地图 is open, I want to transition seamlessly into the next town zone while keeping the map open and updating my blue marker to the new zone.
9. As a player walking to the far-west Gran Floris dungeon gate while the 城镇地图 is open, I want the 城镇地图 to close automatically when the Region Select screen opens.
10. As a player viewing the 城镇地图, I want clicking blank areas of the map not to accidentally close it, while pressing `N`, `Esc`, or clicking the top-right map button reliably closes it.

### 三、底部 HUD 快捷入口、邮件与系统菜单（问题 3）
11. As a player in town or dungeon, I want clicking the bottom HUD chest icon to toggle the Inventory/Equipment panel (same as `I`).
12. As a player in town or dungeon, I want clicking the bottom HUD starburst icon to toggle the Skill Loadout panel (same as `K`).
13. As a player in town or dungeon, I want clicking the bottom HUD `任务` button or the adjacent quest-tracker icon to toggle the Quest panel (same as `L`).
14. As a player in town or dungeon, I want clicking the bottom HUD person icon to toggle the Character/Equipment info view.
15. As a player clicking the bottom HUD green `C` cash-shop button in this single-player game, I want a brief non-intrusive notice stating the cash shop is unavailable offline instead of an empty dead click.
16. As a player with the 城镇地图 open who clicks any bottom HUD panel button, I want the 城镇地图 to close automatically and the clicked panel to open cleanly.
17. As a player in town, I want clicking the bottom HUD envelope icon or interacting with the mailbox in Seria's Room to open the same persistent single-player Mail panel.
18. As a new player opening the Mail panel for the first time, I want to find a welcome supply mail whose attachment (gold/consumables) I can claim into my inventory, and I want to be able to delete read empty mails.
19. As a player inside a dungeon who clicks the bottom HUD envelope icon, I want a brief notice telling me to check mail back in town so combat flow is not disrupted.
20. As a player in town or dungeon, I want clicking the bottom HUD gear icon to open a lightweight 60/70-style System Menu where I can toggle BGM/SFX audio, view keybind controls, or return to the title screen.

### 四、回城与再次挑战清零冷却（问题 5）
21. As a player returning to town via F4, post-clear Continue menu, or Region Select escape/return, I want all skill cooldowns, consumable cooldowns (slots 1–6), and combat-only gauges (such as Hellbenter forging charge) to reset immediately to zero.
22. As a player clicking "再次挑战" after clearing a dungeon, I want all skill and consumable cooldowns to start completely fresh at zero.
23. As a player standing in town after a dungeon run, I want the bottom HUD skill and consumable quickbar slots to show no frozen cooldown overlays or countdown numbers.

---

## Implementation Decisions

- **统一角色本体与武器 `.NPK` 烘焙（assets importers / render）**：
  - 扩展参考鬼剑士烘焙流水线，基于 60/70 参考鬼剑士本体统一生成无武器默认持剑（`sswd0000`）、太刀（银刃太刀）、短剑（匹配短剑）、巨剑（宽刃巨剑）四套精灵图；
  - 精灵库根据当前 `weapon_kind` 精确选择对应烘焙表（无武器映射到默认短剑表，太刀不再回落到含 `sswd0006` 的旧表），并确保城镇、副本、血之狂暴态与标题画面统一使用 60/70 参考鬼剑士本体。
- **城镇地图不锁步行与跨区（app / render）**：
  - 从城镇移动拦截条件中移除城镇地图开启状态，仅在背包/商店/任务/技能/邮件/系统菜单等模态弹窗打开时暂停行走；
  - 移除城镇鼠标左键点击空白处自动关闭城镇地图的逻辑，保留右上角按钮、`N` 与 `Esc` 关闭；打开其他 HUD 面板或进入地区选关时自动关闭城镇地图。
- **底部 HUD 统一命中与分发（render / app）**：
  - 在经典底部 HUD 渲染模块新增统一按钮枚举与命中测试函数，覆盖背包、技能、任务（含右侧任务追踪图标）、个人信息、邮件、系统菜单、商城 7 个区域；
  - 会话层在城镇与副本鼠标按下事件中优先检测底部 HUD 按钮，按单机规则切换对应面板或输出轻提示。
- **单机邮件与系统菜单面板（progress / render / app）**：
  - 进度档案扩展可序列化的邮件列表（含旧存档兼容迁移与新号默认欢迎补给邮件），提供查看、领取附件（防重复领取、入包/加金币）与删除已读空邮件事务；
  - 赛丽亚房间邮箱交互与底部 HUD 信封按钮复用同一邮件面板与进度数据；
  - 新增轻量系统菜单面板，接入全局音频 BGM/SFX 开关状态、键位说明与返回标题流转。
- **回城与再次挑战冷却清理（app / core）**：
  - 在回城恢复入口与重开副本入口统一清空技能冷却表、消耗品冷却数组以及一觉铸剑计数与临时 Buff 图标计时器。

---

## Testing Decisions

### 什么是好测试
- 仅验证外部可观测行为（状态流转、存档变更、冷却归零、离屏像素与按钮命中），不耦合私有函数或绘制内部顺序。
- 全程固定种子与确定性步长，不依赖窗口、音频设备或系统时钟。

### 两大高层测试接缝（完全复用既有接缝）
1. **端到端无头会话接缝（`GameSession`：`on_key` / `on_mouse_down` / `on_mouse_up` / `tick`）**
2. **无头离屏渲染接缝（`render_frame` 离屏像素缓冲 + 命中测试）**

### 仓库先例
- 沿用 Spec 0005 / Spec 0006 在会话测试与离屏渲染测试中建立的无头测试套件与像素断言模式。

---

## Out of Scope

- 多人联机、商城内购、拍卖行、公会与玩家间邮寄功能。
- 新增光剑/钝器等新武器品类或调整装备数值平衡。
- 脱离本地 `.NPK` 原件的手绘武器贴图。
