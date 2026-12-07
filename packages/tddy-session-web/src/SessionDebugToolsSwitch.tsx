/**
 * The per-session **Debug tools** switch (`#app-debug` n1), a bug icon in the session's top bar
 * beside Agent activity: red while the daemon holds a grant for the session, muted otherwise.
 *
 * Rendered only for an ordinary session (never an orchestrator or project-home session) of a project
 * that matches the Settings URL list, and only while the tools are effectively on. Flipping it asks
 * the daemon to grant or revoke the session — an operator-only call the daemon refuses from an
 * agent's token. Grants live in the daemon's memory, so after a restart every switch reads off.
 *
 * PRD: docs/ft/coder/app-debug-tools.md (§ The per-session switch).
 */

import { useEffect, useState, type ReactElement } from "react";
import { Bug } from "lucide-react";
import { Button } from "tddy-ui-web";
import type { Client } from "@connectrpc/connect";
import { tddyDebug, useHttpClient } from "tddy-client-web";
import { DaemonConfigService } from "tddy-client-web/gen/daemon_config_pb";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import { ORCHESTRATOR_ROLE, PROJECT_HOME_ROLE } from "./utils/projectHomeGroups";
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
    <Button
      data-testid={`${SESSION_DEBUG_TOOLS_SWITCH_TEST_ID}-${sessionId}`}
      variant="ghost"
      size="icon-sm"
      title={held ? "Debug tools on for this session — click to turn off" : "Debug tools: let this session reach the dashboard"}
      aria-pressed={held}
      onClick={() => flip(!held)}
    >
      <Bug className={held ? "h-4 w-4 text-red-500" : "h-4 w-4"} />
    </Button>
  );
}

/**
 * The switch with its inputs read from the daemon: whether the tools are effectively on and which
 * projects are eligible (`GetConfig`), and whether this session holds a grant (`ListSessionGrants`).
 * A failed read hides the switch — the daemon's refusal stands, nothing is guessed.
 */
export function SessionDebugToolsToggle(props: { session: SessionEntry; sessionToken: string }): ReactElement | null {
  const { session, sessionToken } = props;
  const configClient = useHttpClient(DaemonConfigService);
  const client = useHttpClient(AppDebugService);
  const [standing, setStanding] = useState<{ on: boolean; eligible: boolean; granted: boolean } | null>(null);

  useEffect(() => {
    let cancelled = false;
    const read = () => {
      void Promise.all([configClient.getConfig({ sessionToken }), client.listSessionGrants({ sessionToken })])
        .then(([config, grants]) => {
          if (cancelled) return;
          const status = config.appDebugTools;
          setStanding({
            on: status?.effective ?? false,
            eligible: (status?.eligibleProjects ?? []).some((p) => p.projectId === session.projectId),
            granted: grants.grants.some((g) => g.sessionId === session.sessionId),
          });
        })
        .catch((err) => {
          dSwitch("reading the debug tools standing failed: %o", err);
          if (!cancelled) setStanding(null);
        });
    };
    read();
    window.addEventListener("focus", read);
    return () => {
      cancelled = true;
      window.removeEventListener("focus", read);
    };
  }, [configClient, client, sessionToken, session.sessionId, session.projectId]);

  if (!standing) return null;
  return (
    <SessionDebugToolsSwitch
      sessionId={session.sessionId}
      orchestrator={session.sessionRole === ORCHESTRATOR_ROLE || session.sessionRole === PROJECT_HOME_ROLE}
      projectEligible={standing.eligible}
      toolsEffectivelyOn={standing.on}
      granted={standing.granted}
      client={client}
      sessionToken={sessionToken}
    />
  );
}
