---
title: pi
description: What the sidebar shows for pi panes, and how the extension bridge maps its events.
---

[pi](https://github.com/earendil-works/pi-coding-agent) works with the
sidebar through a TypeScript extension bridge, so the visible surface is
similar to OpenCode but with prompt text included.

## What you get

### Status and prompts

- Live status from `session_start` / `before_agent_start` / `agent_settled`
- Prompt text from `before_agent_start`
- Elapsed time since the last prompt
- Graceful quit teardown from `session_shutdown`

### Activity log

- Tool calls recorded from `tool_execution_end`, with pi tool names
  normalized to the shared vocabulary (`bash` → `Bash`, `read` → `Read`,
  `write` → `Write`, `edit` → `Edit`, `grep` → `Grep`, `find` → `Glob`)

### Git

- Branch display from the pane's `cwd`

## What is not available

| Feature                     | Why |
| --------------------------- | --- |
| Response text display (`▷ ...`) | `agent_settled` carries no message text |
| Waiting status + wait reason | pi has no permission-prompt lifecycle event |
| Permission badge            | pi does not expose Claude-style permission modes |
| Background shell state      | pi does not report a background flag through tool events |
| Task progress counter       | pi does not emit task-progress events |
| Sub-agent tree              | pi does not emit sub-agent lifecycle events |
| Worktree lifecycle tracking | pi does not emit `WorktreeCreate` / `WorktreeRemove` |

## Setup

Wire the extension bridge from [pi setup](/tmux-agent-sidebar/getting-started/pi/).
