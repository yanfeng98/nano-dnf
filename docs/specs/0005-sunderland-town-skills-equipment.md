# Spec 0005：雷鸣废墟、全关卡四档难度、鬼剑士新技能、真实装备耐久体系与西海岸主城扩展

- **状态**：历史实施规格。初始实现及后续修正见提交 `2c1e063`、`1fdbb79`。
- **参考录像**：`00005-雷鸣废墟.mp4`（6 分 40 秒，960×720@30fps）
- **关联术语与决策**：`GLOSSARY.md`、`ADR-0068`、`ADR-0074`、`ADR-0075`、`ADR-0076`

---

## Problem Statement

当前版本的 `nano-dnf` 仅完成格兰之森前两关（幽暗密林、幽暗密林深处）和赫顿玛尔四区主城，距离参考录像 `00005-雷鸣废墟.mp4` 展示的经典 60/70 完整游玩循环存在五大断层：

1. **雷鸣废墟关卡空缺**：关卡表中的「雷鸣废墟」尚无房间布局、夜色废墟地块、专属 BGM、新怪物族群与领主「落雷凯诺」，无法推进格兰之森后续章节。
2. **全关卡缺少难度梯度与快速验收入口**：所有关卡仅有单一固定难度，无法复现原版 DNF 的「普通级 / 冒险级 / 勇士级 / 王者级」挑战递进、冠军精英刷新与奖励缩放；同时新档验收后续关卡必须从头串行打穿前置关，测试成本过高。
3. **鬼剑士基础机动与辅助技能不足**：技能库缺少参考录像中高频使用的「后跳」「三段斩」「刀魂之卡赞」，玩家缺少取消普攻后摇的闪避手段、多段突进连斩与贴地增益阵体验。
4. **装备与经济循环仍是占位态**：现有装备加成为 0、无耐久度损耗与修理机制、背包未区分四标签、通关后房间缺少行脚商人「德利拉」，且角色武器精灵固定为单一太刀外观，装备巨剑等不同武器既无属性手感差异也无视觉换装反馈。
5. **城镇与主线任务链路不完整**：赫顿玛尔市区东端尚未联通「西海岸」，火罐缺少商店/罐子/修理交互，西海岸缺少「莎兰」与《修补大魔法阵的材料》主线任务的收集—交付闭环。

---

## Solution

以参考录像 `00005-雷鸣废墟.mp4` 为第一视觉与玩法真值、以本地客户端 `.NPK` / `.ogg` 原件为强制素材优先来源，分四个有序阶段交付一套完整可玩的扩展体验：

1. **全关卡四档难度 + 雷鸣废墟完整副本 + 通关后德利拉**：所有已开放关卡在地区选关地图统一支持「普通级 / 冒险级 / 勇士级 / 王者级」切换与逐档通关解锁，并在标题界面提供「测试版本」勾选开关（直接解锁全部已开放关卡，同时保留各关卡内四档难度的逐级通关解锁）。雷鸣废墟按录像钉死 6 格单线副本图、暗紫夜色废墟布景、原生 BGM、逐房怪物与冠军精英、领主「落雷凯诺」双层血条与天雷机制，以及通关后活动阶段的领主房 NPC「德利拉」。
2. **三大鬼剑士经典技能并入技能库**：「后跳」（快捷槽与 `↓+C` 双触发、可取消普攻后摇）、「三段斩」（1–3 段手动连按、段间可转向、末段小浮空/击退）、「刀魂之卡赞」（贴地红阵与鬼神虚影、站圈内加力量/攻击力 BUFF）加入现有技能库，供玩家自由装配到快捷槽。
3. **真实装备攻防、耐久修理、四分栏背包与客户端武器换装图层**：装备物理/魔法攻击力、物理防御力与饰品属性正式参与伤害与减伤公式，区分武器类型（如巨剑 vs 太刀）攻速权重；战斗累计损耗装备耐久度，归零时属性失效并提示但绝不销毁装备；德利拉与火罐提供统一双栏商店（出售/购买/修理/全部修理）与四分栏背包（装备/消耗品/材料/任务）及 Tooltip；从客户端 `.NPK` 烘焙巨剑/太刀等武器换装图层，随穿戴武器实时切换角色手持外观。
4. **西海岸主城分区、火罐商店与莎兰主线任务闭环**：从赫顿玛尔市区东端经专属过场图切入可走动的「西海岸」分区（含独立 BGM、白色神殿建筑、路牌与 NPC「莎兰」），赫顿玛尔市区开放「火罐」交互，完整跑通主线任务《修补大魔法阵的材料》从接取、雷鸣废墟掉落计数到西海岸莎兰交付领奖的全流程。

