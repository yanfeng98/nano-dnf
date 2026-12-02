# Spec 0006：背包零透底拖拽买卖、纯单机城镇交互、西海岸向北莎兰路径、60/70 阿拉德羊皮纸全图、落雷凯诺校准与全关卡翻牌

- **状态**：`done`（集成分支 `feat/spec-0006-polish`）
- **参考录像**：`00003-过去的城镇1.mp4`、`00004-过去的城镇2.mp4`、`00005-雷鸣废墟.mp4`
- **关联术语与决策**：`GLOSSARY.md`、`ADR-0068`、`ADR-0074`

---

## Problem Statement

玩家在实玩验收当前版本时遇到六个直接破坏游玩体验与 60/70 还原度的痛点：

1. **背包面板仍存在透明漏底且缺少拖拽出售**：背包底栏左下角与右下「复活币」区域透出背后的城镇画面，残留韩文 `무게` 标签；玩家无法在打开商店时直接将背包物品拖入商店出售。
2. **城镇实景分区与城镇地图不够准确**：城镇地图（按 `N` 打开）仍是深蓝底抽象方块连线图，而非玩家期望的 60/70 阿拉德大陆羊皮纸全图；从赫顿玛尔向东进入西海岸后，缺少向北前往魔导师公会 / 海岸三番街寻找莎兰的实际步行路径，且各区拼接、传送门与 NPC 站位仍需对照 `00003`/`00004` 录像复核。
3. **城镇任意空地按 `Space` / `Esc` 误跳副本选关**：在城镇非 NPC 区域按 `Space` / `Enter`（或无弹窗时按 `Esc`）会直接跳转至地区选关界面，极易误触。
4. **单机游戏残留联机/社交入口**：城镇右上角仍展示「决斗场」「推荐好友」「队伍信息」「社区」与联机频道条，与本作纯单机定位冲突。
5. **雷鸣废墟领主与领主房未完全对齐参考图**：雷鸣废墟领主「落雷凯诺」目标框头像仍复用 `elite` 头像，领主房同场伴随牛头护卫与小怪配置需对照参考图与 `00005-雷鸣废墟.mp4` 最终校准。
6. **雷鸣废墟等关卡通关后没有翻牌**：翻牌奖励目前仅对幽暗密林与幽暗密林深处生效，雷鸣废墟及其他关卡直接返回空奖励；且在通关战绩页按 `Space` / `Enter` 会直接跳过宝箱与四张翻牌进入通关后活动。

---

## Solution

以 `GLOSSARY.md` 领域口径和本地客户端 `.NPK` 原件为唯一事实源，交付六个独立可验收的改进闭环：

1. **纯单机城镇 HUD 与防误触按键**：移除城镇右上角所有多人/社交菜单及联机频道条，仅保留单机入口（城镇地图）；城镇中 `Space`/`Enter` 仅在靠近 NPC 或格兰之森西桥副本入口时生效，`Esc` 仅关闭已打开的面板，空地按下留在城镇不跳选关。
2. **零透底背包与商店并排拖拽买卖**：为背包整框补齐不透明深色底板并清除残留韩文 `무게`；打开 NPC 商店（含德利拉与城镇商店）时商店与背包左右并排展示，支持背包 ↔ 装备槽拖拽穿脱、背包拖入商店直接出售（复活币/任务品禁卖并提示、已穿戴须先卸回背包、堆叠物单次拖入卖 1 个、非商店态拖出窗口不丢弃）。
3. **全关卡翻牌奖池与不跳过按键流程**：为雷鸣废墟及所有已开放关卡补齐翻牌奖励（幽暗密林与深处保留录像参考奖励，其余关卡按种子与关卡等级抽取 1 件物品 + 金币）；战绩页按 `Space`/`Enter` 改为快进到宝箱/翻牌而非跳过，翻牌页支持鼠标点击或按 `1–4` 选牌（按 `Space`/`Enter` 不误跳过）。
4. **雷鸣废墟领主落雷凯诺专属头像与领主房校准**：从客户端 `.NPK` 烘焙落雷凯诺专属怪物头像，校准领主房为落雷凯诺（白肤青弯刀 + 粉色领主头顶名 + 落雷技能）与同场牛头护卫及雷鸣废墟小怪。
5. **城镇实景分区重审与西海岸向北找莎兰路径**：对照 `00003-过去的城镇1.mp4`、`00004-过去的城镇2.mp4` 与 `Script_70.pvf` / `.NPK` 原件校准赛丽亚的房间、赫顿玛尔小巷、赫顿玛尔市区、格兰之森西桥与西海岸实景，并补齐「西海岸主街向北 → 魔导师公会 / 海岸三番街分支（莎兰所在区）」的可步行切区路径；未开放大区边界提示暂未开放。
6. **60/70 阿拉德大陆羊皮纸城镇全图**：从客户端 `sprite_map_minimap.NPK` 与 `sprite_interface2_minimap_town(简体补丁).NPK` 烘焙完整 60/70 阿拉德羊皮纸全图，按 `N` 或点击地图按钮打开后实时标出玩家蓝点与已开放区 NPC 图标。

