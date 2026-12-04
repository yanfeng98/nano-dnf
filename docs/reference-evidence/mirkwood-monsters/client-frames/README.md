# 幽暗密林 · 客户端动作原帧

[总览图](overview.png)

从项目实际使用的角色图集中提取待机、移动、攻击、倒地四种状态。透明原帧只裁去空白，保留原始像素。图集行列均从 0 起。

| 角色 | 图集与行号 | 待机 | 移动 | 攻击 | 倒地 |
| --- | --- | --- | --- | --- | --- |
| 哥布林 | goblin-reference.png · 第 0 行 | [0](grunt/idle-00.png) | [12](grunt/walk-12.png) | [3](grunt/attack-03.png) | [9](grunt/down-09.png) |
| 投掷哥布林 | caster-reference.png · 第 0 行 | [0](caster/idle-00.png) | [3](caster/walk-03.png) | [9](caster/attack-09.png) | [16](caster/down-16.png) |
| 胆小哥布林 | monsters.png · 第 1 行 | [0](coward/idle-00.png) | [12](coward/walk-12.png) | [3](coward/attack-03.png) | [9](coward/down-09.png) |
| 青哥布林 | monsters.png · 第 6 行 | [0](goblin-blue/idle-00.png) | [12](goblin-blue/walk-12.png) | [3](goblin-blue/attack-03.png) | [9](goblin-blue/down-09.png) |
| 赤哥布林 | monsters.png · 第 7 行 | [0](goblin-red/idle-00.png) | [12](goblin-red/walk-12.png) | [3](goblin-red/attack-03.png) | [9](goblin-red/down-09.png) |
| 十夫长 | monsters.png · 第 4 行 | [0](elite/idle-00.png) | [12](elite/walk-12.png) | [3](elite/attack-03.png) | [9](elite/down-09.png) |
| 牛头怪 | monsters.png · 第 3 行 | [0](brute/idle-00.png) | [23](brute/walk-23.png) | [4](brute/attack-04.png) | [12](brute/down-12.png) |
| 牛头巨兽 | monsters.png · 第 5 行 | [0](boss/idle-00.png) | [23](boss/walk-23.png) | [4](boss/attack-04.png) | [12](boss/down-12.png) |

燃烧投手和诅咒赤哥布林分别沿用投掷哥布林和赤哥布林原帧。两套光环的前后层见上级目录的强化怪光环图。

这些原件是横版动作精灵。独立建模时，用它们核对头脸、肌肉块面、四肢长度、动作和装备位置。素材没有顶视、底视或完整同姿势环视。
