//! A daemon's app debug tools over fakes for its projects, sessions and token holders, with a real
//! audit trail on disk.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_app_debug::{
    AppDebug, AppDebugParts, AuditLog, Caller, CallerResolver, Principal, ProjectRef,
    ProjectSource, SessionFacts, SessionSource,
};
use tddy_daemon_kernel::config::AppDebugToolsConfig;

pub const OPERATOR: &str = "operator";
pub const OPERATOR_OS_USER: &str = "testdev";
pub const OTHER_USER: &str = "someone-else";
pub const OTHER_OS_USER: &str = "otherdev";

pub const OPERATOR_TOKEN: &str = "operator-token";
pub const OTHER_USERS_TOKEN: &str = "other-users-token";

pub const TDDY_CODER_PROJECT: &str = "tddy-coder";
pub const TDDY_CODER_SESSION: &str = "session-on-tddy-coder";

/// The token the agent of `session_id` holds.
pub fn agent_token_for(session_id: &str) -> String {
    format!("agent-token:{session_id}")
}

struct Projects(Vec<ProjectRef>);

impl ProjectSource for Projects {
    fn projects(&self) -> Vec<ProjectRef> {
        self.0.clone()
    }
}

struct Sessions(HashMap<String, SessionFacts>);

impl SessionSource for Sessions {
    fn session(&self, os_user: &str, session_id: &str) -> Option<SessionFacts> {
        self.0
            .get(session_id)
            .filter(|facts| facts.os_user == os_user)
            .cloned()
    }
}

/// The operator and another mapped user hold user tokens; every `agent-token:<session>` is the
/// operator's agent for that session.
struct Tokens;

#[async_trait]
impl CallerResolver for Tokens {
    async fn resolve(&self, session_token: &str) -> Option<Caller> {
        if let Some(session_id) = session_token.strip_prefix("agent-token:") {
            return Some(Caller {
                login: OPERATOR.to_string(),
                os_user: OPERATOR_OS_USER.to_string(),
                principal: Principal::Agent {
                    session_id: session_id.to_string(),
                },
            });
        }
        match session_token {
            OPERATOR_TOKEN => Some(Caller {
                login: OPERATOR.to_string(),
                os_user: OPERATOR_OS_USER.to_string(),
                principal: Principal::User,
            }),
            OTHER_USERS_TOKEN => Some(Caller {
                login: OTHER_USER.to_string(),
                os_user: OTHER_OS_USER.to_string(),
                principal: Principal::User,
            }),
            _ => None,
        }
    }
}

/// A daemon hosting the tddy-coder project, with one ordinary session on it.
pub struct ADaemon {
    enabled: bool,
    audit_dir: Option<PathBuf>,
}

pub fn a_daemon_hosting_tddy_coder() -> ADaemon {
    ADaemon {
        enabled: true,
        audit_dir: None,
    }
}

impl ADaemon {
    /// The operator has not switched the tools on in Settings.
    pub fn switched_off(mut self) -> Self {
        self.enabled = false;
        self
    }

    /// The audit trail lives in `dir`.
    pub fn auditing_into(mut self, dir: PathBuf) -> Self {
        self.audit_dir = Some(dir);
        self
    }

    pub fn start(self) -> RunningTools {
        let temp = tempfile::tempdir().expect("no temp dir");
        let audit_dir = self.audit_dir.unwrap_or_else(|| temp.path().join("audit"));
        let mut sessions = HashMap::new();
        sessions.insert(
            TDDY_CODER_SESSION.to_string(),
            SessionFacts {
                session_id: TDDY_CODER_SESSION.to_string(),
                project_id: TDDY_CODER_PROJECT.to_string(),
                os_user: OPERATOR_OS_USER.to_string(),
                orchestrator: false,
                name: TDDY_CODER_SESSION.to_string(),
            },
        );
        let tools = Arc::new(AppDebug::new(AppDebugParts {
            settings: AppDebugToolsConfig {
                enabled: self.enabled,
                ..AppDebugToolsConfig::default()
            },
            projects: Arc::new(Projects(vec![ProjectRef {
                project_id: TDDY_CODER_PROJECT.to_string(),
                name: "tddy-coder".to_string(),
                git_url: "git@github.com:uppin/tddy-coder.git".to_string(),
                os_user: OPERATOR_OS_USER.to_string(),
                deleted: false,
            }])),
            sessions: Arc::new(Sessions(sessions)),
            callers: Arc::new(Tokens),
            audit: AuditLog::at(audit_dir.clone()),
        }));
        RunningTools {
            tools,
            audit_dir,
            _dir: temp,
        }
    }
}

pub struct RunningTools {
    pub tools: Arc<AppDebug>,
    pub audit_dir: PathBuf,
    _dir: tempfile::TempDir,
}

impl RunningTools {
    /// The operator switches `session_id` on (or off) from their dashboard.
    pub async fn operator_sets_grant(&self, session_id: &str, enabled: bool) {
        use tddy_service::proto::app_debug::{AppDebugService, SetSessionGrantRequest};
        self.tools
            .service()
            .set_session_grant(tddy_rpc::Request::direct(SetSessionGrantRequest {
                session_token: OPERATOR_TOKEN.to_string(),
                session_id: session_id.to_string(),
                enabled,
            }))
            .await
            .expect("the operator changes the grant");
    }

    /// Replace the audit directory with a regular file, so nothing can be written under it.
    pub fn make_the_audit_trail_unwritable(&self) {
        if self.audit_dir.exists() {
            std::fs::remove_dir_all(&self.audit_dir).expect("the audit directory is removed");
        }
        std::fs::write(&self.audit_dir, b"not a directory").expect("the blocker is written");
    }
}
