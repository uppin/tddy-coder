/**
 * Acceptance: a key passphrase a session is waiting on is an inbox item of that session, and is
 * answered through the serving daemon's prompt store (`#vault-prompt` 4/5).
 *
 * The daemon publishes a `PENDING_PASSPHRASE` session notification naming the host and the prompt —
 * never the key. The drawer row and the session view turn it into an "Unlock key" item; the item
 * opens the Hosts screen's passphrase dialog bound to **that** prompt id, reading the prompt from
 * the operator's own prompt store, and the answer goes back to the store in plaintext over the
 * local link — for a peer's prompt under the peer's id, which the serving daemon encrypts under
 * the key it pinned for that peer. A notification whose prompt the store does not carry is another
 * operator's key.
 *
 * Driven over the in-memory daemon (`aSessionServiceBackend`): the notification feed and the store
 * are push-driven fakes the spec raises at the moment it wants, and the store's answer is unary, so
 * each answer is recorded and read back off the double.
 *
 * PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md
 */

import React from "react";
import { HostService, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { PassphraseOperation } from "tddy-client-web/gen/activity_pb";
import { daemonRpcIdentity, type DaemonHost } from "tddy-client-web";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { mountWithPerDaemonLiveKitRpc } from "../support/rpc/perDaemonLiveKitRpc";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import {
  aPendingPassphraseNotification,
  aSessionNotificationFeed,
  type SessionNotificationFeed,
} from "../support/rpc/sessionNotificationFeed";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { hostPassphraseDialogPage } from "../support/pages/hostsScreenPage";
import { pendingPassphrasePage } from "../support/pages/pendingPassphrasePage";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/** The daemon serving this UI. */
const THIS_HOST: DaemonHost = { instanceId: "local", label: "local (this daemon)" };
/** A peer daemon, reached over the common room. */
const PEER_HOST: DaemonHost = { instanceId: "server-2", label: "server-2" };

/** A running session on this host, whose push is blocked on a key passphrase. */
const SESSION_HERE = {
  sessionId: "unlock-here-aaaaaaaa-0000-4000-8000-000000000001",
  createdAt: "2026-12-09T09:00:00Z",
  status: "active",
  repoPath: "/home/ada/feature-unlock",
  pid: 51001,
  isActive: true,
  projectId: "proj-unlock",
  daemonInstanceId: THIS_HOST.instanceId,
  pendingElicitation: false,
};
const SESSION_HERE_LABEL = "feature-unlock";

/** A running session on the peer, whose clone is blocked on a key passphrase the peer asks for. */
const SESSION_ON_PEER = {
  sessionId: "bbbbbbbb-0000-4000-8000-000000000002",
  createdAt: "2026-12-09T08:00:00Z",
  status: "active",
  repoPath: "/home/ada/peer-checkout",
  pid: 51002,
  isActive: true,
  projectId: "proj-unlock-peer",
  daemonInstanceId: PEER_HOST.instanceId,
  pendingElicitation: false,
};
const SESSION_ON_PEER_LABEL = "peer-checkout";

const PROMPT_ID = "prompt-unlock-1";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";
const PASSPHRASE = "correct horse battery staple";
const OPERATOR_TOKEN = "fake-token";

/** How long the surface has to open the store's feed — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

/**
 * The prompt `host` raises for `sessionId`, as the serving daemon's store shows it: under the
 * raising host's id, with the session and operation the dialog names.
 */
function thePrompt(host: DaemonHost, sessionId: string, overrides: { promptId?: string; subject?: string; operation?: HostPromptOperation } = {}) {
  return {
    promptId: PROMPT_ID,
    daemonInstanceId: host.instanceId,
    subject: KEY_PATH,
    sessionId,
    operation: HostPromptOperation.PUSH,
    ...overrides,
  };
}

/** The notification the serving daemon publishes for that prompt: the host and the prompt, no key. */
function theNotification(host: DaemonHost, session: { sessionId: string }, label: string) {
  return aPendingPassphraseNotification(session.sessionId, label, {
    daemonInstanceId: host.instanceId,
    promptId: PROMPT_ID,
    operation: PassphraseOperation.PUSH,
  });
}

/** The sessions drawer of one daemon that both lists the session and keeps its prompts. */
function aDrawerOnThisHost(): {
  backend: SessionServiceBackend;
  notifications: SessionNotificationFeed;
  store: OperatorPromptStoreDouble;
} {
  const notifications = aSessionNotificationFeed();
  const store = anOperatorPromptStore();
  const backend = aSessionServiceBackend({
    sessions: [SESSION_HERE],
    sessionNotifications: notifications,
    hostPrompts: aHostPromptFeed(),
  }).implement(store.service, store.handlers);
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />, [THIS_HOST]), backend);
  untilTheNotificationFeedIsOpen(notifications);
  return { backend, notifications, store };
}

