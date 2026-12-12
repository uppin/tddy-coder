import type { OrchestratorDefaults, ProjectEntry } from "tddy-client-web/gen/project_pb";
import type { SelectableAgent } from "./selectableAgentOptions";

/**
 * What a new orchestrator for a project starts with on one host (`#orchestrators` 11/11): the
 * composer's agent (`sessionType`), model, effort and provider account. Each `""` means "the
 * agent's (or host's) own default" — the composer then shows what the agent or host serves.
 */
export interface OrchestratorDefaultsChoice {
  model: string;
  effort: string;
  providerAccountId: string;
  sessionType: string;
}

/** Nothing saved: every control at the agent's own default. */
export const NO_ORCHESTRATOR_DEFAULTS: OrchestratorDefaultsChoice = {
  model: "",
  effort: "",
  providerAccountId: "",
  sessionType: "",
};

/** The fields of a `ListProjects` row the defaults are read from. */
export type ProjectDefaultsRow = Pick<ProjectEntry, "projectId" | "daemonInstanceId" | "orchestratorDefaults">;

/**
 * The defaults `projectId` has saved on `daemonInstanceId`, read from a `ListProjects` answer: the
 * row for that project **on that host** — defaults are per host, as main is — or
 * {@link NO_ORCHESTRATOR_DEFAULTS} when that host lists no such row or saved none.
 */
export function orchestratorDefaultsFor(
  projects: readonly ProjectDefaultsRow[],
  projectId: string,
  daemonInstanceId: string,
): OrchestratorDefaultsChoice {
  const row = projects.find((p) => p.projectId === projectId && p.daemonInstanceId === daemonInstanceId);
  const defaults = row?.orchestratorDefaults;
  if (!defaults) return NO_ORCHESTRATOR_DEFAULTS;
  return {
    model: defaults.model ?? "",
    effort: defaults.effort ?? "",
    providerAccountId: defaults.providerAccountId ?? "",
    sessionType: defaults.sessionType ?? "",
  };
}

/**
 * The `SetProjectOrchestratorDefaultsRequest.defaults` the settings pane sends for `choice`:
 * `undefined` — clear — when every control is at the agent's own default, so a project whose
 * defaults were all cleared lists none.
 */
export function orchestratorDefaultsMessage(
  choice: OrchestratorDefaultsChoice,
): Omit<OrchestratorDefaults, "$typeName" | "$unknown"> | undefined {
  if (
    choice.model === "" &&
    choice.effort === "" &&
    choice.providerAccountId === "" &&
    choice.sessionType === ""
  ) {
    return undefined;
  }
  return {
    model: choice.model,
    effort: choice.effort,
    providerAccountId: choice.providerAccountId,
    sessionType: choice.sessionType,
  };
}

/**
 * Picks the initial orchestrator `sessionType` from a host's `project_home_main`-capable agents
 * and a project's saved `sessionType` default. Falls back to the first capable agent when
 * nothing is saved or the saved type is not offered on that host.
 */
export function resolveOrchestratorSessionType(
  capableAgents: readonly { sessionType: string }[],
  savedSessionType: string,
): string | null {
  if (savedSessionType !== "" && capableAgents.some((a) => a.sessionType === savedSessionType)) {
    return savedSessionType;
  }
  const first = capableAgents.find((a) => a.sessionType !== "");
  return first ? first.sessionType : null;
}

/**
 * Agents on `daemonInstanceId` that declare `project_home_main` and a non-empty `sessionType`
 * — the candidates both Project Settings and NewSessionModal's Orchestrator kind select from.
 */
export function capableOrchestratorAgents<
  T extends Pick<SelectableAgent, "daemonInstanceId" | "capabilities" | "sessionType">,
>(agents: readonly T[], daemonInstanceId: string): T[] {
  return agents.filter(
    (a) =>
      a.daemonInstanceId === daemonInstanceId &&
      a.capabilities.includes("project_home_main") &&
      a.sessionType !== "",
  );
}
