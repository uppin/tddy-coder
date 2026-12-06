/**
 * The per-session **Debug tools** switch on a drawer row (`#app-debug` n1).
 *
 * Rendered only for an ordinary session (never an orchestrator or project-home session) of a project
 * that matches the Settings URL list, and only while the tools are effectively on. Flipping it asks
 * the daemon to grant or revoke the session — an operator-only call the daemon refuses from an
 * agent's token. Grants live in the daemon's memory, so after a restart every switch reads off.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md (§ The per-session switch).
 */

import type { Client } from "@connectrpc/connect";
import type { AppDebugService } from "tddy-client-web/gen/app_debug_pb";

/** The switch's `data-testid`, suffixed with the session id. */
export const SESSION_DEBUG_TOOLS_SWITCH_TEST_ID = "session-debug-tools-switch";

export interface SessionDebugToolsSwitchProps {
  readonly sessionId: string;
  /** True for an orchestrator or project-home session: no switch. */
  readonly orchestrator: boolean;
  /** The session's project matches the Settings URL list. */
  readonly projectEligible: boolean;
  /** The daemon reports the tools effectively on. */
  readonly toolsEffectivelyOn: boolean;
  /** Whether the daemon currently holds a grant for the session. */
  readonly granted: boolean;
  readonly client: Client<typeof AppDebugService>;
  readonly sessionToken: string;
  /** Called with the grant as the daemon now holds it. */
  readonly onGrantChanged?: (granted: boolean) => void;
}

export function SessionDebugToolsSwitch(props: SessionDebugToolsSwitchProps): JSX.Element | null {
  void props;
  // TODO(windows): implement
  return null;
}
