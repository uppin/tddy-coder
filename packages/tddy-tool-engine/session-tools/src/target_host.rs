//! The host a tool's target runs on, as its arguments name it.

use serde_json::Value;

/// The argument every project-home target tool takes to name the host its target runs on. Empty or
/// absent is this host.
pub const TARGET_DAEMON_INSTANCE_ID: &str = "daemon_instance_id";

/// The host `args_json` names in [`TARGET_DAEMON_INSTANCE_ID`], or `None` for this host (the
/// argument absent or empty, or `args_json` not an object).
pub fn target_daemon_instance_id(args_json: &str) -> Option<String> {
    let args: Value = serde_json::from_str(args_json).ok()?;
    let host = args.get(TARGET_DAEMON_INSTANCE_ID)?.as_str()?.trim();
    (!host.is_empty()).then(|| host.to_string())
}

/// `args_json` aimed at `codebase` instead: its `session_id` and [`TARGET_DAEMON_INSTANCE_ID`]
/// replaced, every other argument kept.
pub fn retarget_args(
    args_json: &str,
    codebase: &tddy_worktree_service_rules::session_target::CodebaseHalf,
) -> String {
    let Ok(Value::Object(mut args)) = serde_json::from_str::<Value>(args_json) else {
        return args_json.to_string();
    };
    args.insert(
        "session_id".to_string(),
        Value::String(codebase.session_id.clone()),
    );
    args.insert(
        TARGET_DAEMON_INSTANCE_ID.to_string(),
        Value::String(codebase.daemon_instance_id.clone()),
    );
    Value::Object(args).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_host_is_read_from_the_arguments() {
        // When
        let host =
            target_daemon_instance_id(r#"{"session_id":"s1","daemon_instance_id":"host-b"}"#);

        // Then
        assert_eq!(host.as_deref(), Some("host-b"));
    }

    #[test]
    fn an_empty_or_absent_host_is_this_host() {
        // When
        let absent = target_daemon_instance_id(r#"{"session_id":"s1"}"#);
        let empty = target_daemon_instance_id(r#"{"session_id":"s1","daemon_instance_id":""}"#);
        let blank = target_daemon_instance_id(r#"{"session_id":"s1","daemon_instance_id":"  "}"#);

        // Then
        assert_eq!((absent, empty, blank), (None, None, None));
    }

    #[test]
    fn retargeting_names_the_codebase_host_and_session_and_keeps_the_rest() {
        // Given a diff aimed at a split session's agent half, and that session's codebase half
        let args = r#"{"session_id":"agent-half","path":"src/lib.rs"}"#;
        let codebase = tddy_worktree_service_rules::session_target::CodebaseHalf {
            daemon_instance_id: "udoo".to_string(),
            session_id: "codebase-half".to_string(),
        };

        // When the arguments are retargeted at the codebase half
        let retargeted: Value = serde_json::from_str(&retarget_args(args, &codebase))
            .expect("retargeted args are JSON");

        // Then they name the codebase session on its host, and keep every other argument
        assert_eq!(
            retargeted,
            serde_json::json!({
                "session_id": "codebase-half",
                "daemon_instance_id": "udoo",
                "path": "src/lib.rs"
            })
        );
    }
}
