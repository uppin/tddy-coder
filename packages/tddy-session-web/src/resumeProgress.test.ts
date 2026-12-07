import { describe, expect, it } from "bun:test";
import { create } from "@bufbuild/protobuf";
import {
  ResumeSessionEventSchema,
  StartPhase_Boundary,
  StartPhase_Step,
  StartPhaseSchema,
  StartRemoteCallSchema,
  type ResumeSessionEvent,
} from "tddy-client-web/gen/session_pb";
import { NO_RESUME_PROGRESS, resumeProgressAfter, type ResumeProgressState } from "./resumeProgress";

function aPhase(step: StartPhase_Step, boundary: StartPhase_Boundary): ResumeSessionEvent {
  return create(ResumeSessionEventSchema, {
    event: { case: "phase", value: create(StartPhaseSchema, { step, boundary }) },
  });
}

function aRemoteCall(command: string): ResumeSessionEvent {
  return create(ResumeSessionEventSchema, {
    event: { case: "remoteCall", value: create(StartRemoteCallSchema, { host: "coder target", command }) },
  });
}

function after(events: ResumeSessionEvent[]): ResumeProgressState {
  return events.reduce((state, event, i) => resumeProgressAfter(state, event, 1_000 + i), NO_RESUME_PROGRESS);
}

describe("resumeProgressAfter", () => {
  it("lists each step in the order it began, running until it ends", () => {
    // Given / When
    const state = after([
      aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN),
      aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.END),
      aPhase(StartPhase_Step.SESSION_FILES, StartPhase_Boundary.BEGIN),
    ]);

    // Then
    expect(state.steps.map((s) => [s.step, s.state])).toEqual([
      [StartPhase_Step.REATTACH, "done"],
      [StartPhase_Step.SESSION_FILES, "running"],
    ]);
  });

  it("keeps the time a step began, for its elapsed time", () => {
    // Given / When
    const state = after([aPhase(StartPhase_Step.AGENT, StartPhase_Boundary.BEGIN)]);

    // Then
    expect(state.steps[0]?.startedAtMs).toBe(1_000);
  });

  it("remembers the last remote call the resume ran", () => {
    // Given / When
    const state = after([aRemoteCall("tmux has-session"), aRemoteCall("cat > .tddy/hooks.json")]);

    // Then
    expect(state.lastRemoteCall).toBe("cat > .tddy/hooks.json");
  });
});
