//! Acceptance: peers' prompts come to the operator's own daemon, which encrypts the answer for them
//! (`#vault-prompt` 4/5).
//!
//! The daemon serving the operator's UI follows each peer's `StreamHostPrompts` with the operator's
//! own token while the operator's store feed is open, and merges what it hears into that feed under
//! the peer's id. A heartbeat keeps a quiet forwarded feed alive past the peer forward's idle
//! timeout, and a feed that ends is followed again. The operator answers in plaintext on this
//! machine; this daemon encrypts the answer under the key the peer published with the prompt and
//! forwards only the ciphertext — after checking that key against the one it pinned for the peer. A
//! changed key blocks answering until the operator confirms it twice; a fingerprint that is not the
//! key's own is never answered. A decline is forwarded as one.
//!
//! The peer is a second in-process daemon behind a real `CommonRoom`, reached through an in-memory
//! `PeerForwarder` that hands each forwarded call to its `HostService`. No LiveKit.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-peer-relay.md

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use pretty_assertions::assert_eq;
use prost::Message;
use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel_api::api::peer_forwarding::{CommonRoom, PEER_FORWARD_STREAM_IDLE_TIMEOUT};
use tddy_daemon_kernel_api::api::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service::host_key_pins::HostKeyPins;
use tddy_host_service::host_keypair::{FileHostKeypair, HostKeypair};
use tddy_host_service::host_prompts::{
    AnswerHandoff, HostPromptRegistry, InMemoryHostPromptRegistry, PendingPrompt, PromptKind,
    PromptReply,
};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_rpc::{Code, Request, RequestMetadata, Status};
use tddy_service_interface::proto::host::{
    AnswerHostPromptRequest, HostPromptEvent, HostPromptKind, HostService, StreamHostPromptsRequest,
};
use tddy_service_interface::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service_interface::proto::operator_prompts::{
    AnswerOperatorPromptRequest, ConfirmPeerHostKeyRequest, DeclineOperatorPromptRequest,
    HostKeyStanding, OperatorPrompt, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};
use tempfile::TempDir;
use tokio::sync::{mpsc, watch};

const OPERATOR_TOKEN: &str = "operator-token";
const AGENT_TOKEN: &str = "agent-token";
const ANOTHER_OPERATOR_TOKEN: &str = "another-operator-token";
const ANOTHER_OPERATOR: &str = "somebody-else";
/// The daemon serving the operator's UI.
const THIS_DAEMON: &str = "workstation";
/// The peer whose key prompt the operator answers from here.
const PEER: &str = "mantas-udoo-ros";
const KEY: &str = "/home/testuser/.ssh/id_ed25519";
const SECRET: &[u8] = b"correct horse battery staple";
/// The longest a test waits for something the daemons owe it before calling it missing.
const A_MOMENT: Duration = Duration::from_secs(5);

// ---------------------------------------------------------------------------------------------
// Two daemons
// ---------------------------------------------------------------------------------------------

/// Who a token is, on either daemon: the operator signs in to both as the same GitHub user.
fn callers() -> (SessionUserResolver, SessionCallerResolver) {
    let caller_of = |token: &str| match token {
        OPERATOR_TOKEN => Some((TEST_USER, CallerPrincipal::Operator)),
        AGENT_TOKEN => Some((TEST_USER, CallerPrincipal::Agent)),
        ANOTHER_OPERATOR_TOKEN => Some((ANOTHER_OPERATOR, CallerPrincipal::Operator)),
        _ => None,
    };
    (
        Arc::new(move |token: &str| caller_of(token).map(|(login, _)| login.to_string())),
        Arc::new(move |token: &str| {
            caller_of(token).map(|(login, principal)| SessionCaller {
                login: login.to_string(),
                principal,
            })
        }),
    )
}

fn config_of(instance_id: &str) -> DaemonConfig {
    DaemonConfig {
        daemon_instance_id: Some(instance_id.to_string()),
        ..test_config()
    }
}

/// The peer daemon: its own prompts, and the keypair its answers are encrypted for.
struct APeerDaemon {
    service: Arc<HostServiceImpl>,
    prompts: Arc<InMemoryHostPromptRegistry>,
    keypair: Arc<FileHostKeypair>,
    _dir: TempDir,
}

