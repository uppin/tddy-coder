import type React from "react";
import { inputClass, labelClass } from "./createSessionFormStyles";
import type { SelectableAgent } from "./selectableAgentOptions";

export interface NewSessionModalAgentFieldProps {
  /** The agents the session's host serves, in the daemon's order. */
  agents: readonly SelectableAgent[];
  /** The chosen agent's session type; `null` while the host serves none. */
  sessionType: string | null;
  onChoose: (sessionType: string) => void;
  /**
   * True for the Orchestrator kind: an agent whose spec does not declare `project_home_main` cannot
   * be held read-only, so it is listed disabled with that reason beside the select.
   */
  readOnlyOnly: boolean;
}

/**
 * The modal's **Agent** select (n34), test id `new-session-modal-agent-select`: the agents the
 * chosen host serves, by session type. For the Orchestrator kind every agent that cannot be held
 * read-only is disabled in the list, and a line under the select names why
 * (`new-session-modal-agent-reason-<sessionType>`).
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (4–6)
 */
export function NewSessionModalAgentField({
  agents,
  sessionType,
  onChoose,
  readOnlyOnly,
}: NewSessionModalAgentFieldProps): React.ReactElement | null {
  const incapable = readOnlyOnly
    ? agents.filter((agent) => !agent.capabilities.includes("project_home_main"))
    : [];
  return (
    <div>
      <label className={labelClass} htmlFor="new-session-modal-agent">
        Agent
      </label>
      <select
        id="new-session-modal-agent"
        data-testid="new-session-modal-agent-select"
        className={inputClass}
        value={sessionType ?? ""}
        onChange={(e) => onChoose(e.target.value)}
      >
        {sessionType === null && <option value="">No agent is served here</option>}
        {agents.map((agent) => {
          const heldReadOnly = agent.capabilities.includes("project_home_main");
          return (
            <option
              key={`${agent.daemonInstanceId}/${agent.sessionType}`}
              value={agent.sessionType}
              disabled={readOnlyOnly && !heldReadOnly}
            >
              {agent.label}
            </option>
          );
        })}
      </select>
      {incapable.map((agent) => (
        <p
          key={agent.sessionType}
          data-testid={`new-session-modal-agent-reason-${agent.sessionType}`}
          className="mt-1 text-xs text-muted-foreground"
        >
          {agent.label} cannot be held read-only.
        </p>
      ))}
    </div>
  );
}
