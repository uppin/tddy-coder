import type React from "react";
import { CreateSessionModelField } from "./CreateSessionModelField";
import type { AgentModelsState } from "./useAgentModels";
import { inputClass, labelClass } from "./createSessionFormStyles";
import { NewSessionModalAgentField } from "./NewSessionModalAgentField";
import type { SelectableAgent } from "./selectableAgentOptions";

export interface NewSessionModalCodingFieldsProps {
  /** The agents the session's host serves, in the daemon's order. */
  agents: readonly SelectableAgent[];
  /** The chosen agent's session type; `null` while the host serves none. */
  sessionType: string | null;
  onChooseAgent: (sessionType: string) => void;
  /** True for the Orchestrator kind: only `project_home_main` agents can be chosen. */
  readOnlyOnly: boolean;
  /** The models the modal offers — the roster's slice of what the agent serves. */
  agentModels: AgentModelsState;
  model: string;
  setModel: (model: string) => void;
  /** The effort field the agent's served levels render as; `null` for an agent without levels. */
  effortField: React.ReactNode;
  /** The provider field, when the harness can run on an account; `null` when it cannot. */
  providerField: React.ReactNode;
  /** The **Use Composer** choice — Cursor only, unchecked on every open. */
  composer?: { checked: boolean; onToggle: (checked: boolean) => void };
  /** The Coding kind's branch name; blank lets the daemon generate one. Other kinds: no field. */
  branch?: { value: string; onChange: (name: string) => void };
  /** The Coding kind's **More options** hand-off. Other kinds: no link. */
  onMoreOptions?: () => void;
}

/**
 * The agent-kind fields under the modal's shared controls (n34): agent, model, effort, provider —
 * and, for the Coding kind only, the branch name and the **More options** hand-off.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (4–6)
 */
export function NewSessionModalCodingFields({
  agents,
  sessionType,
  onChooseAgent,
  readOnlyOnly,
  agentModels,
  model,
  setModel,
  effortField,
  providerField,
  composer,
  branch,
  onMoreOptions,
}: NewSessionModalCodingFieldsProps): React.ReactElement {
  return (
    <>
      <NewSessionModalAgentField
        agents={agents}
        sessionType={sessionType}
        onChoose={onChooseAgent}
        readOnlyOnly={readOnlyOnly}
      />
      <div className="grid grid-cols-2 gap-3">
        <CreateSessionModelField agentModels={agentModels} model={model} setModel={setModel} />
        {effortField}
        {composer !== undefined && (
          <div className="flex items-end pb-1">
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                data-testid="new-session-modal-use-composer"
                checked={composer.checked}
                onChange={(e) => composer.onToggle(e.target.checked)}
              />
              Use Composer
            </label>
          </div>
        )}
        {providerField}
        {branch !== undefined && (
          <div>
            <label className={labelClass} htmlFor="new-session-modal-branch">
              Branch name
            </label>
            <input
              id="new-session-modal-branch"
              data-testid="new-session-modal-branch-input"
              className={inputClass}
              value={branch.value}
              placeholder="Generated when blank"
              onChange={(e) => branch.onChange(e.target.value)}
            />
          </div>
        )}
      </div>
      {onMoreOptions !== undefined && (
        <div className="flex justify-end">
          <button
            type="button"
            data-testid="new-session-modal-more-options"
            className="text-sm text-muted-foreground underline hover:text-foreground"
            onClick={onMoreOptions}
          >
            More options — attachments are not carried over
          </button>
        </div>
      )}
    </>
  );
}