fn a_peer_daemon() -> APeerDaemon {
    let dir = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let keypair = Arc::new(FileHostKeypair::with_fs(
        dir.path().join("keys"),
        tddy_fs_testing::disk_fs(),
    ));
    let (logins, callers) = callers();
    let service = HostServiceImpl::new(
        config_of(PEER),
        dir.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(prompts.clone())
    .with_host_keypair(keypair.clone());
    APeerDaemon {
        service: Arc::new(service),
        prompts,
        keypair,
        _dir: dir,
    }
}

impl APeerDaemon {
    fn a_key_prompt_for(&self, login: &str) -> PendingPrompt {
        self.prompts
            .issue(login, PromptKind::SshKeyPassphrase, KEY, now_unix_ms())
    }

    fn fingerprint(&self) -> String {
        self.keypair.published().unwrap().fingerprint
    }
}

/// The common room, as far as the serving daemon can see: one peer, reached in memory.
///
/// It hands each forwarded call to whichever peer daemon currently answers as [`PEER`] — a test
/// swaps it to stand for a peer that regenerated its key — and records what crossed the wire.
#[derive(Default)]
struct TheCommonRoom {
    peer: Mutex<Option<Arc<HostServiceImpl>>>,
    /// How many times the serving daemon has followed the peer's prompt feed.
    follows: watch::Sender<usize>,
    /// Bumped to end every feed currently relayed.
    cuts: watch::Sender<u64>,
    /// What the serving daemon sent the peer as `AnswerHostPrompt`, as decoded on arrival.
    answers: Mutex<Vec<AnswerHostPromptRequest>>,
    /// The raw bytes of each of those calls.
    answer_bytes: Mutex<Vec<Vec<u8>>>,
    /// Set: every prompt event is relayed claiming this fingerprint instead of its own.
    forged_fingerprint: Mutex<Option<String>>,
}

impl TheCommonRoom {
    fn reaching(peer: &APeerDaemon) -> Arc<Self> {
        let room = Arc::new(Self::default());
        room.now_reaches(peer);
        room
    }

    fn now_reaches(&self, peer: &APeerDaemon) {
        *self.peer.lock().unwrap() = Some(Arc::clone(&peer.service));
    }

    fn the_peer(&self) -> Arc<HostServiceImpl> {
        self.peer.lock().unwrap().clone().expect("a peer to reach")
    }

    /// End every relayed feed, the way a dropped peer connection does.
    fn cut_the_feeds(&self) {
        self.cuts.send_modify(|cuts| *cuts += 1);
    }

    /// Wait until the serving daemon has followed the peer's feed `n` times.
    async fn followed(&self, n: usize) {
        tokio::time::timeout(
            PEER_FORWARD_STREAM_IDLE_TIMEOUT * 4,
            self.follows.subscribe().wait_for(|follows| *follows >= n),
        )
        .await
        .unwrap_or_else(|_| panic!("the serving daemon followed the peer's feed {n} time(s)"))
        .unwrap();
    }

    fn forwarded_answers(&self) -> Vec<AnswerHostPromptRequest> {
        self.answers.lock().unwrap().clone()
    }

    fn anything_forwarded_carries(&self, secret: &[u8]) -> bool {
        self.answer_bytes
            .lock()
            .unwrap()
            .iter()
            .any(|bytes| bytes.windows(secret.len()).any(|window| window == secret))
    }
}

#[async_trait]
impl PeerForwarder for TheCommonRoom {
    async fn is_connected(&self) -> bool {
        true
    }

    async fn call_unary(
        &self,
        peer_id: &str,
        _service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        assert_eq!(
            (peer_id, method),
            (PEER, "AnswerHostPrompt"),
            "an unexpected forward"
        );
        let request = AnswerHostPromptRequest::decode(body.as_slice()).expect("an answer");
        self.answers.lock().unwrap().push(request.clone());
        self.answer_bytes.lock().unwrap().push(body);
        let answered = self
            .the_peer()
            .answer_host_prompt(Request::direct(request))
            .await?;
        Ok(answered.into_inner().encode_to_vec())
    }

    async fn call_server_stream(
        &self,
        peer_id: &str,
        _service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        assert_eq!(
            (peer_id, method),
            (PEER, "StreamHostPrompts"),
            "an unexpected forward"
        );
        let request = StreamHostPromptsRequest::decode(body.as_slice()).expect("a feed request");
        let mut events = self
            .the_peer()
            .stream_host_prompts(Request::direct(request))
            .await?
            .into_inner();
        let forged = self.forged_fingerprint.lock().unwrap().clone();
        let (tx, rx) = mpsc::channel(16);
        // Subscribed before the follow is counted, so a cut that follows the count ends this feed.
        let mut cuts = self.cuts.subscribe();
        self.follows.send_modify(|follows| *follows += 1);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cuts.changed() => break,
                    event = events.next() => {
                        let Some(event) = event else { break };
                        let frame = event.map(|mut event: HostPromptEvent| {
                            if let Some(forged) = &forged {
                                if !event.prompt_id.is_empty() && !event.heartbeat {
                                    event.host_public_key_fingerprint = forged.clone();
                                }
                            }
                            event.encode_to_vec()
                        });
                        if tx.send(frame).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(rx)
    }
}

/// The peer is online, as the serving daemon's peer discovery would report it.
struct ThePeerIsOnline;

#[async_trait]
impl EligibleDaemonSource for ThePeerIsOnline {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        vec![EligibleDaemonInfo {
            instance_id: DaemonInstanceId(PEER.to_string()),
            label: PEER.to_string(),
        }]
    }
}

/// The daemon serving the operator's UI, which reaches the peer through `room`.
struct TheServingDaemon {
    service: HostServiceImpl,
    /// The pins it answers peers' prompts under, as it keeps them.
    pins: Arc<HostKeyPins>,
    _dir: TempDir,
}

fn the_serving_daemon(room: &Arc<TheCommonRoom>) -> TheServingDaemon {
    let dir = TempDir::new().unwrap();
    let config = config_of(THIS_DAEMON);
    let (logins, callers) = callers();
    let pins = Arc::new(HostKeyPins::with_fs(dir.path(), tddy_fs_testing::disk_fs()));
    let service = HostServiceImpl::new(
        config.clone(),
        dir.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(Arc::new(InMemoryHostPromptRegistry::new()))
    .with_host_key_pins(Arc::clone(&pins))
    .with_eligible_daemon_source(Arc::new(ThePeerIsOnline))
    .with_common_room(CommonRoom::new(
        Arc::clone(room) as Arc<dyn PeerForwarder>,
        &config,
    ));
    TheServingDaemon {
        service,
        pins,
        _dir: dir,
    }
}

/// A call from a dashboard opened at localhost on the serving daemon's host.
fn from_this_machine() -> RequestMetadata {
    RequestMetadata::over_http_from("127.0.0.1:51234".parse::<SocketAddr>().unwrap(), false)
}

/// A call from a dashboard opened over the LAN.
fn from_the_lan() -> RequestMetadata {
    RequestMetadata::over_http_from("192.168.1.20:51234".parse::<SocketAddr>().unwrap(), false)
}

type Feed = std::pin::Pin<
    Box<dyn futures_util::Stream<Item = Result<OperatorPromptUpdate, Status>> + Send>,
>;

impl TheServingDaemon {
    async fn the_feed_of(&self, token: &str) -> Feed {
        Box::pin(
            self.service
                .stream_operator_prompts(Request::with_metadata(
                    StreamOperatorPromptsRequest {
                        session_token: token.to_string(),
                    },
                    from_this_machine(),
                ))
                .await
                .expect("the operator's feed opens")
                .into_inner(),
        )
    }

    async fn answer(&self, prompt_id: &str) -> (bool, String) {
        let answered = self
            .service
            .answer_operator_prompt(Request::with_metadata(
                AnswerOperatorPromptRequest {
                    session_token: OPERATOR_TOKEN.to_string(),
                    daemon_instance_id: PEER.to_string(),
                    prompt_id: prompt_id.to_string(),
                    answer: SECRET.to_vec(),
                },
                from_this_machine(),
            ))
            .await
            .expect("the store takes the call")
            .into_inner();
        (answered.accepted, answered.rejection_reason)
    }

    async fn decline(&self, prompt_id: &str) -> bool {
        self.service
            .decline_operator_prompt(Request::with_metadata(
                DeclineOperatorPromptRequest {
                    session_token: OPERATOR_TOKEN.to_string(),
                    daemon_instance_id: PEER.to_string(),
                    prompt_id: prompt_id.to_string(),
                },
                from_this_machine(),
            ))
            .await
            .expect("the store takes the call")
            .into_inner()
            .accepted
    }

    async fn confirm_the_new_key(&self, fingerprint: &str, step: u32) -> bool {
        self.confirm(from_this_machine(), OPERATOR_TOKEN, fingerprint, step)
            .await
            .expect("the store takes the call")
    }

    /// `ConfirmPeerHostKey` step `step` of `fingerprint`, as `token` sends it from `metadata`.
    async fn confirm(
        &self,
        metadata: RequestMetadata,
        token: &str,
        fingerprint: &str,
        step: u32,
    ) -> Result<bool, Code> {
        self.service
            .confirm_peer_host_key(Request::with_metadata(
                ConfirmPeerHostKeyRequest {
                    session_token: token.to_string(),
                    daemon_instance_id: PEER.to_string(),
                    fingerprint: fingerprint.to_string(),
                    step,
                },
                metadata,
            ))
            .await
            .map(|response| response.into_inner().released)
            .map_err(|status| status.code())
    }
}

/// A peer back with a new prompt key, asking the operator — after the serving daemon pinned its old
/// one.
struct AChangedKey {
    before: APeerDaemon,
    after: APeerDaemon,
    room: Arc<TheCommonRoom>,
    daemon: TheServingDaemon,
    feed: Feed,
    prompt: PendingPrompt,
    waiting: AnswerHandoff,
}

async fn a_peer_back_with_a_new_key() -> AChangedKey {
    // The serving daemon sees the peer's key …
    let before = a_peer_daemon();
    let room = TheCommonRoom::reaching(&before);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;
    before.a_key_prompt_for(TEST_USER);
    the_next_prompt_on(&mut feed).await;
    // … and the peer comes back with a new one, and asks
    let after = a_peer_daemon();
    room.now_reaches(&after);
    room.cut_the_feeds();
    room.followed(2).await;
    let prompt = after.a_key_prompt_for(TEST_USER);
    let waiting = after
        .prompts
        .awaited_answer(&prompt.prompt_id)
        .expect("the operation claims its answer");
    AChangedKey {
        before,
        after,
        room,
        daemon,
        feed,
        prompt,
        waiting,
    }
}

/// The next prompt issued on `feed`, skipping resolutions, within [`A_MOMENT`].
async fn the_next_prompt_on(feed: &mut Feed) -> OperatorPrompt {
    loop {
        let update = tokio::time::timeout(A_MOMENT, feed.next())
            .await
            .expect("the store sends the prompt it owes")
            .expect("the feed is open")
            .expect("an update, not an error")
            .update
            .expect("an update carries an issued or a resolved prompt");
        if let Update::Issued(prompt) = update {
            return prompt;
        }
    }
}

/// `prompt`, raised on the peer, as the operator's feed on the serving daemon shows it.
fn the_peers(
    prompt: &PendingPrompt,
    fingerprint: &str,
    standing: HostKeyStanding,
) -> OperatorPrompt {
    OperatorPrompt {
        prompt_id: prompt.prompt_id.clone(),
        daemon_instance_id: PEER.to_string(),
        kind: HostPromptKind::SshKeyPassphrase as i32,
        subject: KEY.to_string(),
        expires_at_unix_ms: prompt.expires_at_unix_ms,
        session_id: String::new(),
        operation: 0,
        host_key_fingerprint: fingerprint.to_string(),
        standing: standing as i32,
    }
}

/// What the peer's waiting operation was handed, within [`A_MOMENT`].
async fn what_the_peer_received(waiting: AnswerHandoff) -> PromptReply {
    tokio::time::timeout(A_MOMENT, waiting)
        .await
        .expect("the peer is told at once")
        .expect("the reply is delivered")
}

// ---------------------------------------------------------------------------------------------
// Following peers
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_peers_prompt_appears_in_the_operators_feed_naming_the_peer() {
    // Given the operator's feed open on the daemon serving their UI
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;

    // When the peer asks for the operator's key passphrase
    let prompt = peer.a_key_prompt_for(TEST_USER);

    // Then the operator sees it here, naming the peer and the key it will be encrypted under
    assert_eq!(
        the_next_prompt_on(&mut feed).await,
        the_peers(&prompt, &peer.fingerprint(), HostKeyStanding::FirstSight)
    );
}

#[tokio::test]
async fn another_operators_peer_prompt_never_appears() {
    // Given the operator's feed open on the daemon serving their UI
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;

    // When the peer asks another operator first, then this one
    let _theirs = peer.a_key_prompt_for(ANOTHER_OPERATOR);
    let ours = peer.a_key_prompt_for(TEST_USER);

    // Then the first prompt this operator sees is their own
    assert_eq!(
        the_next_prompt_on(&mut feed).await.prompt_id,
        ours.prompt_id
    );
}

#[tokio::test(start_paused = true)]
async fn a_silent_peer_feed_outlives_the_forward_idle_timeout() {
    // Given the operator's feed open, following the peer
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;

    // When the peer has nothing to ask for three times the forward's idle timeout, then asks
    tokio::time::sleep(PEER_FORWARD_STREAM_IDLE_TIMEOUT * 3).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);

    // Then the prompt arrives on the feed the daemon followed first: it never went idle
    assert_eq!(
        (
            the_next_prompt_on(&mut feed).await.prompt_id,
            *room.follows.borrow()
        ),
        (prompt.prompt_id.clone(), 1)
    );
}

#[tokio::test(start_paused = true)]
async fn an_ended_peer_feed_is_followed_again() {
    // Given the operator's feed open, following the peer
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;

    // When the peer's feed ends, and the peer asks after the daemon followed it again
    room.cut_the_feeds();
    room.followed(2).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);

    // Then the operator still hears it
    assert_eq!(
        the_next_prompt_on(&mut feed).await.prompt_id,
        prompt.prompt_id
    );
}