---

## User Stories

### 一、纯单机城镇 UI 与防误触按键
1. As a single-player gamer, I want the town top-right HUD to remove 决斗场, 推荐好友, 队伍信息, 社区, and the online channel banner, so that the interface reflects a clean offline single-player experience.
2. As a player in town, I want only functional single-player town controls (such as 城镇地图(N)) visible in the top-right corner, so that every button on screen does something real.
3. As a player walking in town, I want pressing Space or Enter on empty ground away from NPCs and dungeon gates to do nothing, so that I never accidentally jump into the region select screen.
4. As a player standing near a town NPC or the Gran Floris West Bridge gate, I want pressing Space or Enter to interact with that NPC or open the region select screen, so that intentional interaction still works smoothly.
5. As a player in town with no open panels, I want pressing Esc to stay in town instead of jumping to the region select screen, while pressing Esc with an open panel closes that panel.

### 二、零透底背包与商店并排拖拽穿脱/出售
6. As a player opening my inventory, I want the entire inventory window (including the bottom-left cutout and bottom-right resurrect coin bar) to have a solid opaque background with no transparent holes leaking the town behind it and no leftover Korean `무게` text.
7. As a player managing equipment, I want to drag equipment items from the inventory grid onto the equipment slot area to equip them, and drag equipped items back to the inventory grid to unequip them.
8. As a player visiting a town shop or Delilah, I want the shop window and my inventory window to appear side-by-side so that I can inspect and drag items directly from my bag into the shop to sell them.
9. As a player dragging a single piece of equipment from my bag into an open shop, I want it to sell immediately for gold and update my inventory and gold balance.
10. As a player dragging a stacked consumable or material from my bag into an open shop, I want each drag-drop to sell 1 unit by default so that I do not accidentally sell an entire stack of potions.
11. As a player accidentally dragging a Resurrect Coin or quest item into the shop, I want the shop to reject the sale and show a brief unsellable notice so that I never lose protected items.
12. As a player trying to drag an already-equipped item directly into the shop, I want it to be rejected until I unequip it back into my bag, preventing accidental loss of worn gear.
13. As a player dragging a bag item outside the inventory window while no shop is open, I want the item to remain safely in my bag without being dropped or destroyed.

### 三、全关卡翻牌奖励与不跳过按键流程
14. As a player clearing 雷鸣废墟 (or any other unlocked stage), I want the post-clear sequence to always run `战绩 → 宝箱 → 四张牌翻牌 → 领奖` instead of skipping card flip due to a missing stage reward entry.
15. As a player clearing 幽暗密林 or 幽暗密林深处, I want the card flip reward to preserve the verified reference recording prizes (古老的法杖 + 3526 金币 / 古老的库尼族图腾 + 6094 金币).
16. As a player clearing 雷鸣废墟 or later stages, I want the card flip reward to grant a seeded stage-appropriate equipment/item plus gold scaled to the stage level and immediately add both to my persistent profile.
17. As a player on the post-clear `战绩` screen, I want pressing Space or Enter to fast-forward straight to the chest/card-flip phase instead of skipping past card flip into post-clear play.
18. As a player on the `四张牌` card-flip screen, I want to pick a card by clicking it or pressing keys `1–4` (or let the 3-second countdown auto-pick card 1), while pressing Space or Enter never skips the card flip.

