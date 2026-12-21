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

import { create } from "@bufbuild/protobuf";
import {
  CloneProgressSchema,
  StartPhase_Boundary,
  StartPhase_Step,
  StartPhaseSchema,
  StartSessionEventSchema,
} from "tddy-client-web/gen/session_pb";
import type { TaskLogTag } from "tddy-client-web/gen/tasks_pb";
import {
  NO_START_PROGRESS,
  startProgressAfter,
  startProgressFailed,
  type StartProgressState,
} from "./startProgress";

/** A tag's step name (`clone`, `key_unlock`, …) as the step it names; unknown names fold to nothing. */
const STEP_BY_NAME: Readonly<Record<string, StartPhase_Step>> = {
  clone: StartPhase_Step.CLONE,
  worktree: StartPhase_Step.WORKTREE,
  semantic_index: StartPhase_Step.SEMANTIC_INDEX,
  agent: StartPhase_Step.AGENT,
  key_unlock: StartPhase_Step.KEY_UNLOCK,
  reattach: StartPhase_Step.REATTACH,
  session_files: StartPhase_Step.SESSION_FILES,
};

/** A log line as far as the fold reads it: its tag, if its writer tagged it. */
export interface TaggedLogLine {
  tag?: TaskLogTag;
}

/** The start's progress after `lines`, oldest first. */
export function startProgressFromLog(lines: readonly TaggedLogLine[]): StartProgressState {
  let state: StartProgressState = NO_START_PROGRESS;
  for (const line of lines) {
    const tag = line.tag;
    if (!tag) continue;
    const attributes = tag.attributes ?? {};
    if (tag.kind === "start.step") {
      const step = STEP_BY_NAME[attributes.step ?? ""];
      if (step === undefined) continue;
      const boundary =
        attributes.boundary === "begin"
          ? StartPhase_Boundary.BEGIN
          : attributes.boundary === "end"
            ? StartPhase_Boundary.END
            : StartPhase_Boundary.UNSPECIFIED;
      if (boundary === StartPhase_Boundary.UNSPECIFIED) continue;
      state = startProgressAfter(
        state,
        create(StartSessionEventSchema, {
          event: {
            case: "phase",
            value: create(StartPhaseSchema, { step, boundary, detail: attributes.detail ?? "" }),
          },
        }),
      );
    } else if (tag.kind === "start.clone") {
      const percent = Number.parseInt(attributes.percent ?? "", 10);
      state = startProgressAfter(
        state,
        create(StartSessionEventSchema, {
          event: {
            case: "cloneProgress",
            value: create(CloneProgressSchema, {
              stage: attributes.stage ?? "",
              percent: Number.isFinite(percent) ? percent : 0,
            }),
          },
        }),
      );
    } else if (tag.kind === "start.end" && attributes.state === "failed") {
      state = startProgressFailed(state);
    }
  }
  return state;
}
