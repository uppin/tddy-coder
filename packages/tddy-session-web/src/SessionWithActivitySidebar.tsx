import React, { useEffect, useState, type CSSProperties } from "react";
import type { Client } from "@connectrpc/connect";
import { ListTree } from "lucide-react";
import { useIsNarrowViewport, Button } from "tddy-ui-web";
import { ActivityService } from "tddy-client-web/gen/activity_pb";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import { PathAccessRequests } from "./PathAccessRequests";
import { ORCHESTRATOR_ROLE, PROJECT_HOME_ROLE } from "./utils/projectHomeGroups";
import { SessionActivitySidebar } from "./SessionActivitySidebar";
import { SessionDebugToolsToggle } from "./SessionDebugToolsSwitch";
import { SessionWorkQueueSidebar } from "./SessionWorkQueueSidebar";
import { defaultActivitySidebarOpen } from "./activitySidebarState";
import { useHttpClient } from "tddy-client-web";
import { AgentActivityDetailDialog, SubagentConversationDialog, rosterHalfOf, useAcpReplay, type ChatMessage } from "tddy-chat-web";

/** Inline layout (PRD § Inline layout contract): the docked column and the content beside it are
 *  measured against each other, so their flex structure is not left to a stylesheet. */
const ROOT_STYLE: CSSProperties = {
  display: "flex",
  flexDirection: "column",
  flex: 1,
  minHeight: 0,
  minWidth: 0,
};
const ROW_STYLE: CSSProperties = {
  display: "flex",
  position: "relative",
  flex: 1,
  minHeight: 0,
};
const COLUMN_STYLE: CSSProperties = {
  display: "flex",
  flexDirection: "column",
  flex: 1,
  minWidth: 0,
  minHeight: 0,
};

/**
 * The session view with the Agent Activity transcript docked as a **right sidebar**
 * (`#project-home` 3/7), replacing the top-bar popover.
 *
 * - `toolbar` is where the toggle (with its unread badge) is rendered, in the main pane's header.
 *   The toggle appears once the session has transcript entries, as the popover's icon did.
 * - On selecting a session the sidebar's open state is `defaultActivitySidebarOpen(session)`; a
 *   toggle applies to that session until another one is selected.
 * - `suppressed` (the main pane already shows the Activities view) renders neither toggle nor
 *   sidebar: one transcript per pane.
 * - At mobile width the sidebar is a full-width overlay instead of a docked column.
 *
 * - `workQueuePanel` (a session that owns a work queue) docks the queue in the same slot, behind its
 *   own toggle. The two sidebars are mutually exclusive — opening one closes the other — and a
 *   session that owns a queue opens on it.
 *
 * `children` always sit in the same slot of the tree, so opening or closing the sidebar never
 * remounts them (an open agent conversation inside them would otherwise cancel itself).
 *
 * Feature: docs/ft/web/agent-activity-pane.md § Right sidebar.
 */
