use serde_json::{Map, Value};

use crate::event::{AgentEvent, EventAdapter};
use crate::tmux::HERMES_AGENT;
use crate::tool_name::CanonicalTool;

use super::{json_str, json_value_or_null, optional_str};

/// Adapter for [Hermes Agent](https://github.com/NousResearch/hermes-agent)
/// (Nous Research, Python).
///
/// Hermes has no `settings.json` hook table — shell hooks are declared in
/// `~/.hermes/config.yaml` under the `hooks:` block and receive a JSON
/// payload on stdin (see `agent/shell_hooks.py` upstream):
///
/// ```json
/// {
///   "hook_event_name": "post_tool_call",
///   "tool_name": "terminal",
///   "tool_input": {"command": "ls"},
///   "session_id": "sess_abc123",
///   "cwd": "/home/user/project",
///   "extra": { ...event-specific kwargs... }
/// }
/// ```
///
/// Event mapping (Hermes hook → internal event):
/// - `on_session_start` → `session-start` (once per new session)
/// - `pre_llm_call`     → `user-prompt-submit` (marks the pane running;
///   fires before every LLM call, so no prompt text is extracted)
/// - `post_tool_call`   → `activity-log`
/// - `on_session_end`   → `stop` (per-turn finalization — Hermes emits this
///   when a turn completes or is interrupted, which matches the granularity
///   of Claude's `Stop`)
/// - `pre_approval_request` → `notification` with wait_reason `permission`
///   (fires when a dangerous command needs an approval decision; the
///   subsequent `post_tool_call` flips the pane back to running)
/// - `subagent_start` / `subagent_stop` → `subagent-start` / `subagent-stop`
///
/// Hermes has no reliable process-exit hook for the interactive CLI
/// (`on_session_finalize` only fires in gateway flows), so pane teardown is
/// owned by the polling side in `tmux/query.rs`, same as Codex/OpenCode.
pub struct HermesAdapter;

/// Hermes tool IDs are lowercase snake_case (`terminal`, `read_file`, …)
/// but the internal label extractor in `src/cli/label.rs` keys off
/// Claude-style PascalCase names. Normalise here so the activity log and
/// its strategy table share a single vocabulary across agents.
fn normalize_tool_name(raw: &str) -> String {
    let canonical = match raw {
        "terminal" => CanonicalTool::Bash,
        "read_file" => CanonicalTool::Read,
        "write_file" => CanonicalTool::Write,
        "patch" => CanonicalTool::Edit,
        "search_files" => CanonicalTool::Grep,
        "web_search" => CanonicalTool::WebSearch,
        "web_extract" => CanonicalTool::WebFetch,
        "delegate_task" => CanonicalTool::Agent,
        other => return other.to_string(),
    };
    canonical.as_str().to_string()
}

/// Translate Hermes' tool arguments into the keys the Claude-style label
/// extractor expects. Hermes file tools use `path`; the label strategies
/// look for `file_path`. Keys are added alongside the originals rather
/// than replacing them so downstream consumers that want the raw payload
/// still see it.
fn normalize_tool_input(tool_name: &str, input: Value) -> Value {
    let Value::Object(mut map) = input else {
        return input;
    };
    let rewrites: &[(&str, &str)] = match tool_name {
        "Read" | "Write" | "Edit" => &[("path", "file_path")],
        _ => &[],
    };
    copy_keys(&mut map, rewrites);
    Value::Object(map)
}

fn copy_keys(map: &mut Map<String, Value>, pairs: &[(&str, &str)]) {
    for (src, dst) in pairs {
        if map.contains_key(*dst) {
            continue;
        }
        if let Some(value) = map.get(*src).cloned() {
            map.insert((*dst).to_string(), value);
        }
    }
}

/// Read a string from the payload's `extra` object (event-specific kwargs
/// that were not promoted to top-level payload keys by Hermes).
fn extra_str<'a>(val: &'a Value, key: &str) -> &'a str {
    val.get("extra")
        .and_then(|e| e.get(key))
        .and_then(|v| v.as_str())
        .unwrap_or("")
}

fn optional_extra_str(val: &Value, key: &str) -> Option<String> {
    let s = extra_str(val, key);
    if s.is_empty() { None } else { Some(s.into()) }
}