---

## User Stories

### 一、全关卡四档难度与测试版本开关

1. As a player, I want to switch between 普通级, 冒险级, 勇士级, and 王者级 using left/right arrows on any unlocked stage card in the region map, so that I can choose the challenge tier I want to play.
2. As a player, I want every newly unlocked stage to start with only 普通级 available, so that I experience the authentic DNF difficulty progression.
3. As a player, I want clearing 普通级 on a stage to unlock both 冒险级 for that stage and 普通级 for the next stage in the chain, so that I can progress forward without being forced to master 王者级 first.
4. As a player, I want clearing 冒险级 to unlock 勇士级 and clearing 勇士级 to unlock 王者级 on that stage without requiring a minimum letter rank, so that difficulty progression feels fair and never soft-locks me.
5. As a player, I want each stage difficulty to independently track its clear status and best rating, so that I can see my mastery across all four tiers.
6. As a player, I want higher difficulties to scale enemy HP, attack damage, elite/boss evasion, and attack cadence, so that 冒险级/勇士级/王者级 feel meaningfully tougher than 普通级.
7. As a player, I want champion elites with affixes and auras (such as 阴沉之冰霜哥布林) to appear starting at 冒险级 and above, so that higher tiers introduce distinct tactical threats.
8. As a player, I want higher difficulties to grant proportionally more experience, gold, and equipment drops, so that taking on harder tiers feels rewarding.
9. As a tester or returning player, I want a checkable 「测试版本」 option on the title screen, so that I can immediately unlock all available stages for fast playtesting.
10. As a tester using 「测试版本」, I want each stage's four difficulties to still unlock tier-by-tier through actual clears, so that I can still verify the genuine difficulty unlock flow inside any stage.

### 二、雷鸣废墟完整副本与领主落雷凯诺

11. As a player, I want to enter 雷鸣废墟 (Lv.6–9) from the Gran Floris region map and navigate its 6-room linear dungeon layout `(0,0)→(1,0)→(2,0)→(2,1)→(2,2)→(3,2)`, so that the dungeon map matches the reference recording.
12. As a player, I want 雷鸣废墟 rooms to use the dark-purple night forest ruin tile set, stone pillars, ruin statues, red-apple trees, barrels, and tall grass without rain, so that the stage atmosphere is visually distinct from 幽暗密林.
13. As a player, I want 雷鸣废墟 normal rooms to play the client's native `sunderland.ogg` BGM and the boss room to switch to `sunderland_boss.ogg`, so that the audio matches original DNF.
14. As a player, I want to fight 胆小哥布林 (with coward/weakened behavior and speech bubbles), 冰霜哥布林 (with frost projectiles and freeze status), 青哥布林, 猫妖, and 十夫长 (with rallying speech bubbles), so that room encounters feel lively and faithful.
15. As a player, I want to encounter the champion elite 阴沉之冰霜哥布林 (`强化 - 异常状态抗性` with blue aura) and 牛头先锋 in the later rooms of 雷鸣废墟, so that difficulty ramps naturally toward the boss.
16. As a player, I want to fight the boss `Lv8 领主 - 落雷凯诺` with a 2-layer orange-to-red health bar in the target HUD and a pink overhead boss name, so that the boss encounter reads clearly.
17. As a player, I want 落雷凯诺 to telegraph ground lightning strikes with glowing yellow ground markers before blue-white lightning bolts strike down, so that I can dodge them using footsies or Backstep.
18. As a player, I want 落雷凯诺's room to include its escort monsters (such as 牛头先锋 and goblins) matching the recording, so that boss crowd control matters.
19. As a player, I want clearing 雷鸣废墟 to run the standard results screen and 4-card flip reward flow before returning me to the cleared boss room in post-clear play, so that dungeon completion stays consistent across stages.
20. As a player, I want NPC 德利拉 to appear in the cleared boss room during post-clear play alongside the `Continue?` menu, so that I can repair gear and sell unwanted drops before choosing whether to retry or return to town.