/**
 * The drawer of this daemon, with a session on a peer: the serving daemon's store carries the
 * peer's prompt under the peer's id, the way the serving daemon's follows merge it (`#vault-prompt`
 * 4/5). Each host still answers from its own backend, so a host call landing on the peer's backend
 * proves it was routed to the peer.
 */
function aDrawerWithAPeerRaisingThePrompt(): {
  thisHost: SessionServiceBackend;
  peer: SessionServiceBackend;
  notifications: SessionNotificationFeed;
  store: OperatorPromptStoreDouble;
} {
  const notifications = aSessionNotificationFeed();
  const store = anOperatorPromptStore();
  const thisHost = aSessionServiceBackend({
    daemons: [
      { instanceId: THIS_HOST.instanceId, label: THIS_HOST.label, isLocal: true },
      { instanceId: PEER_HOST.instanceId, label: PEER_HOST.label, isLocal: false },
    ],
    sessions: [SESSION_HERE],
    sessionNotifications: notifications,
    hostPrompts: aHostPromptFeed(),
  }).implement(store.service, store.handlers);
  const peer = aSessionServiceBackend({ sessions: [SESSION_ON_PEER], hostPrompts: aHostPromptFeed() });
  mountWithPerDaemonLiveKitRpc(
    withSelectedDaemon(<SessionsDrawerScreen />, [THIS_HOST, PEER_HOST], [
      // The peer session's coder is live in the common room, which is how a cross-host row is listed.
      `daemon-${PEER_HOST.instanceId}-${SESSION_ON_PEER.sessionId}`,
    ]),
    {
      [daemonRpcIdentity(THIS_HOST.instanceId)]: thisHost,
      [daemonRpcIdentity(PEER_HOST.instanceId)]: peer,
    },
    { httpBackend: thisHost },
  );
  untilTheNotificationFeedIsOpen(notifications);
  return { thisHost, peer, notifications, store };
}

/** Both feeds are push-driven, so a spec must not push before the screen has subscribed. */
function untilTheNotificationFeedIsOpen(notifications: SessionNotificationFeed) {
  cy.wrap(null, { log: false }).should(() => {
    expect(notifications.subscriptionCount(), "the drawer's notification stream").to.equal(1);
  });
}

