/**
 * Acceptance test (`#vault-prompt` 3/5): a session whose start waits on its owner's locked
 * credential vault shows an "Unlock vault" inbox item, and its dialog answers the vault prompt
 * through the serving daemon's prompt store — in plaintext over the local link, never encrypted in
 * the browser.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md
 */

import React from "react";
import { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { PassphraseKind, PassphraseOperation } from "tddy-client-web/gen/activity_pb";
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

/** How long the surface has to open the store's feed after mount. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

const THIS_HOST: DaemonHost = { instanceId: "local", label: "workstation" };
const SESSION = {
  sessionId: "unlock-vault-aaaaaaaa-0000-4000-8000-000000000001",
  createdAt: "2026-12-20T09:00:00Z",
  status: "active",
  repoPath: "/home/ada/feature-vault",
  pid: 51001,
  isActive: true,
  projectId: "proj-vault",
  daemonInstanceId: THIS_HOST.instanceId,
  pendingElicitation: false,
};
const SESSION_LABEL = "feature-vault";
const PROMPT_ID = "prompt-vault-1";
const OWNER = "ada";
const PASSPHRASE = "correct horse battery staple";
const OPERATOR_TOKEN = "fake-token";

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

/** The session's start waits on ada's locked vault: the inbox notice, and the prompt in the store. */
function theStartAsksForTheVaultPassphrase(notifications: SessionNotificationFeed, store: OperatorPromptStoreDouble) {
  cy.then(() =>
    notifications.push(
      aPendingPassphraseNotification(SESSION.sessionId, SESSION_LABEL, {
        daemonInstanceId: THIS_HOST.instanceId,
        promptId: PROMPT_ID,
        operation: PassphraseOperation.VAULT_SESSION_START,
        kind: PassphraseKind.CREDENTIAL_VAULT,
      }),
    ),
  );
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() =>
    store.raise({
      promptId: PROMPT_ID,
      daemonInstanceId: THIS_HOST.instanceId,
      kind: HostPromptKind.VAULT_PASSPHRASE,
      subject: `the credential vault of ${OWNER} on ${THIS_HOST.label}`,
      sessionId: SESSION.sessionId,
      operation: HostPromptOperation.VAULT_SESSION_START,
    }),
  );
}

describe("A session waiting on its owner's credential vault", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    cy.window().then((win) => win.localStorage.setItem("tddy_session_token", OPERATOR_TOKEN));
  });

  it("the_inbox_shows_unlock_vault_and_answers_it_through_the_store", () => {
    // Given a session on the serving daemon whose start waits on ada's locked vault
    const { notifications, store } = aDrawerServedByThisHost();
    cy.window().then((win) => cy.spy(win.crypto.subtle, "encrypt").as("encrypt"));
    theStartAsksForTheVaultPassphrase(notifications, store);

    // When ada opens the row's "Unlock vault" item and types the vault passphrase
    pendingPassphrasePage.unlock("row", SESSION.sessionId).should("contain.text", "Unlock vault");
    pendingPassphrasePage.openDialog("row", SESSION.sessionId);
    hostPassphraseDialogPage
      .root(THIS_HOST.instanceId)
      .should("contain.text", "credential vault")
      .and("contain.text", THIS_HOST.label)
      .and("not.contain.text", "SSH key");
    hostPassphraseDialogPage.input().type(PASSPHRASE);
    hostPassphraseDialogPage.submit().click();

    // Then the store received the passphrase as typed, for that prompt, and nothing was encrypted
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
});
