---
title: pi setup
description: Wire up the pi extension bridge from the bundled extension directory.
---

[pi](https://github.com/earendil-works/pi-coding-agent) has no declarative
hook config — it exposes a TypeScript extension API (`pi.on("event", ...)`).
The sidebar ships a small bridge extension that subscribes to pi's lifecycle
events and forwards them to the `hook.sh` wrapper.

## Extension bridge

### Link the extension file

Create pi's global extensions directory if it does not already exist, then
symlink the extension **file** (not the directory) into it. Linking the
single file lets the bridge coexist with any other extensions you have
installed:

```sh
mkdir -p ~/.pi/agent/extensions
ln -sf ~/.tmux/plugins/tmux-agent-sidebar/.pi/extensions/tmux-agent-sidebar.ts \
  ~/.pi/agent/extensions/tmux-agent-sidebar.ts
```

If you keep `tmux-agent-sidebar` in a different path, point the symlink at
that copy instead. The bridge resolves `hook.sh` relative to the real
(symlink-resolved) extension location, then falls back to the standard TPM
path and finally to a `tmux-agent-sidebar` binary on `PATH`.

### Reload pi

Restart pi, or run `/reload` in a running session, so it discovers the new
extension. Auto-discovered extensions support hot reload.

## Event mapping

| pi event | Sidebar event | Notes |
| --- | --- | --- |
| `session_start` | `session-start` | the `reason` (`startup` / `reload` / `new` / `resume` / `fork`) becomes the session source |
| `before_agent_start` | `user-prompt-submit` | carries the prompt text |
| `tool_execution_end` | `activity-log` | args are cached from `tool_execution_start` (the end event omits them) |
| `agent_settled` | `stop` | pi will not continue automatically |
| `session_shutdown` (reason `quit`) | `session-end` | `reload` / `new` / `resume` / `fork` are followed by a fresh `session_start` and need no teardown |

The quit event is delivered synchronously (`spawnSync`) because pi exits
right after `session_shutdown` handlers return — a fire-and-forget child
would lose its stdin payload when the event loop drains.

## Notes

- Tool names are normalized to the shared vocabulary (`bash` → `Bash`,
  `read` → `Read`, `write` → `Write`, `edit` → `Edit`, `grep` → `Grep`,
  `find` → `Glob`), and `path` is rewritten to `file_path` for label
  extraction.
- Hard kills (`kill -9`, terminal close) fire no hooks; the sidebar reaps
  those panes from its polling loop, the same teardown path used for Codex,
  OpenCode, and Hermes.
