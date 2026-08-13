---
title: Hermes setup
description: Wire up Hermes Agent shell hooks so the sidebar can track its panes.
---

[Hermes Agent](https://github.com/NousResearch/hermes-agent) (Nous Research)
supports shell-script hooks natively: each `hooks:` entry in
`~/.hermes/config.yaml` runs a command with a JSON payload on stdin, which is
exactly the contract the sidebar's `hook.sh` wrapper implements.

## Steps

1. Add the hook entries to `~/.hermes/config.yaml`:

   ```yaml
   hooks:
     on_session_start:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes session-start"
     pre_llm_call:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes user-prompt-submit"
     post_tool_call:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes activity-log"
     pre_approval_request:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes notification"
     on_session_end:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes stop"
     subagent_start:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes subagent-start"
     subagent_stop:
       - command: "~/.tmux/plugins/tmux-agent-sidebar/hook.sh hermes subagent-stop"
   ```

   If you keep `tmux-agent-sidebar` in a different path, point the commands at
   that copy instead.

2. Approve the hooks. Hermes prompts once per `(event, command)` pair on a
   TTY and persists the decision to `~/.hermes/shell-hooks-allowlist.json`.
   To skip the prompts, either start Hermes with `--accept-hooks`, export
   `HERMES_ACCEPT_HOOKS=1`, or add to `~/.hermes/config.yaml`:

   ```yaml
   hooks_auto_accept: true
   ```

3. Start (or restart) Hermes inside a tmux pane. The pane appears in the
   sidebar as soon as the first hook fires.

## Notes

- Hermes emits `on_session_end` once per turn (completed or interrupted), so
  the pane flips between `running` and `idle` the same way it does for
  Claude Code.
- The interactive CLI has no reliable process-exit hook
  (`on_session_finalize` only fires in gateway flows), so the sidebar reaps
  exited Hermes panes from its polling loop — the same teardown path used
  for Codex and OpenCode.
