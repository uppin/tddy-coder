/**
 * A start's progress read back from its task's log (`#start-tab` 5/8): the same steps and clone
 * progress the create pane folds from the live `StartSessionEvent` stream, folded instead from the
 * tagged lines the start task logs (`#start-tab` 1/8) — so a start opened later, or from another
 * browser, shows the steps it has been through.
 *
 * Tags read: `start.step` (`step`, `boundary=begin|end`, `detail?`), `start.clone` (`stage`,
 * `percent`), `start.end` (`state=failed` marks the active step failed). Untagged lines and
 * `start.call` / `start.worktree` lines change no step.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

import type { TaskLogTag } from "tddy-client-web/gen/tasks_pb";
import { NO_START_PROGRESS, type StartProgressState } from "./startProgress";

/** A log line as far as the fold reads it: its tag, if its writer tagged it. */
export interface TaggedLogLine {
  tag?: TaskLogTag;
}

/** The start's progress after `lines`, oldest first. */
export function startProgressFromLog(lines: readonly TaggedLogLine[]): StartProgressState {
  // TODO(progress-tab): implement
  void lines;
  return NO_START_PROGRESS;
}
