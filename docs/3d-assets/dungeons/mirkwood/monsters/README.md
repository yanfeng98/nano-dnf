# 幽暗密林 · 怪物八视图修订稿

[客户端待机图与修订稿对照](overview.png) · [两只牛的侧身对照](bovine-comparison.png) · [两种强化光环原始帧](champion-effects.png)

本批 3D 建模涵盖 7 种基础外形及 2 种共用外形的强化变体。每种基础外形配有 8 张概念图和 4 张客户端动作原帧。燃烧投手和诅咒赤哥布林沿用基础版的建模图，火焰与暗色光环在游戏中分层绘制。

| 项目内战斗条目 | 八视图 | 对照后调整 |
| --- | --- | --- |
| 哥布林 | [苔甲斥候](grunt/overview.png) · [骨骼、动画与 Blender 工程](grunt/model/README.md) | 青绿肤色、缩小头部、窄耳后掠、拉长手臂和小腿 |
| 投掷哥布林 | [岩袋投手](caster/overview.png) · [原件、低模与 Blender 工程](caster/model/README.md) | 青绿皮肤、前倾窄肩、木框石筐和外露石块 |
| 燃烧之投掷哥布林 | [与投掷哥布林共用](caster/overview.png) | 火焰光环独立，身体和装备共用 |
| 胆小哥布林 | [枯叶逃兵](coward/overview.png) · [低模与 Blender 工程](coward/model/README.md) | 草绿皮肤、浅色短叉须、紧张神态和瘦长四肢 |
| 青哥布林 | [青岩巫徒](goblin-blue/overview.png) · [低模与 Blender 工程](goblin-blue/model/README.md) | 青蓝肤色、贴头的紫巾和薄护腕，缩减披肩体积 |
| 赤哥布林 | [赤陶巫徒](goblin-red/overview.png) · [低模与 Blender 工程](goblin-red/model/README.md) | 赤红皮肤、缩小头脸、强化瘦长的裸露四肢 |
| 诅咒之赤哥布林 | [与赤哥布林共用](goblin-red/overview.png) | 暗色光环独立，去掉旧版额外兽角 |
| 牛头怪 | [树根蛮卫](brute/overview.png) · [原件、低模与 Blender 工程](brute/model/README.md) | 黄褐色、宽短口鼻和微张下颌，一臂低垂、一臂屈肘，前后错步 |
| 领主 · 牛头巨兽 | [铁角林王](boss/overview.png) · [原件、低模与 Blender 工程](boss/model/README.md) | 同用低头短吻、错步和高低错开的双臂，增厚肩背，保留红褐肤色、短白额鬃和原创项圈 |

单图顺序为顶视、左前 45°、正面、右前 45°、左侧、右侧、背面和底视。左右按角色自身计算。斜前角是目测参考，各图的小配件位置以正、侧、背面交叉核对。

## 对照依据

取游戏渲染实际使用的待机素材。哥布林和投掷哥布林分别取自 goblin-reference.png 和 caster-reference.png，其余取 monsters.png 对应行。两种强化怪的个体外观复用由 draw_enemy 的素材分派确认，光环来自 draw_champion_aura。

## 3D 建模使用的动作原帧

用待机和移动原帧核对整体轮廓、头身比与关节方向，用攻击和倒地原帧核对装备位置与肌肉块面。建立三维比例时优先核对原帧中的可见细节。

| 基础外形 | 客户端原帧 |
| --- | --- |
| 哥布林 | [待机](client-frames/grunt/idle-00.png) · [移动](client-frames/grunt/walk-12.png) · [攻击](client-frames/grunt/attack-03.png) · [倒地](client-frames/grunt/down-09.png) |
| 投掷哥布林 | [待机](client-frames/caster/idle-00.png) · [移动](client-frames/caster/walk-03.png) · [攻击](client-frames/caster/attack-09.png) · [倒地](client-frames/caster/down-16.png) |
| 胆小哥布林 | [待机](client-frames/coward/idle-00.png) · [移动](client-frames/coward/walk-12.png) · [攻击](client-frames/coward/attack-03.png) · [倒地](client-frames/coward/down-09.png) |
| 青哥布林 | [待机](client-frames/goblin-blue/idle-00.png) · [移动](client-frames/goblin-blue/walk-12.png) · [攻击](client-frames/goblin-blue/attack-03.png) · [倒地](client-frames/goblin-blue/down-09.png) |
| 赤哥布林 | [待机](client-frames/goblin-red/idle-00.png) · [移动](client-frames/goblin-red/walk-12.png) · [攻击](client-frames/goblin-red/attack-03.png) · [倒地](client-frames/goblin-red/down-09.png) |
| 牛头怪 | [待机](client-frames/brute/idle-00.png) · [移动](client-frames/brute/walk-23.png) · [攻击](client-frames/brute/attack-04.png) · [倒地](client-frames/brute/down-12.png) |
| 牛头巨兽 | [待机](client-frames/boss/idle-00.png) · [移动](client-frames/boss/walk-23.png) · [攻击](client-frames/boss/attack-04.png) · [倒地](client-frames/boss/down-12.png) |

投掷哥布林和赤哥布林的动作原帧也用于对应的强化变体。光环按前后层单独参考。

## 生成设定

使用内置 ImageGen，以已入库的原创八视图为编辑参考，按实装素材核对主色、轮廓、站姿和装备类型。用清晰的肌肉块面、较少的毛束、适度锐化的五官和暖灰背景呈现复古奇幻轮廓。保留原创五官、服装结构、纹样和配件造型。
