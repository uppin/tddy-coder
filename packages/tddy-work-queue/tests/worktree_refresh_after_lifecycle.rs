//! `#queue-truth` 10/12: a session's worktree is read again when the session starts living or ends —
//! the events that change whether it is in use — and not on the turns in between.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_work_queue::api::state_sync::{SessionLifecycleRecorder, StateSyncError, WorktreeRefresh};
use tddy_work_queue::state_sync::{AliveSessions, WorktreeRefreshedAfterLifecycle};
use tddy_work_queue_rules::item_signals::SessionLifecycle;

const SESSION: &str = "worker";

struct NothingToRecord;

#[async_trait]
impl SessionLifecycleRecorder for NothingToRecord {
    async fn on_lifecycle(&self, _: &str, _: &SessionLifecycle) -> Result<(), StateSyncError> {
        Ok(())
    }
}

#[derive(Default)]
struct Asked(Mutex<Vec<String>>);

impl WorktreeRefresh for Asked {
    fn refresh_worktree_of(&self, session_id: &str) {
        self.0.lock().unwrap().push(session_id.to_string());
    }
}

fn a_recorder_asking(asked: &Arc<Asked>) -> (WorktreeRefreshedAfterLifecycle, Arc<AliveSessions>) {
    let alive = Arc::new(AliveSessions::default());
    (
        WorktreeRefreshedAfterLifecycle::new(
            Arc::new(NothingToRecord),
            Arc::clone(&alive),
            asked.clone(),
        ),
        alive,
    )
}

fn ended() -> SessionLifecycle {
    SessionLifecycle::Ended {
        outcome: "done".to_string(),
        failed: false,
    }
}

#[tokio::test]
async fn a_session_starting_and_ending_asks_for_its_worktree_and_its_turns_do_not() {
    // Given
    let asked = Arc::new(Asked::default());
    let (recorder, alive) = a_recorder_asking(&asked);

    // When
    for lifecycle in [
        SessionLifecycle::Running,
        SessionLifecycle::IdleAfterTurn,
        SessionLifecycle::Running,
        ended(),
    ] {
        recorder.on_lifecycle(SESSION, &lifecycle).await.unwrap();
    }

    // Then
    assert_eq!(
        *asked.0.lock().unwrap(),
        vec![SESSION.to_string(), SESSION.to_string()]
    );
    assert!(!alive.is_alive(SESSION));
}

#[tokio::test]
async fn a_session_that_lives_again_after_ending_asks_again() {
    // Given
    let asked = Arc::new(Asked::default());
    let (recorder, alive) = a_recorder_asking(&asked);
    recorder
        .on_lifecycle(SESSION, &SessionLifecycle::Running)
        .await
        .unwrap();
    recorder.on_lifecycle(SESSION, &ended()).await.unwrap();

    // When
    recorder
        .on_lifecycle(SESSION, &SessionLifecycle::Running)
        .await
        .unwrap();

    // Then
    assert_eq!(asked.0.lock().unwrap().len(), 3);
    assert!(alive.is_alive(SESSION));
}
