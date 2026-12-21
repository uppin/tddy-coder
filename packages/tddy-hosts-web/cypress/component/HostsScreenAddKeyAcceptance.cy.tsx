/**
 * Cypress component acceptance: the add-key action on a host row.
 *
 * This is the surface that *starts* the whole node. The daemon can serve the round trip — raise a
 * prompt, take a plaintext answer, encrypt it for a peer, unlock a key, hand it to the agent — but
 * until something in the browser issues `AddHostKey` none of it is reachable by an operator.
 *
 * The action is mounted on its own rather than through `HostsScreen`, the way
 * `HostsScreenSshAgentAcceptance` mounts `HostRowSshAgent`: a failure in the action's own behaviour
 * should name this node, not the one that assembles rows.
 *
 * The prompt and its answer travel through the serving daemon's prompt store (`#vault-prompt`
 * 4/5): the store takes the answer in plaintext, and the browser encrypts, fingerprints and pins
 * nothing.
 *
 * Feature: docs/ft/web/hosts-screen-add-key.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  AddHostKeyOutcome,
  HostService,
  HostSshAgentSchema,
  ProbeOutcome,
  SshAgentKeySchema,
  type HostSshAgent,
} from "tddy-client-web/gen/host_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostAddKeyAction } from "../../src/HostAddKeyAction";
import { HostRowSshAgent } from "../../src/HostRowSshAgent";
import { byTestId } from "../support/testIds";
import {
  hostAddKeyOutcome,
  hostAddKeyPage as addKey,
  hostPassphraseDialogPage as dialog,
} from "../support/pages/hostsScreenPage";

const HOST = "workstation-1";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";
const ADDED_FINGERPRINT = "SHA256:JfISx02kSjWJevGy/MjUdXCv76HaRM3YkYNvepTyHD8";
const PASSPHRASE = "correct horse battery staple";
/** The key a peer publishes with its prompt, not the one pinned for it. */
const THE_NEW_KEY = "SHA256:3q2+7wAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/** How long the surface has to open the store's feed — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

const keyChangedNotice = () => byTestId("operator-prompt-key-changed");
const confirmKey = () => byTestId("operator-prompt-confirm-key");
const keyMismatchedNotice = () => byTestId("operator-prompt-key-mismatched");

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/** An ssh-agent that answered for this host and is holding nothing — the state that wants a key. */
function anEmptyAgent(): HostSshAgent {
  return create(HostSshAgentSchema, { outcome: ProbeOutcome.OK, reachable: true, keys: [] });
}

/** An ssh-agent that answered and is already holding a key. */
function anAgentHolding(fingerprint: string): HostSshAgent {
  return create(HostSshAgentSchema, {
    outcome: ProbeOutcome.OK,
    reachable: true,
    keys: [create(SshAgentKeySchema, { keyType: "ssh-ed25519", fingerprint, comment: "ada@ws" })],
  });
}

/** No agent answered for this host's OS user — there is nothing to add a key to. */
function noAgent(): HostSshAgent {
  return create(HostSshAgentSchema, { outcome: ProbeOutcome.OK, reachable: false, keys: [] });
}

/**
 * A daemon that accepts the add and reports the fingerprint its agent now holds.
 *
 * `AddHostKey` returns only when the add has succeeded or failed, so this handler standing in for a
 * completed round trip is what the real call looks like from the browser.
 */
function aBackendThatAdds(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      addHostKey: async () => ({
        added: true,
        outcome: AddHostKeyOutcome.ADDED,
        fingerprint: ADDED_FINGERPRINT,
        failureReason: "",
      }),
      listHostKeyCandidates: async () => ({ candidates: [] }),
    })
    .implement(store.service, store.handlers);
}

/**
 * A daemon that raises a prompt and then stays blocked on the answer — the state an operator is
 * actually looking at while the dialog is up.
 */
function aBackendAwaitingAnAnswer(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      // Never settles: the host is waiting on the passphrase, which is the whole point of the prompt.
      addHostKey: () => new Promise(() => undefined),
      listHostKeyCandidates: async () => ({ candidates: [] }),
    })
    .implement(store.service, store.handlers);
}

function mountAction(sshAgent: HostSshAgent, backend: InMemoryRpcBackend) {
  cy.mountWithClients(<HostAddKeyAction instanceId={HOST} sshAgent={sshAgent} />, backend, { daemons: [
      { instanceId: HOST, label: HOST },
    ] });
}

/**
 * The ssh-agent cell of a host row, as `HostsScreen` assembles it — the action *and* what renders
 * it, rather than the action alone.
 *
 * The one thing mounting the action directly cannot say is whether an operator can reach it. See
 * the test that uses this.
 */
