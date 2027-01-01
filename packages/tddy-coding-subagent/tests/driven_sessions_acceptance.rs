//! `DrivenCodingAgentSessions` over a double of the `ConversationDrivers` port: which driver call a
//! transport takes, what the driver asks for permissions on, and how a failed open is reported.

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tddy_agent_backend_api::api::acp::{
    AcpAgentCommand, AcpTurnEnd, AcpUpdateSink, ConversationDriver, HeadlessCommand, OpenSession,
    PermissionHandler,
};
use tddy_agent_backend_api::api::conversation_drivers::{
    AcpOpenError, AcpOpening, ConversationDrivers,
};
use tddy_coding_subagent::DrivenCodingAgentSessions;
use tddy_coding_subagent_api::api::{
    no_launch_hooks, AcpConversationOpening, AgentTransport, CodingAgentConversation,
    CodingAgentSessions, LaunchedAgent,
};
use tddy_session_store_api::api::error::BackendError;

/// A driver no turn is taken on.
struct IdleDriver;

#[async_trait::async_trait]
impl ConversationDriver for IdleDriver {
    async fn prompt_turn(
        &self,
        _prompt: String,
        _updates: Option<AcpUpdateSink>,
    ) -> Result<AcpTurnEnd, BackendError> {
        unreachable!("no turn is taken in these tests")
    }

    async fn cancel_turn(&self) -> Result<(), BackendError> {
        Ok(())
    }
}

/// The drivers port, recording how each conversation was opened.
#[derive(Default)]
struct RecordingDrivers {
    opened: Mutex<Vec<&'static str>>,
    permissions: Mutex<Option<Arc<dyn PermissionHandler>>>,
    refusal: Option<String>,
}

impl RecordingDrivers {
    fn refusing(reason: &str) -> Self {
        Self {
            refusal: Some(reason.to_string()),
            ..Self::default()
        }
    }

    fn open(
        &self,
        how: &'static str,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
        self.opened.lock().unwrap().push(how);
        *self.permissions.lock().unwrap() = Some(opening.permissions);
        match &self.refusal {
            Some(reason) => Err(AcpOpenError::Session(BackendError::InvocationFailed(
                reason.clone(),
            ))),
            None => Ok(Arc::new(IdleDriver)),
        }
    }
}

#[async_trait::async_trait]
impl ConversationDrivers for RecordingDrivers {
    fn headless(&self, _command: HeadlessCommand) -> Arc<dyn ConversationDriver> {
        Arc::new(IdleDriver)
    }

    async fn open_spawned(
        &self,
        _command: AcpAgentCommand,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
        self.open("spawned", opening)
    }

    async fn open_relayed(
        &self,
        _stream: UnixStream,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
        self.open("relayed", opening)
    }
}

fn a_command_transport() -> AgentTransport {
    AgentTransport::Command(AcpAgentCommand {
        program: PathBuf::from("agent"),
        args: Vec::new(),
        env: Vec::new(),
        cwd: None,
    })
}

fn a_stream_transport() -> AgentTransport {
    let (ours, _theirs) = UnixStream::pair().expect("a socket pair");
    AgentTransport::Stream(ours)
}

async fn open_over(
    drivers: &Arc<RecordingDrivers>,
    transport: AgentTransport,
) -> Result<Box<dyn CodingAgentConversation>, AcpOpenError> {
    DrivenCodingAgentSessions::new(drivers.clone())
        .open_acp(AcpConversationOpening {
            agent: LaunchedAgent {
                transport,
                hooks: no_launch_hooks(),
            },
            session: OpenSession::default(),
            model: "a-model".to_string(),
        })
        .await
}

#[tokio::test]
async fn an_agent_given_as_a_command_is_spawned() {
    // Given
    let drivers = Arc::new(RecordingDrivers::default());

    // When
    let opened = open_over(&drivers, a_command_transport()).await;

    // Then
    assert!(opened.is_ok());
    assert_eq!(*drivers.opened.lock().unwrap(), ["spawned"]);
}

#[tokio::test]
async fn an_agent_given_as_a_stream_is_relayed() {
    // Given
    let drivers = Arc::new(RecordingDrivers::default());

    // When
    let opened = open_over(&drivers, a_stream_transport()).await;

    // Then
    assert!(opened.is_ok());
    assert_eq!(*drivers.opened.lock().unwrap(), ["relayed"]);
}

#[tokio::test]
async fn the_driver_asks_on_the_handle_the_conversation_parks_on() {
    // Given
    let drivers = Arc::new(RecordingDrivers::default());

    // When
    let conversation = open_over(&drivers, a_command_transport())
        .await
        .unwrap_or_else(|_| panic!("the conversation opens"));

    // Then
    let asked_on = drivers.permissions.lock().unwrap().clone().expect("asked");
    assert_eq!(
        Arc::as_ptr(&asked_on).cast::<()>(),
        Arc::as_ptr(&conversation.permission_parking()).cast::<()>()
    );
}

#[tokio::test]
async fn a_failed_open_is_reported_with_the_half_that_failed() {
    // Given
    let drivers = Arc::new(RecordingDrivers::refusing("no session"));

    // When
    let opened = open_over(&drivers, a_command_transport()).await;

    // Then
    let Err(AcpOpenError::Session(BackendError::InvocationFailed(reason))) = opened else {
        panic!("the open fails in its session half");
    };
    assert_eq!(reason, "no session");
}
