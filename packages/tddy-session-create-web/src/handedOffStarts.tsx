import React, { useCallback, useContext, useRef, useState } from "react";
import { ConnectError } from "@connectrpc/connect";
import type { BranchConflict, StartSessionEvent } from "tddy-client-web/gen/session_pb";
import type { StartSessionRequestInit } from "./hooks/useSessionAttachments";
import { isMissingTmuxRefusal } from "./lib/startRefusals";

/**
 * How a handed-off start ended, as far as the browser that handed it off knows (`#start-tab` 7/8).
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
  /**
   * Per-attachment materializing progress the host streamed after `started`, by basename — the
   * latest percent each attachment reached. The Progress tab shows it for the handing browser
   * (`#start-tab` 8/8); the start task's log carries no such line, and no new host tag is added.
   */
  attachmentProgress: Readonly<Record<string, number>>;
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

interface HandedOffStartsStore {
  handOff: HandOffStart;
  retry: RetryHandedOffStart;
  starts: ReadonlyMap<string, HandedOff>;
}

const HandedOffStartsContext = React.createContext<HandedOffStartsStore | null>(null);

const keyOf = (daemonInstanceId: string, taskId: string): string => `${daemonInstanceId}/${taskId}`;

/**
 * Holds every start handed off from this screen, keyed by host and task, for as long as the screen
 * is mounted — the store, not the modal or the pane that started it, drains each stream.
 */
export function HandedOffStartsProvider({ children }: { children: React.ReactNode }): React.ReactElement {
  const [starts, setStarts] = useState<ReadonlyMap<string, HandedOff>>(() => new Map());
  const argsByKey = useRef(new Map<string, HandOffArgs>());

  const handOff: HandOffStart = useCallback(async (args: HandOffArgs): Promise<HandedOff> => {
    const iterator = args.startStream(args.request)[Symbol.asyncIterator]();

    // Read until the host names the start's task. A refusal here rejects the hand-off itself, so
    // the caller (the modal) keeps showing it; a stream that ends first never had a task to hand off.
    let started: { taskId: string; daemonInstanceId: string } | null = null;
    while (started === null) {
      const next = await iterator.next();
      if (next.done) {
        throw new Error("the host ended the start-session stream before it named the start's task");
      }
      if (next.value.event.case === "started") {
        started = next.value.event.value;
      }
    }

    const handedOff: HandedOff = {
      taskId: started.taskId,
      daemonInstanceId: started.daemonInstanceId,
      request: args.request,
      label: args.label,
      projectId: args.projectId,
      outcome: { kind: "running" },
      attachmentProgress: {},
    };
    const key = keyOf(handedOff.daemonInstanceId, handedOff.taskId);
    argsByKey.current.set(key, args);
    setStarts((prev) => new Map(prev).set(key, handedOff));
    args.onStarted(handedOff);

    // The provider — not the component that handed the start off, which may already be gone —
    // reads the stream to its end and records how it ended.
    const settle = (outcome: HandedOffOutcome): void => {
      setStarts((prev) => {
        const current = prev.get(key);
        if (current === undefined) return prev;
        return new Map(prev).set(key, { ...current, outcome });
      });
    };
    void (async (): Promise<void> => {
      try {
        for (;;) {
          const next = await iterator.next();
          if (next.done) {
            settle({ kind: "failed", reason: "the host ended the start-session stream without a result" });
            return;
          }
          const event: StartSessionEvent = next.value;
          if (event.event.case === "attachmentProgress") {
            const reported = event.event.value;
            const total = Number(reported.bytesTotal);
            const percent =
              total <= 0 ? 0 : Math.min(100, Math.round((Number(reported.bytesDone) * 100) / total));
            setStarts((prev) => {
              const current = prev.get(key);
              if (current === undefined) return prev;
              return new Map(prev).set(key, {
                ...current,
                attachmentProgress: { ...current.attachmentProgress, [reported.basename]: percent },
              });
            });
            continue;
          }
          if (event.event.case !== "result") continue;
          const result = event.event.value;
          if (result.branchConflict) {
            settle({ kind: "branchConflict", conflict: result.branchConflict });
            return;
          }
          settle({ kind: "succeeded", sessionId: result.sessionId });
          try {
            await args.onSucceeded?.(result.sessionId);
          } catch {
            // The follow-up answers for itself (a Shell start's tab failure becomes a notice);
            // it never changes how the start itself ended.
          }
          return;
        }
      } catch (err) {
        const reason = ConnectError.from(err).rawMessage;
        settle(isMissingTmuxRefusal(err) ? { kind: "missingTmux", reason } : { kind: "failed", reason });
      }
    })();

    return handedOff;
  }, []);

  const retry: RetryHandedOffStart = useCallback(
    async (from: HandedOff, override: Partial<StartSessionRequestInit>): Promise<HandedOff> => {
      const stored = argsByKey.current.get(keyOf(from.daemonInstanceId, from.taskId));
      if (stored === undefined) {
        throw new Error(`no handed-off start ${from.taskId} on ${from.daemonInstanceId} to retry`);
      }
      const request = { ...from.request, ...override } as StartSessionRequestInit;
      return handOff({ ...stored, request });
    },
    [handOff],
  );

  const store: HandedOffStartsStore = { handOff, retry, starts };
  return <HandedOffStartsContext.Provider value={store}>{children}</HandedOffStartsContext.Provider>;
}

function useStore(): HandedOffStartsStore {
  const store = useContext(HandedOffStartsContext);
  if (store === null) {
    throw new Error("handed-off starts need a HandedOffStartsProvider above them");
  }
  return store;
}

/** The provider's hand-off. */
export function useHandOffStart(): HandOffStart {
  return useStore().handOff;
}

/** The start this browser handed off as `taskId` on `daemonInstanceId`, or `null` when it did not. */
export function useHandedOffStart(daemonInstanceId: string, taskId: string): HandedOff | null {
  return useStore().starts.get(keyOf(daemonInstanceId, taskId)) ?? null;
}

/** The provider's retry: the same `startStream`, `onStarted` and `onSucceeded` as the start it retries. */
export function useRetryHandedOffStart(): RetryHandedOffStart {
  return useStore().retry;
}
