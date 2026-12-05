# 苔甲斥候 · 普通哥布林 3D 模型

使用用户上传的混元模型。正面朝 GLB 的 +Z，脚底位于地面，保留叶冠、尖耳和腰挂。

- [带骨骼和动画的 GLB](goblin-scout-rig.glb) · [可编辑 Blender 工程](goblin-scout-rig.blend)
- [离线动作预览](goblin-scout.html) · [三向造型预览](goblin-scout-overview.png)
- [静态 GLB](goblin-scout.glb) · [静态 Blender 工程](goblin-scout.blend)

16 根骨骼覆盖躯干、头、双臂、手和腿脚。动作由同一份源码导出为 GLB，并烘焙供 F6 林地试战调用。2D 版四种状态提供动作参考。

| 游戏动作 | GLB 片段 | 时长与播放方式 |
| --- | --- | --- |
| 待机 | Idle | 1.40 秒循环，前倾呼吸、头肩轻摆 |
| 移动 | Walk | 0.82 秒原地循环，游戏内按实际位移推进步态 |
| 攻击 | Attack | 0.50 秒单次，重心前移，右爪在 0.28 秒出手 |
| 倒地 | Down | 0.24 秒单次，落地后保持最后一帧 |

在 Blender 的 Action Editor 可以切换四段动作。素材相对的模型尺度供后续 3D 幽暗密林接入时使用。

从仓库根目录运行 `blender -b -t 4 --python-exit-code 1 --python scripts/export-forest-goblin.py`，可重新导出骨骼模型。F6 使用 [林地试战烘焙流程](../../../../../README.md#林地试战)。

[八视图](../overview.png) · [客户端动作原帧](../../client-frames/README.md)
