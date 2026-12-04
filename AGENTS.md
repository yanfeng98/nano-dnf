# nano-dnf — Agent 规范入口

本项目完整协作约定与收工判据以 [CLAUDE.md](CLAUDE.md) 为单一事实源，领域术语以 [GLOSSARY.md](GLOSSARY.md) 为准。

## `.NPK` 客户端原件优先（硬规则）

- **能用客户端 `.NPK` 原件就必须用原件**：凡涉及角色、NPC、场景布景、UI、状态/受击/死亡/技能特效及 `Music/` / `SoundPacks*` 音频，修改前先穷举本地客户端（`/mnt/c/dnf/地下城与勇士/ImagePacks2_70` 与 `ImagePacks2`）；只要存在对应原件，一律通过 `assets/import_dnf_*.py` 提取烘焙使用，以客户端原件取代手绘图形或占位资源。
- **回退条件**：仅在穷举确认本地客户端确无对应 60/70 原件时，才按 `docs/adr/0074-1to1-dnf-fidelity-and-asset-fallback.md` 从参考录像精抠或 1:1 重建。

## 独立 Worktree 开发、自动合并与本地构建（收工习惯）

- **一律在独立 `git worktree` 上开发**：凡开始任何功能开发、缺陷修复或资源改动，必须先从最新 `main` 创建新的独立 `git worktree` 与特性分支（如 `git worktree add ../nano-dnf-wt-<topic> -b fix/<topic>`），所有编辑、校验与提交均在该 worktree 内完成，不直接在主工作区 `main` 上修改代码。
- **自动合并进 `main` 并删除 worktree**：在 worktree 特性分支上完成修复并通过全量校验（`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings` 与测试）后，无需再额外停下来询问，直接无冲突合并回本地 `main` 分支，并立即删除已合并的 worktree（`git worktree remove <path>`）与临时分支（`git branch -d <branch>`）。
- **自动构建 Windows 可玩包与运行时资源白名单（严禁打包多余资源）**：合并进 `main` 后，立即执行 `cd rust && cargo zigbuild --release --target x86_64-pc-windows-gnu -p nano-dnf` 编译最新 `nano-dnf.exe`，更新 `dist/nano-dnf-windows/nano-dnf.exe` 与 `dist/nano-dnf-windows/README.md`，并**必须通过 `python3 scripts/sync-runtime-assets.py dist/nano-dnf-windows/assets` 同步运行时 `assets/`**（与 `.github/workflows/release.yml` 共用同一份 Rust 源码运行期白名单）。
  - **硬性禁令**：严禁整目录拷贝 `assets/`（如 `cp -r assets/`）到 `dist/nano-dnf-windows/assets/`，严禁将 `assets/dnf_src/`、导入脚本、调试/预览/候选图集（`*-reference.png`、`dnf_effect_*`、`dnf_skillicon_atlas.png` 等）或未被 Rust 运行时加载的任何图片/音频打入最终分发目录或安装包。
  - **收工体积核验**：每次同步后必须执行 `du -sh dist/nano-dnf-windows/ dist/nano-dnf-windows/assets/` 确认最终包体积正常（仅含 `nano-dnf.exe`、`README.md` 与白名单运行时资源，无任何冗余大目录）。

## 打 tag 与自动发布

- **七段版本说明模板**：每次发版必须使用 annotated tag（`git tag -a v0.0.x`），严格遵循 [CLAUDE.md](CLAUDE.md) 中的七段版本说明模板（标题 / 简介 / 运行与发布说明 / 自上版以来的变更 / 实跑验证数字 / 提交列表 / 已知未完）。修改已有标签时须先删远端再重推（`git push origin :refs/tags/v0.0.x`）。
- **推送 `v*` 标签自动发布 Windows 便携包**：推送任意以 `v` 开头的标签到远端（`git push origin v*`）会自动触发 [.github/workflows/release.yml](.github/workflows/release.yml)，在 `windows-latest` 上编译 `nano-dnf.exe`、打包 `nano-dnf-windows-x86_64-<tag>.zip`（含 `nano-dnf.exe`、`README.md` 与运行时 `assets/`），并以 tag 正文作为 Release Notes 自动发布到 GitHub Releases（仅本地打标或非 `v*` 标签不会触发；也支持在 Actions 页面手动 `workflow_dispatch`）。
- **发布后核对 Release 正文 = tag 注释**：`release.yml` 用 `git tag -l --format="%(contents)" <tag>` 取正文；CI 的 checkout 可能把 tag 解析成轻量 tag，取到的是最后一条提交信息，于是 Release 正文只剩一行 commit 标题（tag 注释本身没坏）。发版后必须用 GitHub API（`/releases/tags/<tag>` 的 `body`）或 `gh release view <tag> --json body` 核对：正文以 `v0.0.x — ...` 开头、含七段，且与 `git tag -l --format='%(contents)' <tag>` 逐字一致。
- **Release 正文修正（不动提交/工作区）**：若正文不一致，先 `git tag -l --format='%(contents)' <tag> > /tmp/notes.md` 取回注释，再 `gh release edit <tag> --notes-file /tmp/notes.md`。本机没有 `gh` 登录时，可临时推一个只含一次性 workflow 的分支，在 CI 里用 `GITHUB_TOKEN` 执行同一条 `gh release edit`；workflow 里先 `git fetch --force origin refs/tags/<tag>:refs/tags/<tag>` 再取 `%(contents)`，绕开 checkout 的轻量 tag 问题。跑完删除临时分支；临时提交可用临时 `GIT_INDEX_FILE` + `git commit-tree` 生成，不碰主工作区。

## 最终交付物入库

- 交付项目的最终模型、图像、预览或其他文件时，将可用成品、可继续编辑的源文件和所需依赖放进仓库的对应目录。将临时输出目录用于预览和中间文件。
- 新增或更新角色、怪物和副本的 3D 素材时，按[3D 素材目录](docs/3d-assets/README.md)落盘，并更新对应入口。
- 收工前确认最终文件已纳入 Git 提交，回复时给出仓库路径和提交号。

## 文档和参考素材清理

- **默认删除**：清理 `docs/` 时，直接删除已被替代且无独立信息的草稿、旧待办、重复截图和可重生成的中间产物。需要追溯的旧版本可从 Git 历史找回。
- **按需归档**：仅将仍有独立价值的历史决策、原始证据或难以重现的测量记录归档。仍供现行文档或脚本使用的内容放在使用处。
- **验证引用**：删除或移动前，检查文档、清单和脚本的引用，包括按前缀或时间戳拼出的文件名。清理后验证相关链接和脚本输入。

## 参考指针

- 领域术语与口径：[GLOSSARY.md](GLOSSARY.md)
- 完整开发规范、客户端路径、录像规范与收工判据：[CLAUDE.md](CLAUDE.md)
- 最新交接状态：[CODEX_HANDOFF.md](CODEX_HANDOFF.md)
- Rust 模块映射与架构决策：[rust/MAP.md](rust/MAP.md)、[rust/DECISIONS.md](rust/DECISIONS.md)
