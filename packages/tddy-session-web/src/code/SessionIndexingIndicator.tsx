import type { Client } from "@connectrpc/connect";
import type { CodeNavigationService } from "tddy-client-web/gen/code_navigation_pb";
import {
  currentPhaseHeadline,
  useCodeIndexProgress,
  type CodeIndexStatus,
} from "./useCodeIndexProgress";

export interface SessionIndexingIndicatorProps {
  /** `code_navigation.CodeNavigationService` on the host that owns the session. */
  client: Client<typeof CodeNavigationService>;
  sessionToken: string;
  sessionId: string;
}

/**
 * The session header's code-index indicator: "Indexing — <phase> <n>%" while the session's
 * worktree index loads, the failure's reason if it fails, "Index not loaded" while nothing holds
 * an index the worktree has — it loads on first use — and nothing once the index is ready, or once
 * the watch has ended and nothing is known.
 *
 * Follows `code_navigation.WatchCodeIndex(session)` (`useCodeIndexProgress`), which only watches:
 * it shows loads the Code pane or the agent's code tools started, and never starts one itself.
 * The Code pane's `CodeIndexStatusStrip` follows its own `CodeSession` in more detail.
 *
 * Feature docs: docs/ft/web/session-drawer.md (Start progress) and docs/ft/web/session-code-pane.md (Indexing indicator)
 */
export function SessionIndexingIndicator({
  client,
  sessionToken,
  sessionId,
}: SessionIndexingIndicatorProps) {
  const status = useCodeIndexProgress(client, sessionToken, sessionId);

  const shown = headerLineOf(status);
  if (shown === null) return null;
  return (
    <span
      data-testid="session-indexing-indicator"
      data-state={shown.state}
      className="mr-auto text-xs text-muted-foreground"
    >
      {shown.text}
    </span>
  );
}

/** What the header says for `status`, and the state it marks; `null` when it says nothing. */
function headerLineOf(status: CodeIndexStatus): { state: string; text: string } | null {
  switch (status.kind) {
    case "progress":
      return { state: "loading", text: `Indexing — ${currentPhaseHeadline(status.progress)}` };
    case "failed":
      return { state: "failed", text: `Indexing failed — ${status.reason}` };
    case "notLoaded":
      return { state: "not-loaded", text: "Index not loaded" };
    default:
      return null;
  }
}
