/**
 * tmux-agent-sidebar bridge for the pi coding agent.
 *
 * Install by symlinking this single file into pi's global extensions
 * directory (it coexists with any other extensions you have):
 *
 *   mkdir -p ~/.pi/agent/extensions
 *   ln -sf ~/.tmux/plugins/tmux-agent-sidebar/.pi/extensions/tmux-agent-sidebar.ts \
 *     ~/.pi/agent/extensions/tmux-agent-sidebar.ts
 *
 * Then restart pi (or run /reload).
 *
 * Pi has no declarative hook config; extensions subscribe to lifecycle
 * events via `pi.on(...)`. This bridge forwards the events the sidebar
 * understands to the `hook.sh` wrapper (or the bare binary on PATH as a
 * fallback), piping a small JSON payload on stdin — the same contract the
 * Claude Code / Codex / Hermes hooks use.
 */
import { spawn, spawnSync } from "node:child_process";
import { existsSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const resolveHookScript = (): string | null => {
  // import.meta.url may point at the symlink in ~/.pi/agent/extensions;
  // resolve to the real file inside the plugin checkout before walking up.
  let selfPath = fileURLToPath(import.meta.url);
  try {
    selfPath = realpathSync(selfPath);
  } catch {
    // Keep the unresolved path — the walk below simply won't find hook.sh.
  }
  let dir = dirname(selfPath);
  for (let i = 0; i < 4; i += 1) {
    const candidate = resolve(dir, "hook.sh");
    if (existsSync(candidate)) {
      return candidate;
    }
    const parent = dirname(dir);
    if (parent === dir) {
      break;
    }
    dir = parent;
  }
  // TPM installs land in a fixed location; cover the case where this file
  // was copied (not symlinked) out of the plugin directory.
  const tpmCandidate = resolve(
    homedir(),
    ".tmux/plugins/tmux-agent-sidebar/hook.sh",
  );
  return existsSync(tpmCandidate) ? tpmCandidate : null;
};

const HOOK_COMMAND = (() => {
  const hookScript = resolveHookScript();
  return hookScript
    ? { cmd: "bash", prefix: [hookScript, "pi"] }
    : { cmd: "tmux-agent-sidebar", prefix: ["hook", "pi"] };
})();

// Fire-and-forget: hook payloads must never slow down or break the agent.
// The child is unref'd so pi's event loop never waits on it.
const hook = (eventName: string, payload: unknown) => {
  try {
    const child = spawn(HOOK_COMMAND.cmd, [...HOOK_COMMAND.prefix, eventName], {
      stdio: ["pipe", "ignore", "ignore"],
    });
    child.on("error", () => {});
    child.stdin.on("error", () => {});
    child.stdin.end(JSON.stringify(payload));
    child.unref();
  } catch {
    // Pi should keep running even if the bridge or the sidebar binary is
    // unavailable.
  }
};

// Synchronous variant for `session_shutdown`: pi exits right after the
// handlers return, and an unref'd async child loses its stdin payload when
// the event loop drains. Blocking for the ~10–40ms the wrapper needs is
// invisible during process teardown and guarantees delivery.
const hookSync = (eventName: string, payload: unknown) => {
  try {
    spawnSync(HOOK_COMMAND.cmd, [...HOOK_COMMAND.prefix, eventName], {
      input: JSON.stringify(payload),
      stdio: ["pipe", "ignore", "ignore"],
      timeout: 5000,
    });
  } catch {
    // Same failure tolerance as the async path.
  }
};

export default function (pi: ExtensionAPI) {
  // `tool_execution_end` does not carry the tool arguments, so cache them
  // from `tool_execution_start` keyed by toolCallId. The map is bounded —
  // entries are deleted on completion; a pathological leak is capped by
  // dropping the oldest entries.
  const pendingToolArgs = new Map<string, unknown>();

  pi.on("session_start", async (event, ctx) => {
    hook("session-start", {
      cwd: ctx.cwd,
      session_id: ctx.sessionManager.getSessionId(),
      source: event.reason,
    });
  });

  pi.on("session_shutdown", async (event) => {
    // Only a real quit tears the pane down. "reload" / "new" / "resume" /
    // "fork" are followed by a fresh session_start, which resets pane state
    // on its own — sending session-end here would briefly blank the pane.
    if (event.reason === "quit") {
      hookSync("session-end", { end_reason: "quit" });
    }
  });

  pi.on("before_agent_start", async (event, ctx) => {
    hook("user-prompt-submit", {
      cwd: ctx.cwd,
      session_id: ctx.sessionManager.getSessionId(),
      prompt: event.prompt,
    });
  });

  pi.on("agent_settled", async (_event, ctx) => {
    hook("stop", {
      cwd: ctx.cwd,
      session_id: ctx.sessionManager.getSessionId(),
      last_message: "",
    });
  });

  pi.on("tool_execution_start", async (event) => {
    if (pendingToolArgs.size > 1000) {
      pendingToolArgs.clear();
    }
    pendingToolArgs.set(event.toolCallId, event.args ?? null);
  });

  pi.on("tool_execution_end", async (event) => {
    const args = pendingToolArgs.get(event.toolCallId) ?? null;
    pendingToolArgs.delete(event.toolCallId);
    hook("activity-log", {
      tool_name: event.toolName ?? "",
      tool_input: args ?? {},
      tool_response: {
        result: event.result ?? null,
        isError: event.isError === true,
      },
    });
  });
}