### 四、雷鸣废墟领主落雷凯诺与领主房校准
19. As a player fighting the boss of 雷鸣废墟, I want the boss to be `领主 - 落雷凯诺` with its native white-skinned cyan-blade sprite, pink overhead boss name, two-layer orange-to-red health bar, and telegraphed lightning strike attack.
20. As a player targeting 落雷凯诺, I want the top-left target HUD to show 落雷凯诺's dedicated client-native monster portrait rather than reusing the generic `elite` portrait.
21. As a player entering the 雷鸣废墟 boss room, I want 落雷凯诺 to be accompanied by Tau Vanguard guard(s) and Sunderland goblins matching the reference screenshot and `00005-雷鸣废墟.mp4`.

### 五、城镇实景重审与西海岸向北找莎兰路径
22. As a player exploring town, I want 赛丽亚的房间, 赫顿玛尔小巷, 赫顿玛尔市区, 格兰之森西桥, and 西海岸 to match the layout, walkable bounds, doorway directions, and NPC placements verified from `00003-过去的城镇1.mp4`, `00004-过去的城镇2.mp4`, and client assets.
23. As a player walking east from 赫顿玛尔 into 西海岸, I want to walk north from the West Coast main street into the north Mage Guild / 海岸三番街 branch to reach 莎兰, and walk south back to West Coast main street.
24. As a player approaching exits toward unopened outer regions (such as 天空之城, 亡者峡谷, 天帷巨兽, 万年雪山, 诺斯玛尔), I want a clear blocked/unopened notice instead of walking off-map or silently doing nothing.

### 六、60/70 阿拉德大陆羊皮纸城镇全图
25. As a player pressing `N` or clicking the top-right 城镇地图 button in town, I want to see the authentic 60/70 Arad continent full parchment town map baked from native client `.NPK` assets instead of an abstract dark box diagram.
26. As a player viewing the 城镇地图, I want my blue player location marker to accurately reflect my current town zone (including 赛丽亚的房间, 赫顿玛尔小巷/市区, 格兰之森西桥, 西海岸, and the north 莎兰 branch) alongside NPC icons for open zones.
27. As a player viewing the 城镇地图, I want unopened Arad regions to remain authentically illustrated on the parchment map while clearly staying non-enterable in the walkable town.

---

## Implementation Decisions

- **纯单机城镇 UI 与输入交互（core / render / app）**：
  - 城镇交互判定函数返回可选动作（`Option<TownNpcAction>`），无近身 NPC 且未在西桥副本入口时返回 `None`，彻底消除空地按 `Space`/`Enter` 跳转选关；城镇 `Esc` 仅关闭已打开弹窗/地图，无弹窗时保持在城镇。
  - 城镇右上角 HUD 删除联机频道条与多人社交菜单条目，仅保留单机城镇地图按钮及其命中区域。
- **零透底背包与商店并排拖拽出售（progress / render / app）**：
  - 背包绘制在原件边框底层补齐完整不透明实底并完整遮蔽底栏透明挖空区与韩文 `무게` 文本。
  - 商店面板（城镇商店与德利拉商店）打开时与背包面板采用固定不重叠的左右并排布局；扩展鼠标释放处理，支持「背包物品 → 商店命中区」触发单件出售事务。
  - 进度模块的出售接口强制校验不可卖类型（复活币、任务物品）并返回明确拒卖原因；堆叠物品单次仅扣减数量 1 并返还单价金币；已穿戴装备槽禁止直接拖入商店出售。
- **全关卡翻牌奖池与战绩快进（reward / app）**：
  - 翻牌创建函数对幽暗密林与幽暗密林深处维持录像参考奖励，对其余全部已开放关卡（含雷鸣废墟）基于本局种子与关卡等级从关卡装备/物品池确定性抽取 1 件物品与金币，不再返回 `None`。
  - 胜利结算阶段按 `Space`/`Enter` 在 `Stats` 阶段将阶段直接推进到 `Chest`（或 `Cards`），在 `Chest`/`Cards`/`Reveal`/`Fade` 阶段不提前调用通关后恢复；`Cards` 阶段新增数字键 `1–4` 选牌映射。
- **雷鸣废墟领主落雷凯诺头像与领主房配置（assets importers / core / render）**：
  - 从客户端 `.NPK` 提取落雷凯诺专属头像并烘焙入头像图集，目标框渲染改为读取落雷凯诺专属头像键。
  - 对照 `00005-雷鸣废墟.mp4` 与参考图校准雷鸣废墟领主房的同场怪物配置，确保落雷凯诺与伴随牛头护卫及小怪同场出现且死亡/掉落正常。
