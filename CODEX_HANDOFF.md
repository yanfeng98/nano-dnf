# Codex 交接 · 经典男鬼剑士 3D

## 下一步

用户已确认以经典 60／70 版本男鬼剑士为造型基准，并同意按正面、侧面、背面三视图验收外观。三视图已交付，具体造型仍待用户确认。确认后，用同一份参考制作原创四职业融合角色的轻量 Three.js 模型。

- 以持刀站姿、异化左臂和鬼手腕链作为职业辨识点。狂战士的血气、鬼泣的封印牌、阿修罗的蒙眼布与波动、剑影的肩后鬼影融入同一个角色。
- 项目里已有的「巡灯人」属于旧训练房原型。旧模型的造型、轮廓评分和验收结果只对应旧参考。新模型使用独立的 img2threejs 状态。
- 首轮交付静态 3D 样模。提供可离线旋转、缩放和局部检视的 Three.js 页面，以及用统一机位拍摄的正、侧、背面对比。报告实际文件大小。按此前约定可一并提供 GLB。训练房接入待外观确认后再安排。

主参考图位于 Windows 的 %USERPROFILE%/Documents/Codex/2026-12-01/qin/outputs/classic-male-slayer-four-paths-turnaround.png。它是为本项目生成的原创概念图。可查看 [男鬼剑士官方职业设定](https://www.dfoneople.com/gameinfo/character/Slayer%28M%29)。

## 仓库状态

- 已验收的 2D／3D 训练房于 637972a 合并进本地 main。[总工单 #1](https://github.com/yanfeng98/nano-dnf/issues/1) 与子工单 #2–#7 已关闭。玩法和验收口径见 [ADR 0077](docs/adr/0077-switch-between-2d-and-3d-during-combat.md)。
- 本文编写前，本地 main 已推进到 bfb71b9，该提交合并了猛毒雷鸣废墟与技能、面板及商店工作（#14–#21）。接手先重新查看 Git 状态和远端。原训练房验收仅对应当时的功能与外观。
- 训练房验收版 Windows 包位于 %USERPROFILE%/Documents/Codex/2026-12-01/qin/outputs/nano-dnf-main-637972a-windows-x64.zip。
- 依照 [AGENTS.md](AGENTS.md) 与 [CLAUDE.md](CLAUDE.md) 开展开发。旧开发交接可从提交 bfb71b9 中的 HANDOFF.md 查阅。

## 建议技能

- **img2threejs 2.0.1**。Windows 和 WSL Codex 已安装。使用角色重建流程。按新参考分别核对三视图、四个分支的识别细节和关键连接。
- **imagegen**。用户要求调整概念图时使用。
- **grill-with-docs**。用户调整职业设计范围，或开始决定如何接入训练房时使用。
