# CLAUDE.md — PawChan

本项目以 `AGENTS.md` 作为跨工具单一真相源，请严格遵循以下导入内容：

@AGENTS.md

## Claude Code 专属提醒

1. **禁止沿用上游自动推送/发版习惯**：本仓库是 `Kokoro-Engine` 的 PawChan 魔改分支，**严禁** commit 后自动 `git push`、打 tag、执行 `/tauri-release` 或创建 GitHub Release；任何远端写操作必须先获得用户明确授权。
2. **开局只读三件套**：除上方自动加载的 `AGENTS.md` 外，接手任务先读 `plans/SPEC.md` 与 `plans/CURRENT.md`，按需再翻 `docs/pawchan/` 或上游 `docs/`。
3. **禁止触碰本机真实 Claude Code 配置**：调试或验证 Harness Hook 时，一律通过临时 `--settings` 与 `CLAUDE_CONFIG_DIR` 隔离，绝不修改用户真实的 `~/.claude/settings.json`。