// ---------------------------------------------------------------------------------------------
// Answering peers
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn an_answer_reaches_the_peer_only_encrypted_under_its_published_key() {
    // Given a peer waiting on the operator's key passphrase, shown on the serving daemon
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);
    let waiting = peer
        .prompts
        .awaited_answer(&prompt.prompt_id)
        .expect("the operation claims its answer");
    the_next_prompt_on(&mut feed).await;

    // When the operator answers it here, in plaintext
    let answered = daemon.answer(&prompt.prompt_id).await;

    // Then the peer receives a ciphertext only its own key opens, and the plaintext never crossed
    let PromptReply::Encrypted(ciphertext) = what_the_peer_received(waiting).await else {
        panic!("the peer is handed a ciphertext");
    };
    assert_eq!(
        (
            answered,
            peer.keypair.decrypt(&ciphertext).unwrap(),
            room.forwarded_answers().len(),
            room.anything_forwarded_carries(SECRET),
        ),
        ((true, String::new()), SECRET.to_vec(), 1, false)
    );
}

#[tokio::test(start_paused = true)]
async fn a_changed_peer_key_blocks_answering_until_two_confirmations() {
    // Given the peer came back with a new key, and asks
    let AChangedKey {
        after,
        room,
        daemon,
        mut feed,
        prompt,
        waiting,
        ..
    } = a_peer_back_with_a_new_key().await;

    // When the operator answers before confirming, after one confirmation, and after both
    let shown = the_next_prompt_on(&mut feed).await;
    let unconfirmed = daemon.answer(&prompt.prompt_id).await;
    let first_step = daemon.confirm_the_new_key(&after.fingerprint(), 1).await;
    let once_confirmed = daemon.answer(&prompt.prompt_id).await;
    let second_step = daemon.confirm_the_new_key(&after.fingerprint(), 2).await;
    let twice_confirmed = daemon.answer(&prompt.prompt_id).await;

    // Then the change is shown, nothing reaches the peer until both steps, and then it does
    assert_eq!(
        shown,
        the_peers(&prompt, &after.fingerprint(), HostKeyStanding::Changed)
    );
    assert!(
        !unconfirmed.0 && unconfirmed.1.contains("changed") && !once_confirmed.0,
        "refused until confirmed twice: {unconfirmed:?}, {once_confirmed:?}"
    );
    assert_eq!(
        (first_step, second_step, twice_confirmed),
        (false, true, (true, String::new()))
    );
    let PromptReply::Encrypted(ciphertext) = what_the_peer_received(waiting).await else {
        panic!("the peer is handed a ciphertext");
    };
    assert_eq!(
        (
            after.keypair.decrypt(&ciphertext).unwrap(),
            room.forwarded_answers().len()
        ),
        (SECRET.to_vec(), 1)
    );
}

