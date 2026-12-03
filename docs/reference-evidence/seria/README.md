# 赛丽亚 · DNF 70 版角色参考

[总览图](overview.png) 汇集 1 张官方对话立绘与 6 张全身精灵图。单张 PNG 保留解码后的原始像素、透明通道和画布尺寸。总览通过最近邻插值放大原图。

| 图像 | 原始尺寸 | NPK | IMG 条目 | 帧号 |
| --- | --- | --- | --- | ---: |
| [对话立绘](frames/dialogue-portrait.png) | 171 × 212 | `sprite_interface.NPK` | `sprite/interface/npc_dialog_face.img` | 1 |
| [城镇正面](frames/town-front.png) | 56 × 111 | `sprite_map_npc.NPK` | `sprite/map/npc/npc_se.img` | 0 |
| [斜前方](frames/oblique-front.png) | 45 × 98 | `sprite_monster_event_seria.NPK` | `sprite/monster/event/seria/seria_body.img` | 178 |
| [近侧面](frames/near-profile.png) | 36 × 111 | `sprite_monster_abnova.NPK` | `sprite/monster/abnova/seria.img` | 0 |
| [背面动作](frames/back-action.png) | 39 × 108 | `sprite_monster_event_seria.NPK` | `sprite/monster/event/seria/seria_body.img` | 43 |
| [斜背面动作](frames/back-oblique.png) | 58 × 88 | `sprite_monster_event_seria.NPK` | `sprite/monster/event/seria/seria_body.img` | 136 |
| [背身动作，两靴可见](frames/back-wide-stance.png) | 63 × 84 | `sprite_monster_event_seria.NPK` | `sprite/monster/event/seria/seria_body.img` | 74 |

全部帧来自本地客户端 `ImagePacks2_70`，帧号从 0 起。城镇正面帧与 项目的赛丽亚房间图集（`assets/seriaroom.png`） 中的城镇站姿采用同一原件。

建模时用立绘核对头脸和领口，用城镇站姿核对全身比例，用近侧面观察服装厚度。三张背身图保留原动作姿势，适合观察背部、裙摆与靴子。素材缺少中立站姿背面、顶视和底视。
