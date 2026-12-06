# 四职业融合鬼剑士 · 动画模型

从混元导出的角色高模减面、绑定骨骼并制作动画。当前版本有 55,994 个三角面、21 个骨骼节点和待机、走路、挥剑三段动画。

- [动画 GLB](four-path-swordsman-rig.glb) 内嵌三张 2048 × 2048 贴图，可导入支持 glTF 2.0 的工具。
- [Blender 工程](four-path-swordsman-rig.blend) 保留骨骼、动画和三张原尺寸 4096 × 4096 贴图，可在 Blender 4.5 继续编辑。
- [离线预览](four-path-swordsman-rig.html) 双击用浏览器打开。拖动旋转，滚轮缩放，WASD 移动，空格挥剑。

链条和衣摆随骨骼变形。

## 林地试战

在标题界面按 `F6`，用方向键查看低位持剑待机、起停和走路。步行时右手靠近髋部，剑尖朝行进方向斜下。前脚以脚跟落地，脚掌踩实后承重，后脚以脚尖蹬离地面。[左右朝向游戏预览](forest-walk-preview.gif)

游戏使用由 [动作源码](../../../../../scripts/forest_duel_motion.py) 和 [烘焙脚本](../../../../../scripts/bake-forest-duel.py) 生成的网格帧。上面的 GLB 和离线模型预览播放模型最初附带的动作。

[八视角参考说明](../README.md)
