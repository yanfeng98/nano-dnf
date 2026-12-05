# 3D 素材目录

| 使用位置 | 素材入口 |
| --- | --- |
| 玩家角色 | [四职业融合鬼剑士](player/four-path-swordsman/README.md) · 八视图、动画 GLB、Blender 源文件与预览 |
| 城镇 NPC | [原创城镇向导](town/original-town-guide/README.md) · 八视图、低模 GLB、Blender 源文件与预览 |
| 副本 | [幽暗密林](dungeons/mirkwood/README.md) · 怪物清单、八视图、客户端原帧与已交付模型 |

## 新增素材

- 玩家角色放在 `player/<角色 ID>/`，城镇 NPC 放在 `town/<角色 ID>/`。副本按游戏中的关卡 ID 放在 `dungeons/<关卡 ID>/`，按需建立 `monsters/`、`scenes/` 或 `effects/`。
- 同一对象的八视图放在 `views/`，GLB、Blender 源文件和离线预览放在 `model/`，并从对象或副本的 README 链接可用文件。副本内用于建模对照的客户端原帧随对应素材保存。
- 跨副本或变体复用时，从各自入口链接到已有素材。进入游戏运行时的资源放在 `assets/`，按[运行时资源白名单规则](../../AGENTS.md#独立-worktree-开发自动合并与本地构建收工习惯)同步。

## 林地试战

标题界面按 `F6` 可试玩。鬼剑士和普通哥布林取自上表的 GLB，运行时使用嵌入程序的网格、平滑法线和原始底色贴图，源模型仍可在 Blender 中编辑。鬼剑士的三段普攻、上挑、跳斩和哥布林的步态、抓击与受击动作在 [forest_duel_motion.py](../../scripts/forest_duel_motion.py) 中定义。战斗帧沿用现有伤害判定时机。修改 GLB 或动作源后，可从仓库根目录运行 `blender -b -t 4 --python-exit-code 1 --python scripts/bake-forest-duel.py` 重新生成 `assets/models/forest-duel/` 中的网格和贴图。

普通哥布林的待机、移动、攻击与倒地另有可编辑的骨骼模型和动作预览。[苔甲斥候动画文件](dungeons/mirkwood/monsters/grunt/model/README.md)

鬼剑士动作以当前 2D 版的走路和普通攻击为对照。普通行走的八帧约每 0.8 秒循环一次，3D 步态按实际位移推进，让承重脚留在地面。林地普攻采用独立节拍，分别表现先高后低的前扫、先送剑再横向回收，以及跨步上撩。原版动作的停顿与出刀先后参考本地 70 版客户端，模型和动作由本项目制作。

林地的三段地面普攻每段烘焙 41 帧。右手先带剑，左手随后握住剑柄末端。每段分别编排锁骨、肘和前臂旋转，持续握持时逐帧校验两只手掌的位置。第一刀以后脚撑住蓄力，换重心后让前脚跟先落地。第二刀送肩伸臂，回剑时转髋并用后脚补步。第三刀屈膝沉剑，以后脚前掌蹬地，前脚重新承重后双手举剑斜指前上方。烘焙时检查每个支撑脚能到达目标位置，并在测试中核对前三段之间的全身姿态接缝。[三段普攻实渲染分帧](player/four-path-swordsman/forest-combo-keyframes.png)
