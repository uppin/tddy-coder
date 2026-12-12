import { useEffect, useRef, useState } from "react";
import { create } from "@bufbuild/protobuf";
import type { Client } from "@connectrpc/connect";
import type { AccountsService } from "tddy-client-web/gen/accounts_pb";
import { ModelInfoSchema, type CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { ProjectEntry } from "tddy-client-web/gen/project_pb";
import { BUILT_IN_PROVIDER } from "./CreateSessionProviderField";
import { offersComposerChoice, rosterDefaultModel, rosterModels } from "./modelRoster";
import {
  capableOrchestratorAgents,
  orchestratorDefaultsFor,
  resolveOrchestratorSessionType,
} from "./orchestratorDefaults";
import type { NewSessionKind } from "./newSessionKind";
import type { SelectableAgent } from "./selectableAgentOptions";
import { useAgentModels, type AgentModelsState } from "./useAgentModels";
import { useCreateSessionEffort } from "./useCreateSessionEffort";
import { useProviderDefault, useProviderRoutes } from "./useProviderRoutes";
import { useSelectableAgents } from "./useSelectableAgents";

export interface NewSessionModalCatalogInput {
  catalogClient: Client<typeof CatalogService>;
  accountsClient?: Client<typeof AccountsService>;
  sessionToken: string;
  projectId: string;
  /** The host's `ListProjects` rows — the Orchestrator kind's saved defaults and the Main
   * checkout kind's primary checkout are read from them. */
  projects: readonly ProjectEntry[];
  /** The kind whose agent and model controls the catalog state serves. */
  kind: NewSessionKind;
  /** The daemon the agents, models and saved defaults come from: a derived host's parent. */
  resolvedDaemon: string;
  /** The daemon this modal is connected to — the fan-out's home read. */
  connectedInstanceId: string;
}

/**
 * The agent-and-model catalog NewSessionModal's agent kinds are filled from (n34): the agents the
 * chosen host serves, the chosen agent's models as the roster slices them (AGENTS.md § Agents and
 * models), the effort levels it declares, the provider accounts its harness can run on, and — for
 * the Orchestrator kind — the project's saved defaults, which pre-fill model, effort and provider.
 *
 * The models are probed by the agent itself, not its session type: a host may serve several session
 * types off one spec, and `ListAgentModels` is per agent. A provider account does not swap the
 * model catalog — the roster pairs the harness with a family, and the account only names where the
 * harness runs.
 *
 * Split out of `NewSessionModal.tsx` to keep that file inside its 500-line budget.
 */
export function useNewSessionModalCatalog({
  catalogClient,
  accountsClient,
  sessionToken,
  projectId,
  projects,
  kind,
  resolvedDaemon,
  connectedInstanceId,
}: NewSessionModalCatalogInput) {
  const { agents, failures: agentFailures } = useSelectableAgents(catalogClient, connectedInstanceId);

  const agentsOnHost = agents.filter((a) => a.daemonInstanceId === resolvedDaemon && a.sessionType !== "");
  const capableAgents = capableOrchestratorAgents(agents, resolvedDaemon);
  const projectOnHost = projects.find((p) => p.projectId === projectId && p.daemonInstanceId === resolvedDaemon);
  const savedDefaults = orchestratorDefaultsFor(projects, projectId, resolvedDaemon);

  const [agentChoice, setAgentChoice] = useState<string | null>(null);
  const [composer, setComposer] = useState(false);
  // A kind or host change starts the agent choice over: each kind's default is its own.
  useEffect(() => {
    setAgentChoice(null);
  }, [kind, resolvedDaemon]);
  const defaultSessionType =
    kind === "orchestrator"
      ? resolveOrchestratorSessionType(capableAgents, savedDefaults.sessionType)
      : (agentsOnHost[0]?.sessionType ?? null);
  const chosenAgent =
    agentChoice !== null ? agentsOnHost.find((a) => a.sessionType === agentChoice) : undefined;
  const sessionType =
    kind === "shell" ? null : agentChoice !== null && chosenAgent !== undefined ? agentChoice : defaultSessionType;
  const selectedAgent = agentsOnHost.find((a) => a.sessionType === sessionType);

  // The models the chosen agent serves, probed by the agent itself.
  const vendorModels = useAgentModels(catalogClient, sessionToken, selectedAgent?.id ?? "", resolvedDaemon);
  // Until the probe is *for* the agent now chosen, the served list is the previous agent's and is
  // not shown: the probe effect clears it a tick after the choice, and a model field showing one
  // agent's default over another agent's list is exactly the gap this closes.
  const selectedAgentId = selectedAgent?.id ?? "";
  const probedAgentRef = useRef(selectedAgentId);
  // Runs after the probe hook's own effect in every commit, so the ref is current whenever state
  // is read again.
  useEffect(() => {
    probedAgentRef.current = selectedAgentId;
  });
  const probeIsForTheAgent = probedAgentRef.current === selectedAgentId;
  const servedModels = probeIsForTheAgent
    ? vendorModels
    : { models: [], defaultModel: "", loading: true, error: null };

  // The provider accounts the harness can run on: none for an agent whose spec names no route kind.
  const providerHarness =
    selectedAgent !== undefined && (selectedAgent.routeProviders ?? []).length === 0
      ? null
      : (sessionType ?? null);
  const providerRoutes = useProviderRoutes(accountsClient, sessionToken, providerHarness);
  // Where the session's harness runs. `null` until the operator chooses: an untouched form names no
  // provider, so a default the daemon holds for the harness may still decide; choosing "built in"
  // is an explicit choice that overrides it.
  const [providerChoice, setProviderChoice] = useState<string | null>(null);
  useEffect(() => {
    setProviderChoice(null);
  }, [providerHarness]);
  const providerDefault = useProviderDefault(accountsClient, sessionToken, providerHarness);
  useEffect(() => {
    const usable = providerRoutes.choices.some((choice) => choice.accountId === providerDefault && choice.supported);
    if (providerDefault !== null && usable) {
      setProviderChoice((chosen) => chosen ?? providerDefault);
    }
  }, [providerDefault, providerRoutes.choices]);
  const providerAccountId = providerChoice !== null && providerChoice !== BUILT_IN_PROVIDER ? providerChoice : "";

  // The roster, not the served list, decides what the modal offers (AGENTS.md § Agents and models).
  // Both read the guarded view, not the probe's raw state: between choosing an agent and its probe
  // answering, the raw state still holds the previous agent's models, and a roster computed from
  // those would offer — and, on a start, send — one agent's models for another.
  const rosterList = rosterModels(sessionType ?? "", servedModels.models, { composer });
  const rosterDefault = rosterDefaultModel(sessionType ?? "", servedModels.defaultModel);
  const [modelChoice, setModelChoice] = useState<string | null>(null);
  useEffect(() => {
    setModelChoice(null);
  }, [sessionType, resolvedDaemon, composer]);
  const defaultsApplyToSessionType =
    kind === "orchestrator" &&
    (agentChoice === null || agentChoice === defaultSessionType) &&
    (savedDefaults.sessionType === "" || sessionType === savedDefaults.sessionType);
  const model =
    defaultsApplyToSessionType && modelChoice === null && savedDefaults.model !== ""
      ? savedDefaults.model
      : modelChoice !== null && rosterList.some((m) => m.id === modelChoice)
        ? modelChoice
        : rosterDefault;
  const agentModels: AgentModelsState = {
    models: rosterList.map((m) => create(ModelInfoSchema, { id: m.id, label: m.label })),
    defaultModel: rosterDefault,
    loading: servedModels.loading,
    error: servedModels.error,
  };

  const { effort, effortField } = useCreateSessionEffort(
    selectedAgent,
    defaultsApplyToSessionType ? savedDefaults.effort : "",
  );

  // The saved provider account pre-fills the Orchestrator kind's provider field, as the model and
  // effort do; a change here is for this start only and saves nothing.
  useEffect(() => {
    if (defaultsApplyToSessionType && savedDefaults.providerAccountId) {
      setProviderChoice(savedDefaults.providerAccountId);
    }
  }, [defaultsApplyToSessionType, savedDefaults.providerAccountId]);

  return {
    agentsOnHost,
    agentFailures,
    capableAgents,
    projectOnHost,
    savedDefaults,
    sessionType,
    chooseAgent: setAgentChoice,
    composer,
    setComposer,
    agentModels,
    model,
    setModel: setModelChoice,
    effort,
    effortField,
    providerChoice,
    setProviderChoice,
    providerHarness,
    providerRoutes,
    providerAccountId,
    /** The operator explicitly chose the vendor, overriding any default account. */
    providerBuiltIn: providerChoice === BUILT_IN_PROVIDER,
    /** Whether the modal shows **Use Composer** — Cursor only, unchecked on every open. */
    offersComposerChoice: sessionType !== null && offersComposerChoice(sessionType),
  };
}

export type NewSessionModalCatalog = ReturnType<typeof useNewSessionModalCatalog>;
