//! Fires armed schedules (`#workqueue` 14/14): re-evaluated on every inbox event and queue change, a
//! schedule whose conditions all hold fires **once** and is disarmed in the same step, however many
//! events arrive at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use tddy_work_queue_rules::schedule::{ConditionState, ScheduleView};

/// What firing a schedule does (the land or propagate engine, through the daemon).
#[async_trait]
pub(crate) trait FireSchedule: Send + Sync {
    async fn fire(&self, view: &ScheduleView) -> Result<(), String>;
}

/// Schedules that have fired, by item id, with the `armed_at` of the firing one: a schedule armed
/// again later carries a new `armed_at` and fires again.
pub(crate) struct ScheduleRunner {
    fire: Arc<dyn FireSchedule>,
    fired: Mutex<HashMap<String, String>>,
}

impl ScheduleRunner {
    pub(crate) fn new(fire: Arc<dyn FireSchedule>) -> Self {
        Self {
            fire,
            fired: Mutex::new(HashMap::new()),
        }
    }

    /// Records the firing in the same step that decides it, so a concurrent event finds it taken.
    fn claim(&self, view: &ScheduleView) -> bool {
        let mut fired = self.fired.lock().unwrap_or_else(|e| e.into_inner());
        let item = &view.schedule.item_id;
        if fired.get(item) == Some(&view.schedule.armed_at) {
            return false;
        }
        fired.insert(item.clone(), view.schedule.armed_at.clone());
        true
    }

    /// Re-evaluated `views` arrived (an inbox event or a queue change): fire each ready one that is
    /// still armed, exactly once. Answers the item ids fired.
    pub(crate) async fn on_change(&self, views: &[ScheduleView]) -> Vec<String> {
        let mut fired = Vec::new();
        for view in views {
            if view.status != ConditionState::Met || !self.claim(view) {
                continue;
            }
            if let Err(why) = self.fire.fire(view).await {
                log::warn!(
                    "schedule for {} failed to fire: {why}",
                    view.schedule.item_id
                );
            }
            fired.push(view.schedule.item_id.clone());
        }
        fired
    }

    /// Whether `item_id`'s schedule is still armed (has not fired).
    #[cfg(test)]
    fn is_armed(&self, item_id: &str) -> bool {
        !self
            .fired
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(item_id)
    }
}

#[cfg(test)]
mod tests {
    //! Armed schedules fire once (`#workqueue` 14/14).

    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    use async_trait::async_trait;
    use pretty_assertions::assert_eq;
    use tddy_changeset_format::changeset::{Schedule, ScheduleKind};
    use tddy_work_queue_rules::schedule::{ConditionState, ScheduleView};

    use super::{FireSchedule, ScheduleRunner};

    #[derive(Default)]
    struct ACountingFire {
        fired: AtomicU32,
    }

    #[async_trait]
    impl FireSchedule for ACountingFire {
        async fn fire(&self, _view: &ScheduleView) -> Result<(), String> {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            self.fired.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn a_merge_view(status: ConditionState) -> ScheduleView {
        ScheduleView {
            schedule: Schedule {
                item_id: "n2".to_string(),
                kind: ScheduleKind::Merge { skip_review: false },
                armed_at: "2026-11-22T12:00:00Z".to_string(),
                armed_by: "octocat".to_string(),
                merge_method: None,
            },
            conditions: Vec::new(),
            status,
            held_up_on: None,
        }
    }

    #[tokio::test]
    async fn an_armed_merge_fires_once_when_its_last_condition_turns_met_and_disarms() {
        // Given
        let fire = Arc::new(ACountingFire::default());
        let runner = ScheduleRunner::new(fire.clone());

        // When — waiting, then met, then met again
        let while_waiting = runner
            .on_change(&[a_merge_view(ConditionState::Waiting)])
            .await;
        let when_met = runner.on_change(&[a_merge_view(ConditionState::Met)]).await;
        let again = runner.on_change(&[a_merge_view(ConditionState::Met)]).await;

        // Then
        assert_eq!(
            (
                while_waiting,
                when_met,
                again,
                fire.fired.load(Ordering::SeqCst),
                runner.is_armed("n2")
            ),
            (vec![], vec!["n2".to_string()], vec![], 1, false)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_events_fire_a_schedule_exactly_once() {
        // Given
        let fire = Arc::new(ACountingFire::default());
        let runner = Arc::new(ScheduleRunner::new(fire.clone()));

        // When — five events land at once
        let mut events = tokio::task::JoinSet::new();
        for _ in 0..5 {
            let runner = runner.clone();
            events
                .spawn(async move { runner.on_change(&[a_merge_view(ConditionState::Met)]).await });
        }
        events.join_all().await;

        // Then
        assert_eq!(fire.fired.load(Ordering::SeqCst), 1);
    }
}
