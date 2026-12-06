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

import { useState, type ReactElement } from "react";
import type { Client } from "@connectrpc/connect";
import { tddyDebug } from "tddy-client-web";
import type { AppDebugService } from "tddy-client-web/gen/app_debug_pb";

const dSwitch = tddyDebug("tddy:session:debug-tools");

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

export function SessionDebugToolsSwitch(props: SessionDebugToolsSwitchProps): ReactElement | null {
  const { sessionId, orchestrator, projectEligible, toolsEffectivelyOn, granted, client, sessionToken, onGrantChanged } =
    props;
  // What the daemon holds, as this switch last heard it. A grant is made and revoked through this
  // very RPC, so the switch owns its reading until the daemon answers; a `granted` prop that moves
  // underneath it (the drawer re-reading the daemon) re-syncs it.
  const [held, setHeld] = useState(granted);
  const [seenGranted, setSeenGranted] = useState(granted);
  if (granted !== seenGranted) {
    setSeenGranted(granted);
    setHeld(granted);
  }
  if (orchestrator || !projectEligible || !toolsEffectivelyOn) return null;

  const flip = (enabled: boolean) => {
    void client
      .setSessionGrant({ sessionToken, sessionId, enabled })
      .then((reply) => {
        const nowHeld = reply.grant !== undefined;
        setHeld(nowHeld);
        onGrantChanged?.(nowHeld);
      })
      .catch((err) => {
        // The daemon refused the flip (an agent's token, an unknown session); the checkbox keeps
        // reading `held`, what the daemon actually holds.
        dSwitch("setSessionGrant %s enabled=%o refused: %o", sessionId, enabled, err);
      });
  };

  return (
    <label className="flex items-center gap-2 text-sm text-muted-foreground">
      <input
        data-testid={`${SESSION_DEBUG_TOOLS_SWITCH_TEST_ID}-${sessionId}`}
        type="checkbox"
        className="h-4 w-4 rounded border-input"
        checked={held}
        onChange={(e) => flip(e.target.checked)}
      />
      Debug tools
    </label>
  );
}
