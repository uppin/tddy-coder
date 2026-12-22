/**
 * Acceptance: the create-session pane asks for provider routes only for an agent whose catalog
 * row says a route can point it elsewhere (`#agent-tools 12/12`).
 *
 * `ListAgents` rows carry each agent's kind, harness and `routeProviders`, read from its spec. A
 * specialized agent definition (a MODEL row) and an agent that always runs on its own vendor have
 * none, so the pane neither offers the provider field nor asks `ListProviderRoutes` for them.
 *
 * Feature doc: docs/ft/daemon/session-agent-roster.md
 * Closes the tool-session provider picker's missing harness metadata (#801).
 */
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { AccountsService } from "tddy-client-web/gen/accounts_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { AgentKind } from "tddy-client-web/gen/types_pb";
import { TEST_IDS, byTestId } from "../support/testIds";
import { withDeclaredSessionTypes } from "../support/servedAgents";

/** A coding agent from the registry, routable to `routeProviders`. */
function aCodingAgent(id: string, routeProviders: string[]) {
  return { id, label: id, kind: AgentKind.CODING_AGENT, harness: id, routeProviders };
}

/** A specialized agent definition: no harness, nothing to route. */
function aDefinition(id: string) {
  return { id, label: id, kind: AgentKind.MODEL, harness: "", routeProviders: [] };
}

/**
 * A daemon listing Claude (routable to Anthropic) first and the `reviewer` definition second, and
 * answering every `ListProviderRoutes` with one usable account — so any request the pane makes is
 * visible as a call and as a shown field.
 */
function aBackend(): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () => withDeclaredSessionTypes({
      agents: [aCodingAgent("claude", ["anthropic"]), aDefinition("reviewer")],
    }))
    .onUnary(CatalogService.method.listTools, () => ({
      tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }],
    }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "opus", label: "Opus" }],
      defaultModel: "opus",
    }))
    .onUnary(AccountsService.method.listProviderRoutes, () => ({
      harnessRoutable: true,
      harnessReason: "",
      options: [
        { accountId: "anthropic-team", label: "Anthropic team", preset: "anthropic", supported: true, reason: "" },
      ],
    }))
    .onUnary(AccountsService.method.listProviderAccountModels, () => ({ modelIds: [] }));
}

function mountWith(backend: InMemoryRpcBackend) {
  const transport = backend.transport();
  cy.mountWithClients(
    <CreateSessionPane
      onHandedOff={cy.stub().as("onHandedOff")}
      client={createClient(SessionService, transport)}
      projectClient={createClient(ProjectService, transport)}
      catalogClient={createClient(CatalogService, transport)}
      accountsClient={createClient(AccountsService, transport)}
      sessionFilesClient={createClient(SessionFilesService, transport)}
      worktreeClient={createClient(WorktreeService, transport)}
      sessionToken="tok"
      onCancel={cy.stub()}
      onCreated={cy.stub()}
    />,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: [] }) },
  );
}

function routeRequestsTo(backend: InMemoryRpcBackend): string[] {
  return backend.callsTo(AccountsService.method.listProviderRoutes).map((call) => call.harness);
}

describe("CreateSessionPane — provider routes follow the catalog's route support", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("does not request provider routes for an agent whose route support is empty", () => {
    // Given — Claude, routable, is selected first: the positive control
    const backend = aBackend();
    mountWith(backend);
    byTestId(TEST_IDS.createSessionProviderField).should("exist");

    // When
    byTestId(TEST_IDS.createSessionAgentSelect).select("reviewer");

    // Then — no field for the definition, and the only harness ever asked about is Claude's
    byTestId(TEST_IDS.createSessionProviderField).should("not.exist");
    cy.wrap(null).should(() => {
      expect(new Set(routeRequestsTo(backend))).to.deep.equal(new Set(["claude"]));
    });
  });
});