impl EventAdapter for HermesAdapter {
    fn parse(&self, event_name: &str, input: &Value) -> Option<AgentEvent> {
        match event_name {
            "session-start" => Some(AgentEvent::SessionStart {
                agent: HERMES_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                source: String::new(),
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "user-prompt-submit" => Some(AgentEvent::UserPromptSubmit {
                agent: HERMES_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                // `pre_llm_call` fires before every LLM call (including
                // mid-turn continuations), so no prompt text is attached;
                // the handler only uses the event to mark the pane running.
                prompt: String::new(),
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "stop" => Some(AgentEvent::Stop {
                agent: HERMES_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                last_message: String::new(),
                response: None,
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "notification" => Some(AgentEvent::Notification {
                agent: HERMES_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                wait_reason: "permission".into(),
                meta_only: false,
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "activity-log" => {
                let raw_name = json_str(input, "tool_name");
                if raw_name.is_empty() {
                    return None;
                }
                let tool_name = normalize_tool_name(raw_name);
                let tool_input =
                    normalize_tool_input(&tool_name, json_value_or_null(input, "tool_input"));
                // `post_tool_call` carries the outcome in `extra`
                // (`result`, `status`, `error_message`, `duration_ms`).
                let tool_response = match input.get("extra") {
                    Some(extra) if extra.is_object() => extra.clone(),
                    _ => Value::Null,
                };
                Some(AgentEvent::ActivityLog {
                    tool_name,
                    tool_input,
                    tool_response,
                })
            }
            "subagent-start" => Some(AgentEvent::SubagentStart {
                agent_type: extra_str(input, "child_role").into(),
                agent_id: optional_extra_str(input, "child_subagent_id")
                    .or_else(|| optional_extra_str(input, "child_session_id")),
            }),
            "subagent-stop" => Some(AgentEvent::SubagentStop {
                agent_type: extra_str(input, "child_role").into(),
                agent_id: optional_extra_str(input, "child_subagent_id")
                    .or_else(|| optional_extra_str(input, "child_session_id")),
                last_message: extra_str(input, "child_summary").into(),
                transcript_path: String::new(),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_start() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "session-start",
                &json!({
                    "hook_event_name": "on_session_start",
                    "session_id": "sess_1",
                    "cwd": "/tmp/project",
                    "extra": {"model": "claude-sonnet-4-20250514", "platform": "cli"}
                }),
            )
            .unwrap();
        match event {
            AgentEvent::SessionStart {
                agent,
                cwd,
                session_id,
                ..
            } => {
                assert_eq!(agent, "hermes");
                assert_eq!(cwd, "/tmp/project");
                assert_eq!(session_id, Some("sess_1".into()));
            }
            other => panic!("expected SessionStart, got {:?}", other),
        }
    }

    #[test]
    fn user_prompt_submit_marks_running_without_prompt() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "user-prompt-submit",
                &json!({"cwd": "/tmp", "session_id": "s"}),
            )
            .unwrap();
        match event {
            AgentEvent::UserPromptSubmit { agent, prompt, .. } => {
                assert_eq!(agent, "hermes");
                assert!(prompt.is_empty());
            }
            other => panic!("expected UserPromptSubmit, got {:?}", other),
        }
    }

    #[test]
    fn stop_from_on_session_end() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "stop",
                &json!({
                    "cwd": "/tmp",
                    "session_id": "s",
                    "extra": {"completed": true, "interrupted": false}
                }),
            )
            .unwrap();
        match event {
            AgentEvent::Stop {
                agent, response, ..
            } => {
                assert_eq!(agent, "hermes");
                assert!(response.is_none());
            }
            other => panic!("expected Stop, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_normalizes_terminal_to_bash() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "tool_name": "terminal",
                    "tool_input": {"command": "cargo build"},
                    "extra": {"result": "ok", "status": "ok", "duration_ms": 42}
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog {
                tool_name,
                tool_input,
                tool_response,
            } => {
                assert_eq!(tool_name, "Bash");
                assert_eq!(tool_input["command"], "cargo build");
                assert_eq!(tool_response["status"], "ok");
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_rewrites_path_to_file_path() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "tool_name": "read_file",
                    "tool_input": {"path": "/tmp/a.rs"}
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog {
                tool_name,
                tool_input,
                ..
            } => {
                assert_eq!(tool_name, "Read");
                assert_eq!(tool_input["file_path"], "/tmp/a.rs");
                // Original key preserved alongside the rewrite.
                assert_eq!(tool_input["path"], "/tmp/a.rs");
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_requires_tool_name() {
        let adapter = HermesAdapter;
        assert!(adapter.parse("activity-log", &json!({})).is_none());
        assert!(
            adapter
                .parse("activity-log", &json!({"tool_input": {"command": "ls"}}))
                .is_none()
        );
    }

    #[test]
    fn subagent_events_read_extra_fields() {
        let adapter = HermesAdapter;
        let start = adapter
            .parse(
                "subagent-start",
                &json!({
                    "extra": {
                        "child_role": "researcher",
                        "child_subagent_id": "sub-1",
                        "child_goal": "survey the codebase"
                    }
                }),
            )
            .unwrap();
        match start {
            AgentEvent::SubagentStart {
                agent_type,
                agent_id,
            } => {
                assert_eq!(agent_type, "researcher");
                assert_eq!(agent_id, Some("sub-1".into()));
            }
            other => panic!("expected SubagentStart, got {:?}", other),
        }

        let stop = adapter
            .parse(
                "subagent-stop",
                &json!({
                    "extra": {
                        "child_role": "researcher",
                        "child_subagent_id": "sub-1",
                        "child_summary": "found 3 call sites"
                    }
                }),
            )
            .unwrap();
        match stop {
            AgentEvent::SubagentStop {
                agent_type,
                agent_id,
                last_message,
                ..
            } => {
                assert_eq!(agent_type, "researcher");
                assert_eq!(agent_id, Some("sub-1".into()));
                assert_eq!(last_message, "found 3 call sites");
            }
            other => panic!("expected SubagentStop, got {:?}", other),
        }
    }

    #[test]
    fn notification_from_pre_approval_request() {
        let adapter = HermesAdapter;
        let event = adapter
            .parse(
                "notification",
                &json!({
                    "cwd": "/tmp",
                    "session_id": "s",
                    "extra": {"command": "rm -rf build/", "surface": "cli"}
                }),
            )
            .unwrap();
        match event {
            AgentEvent::Notification {
                agent,
                wait_reason,
                meta_only,
                ..
            } => {
                assert_eq!(agent, "hermes");
                assert_eq!(wait_reason, "permission");
                assert!(!meta_only);
            }
            other => panic!("expected Notification, got {:?}", other),
        }
    }

    #[test]
    fn ignores_unknown_events() {
        let adapter = HermesAdapter;
        assert!(adapter.parse("session-end", &json!({})).is_none());
        assert!(adapter.parse("permission-denied", &json!({})).is_none());
        assert!(adapter.parse("cwd-changed", &json!({})).is_none());
        assert!(adapter.parse("stop-failure", &json!({})).is_none());
        assert!(adapter.parse("task-created", &json!({})).is_none());
        assert!(adapter.parse("worktree-create", &json!({})).is_none());
    }
}