#[tokio::test]
async fn a_prompt_whose_fingerprint_disagrees_with_its_key_is_refused() {
    // Given a peer prompt relayed claiming a fingerprint that is not its key's
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    *room.forged_fingerprint.lock().unwrap() = Some("SHA256:not-this-keys-fingerprint".into());
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);

    // When the operator tries to answer it
    let shown = the_next_prompt_on(&mut feed).await;
    let (accepted, reason) = daemon.answer(&prompt.prompt_id).await;

    // Then it is shown as mismatched, refused, and nothing reaches the peer
    assert_eq!(
        (
            shown.standing,
            accepted,
            reason.contains("fingerprint"),
            room.forwarded_answers().len()
        ),
        (HostKeyStanding::Mismatched as i32, false, true, 0),
        "refused with {reason:?}"
    );
}

#[tokio::test]
async fn a_decline_reaches_the_peer_and_ends_its_operation_at_once() {
    // Given a peer waiting on the operator's key passphrase, shown on the serving daemon
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);
    let waiting = peer
        .prompts
        .awaited_answer(&prompt.prompt_id)
        .expect("the operation claims its answer");
    the_next_prompt_on(&mut feed).await;

    // When the operator turns it down here
    let declined = daemon.decline(&prompt.prompt_id).await;

    // Then the peer's operation is told at once, by a forwarded decline that carries no answer
    let reply = what_the_peer_received(waiting).await;
    assert!(matches!(reply, PromptReply::Declined), "got {reply:?}");
    let forwarded = room.forwarded_answers();
    assert_eq!(
        (
            declined,
            forwarded.len(),
            forwarded[0].decline,
            forwarded[0].encrypted_answer.is_empty()
        ),
        (true, 1, true, true)
    );
}

