/**
 * Acceptance tests: the passphrase prompt an add-key flow answers through the serving daemon's
 * prompt store, and the plaintext answer that goes to it.
 *
 * The load-bearing test is `carries_the_typed_answer_to_the_store_and_nothing_to_the_host`. A
 * test that only checked "the key was added" would pass just as well with the passphrase going
 * anywhere — which is the entire thing this node exists to prevent. The store is unary, so the
 * recorded answers are directly assertable, and the host must hear nothing at all.
 *
 * The serving daemon encrypts a peer's answer under the key it pinned for that peer
 * (`#vault-prompt` 4/5): the browser never encrypts, fingerprints or pins anything.
 *
 * Feature: docs/ft/web/hosts-screen-add-key.md
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  AddHostKeyOutcome,
  HostPromptKind,
  HostService,
  HostSshAgentSchema,
  ProbeOutcome,
  type HostSshAgent,
} from "tddy-client-web/gen/host_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { HostAddKeyAction } from "../../src/HostAddKeyAction";
import { OperatorPromptDialog } from "../../src/OperatorPromptDialog";
import { byTestId } from "../support/testIds";
import {
  hostAddKeyOutcome,
  hostAddKeyPage as addKey,
  hostPassphraseDialogPage,
} from "../support/pages/hostsScreenPage";

const HOST = "workstation-1";
const PASSPHRASE = "correct horse battery staple";
const KEY_PATH = "/home/ada/.ssh/id_ed25519";
const THE_NEW_KEY = "SHA256:3q2+7wAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/** This spec addresses one host, so the shared dialog page object is bound to it once, here. */
const dialog = {
  root: () => hostPassphraseDialogPage.root(HOST),
  input: hostPassphraseDialogPage.input,
  submit: hostPassphraseDialogPage.submit,
  keyChanged: () => byTestId("operator-prompt-key-changed"),
  confirmKey: () => byTestId("operator-prompt-confirm-key"),
};

/** How long the surface has to open the store's feed after mount — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;
const NO_STORE_SUBSCRIPTION =
  "the surface never subscribed to the serving daemon's prompt store (OperatorPromptService.StreamOperatorPrompts)";

function mountDialog(
  opts: {
    standing?: HostKeyStanding;
    fingerprint?: string;
    onSubmit?: (secret: string) => void;
    onConfirmKey?: () => void;
  } = {},
) {
  cy.mountWithClients(
    <OperatorPromptDialog
      hostId={HOST}
      kind={HostPromptKind.SSH_KEY_PASSPHRASE}
      subject="id_ed25519"
      local
      standing={opts.standing}
      fingerprint={opts.fingerprint}
      onConfirmKey={opts.onConfirmKey}
      onSubmit={opts.onSubmit ?? (() => {})}
      onCancel={() => {}}
    />,
    anInMemoryRpcBackend(),
  );
}

describe("Host add-key passphrase prompt", () => {
  it("surfaces a passphrase prompt naming the host and the key", () => {
    mountDialog();

    dialog.root().should("contain.text", HOST);
    dialog.root().should("contain.text", "id_ed25519");
  });

  it("blocks the flow with a warning when a peer's key has changed", () => {
    mountDialog({ standing: HostKeyStanding.CHANGED, fingerprint: THE_NEW_KEY });

    dialog.keyChanged().should("exist").and("contain.text", THE_NEW_KEY);
    // Blocked, not merely warned: a changed key is exactly the substitution the pin exists to catch.
    dialog.submit().should("be.disabled");
  });

  it("sends the typed answer to the store, in the clear", () => {
    const submitted: string[] = [];
    mountDialog({
      onSubmit: (secret: string) => submitted.push(secret),
    });

    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    cy.then(() => {
      // The store takes the answer as typed: it — not the browser — encrypts a peer's answer.
      expect(submitted, "the dialog submits exactly one answer").to.deep.equal([PASSPHRASE]);
    });
  });

  it("refuses to send an empty passphrase, which unlocks no key", () => {
    // Given a prompt for an encrypted key, with nothing typed
    const submitted: string[] = [];
    mountDialog({ onSubmit: (secret: string) => submitted.push(secret) });

    // When the operator tries to send it anyway
    dialog.submit().click({ force: true });

    // Then nothing went back to the store. Asserted on what left rather than on the control, so a
    // dialog that quietly accepted an empty answer would fail here even with the button still
    // rendered disabled — an empty passphrase unlocks no encrypted key, and answering with one
    // spends the single-use prompt the host is blocked on.
    cy.then(() => {
      expect(submitted, "an empty passphrase is not an answer").to.have.length(0);
    });

    // …and the dialog says so, rather than swallowing the click without explanation.
    dialog.submit().should("be.disabled");
  });

  it("does not echo the passphrase back into the dom after submission", () => {
    mountDialog();

    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // A cleared field is the difference between a secret held for a moment and one left on screen.
    dialog.input().should("have.value", "");
    dialog.root().should("not.contain.text", PASSPHRASE);
  });
});

// ---------------------------------------------------------------------------
// What the add came to
// ---------------------------------------------------------------------------

/** An ssh-agent that answered for this host and is holding nothing — the state that wants a key. */
function anEmptyAgent(): HostSshAgent {
  return create(HostSshAgentSchema, { outcome: ProbeOutcome.OK, reachable: true, keys: [] });
}

