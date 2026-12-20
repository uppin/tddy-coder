import React from "react";
import type { BranchConflict, StartSessionEvent } from "tddy-client-web/gen/session_pb";
import type { StartSessionRequestInit } from "./hooks/useSessionAttachments";

/**
 * How a handed-off start ended, as far as the browser that handed it off knows (`#start-tab` 6/8).
 * `branchConflict` and `missingTmux` are the two endings this browser can answer with a retry, since
 * it still holds the request.
 */
export type HandedOffOutcome =
  | { kind: "running" }
  | { kind: "succeeded"; sessionId: string }
  /** The result named another session owning the branch (a request sent `on_branch_conflict = "reject"`). */
  | { kind: "branchConflict"; conflict: BranchConflict }
  /** The daemon refused `FAILED_PRECONDITION` naming tmux after the start had its task. */
  | { kind: "missingTmux"; reason: string }
  | { kind: "failed"; reason: string };

/** A start this browser handed off: what it asked for, and how it went. */
export interface HandedOff {
  taskId: string;
  daemonInstanceId: string;
  /** The request it was started with — what a retry re-sends, with its override. */
  request: StartSessionRequestInit;
  /** What the start's row calls it until the host lists it. */
  label: string;
  projectId: string;
  outcome: HandedOffOutcome;
}

/** What a start is handed off with. */
export interface HandOffArgs {
  /** Opens `StreamStartSession` for `request` — on the host the request names. A retry calls it again. */
  startStream: (request: StartSessionRequestInit) => AsyncIterable<StartSessionEvent>;
  request: StartSessionRequestInit;
  label: string;
  projectId: string;
  /** The start has its task: the screen adds its row and opens its Progress tab. Also called for a retry. */
  onStarted: (handedOff: HandedOff) => void;
  /** The start created `sessionId` — a Shell start opens its terminal tab here. Also run for a retry. */
  onSucceeded?: (sessionId: string) => Promise<void> | void;
}

/**
 * Hands a start off: reads its stream until `started`, then keeps reading it in the provider — not
 * in the component that called it, which may unmount — until its result or error. Resolves with
 * the handed-off start once it has its task; rejects with the stream's error when the start is
 * refused before it has one, so the caller keeps showing the refusal.
 */
export type HandOffStart = (args: HandOffArgs) => Promise<HandedOff>;

/** Re-sends a handed-off start's request with `override` applied, handed off as a new start. */
export type RetryHandedOffStart = (
  from: HandedOff,
  override: Partial<StartSessionRequestInit>,
) => Promise<HandedOff>;

/**
 * Holds every start handed off from this screen, keyed by host and task, for as long as the screen
 * is mounted — the store, not the modal or the pane that started it, drains each stream.
 */
export function HandedOffStartsProvider({ children }: { children: React.ReactNode }): React.ReactElement {
  // TODO(modal-handoff): implement — a Map<"<host>/<taskId>", HandedOff> plus each start's args.
  return <>{children}</>;
}

/** The provider's hand-off. */
export function useHandOffStart(): HandOffStart {
  // TODO(modal-handoff): implement
  return async () => {
    throw new Error("TODO(modal-handoff): hand-off store not implemented");
  };
}

/** The start this browser handed off as `taskId` on `daemonInstanceId`, or `null` when it did not. */
export function useHandedOffStart(daemonInstanceId: string, taskId: string): HandedOff | null {
  // TODO(modal-handoff): implement
  void daemonInstanceId;
  void taskId;
  return null;
}

/** The provider's retry: the same `startStream`, `onStarted` and `onSucceeded` as the start it retries. */
export function useRetryHandedOffStart(): RetryHandedOffStart {
  // TODO(modal-handoff): implement
  return async () => {
    throw new Error("TODO(modal-handoff): retry not implemented");
  };
}