### 三、三个鬼剑士新技能（后跳 / 三段斩 / 刀魂之卡赞）

21. As a player, I want 后跳, 三段斩, and 刀魂之卡赞 added to my skill library so that I can drag and equip them onto any quickbar slot alongside existing Berserker skills.
22. As a player, I want to trigger 后跳 either from its quickbar slot or via the classic `↓ + C` input, so that I can evade smoothly without sacrificing a quickbar slot if I prefer command input.
23. As a player, I want 后跳 to cancel normal attack recovery frames and grant a brief invulnerability window while hopping backward along the front/back axis, so that combat feels responsive and skill-expressive.
24. As a player, I want 三段斩 to execute up to 3 consecutive forward dashing slashes by pressing the skill key within the chain window, so that I control whether to stop early or commit to all 3 hits.
25. As a player, I want to be able to reverse direction between hits 1, 2, and 3 of 三段斩 using directional input, with the 3rd slash delivering a light launch or knockback and native client slash VFX, so that I can weave through crowds cleanly.
26. As a player, I want 刀魂之卡赞 to summon a ground-anchored red magic circle with a ghostly apparition at my feet for roughly 20 seconds, so that I can establish a combat buff zone.
27. As a player, I want standing inside the 刀魂之卡赞 circle to grant a visible strength/attack buff icon in the lower-left HUD and boost my outgoing damage, while stepping outside or changing rooms removes the buff, so that positioning around the circle matters tactically.

### 四、装备真实属性、耐久度修理、四分栏背包与武器换装图层

28. As a player, I want equipped weapons to add real physical/magical attack power and apply weapon-type speed weights (such as greatsword hitting harder and slightly slower vs katana swinging faster), so that upgrading weapons noticeably changes my combat output and feel.
29. As a player, I want equipped armor across the 5 armor slots (头肩/上衣/下装/腰带/鞋) to provide real physical defense that reduces incoming damage, and accessories to provide HP/MP or attack bonuses, so that gearing up makes higher difficulties survivable.
30. As a player, I want weapon durability to decrease gradually as my attacks connect and armor durability to decrease on random equipped pieces when I take hits, so that gear wear creates a meaningful gold sink.
31. As a player, I want an equipment item whose durability reaches 0 to stop granting its stat bonuses and show a clear red warning indicator without ever being destroyed, so that I am motivated to repair without risking permanent loss of rare gear.
32. As a player, I want to open a classic two-pane shop window when interacting with 德利拉 or 火罐, supporting selling items from my bag, buying shop goods, repairing a single damaged item, or repairing all equipped items with a gold-cost confirmation prompt.
33. As a player, I want my inventory panel to organize items into four tabs (`装备 / 消耗品 / 材料 / 任务`) alongside the 10 equipment slots, gold count, weight/capacity indicator, and resurrect coin count, so that loot stays tidy and readable.
34. As a player, I want hovering or selecting any item in the bag, equipment slots, or shop to display a detailed tooltip showing name, grade, level requirement, slot/type, attack/defense stats, current/max durability, and sell price, so that I can compare gear before equipping or selling.
35. As a player, I want my character's in-hand weapon sprite in both town and dungeons to visually switch in real time between native client `.NPK` weapon layers (such as 太刀 and 巨剑 like 精炼的铁剑) whenever I equip a different weapon type, while skills that temporarily turn the weapon into a blood blade still override it during the cast.
36. As a player, I want consumable quickbar slots (`1–6`) to reflect my actual consumable stacks (including HP/MP potions, herbs/flowers, and resurrect coins) and apply their real recovery or stat effects when triggered.

