# 幽暗密林 · 房间布局八视图

这些原创房间构图均可用既有的地面、石拱门、林墙和道具模块拼装。每套含一张总览和八张独立 PNG。编号 01–08 依次为顶、左前 45°、正、右前 45°、左、右、背、底。

| 房间 | 参考图 | 布局用途 |
| --- | --- | --- |
| 入口林道 | [总览](entry-trail/overview.png) · [八张](entry-trail/views/) | 用泥路引向石拱门，在古树和前景蕨草之间保留连续的可走区域。 |
| 普通战斗空地 | [总览](combat-glade/overview.png) · [八张](combat-glade/views/) | 两端连通，中间留出前后走位空间，倒木和石块分布在边缘。 |
| 领主空地 | [总览](boss-glade/overview.png) · [八张](boss-glade/views/) | 用后侧的断墙和矮柱界定更宽的战斗区。 |

## 支路房间

顶图以上方为北、下方为南。每间均可用相同的地面、林墙和低障碍模块拼装。

| 房间 | 参考图 | 通行关系 |
| --- | --- | --- |
| 北向分岔房 | [总览](north-branch-glade/overview.png) · [八张](north-branch-glade/views/) | 左右主路连通，后侧另开一条支路。 |
| 南向分岔房 | [总览](south-branch-glade/overview.png) · [八张](south-branch-glade/views/) | 左右主路连通，前侧另开一条支路。 |
| 西南转角房 | [总览](southwest-bend-glade/overview.png) · [八张](southwest-bend-glade/views/) | 从左侧进入，转向前侧出口，可旋转用于其他方向的弯路。 |

## 贯通与尽头房

| 房间 | 参考图 | 通行关系 |
| --- | --- | --- |
| 西向分岔房 | [总览](west-branch-glade/overview.png) · [八张](west-branch-glade/views/) | 南北主路连通，西侧另开支路。 |
| 南北贯通房 | [总览](north-south-passage/overview.png) · [八张](north-south-passage/views/) | 前后各有一个出口，左右用林墙、苔石收边。 |
| 单出口尽头房 | [总览](single-exit-nook/overview.png) · [八张](single-exit-nook/views/) | 室内小空地只连一个出入口，通过旋转适配不同门向。 |

## 入口和领主房的定向布局

这两版按仓库的房间连通数据确定出入口方向，画面中的道具与场景为原创拼装参考。坐标从零开始，先列后行。

| 房间 | 对应格 | 参考图 | 通行关系 |
| --- | --- | --- | --- |
| 北门偏右入口房 | 入口格 `(2, 1)` | [总览](north-offset-entry/overview.png) · [八张](north-offset-entry/views/) | 只向北连通，门轴距房间左侧约 67.3%。 |
| 东侧单门领主空地 | 领主格 `(0, 2)` | [总览](east-entry-boss-glade/overview.png) · [八张](east-entry-boss-glade/views/) | 只从东侧进出，北、西、南三边封闭。 |

入口房开门位置以数据中的 67.3% 为准，顶图用于确认偏移方向。领主房收低前景、保留中央空地，用右图校核门洞开口。需要拆件建模时可用[通路地块](../path-tiles/README.md)和[石拱门分件](../forest-gate/parts/README.md)拼装。


拼装时用顶图确定出入口、主要通路和战斗范围，用斜前视图校准林墙与低障碍的高度。生成视角之间的小道具摆位会有偏差，顶图作为房间摆位基准。单件建模时使用 [场景素材目录](../../README.md#场景道具建模参考) 中各模块自己的八视图。
