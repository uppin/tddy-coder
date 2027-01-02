# 2027-01-01 — Queue merges take a merge method, squash by default

**Type:** Fix

**Packages:** `tddy-github`, `tddy-changeset-format`, `tddy-work-queue` (+ `rules`, `api`), `tddy-daemon-rpc`,
`tddy-tool-engine`, `tddy-service-interface`, `tddy-client-web` (generated), `tddy-workqueue-web`

- `tddy-github`: `GithubPrApi::merge_pr_with(number, merge_method)` sends `squash`, `merge` or `rebase`
  (`merge_request_body` refuses any other name before anything is sent); `merge_pr` stays as the merge-commit
  call. The default body refuses, so an implementor that cannot choose the method never merges another way.
- `tddy-changeset-format`: `MergeMethod` (`Squash` default, `Merge`, `Rebase`; `named`, `from_github`,
  `as_github`) and `Schedule.merge_method` (serde-additive; `None` squashes).
- `tddy-work-queue`: `QueueGithub::merge_with`, `engine::land_with` (`land` is squash), `QueueLanding::land`
  takes the method; rules `arm_merge`, `merge_method_of`, `arm_wave(.., method, ..)`.
- `tddy-daemon-rpc`: `DaemonQueueWorld::merge_with`; the method rides `GitWork::Merge`/`Land` and
  `arm_item`/`arm_wave`; a firing schedule merges by its stored method; the answers and the schedule view name it.
- `tddy-tool-engine`: `merge_method` on `work_item_merge`, `work_queue_land`, `work_item_schedule`,
  `work_queue_schedule_wave` (squash when omitted).
- Proto: `merge_method` on `ScheduleWorkItemRequest`, `ScheduleWorkQueueWaveRequest`, `LandWorkQueueRequest`
  and `ScheduleStatusView`; the Schedules panel shows the method of an armed merge.
- Agent docs: `orchestrate-work` and `yolo-streak` state that a queue merge squashes by default.
- Not done: a pre-merge refusal of a registered-stack member (GitHub's own refusal is reported verbatim), a
  method picker in the Land-waves dialog.