### 五、西海岸主城、火罐、莎兰与主线任务闭环

37. As a player, I want walking past the eastern exit of 赫顿玛尔市区 to trigger the West Coast transition screen and enter the walkable 西海岸 town zone with its native `westcoast_new.ogg` BGM, so that the world feels larger and connected to the reference video.
38. As a player, I want 西海岸 to display its client-native white temple buildings, signposts (`亡者峡谷 / 天帷巨兽 / 西海岸市区`, with non-open dungeons showing a polite locked/unopened notice), and NPC 莎兰, and allow walking west back to 赫顿玛尔市区 with the `赫顿玛尔` area banner.
39. As a player, I want to interact with NPC 火罐 in 赫顿玛尔市区 to open his classic `对话 / 商店 / 任务` menu, buy starter gear, consumables, or random Lv.5–9 equipment pots, sell loot, and repair gear.
40. As a player, I want to accept the main quest 《修补大魔法阵的材料》 (from 莎兰 or the quest list), see its objective progress (`寒气结晶 0/2`, `哥布林胶水 0/2`, `猫妖体液 0/2`) in the bottom HUD quest tracker and quest window, and watch those quest materials drop from 雷鸣废墟 monsters into my 任务 tab.
41. As a player, I want to return to 西海岸 and turn in the completed 《修补大魔法阵的材料》 quest to 莎兰 to receive 775 experience points and quest reward items, completing the full town-to-dungeon-to-town RPG loop.

---

## Implementation Decisions

### 模块边界与职责划分
- **核心模拟模块（core）**：
  - 扩展关卡运行上下文，纳入四档难度枚举（普通级 / 冒险级 / 勇士级 / 王者级）及其统一缩放参数表（怪物 HP 倍率、攻击倍率、精英/领主回避率增量、AI 攻击冷却系数、冠军怪刷新开关、经验/金币/掉率倍率），对全部已开放关卡生效。
  - 新增「雷鸣废墟」完整关卡配置与钉死 6 格单线副本图 `(0,0)→(1,0)→(2,0)→(2,1)→(2,2)→(3,2)`、逐房地面带与布景摆位、逐房怪物名册（含胆小哥布林、冰霜哥布林、青哥布林、猫妖、十夫长、冠军怪 `阴沉之冰霜哥布林`、牛头先锋、领主 `落雷凯诺`），并实现落雷凯诺的地面预警光斑 + 延迟落雷伤害判定、胆小哥布林弱化与气泡台词、十夫长喊话气泡。
  - 扩展通关后活动状态：在领主房清房翻牌完成后生成可交互 NPC「德利拉」，与右上角 `Continue?` 菜单和平共存。
  - 技能系统新增「后跳」「三段斩」「刀魂之卡赞」三条技能数据与状态机：
    - 后跳支持快捷槽与 `↓+C` 双输入，允许在普攻后摇窗口打断并施加短暂无敌帧与沿前后轴向后位移；
    - 三段斩采用 3 段连按状态机（单段计时 + 衔接窗口 + 段间朝向刷新 + 末段轻浮空/击退）；
    - 刀魂之卡赞生成带贴地锚点的持续地面阵实体，按帧检测角色是否位于阵半径内以动态挂起/移除力量攻击增益 BUFF，换房清空地面阵。
  - 战斗伤害公式接入穿戴装备的有效物理/魔法攻击力、物理防御力减伤与武器类型攻速权重；0 耐久装备在有效属性汇总时自动忽略；攻击命中累计扣武器耐久，受击随机扣 1 件已穿戴防具耐久。
  - 城镇状态机新增「西海岸」分区与「赫顿玛尔市区 ↔ 西海岸」双向切区切换（含过场过渡态与区域横幅），接入火罐、莎兰与副本内德利拉的统一 NPC 交互触发器。
