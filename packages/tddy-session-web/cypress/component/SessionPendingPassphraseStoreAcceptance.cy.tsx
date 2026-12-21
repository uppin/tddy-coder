/**
 * Acceptance test: a session's pending key passphrase on the serving daemon is answered through the
 * daemon's prompt store, and its inbox item closes when the store resolves the prompt
 * (`#vault-prompt` 2/5).
 *
 * The store's feed carries the operator's own prompts and their resolutions, and takes the answer
 * in plaintext over the local link — so the browser encrypts nothing.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md
 */

import React from "react";
import { HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { PassphraseOperation } from "tddy-client-web/gen/activity_pb";
import { OperatorPromptResolution } from "tddy-client-web/gen/operator_prompts_pb";
import type { DaemonHost } from "tddy-client-web";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemonServedBy } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import {
  aPendingPassphraseNotification,
  aSessionNotificationFeed,
  type SessionNotificationFeed,
} from "../support/rpc/sessionNotificationFeed";
import { aHostPromptFeed } from "../support/rpc/hostPromptFeed";
import { hostPassphraseDialogPage } from "../support/pages/hostsScreenPage";
import { pendingPassphrasePage } from "../support/pages/pendingPassphrasePage";

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

const THIS_HOST: DaemonHost = { instanceId: "local", label: "local (this daemon)" };
const SESSION = {
  sessionId: "unlock-store-aaaaaaaa-0000-4000-8000-000000000001",
  createdAt: "2026-12-20T09:00:00Z",
  status: "active",
  repoPath: "/home/ada/feature-unlock",
  pid: 51001,
  isActive: true,
  projectId: "proj-unlock",
  daemonInstanceId: THIS_HOST.instanceId,
  pendingElicitation: false,
};
const SESSION_LABEL = "feature-unlock";
const PROMPT_ID = "prompt-unlock-1";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";
const PASSPHRASE = "correct horse battery staple";
const OPERATOR_TOKEN = "fake-token";

/** The drawer of the daemon that serves the page, which lists the session and keeps its prompts. */
function aDrawerServedByThisHost(): { notifications: SessionNotificationFeed; store: OperatorPromptStoreDouble } {
  const notifications = aSessionNotificationFeed();
  const store = anOperatorPromptStore();
  const backend = aSessionServiceBackend({
    sessions: [SESSION],
    sessionNotifications: notifications,
    hostPrompts: aHostPromptFeed(),
  }).implement(store.service, store.handlers);
  mountWithRpc(withSelectedDaemonServedBy(<SessionsDrawerScreen />, [THIS_HOST], THIS_HOST.instanceId), backend);
  cy.wrap(null, { log: false }).should(() => expect(notifications.subscriptionCount()).to.equal(1));
  return { notifications, store };
}

/** The session's push waits on a key passphrase: the inbox notice, and the prompt in the store. */
function thePushAsksForThePassphrase(notifications: SessionNotificationFeed, store: OperatorPromptStoreDouble) {
  cy.then(() =>
    notifications.push(
      aPendingPassphraseNotification(SESSION.sessionId, SESSION_LABEL, {
        daemonInstanceId: THIS_HOST.instanceId,
        promptId: PROMPT_ID,
        operation: PassphraseOperation.PUSH,
      }),
    ),
  );
  // Short and named: until the surface subscribes, every later step would time out on a symptom.
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() =>
    store.raise({
      promptId: PROMPT_ID,
      daemonInstanceId: THIS_HOST.instanceId,
      subject: KEY_PATH,
      sessionId: SESSION.sessionId,
      operation: HostPromptOperation.PUSH,
    }),
  );
}

describe("A session's pending passphrase answered through the serving daemon's store", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    cy.window().then((win) => win.localStorage.setItem("tddy_session_token", OPERATOR_TOKEN));
  });

  it("the_inbox_unlock_key_item_answers_through_the_store_and_closes_when_resolved", () => {
    // Given a session on the serving daemon whose push waits on a key passphrase
    const { notifications, store } = aDrawerServedByThisHost();
    cy.window().then((win) => cy.spy(win.crypto.subtle, "encrypt").as("encrypt"));
    thePushAsksForThePassphrase(notifications, store);

    // When the operator unlocks it from the drawer row and types the passphrase
    pendingPassphrasePage.openDialog("row", SESSION.sessionId);
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("contain.text", KEY_PATH);
    hostPassphraseDialogPage.input().type(PASSPHRASE);
    hostPassphraseDialogPage.submit().click();

    // Then the store received the passphrase as typed, for that prompt, as that operator, and the
    // browser encrypted nothing
    cy.wrap(null).should(() =>
      expect(store.answers()).to.deep.equal([
        {
          sessionToken: OPERATOR_TOKEN,
          daemonInstanceId: THIS_HOST.instanceId,
          promptId: PROMPT_ID,
          answer: PASSPHRASE,
          answerBytes: new TextEncoder().encode(PASSPHRASE),
        },
      ]),
    );
    cy.get("@encrypt").should("not.have.been.called");
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("not.exist");
  });

  it("closes the open dialog when the store reports the prompt expired", () => {
    // Given the dialog open for the session's prompt
    const { notifications, store } = aDrawerServedByThisHost();
    thePushAsksForThePassphrase(notifications, store);
    pendingPassphrasePage.openDialog("row", SESSION.sessionId);
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("exist");

    // When the prompt expires unanswered
    cy.then(() => store.resolve(PROMPT_ID, OperatorPromptResolution.EXPIRED));

    // Then the dialog closes — the operator is not left typing into a prompt nobody waits on
    hostPassphraseDialogPage.root(THIS_HOST.instanceId).should("not.exist");
  });
});
