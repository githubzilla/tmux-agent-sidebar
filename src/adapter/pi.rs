use serde_json::{Map, Value};

use crate::event::{AgentEvent, EventAdapter};
use crate::tmux::PI_AGENT;
use crate::tool_name::CanonicalTool;

use super::{json_str, json_value_or_null, optional_str};

/// Adapter for the [pi coding agent](https://github.com/earendil-works/pi-coding-agent).
///
/// Pi has no declarative hook config — it exposes a TypeScript extension API
/// (`pi.on("event", handler)`). The bridge extension bundled at
/// `.pi/extensions/tmux-agent-sidebar.ts` subscribes to pi's lifecycle
/// events and pipes JSON payloads into `hook.sh pi <event>` on stdin,
/// mirroring the OpenCode plugin bridge.
///
/// Event mapping (pi extension event → internal event):
/// - `session_start`       → `session-start` (reason becomes `source`)
/// - `session_shutdown`    → `session-end` (bridge only sends reason `quit`;
///   `reload` / `new` / `resume` / `fork` are followed by a fresh
///   `session_start`, which resets pane state on its own)
/// - `before_agent_start`  → `user-prompt-submit` (carries the prompt text)
/// - `agent_settled`       → `stop` (pi will not continue automatically)
/// - `tool_execution_end`  → `activity-log` (args cached from
///   `tool_execution_start` by the bridge, since the end event omits them)
///
/// `session_shutdown` covers graceful quits; hard kills leave stale pane
/// metadata behind, so pi joins Codex/OpenCode/Hermes in the polling-side
/// teardown path in `tmux/query.rs`. The process comm is `pi`, so
/// `tree_has_agent` detection works unchanged.
pub struct PiAdapter;

/// Pi tool IDs are lowercase (`read`, `bash`, …) but the internal label
/// extractor in `src/cli/label.rs` keys off Claude-style PascalCase names.
/// Normalise here so the activity log and its strategy table share a single
/// vocabulary across agents.
fn normalize_tool_name(raw: &str) -> String {
    let canonical = match raw {
        "bash" => CanonicalTool::Bash,
        "read" => CanonicalTool::Read,
        "write" => CanonicalTool::Write,
        "edit" => CanonicalTool::Edit,
        "grep" => CanonicalTool::Grep,
        "find" => CanonicalTool::Glob,
        other => return other.to_string(),
    };
    canonical.as_str().to_string()
}

/// Translate pi's tool arguments into the keys the Claude-style label
/// extractor expects. Pi file tools use `path`; the label strategies look
/// for `file_path`. Keys are added alongside the originals rather than
/// replacing them so downstream consumers that want the raw payload still
/// see it.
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

impl EventAdapter for PiAdapter {
    fn parse(&self, event_name: &str, input: &Value) -> Option<AgentEvent> {
        match event_name {
            "session-start" => Some(AgentEvent::SessionStart {
                agent: PI_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                source: json_str(input, "source").into(),
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "session-end" => Some(AgentEvent::SessionEnd {
                end_reason: json_str(input, "end_reason").into(),
            }),
            "user-prompt-submit" => Some(AgentEvent::UserPromptSubmit {
                agent: PI_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                prompt: json_str(input, "prompt").into(),
                worktree: None,
                agent_id: None,
                session_id: optional_str(input, "session_id"),
            }),
            "stop" => Some(AgentEvent::Stop {
                agent: PI_AGENT.into(),
                cwd: json_str(input, "cwd").into(),
                permission_mode: String::new(),
                last_message: json_str(input, "last_message").into(),
                response: None,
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
                Some(AgentEvent::ActivityLog {
                    tool_name,
                    tool_input,
                    tool_response: json_value_or_null(input, "tool_response"),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_start_carries_source() {
        let adapter = PiAdapter;
        let event = adapter
            .parse(
                "session-start",
                &json!({"cwd": "/tmp/project", "session_id": "s1", "source": "startup"}),
            )
            .unwrap();
        match event {
            AgentEvent::SessionStart {
                agent,
                cwd,
                source,
                session_id,
                ..
            } => {
                assert_eq!(agent, "pi");
                assert_eq!(cwd, "/tmp/project");
                assert_eq!(source, "startup");
                assert_eq!(session_id, Some("s1".into()));
            }
            other => panic!("expected SessionStart, got {:?}", other),
        }
    }

    #[test]
    fn session_end() {
        let adapter = PiAdapter;
        let event = adapter
            .parse("session-end", &json!({"end_reason": "quit"}))
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::SessionEnd {
                end_reason: "quit".into()
            }
        );
    }

    #[test]
    fn user_prompt_submit_with_prompt() {
        let adapter = PiAdapter;
        let event = adapter
            .parse(
                "user-prompt-submit",
                &json!({"cwd": "/tmp", "session_id": "s", "prompt": "fix the bug"}),
            )
            .unwrap();
        match event {
            AgentEvent::UserPromptSubmit { agent, prompt, .. } => {
                assert_eq!(agent, "pi");
                assert_eq!(prompt, "fix the bug");
            }
            other => panic!("expected UserPromptSubmit, got {:?}", other),
        }
    }

    #[test]
    fn stop_from_agent_settled() {
        let adapter = PiAdapter;
        let event = adapter
            .parse("stop", &json!({"cwd": "/tmp", "session_id": "s"}))
            .unwrap();
        match event {
            AgentEvent::Stop {
                agent, response, ..
            } => {
                assert_eq!(agent, "pi");
                assert!(response.is_none());
            }
            other => panic!("expected Stop, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_normalizes_bash() {
        let adapter = PiAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "tool_name": "bash",
                    "tool_input": {"command": "cargo test"},
                    "tool_response": {"result": "ok", "isError": false}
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
                assert_eq!(tool_input["command"], "cargo test");
                assert_eq!(tool_response["isError"], false);
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_rewrites_path_to_file_path() {
        let adapter = PiAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({"tool_name": "read", "tool_input": {"path": "/tmp/a.rs"}}),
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
    fn activity_log_maps_find_to_glob() {
        let adapter = PiAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({"tool_name": "find", "tool_input": {"pattern": "**/*.rs"}}),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog { tool_name, .. } => assert_eq!(tool_name, "Glob"),
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_requires_tool_name() {
        let adapter = PiAdapter;
        assert!(adapter.parse("activity-log", &json!({})).is_none());
    }

    #[test]
    fn ignores_unknown_events() {
        let adapter = PiAdapter;
        assert!(adapter.parse("notification", &json!({})).is_none());
        assert!(adapter.parse("permission-denied", &json!({})).is_none());
        assert!(adapter.parse("cwd-changed", &json!({})).is_none());
        assert!(adapter.parse("stop-failure", &json!({})).is_none());
        assert!(
            adapter
                .parse("subagent-start", &json!({"agent_type": "X"}))
                .is_none()
        );
        assert!(adapter.parse("task-created", &json!({})).is_none());
        assert!(adapter.parse("worktree-create", &json!({})).is_none());
    }
}