- **成长、背包与任务模块（progress & records）**：
  - 升级通关记录数据结构：每个关卡独立保存四档难度的通关标记、最高已解锁难度与各难度最佳评分；保持向后兼容，旧存档已通关记录自动迁移为「已通普通级（解锁冒险级与下一关普通级）」。
  - 标题界面「测试版本」布尔状态作为运行期配置传入选关解锁判定：开启时所有已开放关卡的普通级均视为可进，但各关卡内部的冒险/勇士/王者解锁仍严格读取真实难度通关记录。
  - 装备条目与背包实例扩展真实属性字段（物理攻击、魔法攻击、物理防御、HP/MP 加成、武器类型、品级、等级限制、当前耐久/最大耐久、买卖价格）与四分栏分类（`装备 / 消耗品 / 材料 / 任务`）；旧存档缺失耐久字段时自动补满。
  - 提供统一的商店事务接口（出售、购买、随机罐子开启、单件修理、全部修理与修理总价试算），确保金币扣减、耐久恢复与背包变更原子一致。
  - 扩展任务数据模型，支持多条件材料计数、副本掉落归属到任务分栏、主线任务《修补大魔法阵的材料》接取/进度查询/莎兰交付与经验物品发放。
- **技能配置与音频模块（loadout & music）**：
  - 技能库注册「后跳」「三段斩」「刀魂之卡赞」，支持自由拖拽进快捷槽并保留旧存档配置兼容。
  - 音频路由表按关卡与城镇分区映射原生客户端 BGM：`sunderland.ogg`（雷鸣废墟普通房）、`sunderland_boss.ogg`（雷鸣废墟领主房）、`westcoast_new.ogg`（西海岸）。
- **素材烘焙与离屏渲染模块（assets importers & render）**：
  - 严格遵循 `.NPK` 原件优先原则，新增/扩展烘焙脚本从本地客户端提取：雷鸣废墟夜色地块与废墟道具、落雷凯诺与天雷特效、牛头先锋与冠军光环、三段斩与刀魂之卡赞特效、德利拉/火罐/莎兰 NPC 原件、西海岸建筑/过场图、以及鬼剑士巨剑/太刀等**武器换装图层**（与身体动作帧解耦对齐，大蹦血剑特效期间按原规则覆盖）。
  - 渲染与 UI 交互扩展：标题页「测试版本」勾选框、地区选关四档难度徽章与左右切换箭头、雷鸣废墟夜色场景与气泡台词、落雷凯诺双层血条与地面雷斑、卡赞红阵与左下角 BUFF 图标、德利拉/火罐经典双栏商店弹窗（含修理确认对话框）、四分栏背包与装备 Tooltip、底部任务快捷图标与任务窗口、西海岸主城与过场图。
- **桌面宿主外壳（app）**：
  - 透传标题页「测试版本」复选框点击、商店/背包/任务/选关难度箭头的鼠标与键盘事件，以及 `↓+C` 后跳组合键检测与新 BGM 播放。

---

## Testing Decisions

### 什么是好测试
- **只测外部行为，不测私有实现细节**：通过公开状态机输入（按键、鼠标命中、交易/交付指令、帧推进）与可观测输出（伤害数值、解锁状态、背包与金币变化、BUFF 生效、离屏渲染像素区域）断言结果，确保内部重构不破坏测试。
- **确定性驱动**：所有核心逻辑测试使用固定时间步与固定种子，不依赖系统时钟、窗口句柄或音频设备。