/** The store is push-driven too: a spec must not raise before the item has subscribed. */
function untilTheStoreFeedIsOpen(store: OperatorPromptStoreDouble) {
  // At least one, not exactly one: the drawer row and the session-view banner each open their own
  // subscription, so the count is whatever is mounted — what the spec needs is that the store is
  // open before it raises a prompt on it.
  cy.wrap(null, { log: false, timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() => {
    expect(store.subscriptionCount(), "the operator's prompt store").to.be.at.least(1);
  });
}

/** Type the passphrase into the open dialog and send it. */
function answerWithThePassphrase() {
  hostPassphraseDialogPage.input().type(PASSPHRASE);
  hostPassphraseDialogPage.submit().click();
}

/** Assert the store took exactly one answer: this operator's, for `PROMPT_ID` on `host`. */
function expectTheAnswerInTheStore(store: OperatorPromptStoreDouble, host: DaemonHost) {
  cy.wrap(null).should(() =>
    expect(store.answers()).to.deep.equal([
      {
        sessionToken: OPERATOR_TOKEN,
        daemonInstanceId: host.instanceId,
        promptId: PROMPT_ID,
        answer: PASSPHRASE,
        answerBytes: new TextEncoder().encode(PASSPHRASE),
      },
    ]),
  );
}

function expectNoAnswerOn(backend: SessionServiceBackend) {
  cy.wrap(backend).should((b: SessionServiceBackend) => {
    expect(b.callsTo(HostService.method.answerHostPrompt), "no host answers directly").to.have.length(0);
  });
}

// ---------------------------------------------------------------------------

describe("A pending key passphrase is an inbox item of its session", () => {
  beforeEach(() => {
    cy.viewport(1280, 800); // desktop: the session list defaults open
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    // Queued after the clears above: a synchronous setItem would run before them and be wiped.
    cy.window().then((win) => win.localStorage.setItem("tddy_session_token", OPERATOR_TOKEN));
  });

  it("the drawer row offers unlock and answers that prompt through the store", () => {
    // Given — a session on this host whose push waits on a key passphrase
    const { notifications, store } = aDrawerOnThisHost();
    cy.then(() => notifications.push(theNotification(THIS_HOST, SESSION_HERE, SESSION_HERE_LABEL)));
    pendingPassphrasePage.item("row", SESSION_HERE.sessionId).should("exist");
    untilTheStoreFeedIsOpen(store);
    cy.then(() => {
      store.raise(thePrompt(THIS_HOST, SESSION_HERE.sessionId));
      // A second question on the same host, raised after it: the item answers its own prompt only.
      store.raise(
        thePrompt(THIS_HOST, "another-session-on-this-host", {
          promptId: "prompt-for-another-session",
          subject: "/home/ada/.ssh/id_other",
          operation: HostPromptOperation.CLONE,
        }),
      );
    });

    // When — the operator unlocks it from the row and answers
    pendingPassphrasePage.openDialog("row", SESSION_HERE.sessionId);
    hostPassphraseDialogPage
      .root(THIS_HOST.instanceId)
      .should("contain.text", KEY_PATH)
      .and("not.contain.text", "/home/ada/.ssh/id_other")
      .and("contain.text", SESSION_HERE_LABEL)
      .invoke("text")
      .should("match", /push/i);
    answerWithThePassphrase();

    // Then — the store took the passphrase, for that prompt on this host
    expectTheAnswerInTheStore(store, THIS_HOST);
  });

  it("a peer host's prompt appears in this daemon's inbox and is answered under the peer", () => {
    // Given — the peer raised the prompt; the notification reached this daemon's inbox
    const { peer, notifications, store } = aDrawerWithAPeerRaisingThePrompt();
    sessionsDrawerPage.drawerItem(SESSION_ON_PEER.sessionId).should("exist");
    cy.then(() => notifications.push(theNotification(PEER_HOST, SESSION_ON_PEER, SESSION_ON_PEER_LABEL)));
    pendingPassphrasePage.item("row", SESSION_ON_PEER.sessionId).should("exist");
    untilTheStoreFeedIsOpen(store);
    cy.then(() =>
      store.raise(
        thePrompt(PEER_HOST, SESSION_ON_PEER.sessionId, { operation: HostPromptOperation.CLONE }),
      ),
    );

    // When — the operator unlocks it from this daemon's drawer
    pendingPassphrasePage.openDialog("row", SESSION_ON_PEER.sessionId);
    hostPassphraseDialogPage.root(PEER_HOST.instanceId).should("contain.text", KEY_PATH);
    answerWithThePassphrase();

    // Then — the store took the answer under the peer's id (the serving daemon encrypts it for
    // the peer), and no host was answered directly
    expectTheAnswerInTheStore(store, PEER_HOST);
    expectNoAnswerOn(peer);
  });

  it("the session view banner opens the same dialog", () => {
    // Given — the operator is looking at the session while it waits on a passphrase
    const { notifications, store } = aDrawerOnThisHost();
    sessionsDrawerPage.drawerItem(SESSION_HERE.sessionId).click();
    sessionsDrawerPage.expectSelected(SESSION_HERE.sessionId);
    cy.then(() => notifications.push(theNotification(THIS_HOST, SESSION_HERE, SESSION_HERE_LABEL)));
    pendingPassphrasePage.item("banner", SESSION_HERE.sessionId).should("exist");
    untilTheStoreFeedIsOpen(store);
    cy.then(() => store.raise(thePrompt(THIS_HOST, SESSION_HERE.sessionId)));

    // When — they unlock it from the banner and answer
    pendingPassphrasePage.openDialog("banner", SESSION_HERE.sessionId);
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("contain.text", KEY_PATH);
    answerWithThePassphrase();

    // Then — the same prompt was answered, through the same store
    expectTheAnswerInTheStore(store, THIS_HOST);
  });

  it("another operator's prompt reads as theirs and offers no dialog", () => {
    // Given — the session waits on a passphrase whose prompt the store does not carry:
    // the feed is live, and carries a question of this operator's own for another session
    const { backend, notifications, store } = aDrawerOnThisHost();
    cy.then(() => notifications.push(theNotification(THIS_HOST, SESSION_HERE, SESSION_HERE_LABEL)));
    pendingPassphrasePage.item("row", SESSION_HERE.sessionId).should("exist");
    untilTheStoreFeedIsOpen(store);
    cy.then(() =>
      store.raise(
        thePrompt(THIS_HOST, "a-session-of-this-operators", {
          promptId: "prompt-this-operator-owns",
          subject: "/home/ada/.ssh/id_mine",
        }),
      ),
    );

    // When / Then — the item says whose key it is, and offers nothing to answer
    pendingPassphrasePage
      .item("row", SESSION_HERE.sessionId)
      .invoke("text")
      .should("match", /another operator/i);
    pendingPassphrasePage.unlock("row", SESSION_HERE.sessionId).should("not.exist");
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("not.exist");
    expectNoAnswerOn(backend);
  });
});