- **城镇实景分区与西海岸向北莎兰分支（core / render / app / assets importers）**：
  - 依据 `00003-过去的城镇1.mp4`、`00004-过去的城镇2.mp4` 与客户端 `.NPK` 复核赫顿玛尔与西海岸各区宽度、可走深度、传送门中心坐标与 NPC 站位；在城镇分区枚举中新增西海岸北侧魔导师公会 / 海岸三番街分支（安置莎兰），打通「赫顿玛尔 ↔ 西海岸主街 ↔ 西海岸北分支（莎兰）」双向步行切区。
  - 未开放大区传送口在靠近时展示统一暂未开放提示，不切入无效区域。
- **60/70 阿拉德大陆羊皮纸城镇全图（assets importers / render）**：
  - 新增客户端 `.NPK` 烘焙脚本，从 `sprite_map_minimap.NPK` 与 `sprite_interface2_minimap_town(简体补丁).NPK` 导出 60/70 阿拉德羊皮纸底图与原版顶栏素材。
  - 重写城镇地图覆盖层渲染，直接绘制客户端羊皮纸全图与顶栏，并将每个已开放城镇分区的逻辑坐标线性映射到全图对应道路节点上绘制玩家蓝点与开放区 NPC 图标。

---

## Testing Decisions

### 什么是好测试
- 只测外部可观测行为（状态机输入输出、金币/背包/解锁变更、离屏像素断言），不耦合私有函数或内部绘制次序。
- 全程使用固定种子与确定性时间步，不依赖真实窗口、音频硬件或系统时间。

### 两大高层测试接缝（完全复用既有接缝）
1. **端到端无头会话接缝（`GameSession`：`on_key` / `on_mouse_down` / `on_mouse_up` / `tick`）**：
   - 覆盖城镇空地 `Space`/`Enter`/`Esc` 无跳转、近身 NPC/西桥入口正常交互；
   - 覆盖并排商店拖拽出售（装备直卖、堆叠单卖 1 个、复活币/任务品拒卖、已穿戴禁直卖、非商店拖出不丢弃）；
   - 覆盖雷鸣废墟领主房阵容、全关卡翻牌生成、`Stats` 按 `Space` 快进不跳过、`Cards` 按 `1–4` 或点击领奖；
   - 覆盖赫顿玛尔 ↔ 西海岸 ↔ 西海岸北分支（莎兰）双向步行切区与未开放大区阻挡提示。
2. **无头离屏渲染接缝（`render_frame` 离屏像素缓冲 + 命中测试）**：
   - 覆盖背包零透底检查（改变背景城镇位置重绘，断言背包内部与左下/右下框像素逐像素一致）；
   - 覆盖纯单机城镇右上角无联机/社交菜单与频道条；
   - 覆盖 60/70 阿拉德羊皮纸全图渲染与各区蓝点映射；
   - 覆盖雷鸣废墟领主落雷凯诺专属头像、粉色头顶名与伴随牛头护卫渲染。

### 仓库先例
- 沿用现有 `app` 会话测试、`render-rs` 城镇与结果页离屏像素测试，以及全量工作区校验 `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace -- --test-threads=2`。

---

## Out of Scope

- 天空之城、天帷巨兽、万年雪山、诺斯玛尔、暗黑城、艾尔文防线等未开放大区的实景步行与新副本内容（仅在羊皮纸城镇全图上呈现原版地貌）。
- 城镇地图上的 NPC 名称搜索输入框、筛选下拉框交互逻辑与自动寻路。
- 装备强化/增幅、拍卖行、邮件、多人联机同步与宠物/时装系统。

---

## Further Notes

- 严格遵守「`.NPK` 客户端原件优先」硬规则：城镇羊皮纸全图、西海岸/北分支布景、落雷凯诺头像均优先从 `/mnt/c/dnf/地下城与勇士/ImagePacks2_70` 与 `ImagePacks2` 提取烘焙。
- 关联工单见 `.scratch/0006-town-inventory-sunderland-reward-polish/issues/`（`01`–`06`）。