### 拟测模块与两大高层接缝（不新增额外接缝）
1. **无头核心模拟接缝（`core` + `progress` + `records` + `music` 公开接口）**：
   - 验证四档难度缩放规律、逐档通关解锁链、旧存档兼容迁移，以及「测试版本」解锁全关卡但保留逐档难度解锁的边界；
   - 验证雷鸣废墟 6 格单线走通、落雷凯诺预警与天雷伤害、通关后德利拉生成；
   - 验证后跳（快捷槽与 `↓+C`、普攻后摇取消、无敌帧）、三段斩（1–3 段连按与段间转向）、刀魂之卡赞（站圈加攻、出圈与换房失效）；
   - 验证装备真实攻防伤害差异、武器攻速权重、耐久度扣减与 0 耐久属性失效但不毁装、德利拉/火罐买卖与单件/全部修理；
   - 验证赫顿玛尔市区 ↔ 西海岸切区、火罐随机罐子、莎兰《修补大魔法阵的材料》接取—掉落—交付闭环，以及三首新 BGM 路由。
2. **无头离屏渲染与交互接缝（`render` 现有 `800×600` 像素缓冲渲染与命中测试）**：
   - 验证标题页「测试版本」复选框、选关地图四档难度切换与箭头命中、雷鸣废墟夜色地块与落雷凯诺双层血条/天雷、巨剑 vs 太刀 `.NPK` 武器换装图层的实时像素变化、双栏商店/四分栏背包与 Tooltip、西海岸场景与莎兰/火罐渲染。

### 仓库内测试先例
- 复用现有 `render` 集成测试模式（城镇分区离屏渲染测试、打击与特效像素断言、实体身份测试、选关界面命中测试）与 `core` / `progress` / `records` 确定性单元测试框架；全量验证继续执行 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --test-threads=2` 以及 Windows 交叉编译校验，最终由业主在 Windows 便携版实玩验收。

---

## Out of Scope

- 雷鸣废墟之后的副本章节（如冰霜幽暗密林、猛毒雷鸣废墟、格拉卡、烈焰格拉卡、暗黑雷鸣废墟）的房间与 Boss 内容（但它们在选关体系中统一继承四档难度框架）。
- 从西海岸路牌进入天空之城、亡者峡谷或天帷巨兽的新地区副本（路牌仅展示名称与暂未开放提示）。
- 鬼剑士转职剧情分支与多职业独立存档（新技能直接并入现有统一技能库）。
- 联机多玩家同步、拍卖行、邮件收发、宠物系统与装扮栏换装（物品栏顶部「宠物 / 装扮栏」标签可按原版框体展示占位，不实现宠物与时装功能）。
- 装备强化（凯丽 +1~+15 增幅）、分解机与深渊模式实战（选关界面「开启深渊模式」保留展示或禁用态）。

---

## Further Notes

- **四阶段落地顺序**：严格按「阶段 1（四档难度 + 测试版本开关 + 雷鸣废墟 + 德利拉）→ 阶段 2（后跳 / 三段斩 / 刀魂之卡赞）→ 阶段 3（装备真实攻防 / 耐久修理 / 双栏商店与四分栏背包 / `.NPK` 武器换装图层）→ 阶段 4（西海岸 + 火罐 + 莎兰 + 《修补大魔法阵的材料》主线闭环）」逐阶段实现、逐阶段跑绿验证。
- **`.NPK` 原件核查**：动手每个阶段前先穷举本地客户端 `/mnt/c/dnf/地下城与勇士` 中的 `ImagePacks2_70`、`ImagePacks2`、`Music`、`SoundPacks*` 与 `Script_70.pvf`，确无对应 60/70 原件时才按 `ADR-0074` 从参考录像精抠或 1:1 高精重建。
- **真值校准**：雷鸣废墟冒险级逐房精确摆位、怪物血量、伤害、技能帧时间与道具名称在实现阶段需二次回到 `00005-雷鸣废墟.mp4` 逐帧抽图核对，禁止凭印象拍参数。
