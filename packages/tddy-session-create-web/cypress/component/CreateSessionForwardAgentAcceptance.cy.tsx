/**
 * Acceptance tests: the new-session form offers "Forward my SSH agent" for a derived host, and shows
 * why the daemon refused a target start (`#target-key` 2/3).
 *
 * A session on a derived host (an SSH alias or a Coder workspace) uses the target's own ssh agent for
 * its git by default, so it keeps working when this computer sleeps. Forwarding this computer's agent
 * instead is the operator's explicit choice: offered only for a derived host, unchecked every time,
 * sent only together with the start's `target`, and warned about once ticked. When the daemon refuses
 * a target start because the key would need this computer, the form shows the daemon's reason as it
 * was written: it names the target, the key and the fixes.
 *
 * The derived host arrives through the clients port double; the RPCs go to the in-memory ConnectRPC
 * backend, so the tests assert on the typed request the form sent.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md.
 */

import { aClientsPortDouble } from "tddy-client-web/testkit";
import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { SessionService, SessionTargetSchema } from "tddy-client-web/gen/session_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { DaemonHost } from "tddy-client-web";
import { createSessionPage } from "../support/pages/createSessionPage";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/** The daemon that reaches the derived host — its parent. */
const PARENT_DAEMON = "workstation-1";
/** The SSH config alias the derived host is known by on its parent. */
const BUILDBOX_ALIAS = "buildbox";
/** The derived host's id: its parent, its kind, its alias. */
const BUILDBOX = `${PARENT_DAEMON}/ssh/${BUILDBOX_ALIAS}`;
/** The Agent select's option value: the agent, on the daemon that offers it. */
const CLAUDE_OPTION = `claude@${PARENT_DAEMON}`;

/** One daemon, and the SSH host it reaches, as the host directory lists them. */
const HOSTS: DaemonHost[] = [
  { instanceId: PARENT_DAEMON, label: "workstation-1 (this daemon)" },
  {
    instanceId: BUILDBOX,
    label: BUILDBOX_ALIAS,
    parent: PARENT_DAEMON,
    target: create(SessionTargetSchema, {
      kind: { case: "ssh", value: { configHost: BUILDBOX_ALIAS } },
    }),
  },
];

/** What the daemon says when buildbox's key would need this computer (#1102's refusal). */
const KEY_REFUSAL =
  "ssh target buildbox: the key /home/dev/.ssh/id_ed25519 that git uses for github.com has a passphrase, " +
  "and no ssh-agent runs on buildbox to hold it.\n" +
  "Fix it by running an ssh-agent at login on buildbox, by removing the key's passphrase, " +
  'or by starting the session with "Forward my SSH agent".';

/** A backend seeded with every RPC CreateSessionPane issues before it starts a session. */
function aFormBackend(): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () =>
      withDeclaredSessionTypes({
        agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude") }],
      }),
    )
    .onUnary(CatalogService.method.listTools, () => ({
      tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }],
    }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({
      branches: ["origin/main"],
      defaultRemote: "origin",
    }));
}

/** A backend whose daemon starts every session it is asked for. */
function aCreateSessionBackend(): InMemoryRpcBackend {
  return aFormBackend().onUnary(SessionService.method.startSession, () => ({
    sessionId: "forwarding-1",
  }));
}

/** A backend whose daemon refuses every start with buildbox's key refusal. */
function aBackendRefusingTheTargetsKey(): InMemoryRpcBackend {
  return aFormBackend().failWith(
    SessionService.method.startSession,
    Code.FailedPrecondition,
    KEY_REFUSAL,
  );
}

function mountCreatePane(backend: InMemoryRpcBackend) {
  cy.mountWithClients(
    <CreateSessionPane
      onHandedOff={cy.stub().as("onHandedOff")}
      client={createClient(SessionService, backend.transport())}
      projectClient={createClient(ProjectService, backend.transport())}
      catalogClient={createClient(CatalogService, backend.transport())}
      sessionFilesClient={createClient(SessionFilesService, backend.transport())}
      worktreeClient={createClient(WorktreeService, backend.transport())}
      sessionToken="fake-token"
      onCancel={cy.stub()}
      onCreated={cy.stub()}
    />,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: HOSTS }) },
  );
}