function mountRow(sshAgent: HostSshAgent, backend: InMemoryRpcBackend) {
  cy.mountWithClients(<HostRowSshAgent instanceId={HOST} sshAgent={sshAgent} />, backend, { daemons: [
      { instanceId: HOST, label: HOST },
    ] });
}

/** The operator names a key and starts the add; the serving daemon then raises its question. */
function theHostAsksForAPassphrase(
  store: OperatorPromptStoreDouble,
  standing?: HostKeyStanding,
  fingerprint?: string,
) {
  addKey.addKey(HOST, KEY_PATH);
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
  );
  cy.then(() => {
    store.raise({
      promptId: "prompt-1",
      daemonInstanceId: HOST,
      subject: KEY_PATH,
      hostKeyFingerprint: fingerprint,
      standing,
    });
  });
}

// ---------------------------------------------------------------------------

describe("Hosts screen add key", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("offers to add a key when an ssh-agent is reachable", () => {
    // Given a host whose agent answered and is holding nothing
    const backend = aBackendThatAdds(anOperatorPromptStore());

    // When its row renders
    mountAction(anEmptyAgent(), backend);

    // Then the operator is offered somewhere to name a key and something to press
    addKey.action(HOST).should("exist");
    addKey.keyField(HOST).should("be.enabled");
    addKey.start(HOST).should("exist");
  });

  it("offers to add a key to an agent that is already holding one", () => {
    // Given an agent already holding a key — a host commonly needs a second
    const backend = aBackendThatAdds(anOperatorPromptStore());

    // When its row renders
    mountAction(anAgentHolding(ADDED_FINGERPRINT), backend);

    // Then the add is still offered: "holding a key" is not "holding every key this host needs"
    addKey.action(HOST).should("exist");
  });

  /**
   * Stated as a contrast rather than as a bare absence.
   *
   * "No control on an unreachable host" is satisfied by a row that renders no control on *any*
   * host, which is exactly the state this node starts from — so on its own that assertion pins
   * nothing. Mounting both states in one test is the same shape
   * `HostsScreenSshAgentAcceptance`'s "distinguishes an empty agent from an absent one" uses, and
   * for the same reason.
   */
  it("offers the add only where there is an agent to add to", () => {
    // Given a host whose agent answered, the add is offered
    mountAction(anEmptyAgent(), aBackendThatAdds(anOperatorPromptStore()));
    addKey.action(HOST).should("exist");

    // Given a host whose agent did not answer, there is no add-key control at all. That host needs
    // an agent started; a control that could only ever fail is worse than none.
    mountAction(noAgent(), aBackendThatAdds(anOperatorPromptStore()));
    addKey.action(HOST).should("not.exist");
  });

  /**
   * The add-key control has to be reachable from the row, and nothing else here says so.
   *
   * Every other test in this file mounts `HostAddKeyAction` on its own, so the line in
   * `HostRowSshAgent` that renders it is unpinned: delete it and the feature is unreachable by any
   * operator while this whole file stays green. Mounted through the row — the way
   * `HostsScreenSshAgentAcceptance` mounts it — that line is what is under test.
   */
  it("offers the add on the row of a host whose agent is reachable", () => {
    // Given a host whose agent answered and is holding nothing
    const backend = aBackendThatAdds(anOperatorPromptStore());

    // When the whole ssh-agent cell of its row renders
    mountRow(anEmptyAgent(), backend);

    // Then the add is there to be used, not merely implemented: somewhere to name a key, and
    // something to press. (The button itself stays disabled until a key is named — the same state
    // the action-level test above asserts.)
    addKey.action(HOST).should("exist");
    addKey.keyField(HOST).should("be.enabled");
    addKey.start(HOST).should("exist");
  });

  it("asks the host to load the key the operator named", () => {
    // Given a host that will accept the add
    const store = anOperatorPromptStore();
    const backend = aBackendThatAdds(store);
    mountAction(anEmptyAgent(), backend);

    // When the operator names a key and starts the add
    addKey.addKey(HOST, KEY_PATH);

    // Then the daemon is asked for that key, on that host. Without the subject the daemon would be
    // guessing which key the operator meant, and the dialog would name a key nobody chose.
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      const calls = b.callsTo(HostService.method.addHostKey);
      expect(calls).to.have.length(1);
      expect(calls[0].subject).to.equal(KEY_PATH);
      expect(calls[0].daemonInstanceId).to.equal(HOST);
    });
  });

  it("raises the passphrase dialog for the key the host asks about", () => {
    // Given an add in flight, with the host blocked on an answer
    const store = anOperatorPromptStore();
    mountAction(anEmptyAgent(), aBackendAwaitingAnAnswer(store));

    // When the serving daemon raises its passphrase question
    theHostAsksForAPassphrase(store);

    // Then the operator sees the dialog, naming the host and the key
    dialog.root(HOST).should("contain.text", KEY_PATH);
  });

  it("confirms the key the agent is now holding once the add succeeds", () => {
    // Given a host that accepts the add and reports the identity it took
    const backend = aBackendThatAdds(anOperatorPromptStore());
    mountAction(anEmptyAgent(), backend);

    // When the operator adds a key
    addKey.addKey(HOST, KEY_PATH);

    // Then the fingerprint the agent reported is shown, so the operator can match it against the
    // key list beside it rather than taking "done" on trust.
    addKey.addedConfirmation(HOST).should("contain.text", ADDED_FINGERPRINT);
  });
});

