import React from "react";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import { sessionDrawerLabel } from "./utils/sessionDrawerLabel";
import { SessionIndicatorDot } from "./SessionIndicatorDot";
import { SessionDrawerMarkBadge } from "./SessionDrawerMarkBadge";
import { SessionDrawerCloseControl } from "./SessionDrawerCloseControl";
import { PendingPassphraseItem } from "./PendingPassphraseItem";
import type { SessionMetadata } from "./lib/sessionParticipantMetadata";
import { ORCHESTRATOR_ROLE, PROJECT_HOME_ROLE } from "./utils/projectHomeGroups";
import { Tooltip, TooltipTrigger, TooltipContent, cn } from "tddy-ui-web";

interface SessionDrawerItemProps {
  session: SessionEntry;
  isSelected: boolean;
  onClick: (sessionId: string) => void;
  depth?: number;
  /** Owning-host label for a cross-host row; `null`/omitted for rows on the selected host. */
  hostLabel?: string | null;
  /**
   * Label of the daemon holding this session's worktree, when that is not the daemon running the
   * agent (docs/ft/daemon/remote-managed-worktree.md). `null`/omitted for co-located sessions —
   * badging every row would claim a split placement that most sessions do not have.
   */
  codebaseHostLabel?: string | null;
  /** Parsed `session` participant-metadata block for this row (presence-driven, req 4). */
  sessionMetadata?: SessionMetadata | null;
  /** Whether this row is ticked for bulk delete. */
  selected?: boolean;
  /** Toggle this row's bulk-delete selection. When provided, a selection checkbox renders. */
  onToggleSelect?: (sessionId: string) => void;
  /** What this row's running close is doing now; `undefined` while no close runs. */
  closingStep?: string;
  /** Close this row's session — its × or trash bin. When absent, the row offers neither. */
  onCloseSession?: (session: SessionEntry) => void;
}


