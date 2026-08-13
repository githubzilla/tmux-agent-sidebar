---
title: Hermes
description: What the sidebar shows for Hermes Agent panes, and how its shell hooks map to sidebar events.
---

[Hermes Agent](https://github.com/NousResearch/hermes-agent) works with the
sidebar through its native shell-hook bridge (`hooks:` in
`~/.hermes/config.yaml`), so no plugin file is needed.

## What you get

### Status and activity

- Live status from `on_session_start` / `pre_llm_call` / `on_session_end`
- Elapsed time since the last LLM call
- Activity log entries from `post_tool_call`, with Hermes tool names
  normalized to the shared vocabulary (`terminal` → `Bash`,
  `read_file` → `Read`, `write_file` → `Write`, `patch` → `Edit`,
  `search_files` → `Grep`, `web_search` → `WebSearch`,
  `web_extract` → `WebFetch`, `delegate_task` → `Agent`)

### Attention cues

- Waiting status + `permission` wait reason from `pre_approval_request`
- Desktop alerts when an approval is required, and when a turn completes

### Sub-agents

- Sub-agent tree from `subagent_start` / `subagent_stop` (delegate tasks)

### Git

- Branch display from the pane's `cwd`

## What is not available

| Feature                     | Why |
| --------------------------- | --- |
| Prompt text display         | `pre_llm_call` fires before every LLM call, not once per user prompt, so no prompt text is attached |
| Response text display (`▷ ...`) | `on_session_end` does not carry the final message text |
| Permission badge            | Hermes does not expose Claude-style permission modes in its hook payloads |
| Background shell state      | Hermes does not report a background flag through `post_tool_call` |
| Task progress counter       | Hermes does not emit task-progress hooks |
| Worktree lifecycle tracking | Hermes does not emit `WorktreeCreate` / `WorktreeRemove` |

## Setup

Wire the shell hooks from [Hermes setup](/tmux-agent-sidebar/getting-started/hermes/).