// ---------------------------------------------------------------------------
// A peer's prompt key, as the store shows it
// ---------------------------------------------------------------------------

describe("Hosts screen add key — a peer's changed key", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("blocks a changed peer key until the operator confirms it twice, then answers", () => {
    // Given an add in flight, with a peer blocked on an answer under a key that is not the pinned one
    const store = anOperatorPromptStore();
    const backend = aBackendAwaitingAnAnswer(store);
    mountAction(anEmptyAgent(), backend);
    theHostAsksForAPassphrase(store, HostKeyStanding.CHANGED, THE_NEW_KEY);

    // Then the dialog shows the change and the new key, and nothing can be sent yet
    keyChangedNotice().should("be.visible").and("contain.text", THE_NEW_KEY);
    dialog.submit().should("be.disabled");

    // When the operator confirms the change once
    confirmKey().click();

    // Then it still cannot be sent: one confirmation releases nothing
    cy.wrap(null).should(() => expect(store.confirmations()).to.have.length(1));
    dialog.submit().should("be.disabled");

    // When the operator confirms it again, and answers
    confirmKey().click();
    keyChangedNotice().should("not.exist");
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store was sent the passphrase for that prompt — and only after both confirmations
    cy.wrap(null).should(() => {
      expect(store.confirmations()).to.deep.equal([
        { daemonInstanceId: HOST, fingerprint: THE_NEW_KEY, step: 1 },
        { daemonInstanceId: HOST, fingerprint: THE_NEW_KEY, step: 2 },
      ]);
      expect(store.answers().map(({ answer }) => answer)).to.deep.equal([PASSPHRASE]);
    });
  });

  it("never answers a prompt whose fingerprint is not its key's own", () => {
    // Given an add in flight, with a prompt the store flags as mismatched
    const store = anOperatorPromptStore();
    mountAction(anEmptyAgent(), aBackendAwaitingAnAnswer(store));
    theHostAsksForAPassphrase(store, HostKeyStanding.MISMATCHED, "SHA256:not-this-keys-fingerprint");

    // Then the dialog says the key cannot be answered, and nothing can be sent
    keyMismatchedNotice().should("exist");
    dialog.submit().should("be.disabled");
  });
});

// ---------------------------------------------------------------------------
// What the host said about the answer
// ---------------------------------------------------------------------------

/** A store that takes the answer and refuses it, the way an expired prompt is refused. */
function aStoreRefusingTheAnswer(rejectionReason: string): OperatorPromptStoreDouble {
  const store = anOperatorPromptStore();
  const { streamOperatorPrompts } = store.handlers as {
    streamOperatorPrompts: () => AsyncGenerator<unknown>;
  };
  return {
    ...store,
    handlers: {
      ...store.handlers,
      streamOperatorPrompts,
      answerOperatorPrompt: async () => ({ accepted: false, rejectionReason }),
    },
  };
}

describe("Hosts screen add key — a refused answer", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("tells the operator when the store refused the answer, and why", () => {
    // Given a prompt the store will refuse because it expired
    const store = aStoreRefusingTheAnswer("this prompt expired before the answer arrived");
    mountAction(anEmptyAgent(), aBackendAwaitingAnAnswer(store));
    theHostAsksForAPassphrase(store);

    // When the operator answers it
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the refusal reaches them. The dialog is already gone by the time the store answers, so a
    // response nobody reads leaves an operator watching a row that will never say anything again.
    hostAddKeyOutcome.saying(HOST, /expired/i);
  });

  it("ends the add when the operator cancels the dialog, so the row can be used again", () => {
    // Given a host blocked on an answer — `AddHostKey` does not return until the prompt is resolved
    const store = anOperatorPromptStore();
    mountAction(anEmptyAgent(), aBackendAwaitingAnAnswer(store));
    theHostAsksForAPassphrase(store);

    // When the operator cancels instead of answering
    dialog.cancel().click();

    // Then the add is over here and the control comes back. Leaving it disabled for the prompt's
    // full lifetime would look like a hung row, with nothing on screen explaining the wait.
    addKey.start(HOST).should("be.enabled");
    addKey.keyField(HOST).should("be.enabled");
    hostAddKeyOutcome.saying(HOST, /cancel/i);
  });
});
