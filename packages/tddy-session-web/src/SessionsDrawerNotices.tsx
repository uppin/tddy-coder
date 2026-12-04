import React from "react";
import { InlineError } from "tddy-ui-web";
import { CloseSessionStepState } from "tddy-client-web/gen/session_pb";
import type { BulkDeleteFailure } from "./useSessionsDrawerDeleteSelection";
import type { CloseFailure } from "./useSessionCloses";

/**
 * Screen-wide reads that failed: the registry unscoped sessions resolve their project from, and the
 * feed the row dots follow. Quiet, one line each, gone once the read recovers.
 */
export function SessionsDrawerLoadNotices({
  projectsError,
  notificationsError,
}: {
  projectsError: string | null;
  notificationsError: string | null;
}) {
  if (!projectsError && !notificationsError) return null;
  return (
    <div className="flex-shrink-0 px-3 py-1 border-b border-border space-y-0.5">
      <InlineError
        testId="sessions-drawer-projects-load-error"
        message={projectsError && `Projects unavailable: ${projectsError}`}
        className="text-xs"
      />
      <InlineError
        testId="sessions-drawer-notifications-error"
        message={notificationsError && `Session notifications unavailable: ${notificationsError}`}
        className="text-xs"
      />
    </div>
  );
}

/**
 * The drawer list's own notices: why the list could not be loaded, one line per row the last bulk
 * delete left behind, and one notice per close that did not do everything it set out to.
 * `undefined` when there is nothing to say, so the drawer draws no slot.
 */
export function sessionsDrawerListNotices(
  listLoadError: string | null,
  bulkDeleteFailures: readonly BulkDeleteFailure[],
  closeFailures: readonly CloseFailure[],
): React.ReactNode | undefined {
  if (!listLoadError && bulkDeleteFailures.length === 0 && closeFailures.length === 0) return undefined;
  return (
    <>
      <InlineError testId="sessions-drawer-load-error" message={listLoadError} className="text-xs" />
      {bulkDeleteFailures.map((failure) => (
        <InlineError
          key={failure.sessionId}
          testId={`sessions-drawer-bulk-delete-error-${failure.sessionId}`}
          message={`Could not delete ${failure.label}: ${failure.reason}`}
          className="text-xs"
        />
      ))}
      {closeFailures.map((failure) => (
        <SessionCloseFailureNotice key={failure.sessionId} failure={failure} />
      ))}
    </>
  );
}

/** A close that did not do everything: why it could not run, or each step that failed and where. */
function SessionCloseFailureNotice({ failure }: { failure: CloseFailure }) {
  return (
    <div
      role="alert"
      data-testid={`sessions-drawer-close-failure-${failure.sessionId}`}
      className="text-xs text-destructive"
    >
      <p>
        Could not close {failure.label}
        {failure.reason ? `: ${failure.reason}` : ""}
      </p>
      {failure.failedSteps.length > 0 && (
        <ul className="list-disc pl-4">
          {failure.failedSteps.map((step, index) => (
            <li key={index}>
              <span className="font-mono">{step.subject}</span>{" "}
              {step.state === CloseSessionStepState.SKIPPED ? "skipped" : "failed"}: {step.message}
              {step.host && ` (on ${step.host})`}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/**
 * The selected session's last failed action, over its pane: what the operator just tried on this
 * session, and why it did not work.
 */
export function SessionsDrawerPaneError({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <InlineError
      testId="sessions-pane-error"
      message={message}
      className="absolute bottom-3 left-1/2 z-40 max-w-[min(90%,40rem)] -translate-x-1/2 rounded-md border border-destructive/40 bg-background px-3 py-1.5 shadow-md"
    />
  );
}

/**
 * What the last Resume says of the tabs it reopened fresh or dropped, over the pane: informational,
 * so it is not the pane's error.
 */
export function SessionsDrawerResumeNotice({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <div
      data-testid="sessions-resume-notice"
      role="status"
      className="absolute bottom-3 left-1/2 z-40 max-w-[min(90%,40rem)] -translate-x-1/2 rounded-md border border-border bg-background px-3 py-1.5 text-xs shadow-md"
    >
      {message}
    </div>
  );
}

/**
 * What a NewSessionModal start says after it left the modal (n34): a session that started but whose
 * follow-up — a Shell start's terminal tab — did not. Informational, like the resume notice: the
 * session itself is fine.
 */
export function SessionsDrawerStartNotice({ message }: { message: string | null }) {
  if (!message) return null;
  return (
    <div
      data-testid="sessions-start-notice"
      role="status"
      className="absolute bottom-3 left-1/2 z-40 max-w-[min(90%,40rem)] -translate-x-1/2 rounded-md border border-border bg-background px-3 py-1.5 text-xs shadow-md"
    >
      {message}
    </div>
  );
}
