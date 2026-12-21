/**
 * Acceptance tests: the create-session form puts a host's passphrase question in front of the
 * operator while their start is waiting on it — and listens to the host that is doing the cloning.
 *
 * `StartPassphrasePrompt` itself is pinned in `CreateSessionClonePassphraseAcceptance.cy.tsx`. What
 * only the real pane can show is the wiring: that a submitted start opens the feed, that the dialog
 * names the right host, and that the pane — which is handed its session token as a prop and is
 * mounted here without the auth context — still renders.
 *
 * The serving daemon's own prompts arrive through its prompt store (`#vault-prompt` 2/5), in
 * plaintext over the local link; any other host keeps the per-host encrypted path until
 * `#vault-prompt` 4/5. So the co-located start below drives the store double, while the split
 * start keeps driving the per-host feed.
 *
 * Feature: docs/ft/daemon/clone-ssh-passphrase.md
 */

import React from "react";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { aDisconnectedRoom } from "tddy-livekit-web/testkit";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CreateSessionPane } from "tddy-session-create-web";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { HostPromptOperation, HostService } from "tddy-client-web/gen/host_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import type { DaemonHost } from "tddy-client-web";
import { SelectedDaemonProvider } from "../../src/app/rpc/selectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aHostPromptFeed, type HostPromptFeed } from "../support/rpc/hostPromptFeed";
import { anRsaOaepKeypair, fingerprintOf } from "../support/hostKeys";
import { createSessionPage } from "../support/pages/createSessionPage";
import { hostPassphraseDialogPage as dialog } from "../support/pages/hostsScreenPage";

/** The daemon running the agent — and, for a co-located start, the one that clones. */
const AGENT_HOST = "laptop-a";
/** The daemon holding the checkout — the one that clones for a split start. */
const CODEBASE_HOST = "workstation-b";
const DAEMON_HOSTS: DaemonHost[] = [
  { instanceId: AGENT_HOST, label: "laptop-a (this daemon)" },
  { instanceId: CODEBASE_HOST, label: "workstation-b" },
];
const KEY_ON_THE_HOST = "/home/mantas/.ssh/id_rsa";

/** How long the surface has to open the store's feed after submit — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

let hostPublicKey: Uint8Array;
let hostFingerprint: string;

/** A host whose start never finishes: it is waiting on something, which is the state under test. */
function aBackendWhoseStartWaits(
  feed: HostPromptFeed,
  store: OperatorPromptStoreDouble,
): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () => withDeclaredSessionTypes({
      agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude"), }],
    }))
    .onUnary(CatalogService.method.listTools, () => ({
      tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }],
    }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({
      branches: ["origin/main"],
      defaultRemote: "origin",
    }))
    .implement(SessionService, {
      // eslint-disable-next-line require-yield
      async *streamStartSession() {
        await new Promise<never>(() => undefined);
      },
    })
    .implement(HostService, {
      ...feed.handlers,
      answerHostPrompt: async () => ({ accepted: true, rejectionReason: "" }),
    })
    .implement(store.service, store.handlers);
}

/** The pane as production mounts it: handed its token as a prop, with no auth context around it. */
function mountCreatePane(backend: InMemoryRpcBackend) {
  mountWithRpc(
    <SelectedDaemonProvider room={aDisconnectedRoom()} daemons={DAEMON_HOSTS} servingInstanceId={AGENT_HOST}>
      <CreateSessionPane
        client={createClient(SessionService, backend.transport())}
        projectClient={createClient(ProjectService, backend.transport())}
        catalogClient={createClient(CatalogService, backend.transport())}
        sessionFilesClient={createClient(SessionFilesService, backend.transport())}
        worktreeClient={createClient(WorktreeService, backend.transport())}
        sessionToken="fake-token"
        onCancel={cy.stub()}
        onCreated={cy.stub()}
      />
    </SelectedDaemonProvider>,
    backend,
  );
}

function theHostAsksForAPassphrase(feed: HostPromptFeed, host: string) {
  // The feed opens when the start is submitted and not before; a prompt raised earlier reaches nobody.
  cy.wrap(null).should(() => expect(feed.subscriptionCount()).to.equal(1));
  cy.then(() =>
    feed.raise({
      promptId: "prompt-1",
      daemonInstanceId: host,
      subject: KEY_ON_THE_HOST,
      hostPublicKey,
      hostPublicKeyFingerprint: hostFingerprint,
    }),
  );
}

function theServingDaemonAsksForAPassphrase(store: OperatorPromptStoreDouble) {
  // The store feed opens when the start is submitted and not before; until the surface subscribes,
  // every later step would time out on a symptom.
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() =>
    store.raise({
      promptId: "prompt-1",
      daemonInstanceId: AGENT_HOST,
      subject: KEY_ON_THE_HOST,
      operation: HostPromptOperation.CLONE,
    }),
  );
}

describe("Passphrase prompt on the create-session form", () => {
  before(() => {
    cy.wrap(anRsaOaepKeypair()).then(async (keypair) => {
      hostPublicKey = (keypair as { spkiDer: Uint8Array }).spkiDer;
      hostFingerprint = await fingerprintOf(hostPublicKey);
    });
  });

  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearAllSessionStorage();
    cy.clearLocalStorage();
  });

  it("opens no prompt feed until a start is submitted", () => {
    // Given a form nobody has submitted
    const feed = aHostPromptFeed();
    const store = anOperatorPromptStore();
    mountCreatePane(aBackendWhoseStartWaits(feed, store));
    createSessionPage.switchToClaudeCliSession();
    createSessionPage.selectProject("proj-1");

    // Then neither channel was opened and no dialog is shown
    cy.then(() => expect(feed.subscriptionCount()).to.equal(0));
    cy.then(() => expect(store.subscriptionCount()).to.equal(0));
    dialog.root(AGENT_HOST).should("not.exist");
  });

  it("asks for the passphrase of the session's own host while a co-located start waits", () => {
    // Given a co-located start that is waiting on its host — the serving daemon, whose prompts
    // arrive through its prompt store rather than the per-host feed
    const feed = aHostPromptFeed();
    const store = anOperatorPromptStore();
    mountCreatePane(aBackendWhoseStartWaits(feed, store));
    createSessionPage.switchToClaudeCliSession();
    createSessionPage.selectProject("proj-1");
    createSessionPage.submit();

    // When the serving daemon asks for the key's passphrase
    theServingDaemonAsksForAPassphrase(store);

    // Then the operator is asked, naming that host and the key — and the per-host feed stayed shut
    dialog.root(AGENT_HOST).should("contain.text", KEY_ON_THE_HOST);
    cy.then(() => expect(feed.subscriptionCount()).to.equal(0));
  });

  it("asks the codebase host, not the agent host, when the codebase is placed elsewhere", () => {
    // Given a split start: the agent runs on one host, the worktree is cloned on another
    const feed = aHostPromptFeed();
    const store = anOperatorPromptStore();
    mountCreatePane(aBackendWhoseStartWaits(feed, store));
    createSessionPage.switchToClaudeCliSession();
    createSessionPage.selectProject("proj-1");
    createSessionPage.enableManagedCodebase();
    createSessionPage.selectCodebaseHost(CODEBASE_HOST);
    createSessionPage.submit();

    // When the host that is cloning asks for a passphrase
    theHostAsksForAPassphrase(feed, CODEBASE_HOST);

    // Then the dialog is the codebase host's, and the agent host is not the one being asked
    dialog.root(CODEBASE_HOST).should("contain.text", KEY_ON_THE_HOST);
    dialog.root(AGENT_HOST).should("not.exist");
  });
});