#[tokio::test(start_paused = true)]
async fn a_changed_key_confirmed_from_elsewhere_or_by_an_agent_is_refused_and_stays_blocked() {
    // Given the peer came back with a new key, and asks
    let AChangedKey {
        before,
        after,
        room,
        daemon,
        mut feed,
        prompt,
        ..
    } = a_peer_back_with_a_new_key().await;
    the_next_prompt_on(&mut feed).await;
    let new_key = after.fingerprint();

    // When both steps are sent from a dashboard on the LAN, and by an agent on this machine
    let from_the_lan = (
        daemon
            .confirm(from_the_lan(), OPERATOR_TOKEN, &new_key, 1)
            .await,
        daemon
            .confirm(from_the_lan(), OPERATOR_TOKEN, &new_key, 2)
            .await,
    );
    let by_an_agent = (
        daemon
            .confirm(from_this_machine(), AGENT_TOKEN, &new_key, 1)
            .await,
        daemon
            .confirm(from_this_machine(), AGENT_TOKEN, &new_key, 2)
            .await,
    );
    let (accepted, reason) = daemon.answer(&prompt.prompt_id).await;

    // Then every step is refused, the old key stays pinned, the new one stays a change, and the
    // operator's answer is still blocked with nothing sent to the peer
    let refused = (Err(Code::PermissionDenied), Err(Code::PermissionDenied));
    assert_eq!(
        (
            from_the_lan,
            by_an_agent,
            daemon.pins.pinned(PEER),
            daemon
                .pins
                .sight(PEER, &after.keypair.published().unwrap().spki_der, &new_key),
            accepted,
            room.forwarded_answers().len(),
        ),
        (
            refused,
            refused,
            Some(before.fingerprint()),
            HostKeyStanding::Changed,
            false,
            0,
        )
    );
    assert!(reason.contains("changed"), "refused with {reason:?}");
}

#[tokio::test]
async fn a_first_sighting_pins_the_peers_key() {
    // Given a peer this daemon has never seen, asking the operator
    let peer = a_peer_daemon();
    let room = TheCommonRoom::reaching(&peer);
    let daemon = the_serving_daemon(&room);
    let mut feed = daemon.the_feed_of(OPERATOR_TOKEN).await;
    room.followed(1).await;
    let prompt = peer.a_key_prompt_for(TEST_USER);
    let pinned_before = daemon.pins.pinned(PEER);

    // When its prompt is shown and answered
    let shown = the_next_prompt_on(&mut feed).await;
    let answered = daemon.answer(&prompt.prompt_id).await;

    // Then the key it was answered under is the one pinned for that peer
    assert_eq!(
        (
            pinned_before,
            HostKeyStanding::try_from(shown.standing).unwrap(),
            answered,
            daemon.pins.pinned(PEER),
        ),
        (
            None,
            HostKeyStanding::FirstSight,
            (true, String::new()),
            Some(peer.fingerprint()),
        )
    );
}