/** Fill the required fields and choose `host`. */
function aStartOn(host: string) {
  createSessionPage.selectProject("proj-1");
  createSessionPage.selectAgent(CLAUDE_OPTION);
  createSessionPage.selectHost(host);
}

/** The forwarding choice of the one start the form sent, with the target it went with. */
function theForwardingOfTheStart(backend: InMemoryRpcBackend) {
  return backend.callsTo(SessionService.method.startSession).map((start) => ({
    targetKind: start.target?.kind.case,
    forwardSshAgent: start.forwardSshAgent,
  }));
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearAllSessionStorage();
});

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

it('offers "Forward my SSH agent", unchecked, once a derived host is chosen', () => {
  // Given
  mountCreatePane(aCreateSessionBackend());

  // When
  createSessionPage.selectHost(BUILDBOX);

  // Then
  createSessionPage
    .forwardSshAgentToggle()
    .should("not.be.checked")
    .closest("label")
    .should("contain.text", "Forward my SSH agent");
});

it("does not offer it on the daemon's own host", () => {
  // Given
  mountCreatePane(aCreateSessionBackend());

  // When
  createSessionPage.selectHost(PARENT_DAEMON);

  // Then
  createSessionPage.forwardSshAgentToggle({ timeout: 500 }).should("not.exist");
});

it("a start with it ticked forwards the operator's agent to the target", () => {
  // Given
  const backend = aCreateSessionBackend();
  mountCreatePane(backend);
  aStartOn(BUILDBOX);

  // When
  createSessionPage.forwardSshAgentToggle().check();
  createSessionPage.submit();

  // Then
  cy.wrap(null).should(() => {
    expect(theForwardingOfTheStart(backend)).to.deep.equal([
      { targetKind: "ssh", forwardSshAgent: true },
    ]);
  });
});

it("a start that leaves it unticked does not forward the agent", () => {
  // Given
  const backend = aCreateSessionBackend();
  mountCreatePane(backend);
  aStartOn(BUILDBOX);

  // When
  createSessionPage.submit();

  // Then
  cy.wrap(null).should(() => {
    expect(theForwardingOfTheStart(backend)).to.deep.equal([
      { targetKind: "ssh", forwardSshAgent: false },
    ]);
  });
});

it("warns that git stops working when this computer sleeps, once it is ticked", () => {
  // Given
  mountCreatePane(aCreateSessionBackend());
  createSessionPage.selectHost(BUILDBOX);
  createSessionPage.forwardSshAgentWarning({ timeout: 500 }).should("not.exist");

  // When
  createSessionPage.forwardSshAgentToggle().check();

  // Then
  createSessionPage
    .forwardSshAgentWarning()
    .should("be.visible")
    .and("contain.text", "stops working when this computer sleeps");
});

it("choosing another host clears the choice", () => {
  // Given a tick on the derived host
  const backend = aCreateSessionBackend();
  mountCreatePane(backend);
  aStartOn(BUILDBOX);
  createSessionPage.forwardSshAgentToggle().check();

  // When the operator goes to the daemon's own host and back
  createSessionPage.selectHost(PARENT_DAEMON);
  createSessionPage.selectHost(BUILDBOX);

  // Then the choice is fresh again
  createSessionPage.forwardSshAgentToggle().should("not.be.checked");
});

it("a target start the daemon refuses shows its reason without the RPC code", () => {
  // Given a daemon that refuses buildbox's start because its key would need this computer
  mountCreatePane(aBackendRefusingTheTargetsKey());
  aStartOn(BUILDBOX);

  // When
  createSessionPage.submit();

  // Then the operator reads the daemon's reason exactly as written, announced as an alert
  createSessionPage.error().should("have.text", KEY_REFUSAL).and("have.attr", "role", "alert");
});
