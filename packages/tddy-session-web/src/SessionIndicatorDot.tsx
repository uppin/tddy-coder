/**
 * The session drawer's indicator dot, and the pieces that decide what it shows.
 *
 * PRD: docs/ft/daemon/session-notifications.md (FR4–FR6).
 *
 * The drawer paints this dot in two places — a row of the expanded list, and a row of the collapsed
 * 12px strip — at different sizes but with identical meaning. They live here as **one** component
 * rather than two JSX blocks sharing a colour map, because a shared map still let the two drift on
 * everything around it: before this changeset the strip was missing a state the expanded list had,
 * and after it the strip was still writing its own `status === "working" && …` by hand.
 */

import React, { useSyncExternalStore } from "react";
import { Home, Unplug } from "lucide-react";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import { sessionIndicatorFor, type SessionIndicator } from "./lib/sessionIndicator";
import { sessionNotificationRegistry } from "./lib/sessionNotificationRegistry";
import { cn } from "tddy-ui-web";

/**
 * The colour each indicator paints its dot.
 *
 * `working` is the same green as `connected` on purpose: it is the *same* claim (the session is
 * alive and healthy), and what distinguishes it is the movement, not the hue. A fourth colour would
 * make "busy" read as a different kind of condition than "idle". `was-live` is a ring rather than a
 * fill for the same reason inverted: the green says "was running", the hollow centre says "not
 * now" — solid green stays strictly *running now* (operator decision, 2026-12-07).
 *
 * `unreachable` never renders as a filled dot — the broken-connection icon stands in for it,
 * coloured by {@link SESSION_INDICATOR_TEXT_COLOR} — so its entry here exists only to keep the map
 * total.
 *
 * Typed by `SessionIndicator` rather than `string`, so the map is total: a new indicator is a
 * compile error here instead of a dot that silently falls back to grey.
 */
export const SESSION_INDICATOR_COLOR: Record<SessionIndicator, string> = {
  connected: "bg-green-500",
  working: "bg-green-500",
  disconnected: "bg-gray-400",
  "needs-input": "bg-yellow-500",
  unreachable: "bg-transparent",
  "was-live": "border-2 border-green-500",
};

/** The same colours for the house icon, which is drawn in text colour rather than filled. */
export const SESSION_INDICATOR_TEXT_COLOR: Record<SessionIndicator, string> = {
  connected: "text-green-500",
  working: "text-green-500",
  disconnected: "text-gray-400",
  "needs-input": "text-yellow-500",
  unreachable: "text-muted-foreground",
  "was-live": "text-green-500",
};

/** What an unreachable row's broken-connection icon says on hover / to a screen reader. */
const UNREACHABLE_LABEL = "Connection lost — the agent may still run";
/** What a was-live row's hollow ring says on hover / to a screen reader. */
const WAS_LIVE_LABEL = "Was running — click to resume";

/** The class carrying the fade-in/fade-out animation; see `sessionIndicatorDotStyles.ts`. */
export const SESSION_INDICATOR_BLINK_CLASS = "tddy-session-dot--working";

/**
 * The indicator one drawer row should show right now, subscribing the caller to that session's
 * notifications.
 *
 * The subscription is per row rather than per drawer because `sessionNotificationRegistry` replaces
 * only the state of the session a notification names — so a frame for one session re-renders that
 * row alone, and a busy daemon does not repaint twelve rows per turn.
 *
 * `Date.now()` is read on each render rather than held on a timer: the only time-dependent rule is
 * the blink window's decay, and the drawer already re-renders on the session-list poll, so a settled
 * blink is picked up within one poll of the window elapsing. A dedicated interval would buy a couple
 * of seconds' precision on a 30-second window at the cost of a timer per row.
 */
export function useSessionIndicator(session: SessionEntry): SessionIndicator {
  const state = useSyncExternalStore(
    (listener) => sessionNotificationRegistry.subscribe(listener),
    () => sessionNotificationRegistry.get(session.sessionId),
  );
  return sessionIndicatorFor(session, state, Date.now());
}

/**
 * Hands a session's current indicator to `children` — for a surface that paints the activity its own
 * way (the work queue's task status icons) rather than as this dot. Subscribes like the dot does.
 */
export function SessionIndicatorState({
  session,
  children,
}: {
  session: SessionEntry;
  children: (indicator: SessionIndicator) => React.ReactNode;
}) {
  return <>{children(useSessionIndicator(session))}</>;
}

interface SessionIndicatorDotProps {
  session: SessionEntry;
  /** Tailwind size classes. The collapsed strip renders a slightly larger dot, being all it shows. */
  sizeClassName?: string;
  /**
   * `"home"` draws a project-home session's indicator as a house icon in the status colour instead
   * of the dot. It occupies the dot's width (negative margins), so row titles stay aligned.
   */
  shape?: "dot" | "home";
  /** Overrides the default test id, where another dot for the same session is on screen. */
  testId?: string;
}

/**
 * The dot itself. `data-status` carries the indicator token so a row states its meaning
 * (`working`, `needs-input`, …) rather than only its colour, and the test id is the same in both
 * placements — the strip and the expanded list are mutually exclusive, so one id addresses
 * whichever the drawer is currently showing.
 */
export function SessionIndicatorDot({
  session,
  sizeClassName = "h-2 w-2",
  shape = "dot",
  testId,
}: SessionIndicatorDotProps) {
  const status = useSessionIndicator(session);
  const resolvedTestId = testId ?? `sessions-drawer-item-status-${session.sessionId}`;
  // The two liveness states the dot alone cannot spell: a filled dot cannot say "not running
  // anymore", so each carries its meaning on hover and to a screen reader, the way the rows'
  // badges carry theirs (`title`), and the house carries "Project home" (`aria-label`).
  const label =
    status === "unreachable" ? UNREACHABLE_LABEL : status === "was-live" ? WAS_LIVE_LABEL : undefined;

  if (status === "unreachable") {
    return (
      <span
        data-testid={resolvedTestId}
        data-status={status}
        title={label}
        className={cn(
          "flex flex-shrink-0 items-center",
          SESSION_INDICATOR_TEXT_COLOR[status],
        )}
      >
        <Unplug
          aria-label={label}
          className={shape === "home" ? "h-3 w-3" : sizeClassName}
          strokeWidth={2.5}
        />
      </span>
    );
  }

  if (shape === "home") {
    return (
      <span
        data-testid={resolvedTestId}
        data-status={status}
        title={label}
        className={cn(
          "-mx-0.5 flex flex-shrink-0 items-center",
          SESSION_INDICATOR_TEXT_COLOR[status],
          status === "working" && SESSION_INDICATOR_BLINK_CLASS,
        )}
      >
        <Home
          data-testid={`sessions-drawer-home-icon-${session.sessionId}`}
          aria-label="Project home"
          className="h-3 w-3"
          strokeWidth={2.5}
        />
      </span>
    );
  }

  return (
    <span
      data-testid={resolvedTestId}
      data-status={status}
      title={label}
      className={cn(
        "flex-shrink-0 rounded-full",
        sizeClassName,
        SESSION_INDICATOR_COLOR[status],
        status === "working" && SESSION_INDICATOR_BLINK_CLASS,
      )}
    />
  );
}
