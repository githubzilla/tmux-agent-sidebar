---
title: Agent support overview
description: What the sidebar shows for Claude Code, Codex, OpenCode, Hermes, and pi, side by side.
---

Claude Code, Codex, OpenCode, Hermes, and pi work with the sidebar, but they expose different sets of hooks — so the sidebar's surface area is narrower for Codex, OpenCode, Hermes, and pi than it is for Claude Code.

## Feature support by agent

| Feature                                  | Claude Code | Codex        | OpenCode     | Hermes       | pi           | Notes                                                                                                                           |
| ---------------------------------------- | ----------- | ------------ | ------------ | ------------ | ------------ | ------------------------------------------------------------------------------------------------------------------------------- |
| Base status tracking                    | ✓           | ✓            | ✓            | ✓            | ✓            | Covers `running`, `idle`, and `error`; `waiting` and `background` depend on agent-specific hooks                                |
| Prompt text display                      | ✓           | ✓            | ✓            | —            | ✓            | Saved from `UserPromptSubmit`; Hermes' `pre_llm_call` fires per LLM call, so no prompt text is attached                        |
| Response text display (`▷ ...`)          | ✓           | ✓            | ✓            | —            | —            | Populated from the `Stop` payload; Hermes' `on_session_end` and pi's `agent_settled` carry no message text                     |
| Background shell state                   | ✓           | —            | —            | —            | —            | Claude Bash tools can report `run_in_background`; the other agents do not currently document a background Bash flag             |
| Waiting status + wait reason             | ✓           | —            | ✓            | ✓            | —            | OpenCode maps permission prompts to waiting notifications; Hermes maps `pre_approval_request`; Claude also has `Notification`, `PermissionDenied`, and `TeammateIdle` |
| API failure reason display               | ✓           | —            | ✓            | —            | —            | `StopFailure` is wired only for Claude and OpenCode                                                                             |
| Permission badge                         | ✓ (`plan` / `edit` / `auto` / `!`) | ✓ (`auto` / `!` only) | — | — | — | Codex badges are inferred from process arguments; OpenCode, Hermes, and pi do not expose permission modes                      |
| Git branch display                       | ✓           | ✓            | ✓            | ✓            | ✓            | Uses the pane `cwd`; Claude updates dynamically via `CwdChanged`                                                                |
| Elapsed time                             | ✓           | ✓            | ✓            | ✓            | ✓            | Since the last prompt                                                                                                            |
| Task progress                            | ✓           | —            | —            | —            | —            | Requires `PostToolUse`; Codex fires `PostToolUse` only for `Bash`, and OpenCode, Hermes, and pi do not surface task progress   |
| Task lifecycle notifications             | ✓           | ✓ (`Stop` only) | ✓         | ✓            | ✓ (`Stop` only) | `Stop` desktop notifications fire for all five. `Notification`, `TaskCompleted`, `StopFailure`, and `PermissionDenied` vary. |
| Sub-agent display                        | ✓           | —            | —            | ✓            | —            | Requires `SubagentStart` / `SubagentStop`; Hermes emits them for delegate tasks                                                |
| Activity log                             | ✓           | ✓ (Bash only) | ✓            | ✓            | ✓            | Codex's `PostToolUse` fires only for `Bash`; OpenCode records the tool events the plugin bridge receives; Hermes records `post_tool_call`; pi records `tool_execution_end` |
| Worktree lifecycle tracking              | ✓           | —            | —            | —            | —            | Requires `WorktreeCreate` / `WorktreeRemove`                                                                                     |