export function SessionDrawerItem({ session, isSelected, onClick, depth, hostLabel, codebaseHostLabel, sessionMetadata, selected, onToggleSelect, closingStep, onCloseSession }: SessionDrawerItemProps) {
  const label = sessionDrawerLabel(session);
  const derivedHostLabel =
    session.target?.kind.case === "ssh" ? session.target.kind.value.configHost : undefined;

  return (
    <Tooltip>
      <div className="flex items-center gap-1">
        {onToggleSelect && (
          <input
            type="checkbox"
            data-testid={`session-row-select-${session.sessionId}`}
            aria-label={`Select session ${label}`}
            checked={selected ?? false}
            onChange={() => onToggleSelect(session.sessionId)}
            className="size-4 shrink-0 rounded border border-input accent-primary"
          />
        )}
        <TooltipTrigger asChild>
          <button
            type="button"
            data-testid={`sessions-drawer-item-${session.sessionId}`}
            data-depth={depth !== undefined ? String(depth) : undefined}
            aria-selected={isSelected ? "true" : undefined}
            onClick={() => onClick(session.sessionId)}
            className={cn(
              "flex-1 min-w-0 text-left flex items-center gap-2 px-3 py-2 rounded-md text-sm transition-colors",
              isSelected
                ? "bg-accent text-accent-foreground"
                : "hover:bg-muted",
            )}
          >
          {/* A project-home session's indicator is a house, by role, never by name — an orchestrator
              called "home" keeps the dot. */}
          <SessionIndicatorDot
            session={session}
            shape={session.sessionRole === PROJECT_HOME_ROLE ? "home" : "dot"}
          />
          {/* Label */}
          <span
            data-testid={`sessions-drawer-item-label-${session.sessionId}`}
            className="truncate flex-1"
          >
            {label}
          </span>
          {/* Orchestrator mark (paused / blocked / done), its note on hover (`#orchestrators` 5/11). */}
          <SessionDrawerMarkBadge session={session} />
          {/* Owning-host badge — only for cross-host rows (a session owned by a non-selected host).
              A host name has no length limit, so the host badges are capped and truncate, and give
              way first when the badges outgrow a narrow drawer: the marks after them stay in view. */}
          {hostLabel && (
            <span
              data-testid={`sessions-drawer-item-host-${session.sessionId}`}
              title={hostLabel}
              className="min-w-0 max-w-20 truncate text-[10px] leading-none px-1.5 py-0.5 rounded bg-muted text-muted-foreground"
            >
              {hostLabel}
            </span>
          )}
          {/* Derived-host badge — the machine the agent runs on, reached through its daemon. */}
          {derivedHostLabel && (
            <span
              data-testid={`sessions-drawer-item-derived-host-${session.sessionId}`}
              title={derivedHostLabel}
              className="min-w-0 max-w-20 truncate text-[10px] leading-none px-1.5 py-0.5 rounded bg-muted text-muted-foreground"
            >
              {derivedHostLabel}
            </span>
          )}
          {/* Codebase-host badge — outlined rather than filled so "the agent runs here" and "the
              code lives there" stay tellable apart when a split row shows both. */}
          {codebaseHostLabel && (
            <span
              data-testid={`sessions-drawer-item-codebase-host-${session.sessionId}`}
              title={`Codebase on ${codebaseHostLabel}`}
              className="min-w-0 max-w-20 truncate text-[10px] leading-none px-1.5 py-0.5 rounded border border-primary/40 bg-primary/10 text-primary"
            >
              {codebaseHostLabel}
            </span>
          )}
          {/* The branch the codebase half works on — the agent half holds no checkout of its
              own to name it by. Only a split row that has recorded one carries it. */}
          {codebaseHostLabel && session.branch && (
            <span
              data-testid={`sessions-drawer-item-branch-${session.sessionId}`}
              title={session.branch}
              className="min-w-0 max-w-28 truncate text-[10px] leading-none px-1.5 py-0.5 rounded bg-muted text-muted-foreground"
            >
              {session.branch}
            </span>
          )}
          {/* Orchestrator marker — a session holding the orchestrator role (read-only, with main's
              reach over the project). Main is marked by its pinned slot, not by this badge. */}
          {session.sessionRole === ORCHESTRATOR_ROLE && (
            <span
              data-testid={`sessions-drawer-item-orchestrator-${session.sessionId}`}
              className="flex-shrink-0 text-[10px] leading-none px-1.5 py-0.5 rounded border border-primary/40 text-primary"
            >
              orchestrator
            </span>
          )}
          </button>
        </TooltipTrigger>
        {onCloseSession && (
          <SessionDrawerCloseControl
            session={session}
            label={label}
            closingStep={closingStep}
            onClose={onCloseSession}
          />
        )}
      </div>
      <TooltipContent
        data-testid={`sessions-drawer-item-tooltip-${session.sessionId}`}
        side="right"
      >
        {session.sessionId}
      </TooltipContent>
      {/* A key passphrase this session waits on (`#key-unlock` 2/7) — beside the row's button, never
          inside it, since the item is a control of its own. */}
      <PendingPassphraseItem sessionId={session.sessionId} sessionLabel={label} variant="row" />
      {/* Parsed `session` participant-metadata block (req 4) — presence-driven from LiveKit. */}
      {sessionMetadata && (
        <div
          data-testid={`sessions-drawer-item-session-meta-${session.sessionId}`}
          className="px-3 pb-1 -mt-1 text-[10px] leading-tight text-muted-foreground"
        >
          <span className="truncate block">{sessionMetadata.workflowGoal}</span>
          <span className="flex items-center gap-1">
            <span>{sessionMetadata.workflowState}</span>
            <span>·</span>
            <span>{sessionMetadata.agent}</span>
            <span>·</span>
            <span>{sessionMetadata.model}</span>
          </span>
        </div>
      )}
    </Tooltip>
  );
}