/**
 * The serving daemon: a `HostService` whose add waits on the prompt, and the prompt store the
 * surface answers through.
 */
function theServingDaemon(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      addHostKey: () => new Promise(() => undefined),
      listHostKeyCandidates: async () => ({ candidates: [] }),
    })
    .implement(store.service, store.handlers);
}

/** Mount the row against the backend, where this host is the serving daemon. */
function mountAction(backend: InMemoryRpcBackend) {
  cy.mountWithClients(<HostAddKeyAction instanceId={HOST} sshAgent={anEmptyAgent()} />, backend, {
    daemons: [{ instanceId: HOST, label: HOST }],
    servingInstanceId: HOST,
  });
}

/**
 * A daemon that refuses the add with `outcome`.
 *
 * `AddHostKey` returns only when the add has succeeded or failed, so a handler that answers at once
 * is what a completed round trip looks like from the browser.
 */
function aBackendReporting(
  store: OperatorPromptStoreDouble,
  outcome: AddHostKeyOutcome,
  failureReason: string,
): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(HostService, {
      addHostKey: async () => ({ added: false, outcome, fingerprint: "", failureReason }),
      listHostKeyCandidates: async () => ({ candidates: [] }),
    })
    .implement(store.service, store.handlers);
}

describe("Host add-key outcomes", () => {
  it("reports a failure without adding a key when the passphrase is wrong", () => {
    // Given a host that decrypts the answer and finds it does not unlock the key
    mountAction(
      aBackendReporting(
        anOperatorPromptStore(),
        AddHostKeyOutcome.WRONG_PASSPHRASE,
        "the answer decrypted but did not unlock the key",
      ),
    );

    // When the operator names a key and starts the add
    addKey.addKey(HOST, KEY_PATH);

    // Then the operator is told the passphrase was the problem — the one failure here worth
    // retyping something for
    hostAddKeyOutcome.saying(HOST, /passphrase/i);

    // And nothing claims a key was loaded. A flow that surfaced the failure while leaving a success
    // standing would send an operator away believing the agent holds a key it never took.
    addKey.addedConfirmation(HOST).should("not.exist");
  });

  /**
   * The reason `AddHostKeyResponse` carries an enum rather than a bool.
   *
   * Every `failureReason` below is **empty on purpose**: with no free text to echo, the only thing
   * that can tell these three apart is the outcome. A component rendering `failureReason` verbatim
   * would pass a version of this test that supplied one, and would still be reporting "it failed"
   * three times over.
   */
  it("distinguishes a wrong passphrase from an absent agent and from an expired prompt", () => {
    mountAction(aBackendReporting(anOperatorPromptStore(), AddHostKeyOutcome.WRONG_PASSPHRASE, ""));
    addKey.addKey(HOST, KEY_PATH);
    hostAddKeyOutcome.saying(HOST, /passphrase/i);
    hostAddKeyOutcome.notSaying(HOST, /expired/i);

    // Nothing to add a key to — the operator needs an agent started, not another attempt.
    mountAction(aBackendReporting(anOperatorPromptStore(), AddHostKeyOutcome.NO_AGENT, ""));
    addKey.addKey(HOST, KEY_PATH);
    hostAddKeyOutcome.saying(HOST, /agent/i);
    hostAddKeyOutcome.notSaying(HOST, /passphrase/i);

    // The answer was fine; it arrived too late. Retyping the same passphrase is the right move, and
    // reading this as a wrong one would send the operator hunting for a passphrase that was correct.
    mountAction(aBackendReporting(anOperatorPromptStore(), AddHostKeyOutcome.PROMPT_EXPIRED, ""));
    addKey.addKey(HOST, KEY_PATH);
    hostAddKeyOutcome.saying(HOST, /expired/i);
    hostAddKeyOutcome.notSaying(HOST, /passphrase/i);
  });
});

