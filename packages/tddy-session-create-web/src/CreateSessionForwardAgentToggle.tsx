import { equals } from "@bufbuild/protobuf";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { SessionTargetSchema, type SessionTarget } from "tddy-client-web/gen/session_pb";

export interface CreateSessionForwardAgentToggleProps {
  forwardSshAgent: boolean;
  setForwardSshAgent: (forwardSshAgent: boolean) => void;
}

/**
 * "Forward my SSH agent" (`#target-key` 2/3): the session on a derived host uses this computer's ssh
 * agent for its git over SSH, instead of the target's own. Off by default and never remembered —
 * a forwarded agent lives only as long as the connection that carries it, so once it is ticked the
 * form says git stops working when this computer sleeps or disconnects.
 */
export function CreateSessionForwardAgentToggle({
  forwardSshAgent,
  setForwardSshAgent,
}: CreateSessionForwardAgentToggleProps): ReactNode {
  return (
    <label className="flex items-start gap-2 text-sm">
      <input
        type="checkbox"
        data-testid="create-session-forward-ssh-agent"
        checked={forwardSshAgent}
        onChange={(event) => setForwardSshAgent(event.target.checked)}
      />
      <span>
        Forward my SSH agent
        {forwardSshAgent && (
          <span
            data-testid="create-session-forward-ssh-agent-warning"
            className="block text-xs text-muted-foreground"
          >
            Git over SSH in this session uses this computer&rsquo;s ssh agent, and stops working when
            this computer sleeps or disconnects.
          </span>
        )}
      </span>
    </label>
  );
}

/**
 * The form's forwarding choice for the start's `sessionTarget`, and its control: no control and no
 * choice without a target, and the choice cleared whenever the target changes.
 */
export function useForwardSshAgentToggle(sessionTarget: SessionTarget | undefined): {
  forwardSshAgent: boolean;
  forwardSshAgentToggle: ReactNode;
} {
  const [forwardSshAgent, setForwardSshAgent] = useState(false);
  // The target, compared by value (`equals`): proto3 messages carry no identity of their own, so a
  // re-render that rebuilds the target must not clear the operator's fresh choice — only a target
  // that is actually another host does.
  const previousTarget = useRef<SessionTarget | undefined>(undefined);
  useEffect(() => {
    const previous = previousTarget.current;
    const unchanged =
      (sessionTarget === undefined) === (previous === undefined) &&
      (sessionTarget === undefined ||
        (previous !== undefined && equals(SessionTargetSchema, sessionTarget, previous)));
    previousTarget.current = sessionTarget;
    if (!unchanged) {
      setForwardSshAgent(false);
    }
  }, [sessionTarget]);

  if (sessionTarget === undefined) {
    return { forwardSshAgent: false, forwardSshAgentToggle: null };
  }
  return {
    forwardSshAgent,
    forwardSshAgentToggle: (
      <CreateSessionForwardAgentToggle
        forwardSshAgent={forwardSshAgent}
        setForwardSshAgent={setForwardSshAgent}
      />
    ),
  };
}