export function SessionWithActivitySidebar(props: {
  session: SessionEntry;
  sessionToken: string;
  client?: Client<typeof ActivityService>;
  suppressed: boolean;
  /** The session's work queue, shown as a sidebar beside Activities. Absent: the session has none. */
  workQueuePanel?: React.ReactNode;
  isMobile?: boolean;
  toolbar: (toggle: React.ReactNode) => React.ReactNode;
  children: React.ReactNode;
}): React.ReactElement {
  const { session, sessionToken, suppressed, toolbar, children, workQueuePanel } = props;
  const sessionId = session.sessionId;

  // `useHttpClient` is called unconditionally (hook rules); the explicit prop wins when present.
  const httpClient = useHttpClient(ActivityService);
  const client = props.client ?? httpClient;
  // Width decides the layout here (a docked column needs room), not the input device.
  const narrow = useIsNarrowViewport();
  const mobile = props.isMobile ?? narrow;

  const chat = useAcpReplay({ sessionId, sessionToken, client });
  const { hasActivity, unreadCount, markSeen, loadSnapshot } = chat;

  // A toggle is kept against the session it was made on, and dropped when another one is selected.
  // One sidebar slot: whichever panel is chosen replaces the other.
  type Panel = "activity" | "work-queue" | null;
  const [override, setOverride] = useState<{ sessionId: string; panel: Panel } | null>(null);
  useEffect(() => {
    setOverride(null);
  }, [sessionId]);
  const defaultPanel: Panel =
    workQueuePanel && session.ownsWorkQueue
      ? "work-queue"
      : defaultActivitySidebarOpen(session)
        ? "activity"
        : null;
  const panel: Panel =
    override !== null && override.sessionId === sessionId ? override.panel : defaultPanel;
  const choose = (next: Panel) => setOverride({ sessionId, panel: next });
  const open = panel === "activity";
  const shown = open && !suppressed && hasActivity;
  const queueOpen = panel === "work-queue" && Boolean(workQueuePanel);

  const [detail, setDetail] = useState<ChatMessage | null>(null);
  // The subagent conversation whose bubble was clicked, opened over the session. Its title is the bubble's.
  const [conversation, setConversation] = useState<{ conversationId: string; title: string } | null>(
    null,
  );
  useEffect(() => {
    setDetail(null);
    setConversation(null);
  }, [sessionId]);

  // Showing the transcript pulls its lazy, once-per-session snapshot and marks what arrived seen.
  useEffect(() => {
    if (!shown) return;
    loadSnapshot();
    if (unreadCount > 0) markSeen();
  }, [shown, unreadCount, loadSnapshot, markSeen]);

  // The Activities view already shows this transcript, so nothing counted while it is up is unread.
  useEffect(() => {
    if (suppressed && unreadCount > 0) markSeen();
  }, [suppressed, unreadCount, markSeen]);

  const activityToggle =
    !suppressed && hasActivity ? (
      <div className="relative inline-flex">
        <Button
          data-testid="agent-activity-button"
          variant="ghost"
          size="icon-sm"
          title="Agent activity"
          aria-expanded={open}
          onClick={() => choose(open ? null : "activity")}
        >
          <svg
            xmlns="http://www.w3.org/2000/svg"
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M22 12h-4l-3 9L9 3l-3 9H2" />
          </svg>
        </Button>
        {unreadCount > 0 && (
          <span
            data-testid="agent-activity-unread-badge"
            className="absolute -right-0.5 -top-0.5 flex min-h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[10px] font-semibold leading-none text-primary-foreground"
          >
            {unreadCount}
          </span>
        )}
      </div>
    ) : null;
  const queueToggle = workQueuePanel ? (
    <Button
      data-testid="work-queue-button"
      variant="ghost"
      size="icon-sm"
      title="Work queue"
      aria-expanded={queueOpen}
      onClick={() => choose(queueOpen ? null : "work-queue")}
    >
      <ListTree className="h-4 w-4" />
    </Button>
  ) : null;
  // Beside Agent activity, whichever view is up: the grant is about the session, not its transcript.
  const debugToggle = <SessionDebugToolsToggle session={session} sessionToken={sessionToken} />;
  const toggle = (
    <>
      {queueToggle}
      {activityToggle}
      {debugToggle}
    </>
  );

  return (
    <div style={ROOT_STYLE}>
      {toolbar(toggle)}
      {(session.sessionRole === ORCHESTRATOR_ROLE || session.sessionRole === PROJECT_HOME_ROLE) && (
        <PathAccessRequests sessionId={sessionId} sessionToken={sessionToken} client={client} />
      )}
      <div style={ROW_STYLE}>
        <div style={COLUMN_STYLE}>{children}</div>
        {shown && (
          <SessionActivitySidebar
            sessionId={sessionId}
            chat={chat}
            mobile={mobile}
            onClose={() => choose(null)}
            onToolClick={setDetail}
            onSubagentClick={(message) => {
              if (message.conversationId) {
                setConversation({ conversationId: message.conversationId, title: message.text });
              }
            }}
          />
        )}
        {queueOpen && (
          <SessionWorkQueueSidebar mobile={mobile} onClose={() => choose(null)}>
            {workQueuePanel}
          </SessionWorkQueueSidebar>
        )}
      </div>
      {detail && (
        <AgentActivityDetailDialog
          message={detail}
          sessionId={sessionId}
          sessionToken={sessionToken}
          client={client}
          onClose={() => setDetail(null)}
        />
      )}
      {conversation && (
        <SubagentConversationDialog
          sessionId={sessionId}
          conversationId={conversation.conversationId}
          title={conversation.title}
          sessionToken={sessionToken}
          rosterHalf={rosterHalfOf(session)}
          client={client}
          onClose={() => setConversation(null)}
        />
      )}
    </div>
  );
}