// ---------------------------------------------------------------------------
// What actually goes on the wire
// ---------------------------------------------------------------------------

describe("The answer the store carries", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("carries the typed answer to the store, and nothing to the host itself", () => {
    // Given the serving daemon, whose add is blocked on a passphrase for a key the operator named
    const store = anOperatorPromptStore();
    const backend = theServingDaemon(store);
    mountAction(backend);
    addKey.addKey(HOST, KEY_PATH);
    cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
      expect(store.subscriptionCount(), NO_STORE_SUBSCRIPTION).to.be.at.least(1),
    );
    cy.then(() =>
      store.raise({ promptId: "prompt-1", daemonInstanceId: HOST, subject: KEY_PATH }),
    );

    // When the operator answers it
    dialog.input().type(PASSPHRASE);
    dialog.submit().click();

    // Then the store received exactly the passphrase, for that prompt — and the host itself heard
    // nothing: there is no per-host answer path left for the page to take
    cy.wrap(null).should(() => {
      expect(
        store.answers().map(({ daemonInstanceId, promptId, answer }) => ({
          daemonInstanceId,
          promptId,
          answer,
        })),
      ).to.deep.equal([{ daemonInstanceId: HOST, promptId: "prompt-1", answer: PASSPHRASE }]);
      expect(
        backend.callsTo(HostService.method.answerHostPrompt),
        "the browser answers no host directly",
      ).to.have.length(0);
    });
  });
});

// ---------------------------------------------------------------------------
// The path the field invites an operator to type
// ---------------------------------------------------------------------------

/**
 * **The UI must not invite a path the host is bound to refuse.**
 *
 * `confined_to_home` (`packages/tddy-daemon/src/host_private_key.rs`) requires an absolute path,
 * and nothing anywhere expands `~` — not the browser, which does not know the host's home, and not
 * the daemon, whose confinement is deliberately lexical and touches the filesystem not at all. So
 * the example this field has been showing since it shipped, `~/.ssh/id_ed25519`, is refused with
 * `KEY_OUTSIDE_HOME`.
 *
 * **The resolution pinned here is absolute paths only**, in the field and in the picker alike:
 *
 * - `ListHostKeyCandidates` returns absolute paths, so the common case is picking, not typing, and
 *   one path syntax across both surfaces is the only way a picked path and a typed one can be
 *   compared by eye.
 * - Expanding `~` would have to happen in the daemon, and the confinement's whole value is that it
 *   is a function of the caller's own input — no `canonicalize`, no `stat`, nothing that could
 *   answer "does this exist?". A second path syntax to reason about is a poor trade for saving five
 *   characters.
 * - The refusal cannot explain itself. `KEY_OUTSIDE_HOME` names no path, on purpose, so an operator
 *   who types the placeholder learns only that their key "must be a path inside your own home" —
 *   about a path that *was* inside it. The browser holds the one piece of context that makes that
 *   refusal legible, so it is the browser that must not send the request.
 */
describe("The key path the add-key field invites", () => {
  it("shows an example the host will accept rather than a tilde path it refuses", () => {
    // Given the add-key control on a host with an agent
    mountAction(aBackendReporting(anOperatorPromptStore(), AddHostKeyOutcome.KEY_UNREADABLE, ""));

    // When the operator reads the example in the field
    // Then it is an absolute path — the only kind `confined_to_home` accepts
    addKey.keyField(HOST).invoke("attr", "placeholder").should("match", /^\//);
    addKey.keyField(HOST).invoke("attr", "placeholder").should("not.contain", "~");
  });

  it("does not send a tilde path for the host to refuse without explanation", () => {
    // Given a host that would report a key it cannot read, saying nothing about why
    const backend = aBackendReporting(anOperatorPromptStore(), AddHostKeyOutcome.KEY_UNREADABLE, "");
    mountAction(backend);

    // When the operator types a path relative to their home and asks for the add
    addKey.addKey(HOST, "~/.ssh/id_ed25519");

    // Then nothing was sent, and the operator is told what is wrong with the path they typed —
    // which is knowledge only this side has: the daemon's refusal is deliberately silent about it
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      expect(
        b.callsTo(HostService.method.addHostKey),
        "a path the host cannot accept was sent anyway",
      ).to.have.length(0);
    });
    hostAddKeyOutcome.saying(HOST, /absolute/i);
  });
});
