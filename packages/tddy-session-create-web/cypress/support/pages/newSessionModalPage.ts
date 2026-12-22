/**
 * Page object for NewSessionModal (n34): the dialog, its kind picker, each kind's controls, and
 * the `StartSession` / `StartTerminalSession` requests the daemon double recorded.
 *
 * All raw selectors and wire inspection live here; test bodies call named methods.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md
 */

import type { InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import type { NewSessionKind } from "../../../src/newSessionKind";
import {
  NEW_SESSION_MODAL_IDS as IDS,
  TEST_IDS,
  byTestId,
  newSessionModalAgentReason,
  newSessionModalKind,
} from "../testIds";

/** How long a lookup waits for something the modal renders after an RPC answers. */
const RENDER_WAIT = { timeout: 5000 };

type RecordingBackend = Pick<InMemoryRpcBackend, "callsTo"> & {
  /** The streamed starts the modal sent, recorded by `aModalWorld` (streams are not in `callsTo`). */
  startRequests?: import("tddy-client-web/gen/session_pb").StartSessionRequest[];
};

/** The option values of a `<select>`, in order. */
const optionValues = (select: Cypress.Chainable<JQuery<HTMLElement>>): Cypress.Chainable<string[]> =>
  select.find("option").then(($options) => [...$options].map((o) => (o as HTMLOptionElement).value));

export const newSessionModalPage = {
  dialog: () => byTestId(IDS.dialog, RENDER_WAIT),

  kindButton: (kind: NewSessionKind) => byTestId(newSessionModalKind(kind), RENDER_WAIT),

  chooseKind(kind: NewSessionKind) {
    newSessionModalPage.kindButton(kind).click();
  },

  /** Asserts `kind` is the one the picker has selected. */
  assertKindSelected(kind: NewSessionKind) {
    newSessionModalPage.kindButton(kind).should("have.attr", "aria-pressed", "true");
  },

  box: () => byTestId(IDS.input, RENDER_WAIT),

  write(text: string) {
    newSessionModalPage.box().type(text);
  },

  start() {
    byTestId(IDS.start, RENDER_WAIT).should("not.be.disabled").click();
  },

  close() {
    byTestId(IDS.close, RENDER_WAIT).click();
  },

  pressEscape() {
    newSessionModalPage.dialog().type("{esc}");
  },

  error: () => byTestId(IDS.error, RENDER_WAIT),

  moreOptions() {
    byTestId(IDS.moreOptions, RENDER_WAIT).click();
  },

  // -- agent, model, effort, provider, host -------------------------------------------------------

  agentSelect: () => byTestId(IDS.agentSelect, RENDER_WAIT),

  chooseAgent(sessionType: string) {
    newSessionModalPage.agentSelect().select(sessionType);
  },

  agentOption: (sessionType: string) =>
    newSessionModalPage.agentSelect().find(`option[value='${sessionType}']`, RENDER_WAIT),

  agentReason: (sessionType: string) => byTestId(newSessionModalAgentReason(sessionType), RENDER_WAIT),

  modelSelect: () => byTestId(TEST_IDS.createSessionModelSelect, RENDER_WAIT),

  /**
   * The model ids offered, in order, once the chosen agent's list is served. The wait skips the
   * loading window between choosing an agent and its probe answering, during which the list is
   * empty — never another agent's models.
   */
  offeredModels: () =>
    newSessionModalPage
      .modelSelect()
      .find("option[value!='']")
      .should(($options) => {
        expect($options.length, "the agent's model list is served").to.be.greaterThan(0);
      })
      .then(($options) => [...$options].map((o) => (o as HTMLOptionElement).value)),

  chooseModel(model: string) {
    newSessionModalPage.modelSelect().select(model);
  },

  chooseEffort(level: string) {
    byTestId(TEST_IDS.createSessionEffortSelect, RENDER_WAIT).select(level);
  },

  effortSelect: () => byTestId(TEST_IDS.createSessionEffortSelect, RENDER_WAIT),

  chooseProvider(accountId: string) {
    byTestId(TEST_IDS.createSessionProviderSelect, RENDER_WAIT).select(accountId);
  },

  hostSelect: () => byTestId(TEST_IDS.createSessionHostSelect, RENDER_WAIT),

  offeredHosts: () => optionValues(newSessionModalPage.hostSelect()),

  chooseHost(instanceId: string) {
    newSessionModalPage.hostSelect().select(instanceId);
  },

  typeBranch(name: string) {
    byTestId(IDS.branchInput, RENDER_WAIT).type(name);
  },

  useComposer() {
    byTestId(IDS.useComposer, RENDER_WAIT).check();
  },

  // -- shell --------------------------------------------------------------------------------------

  chooseShellDirectory(kind: "home" | "new-worktree" | "existing-worktree") {
    byTestId(IDS.shellDirectory, RENDER_WAIT).select(kind);
  },

  chooseExistingWorktree(path: string) {
    byTestId(IDS.shellWorktree, RENDER_WAIT).select(path);
  },

  chooseShellTerminal(kind: "bash" | "tmux") {
    byTestId(IDS.shellTerminal, RENDER_WAIT).select(kind);
  },

  typeTmuxName(name: string) {
    byTestId(IDS.shellTmuxName, RENDER_WAIT).type(name);
  },

  // -- the wire -----------------------------------------------------------------------------------

  /** The one streamed `StartSession` request the modal sent. */
  theStartRequest: (backend: RecordingBackend) =>
    cy
      .wrap(backend)
      .should((b) => {
        expect(b.startRequests ?? [], "one streamed StartSession request").to.have.length(1);
      })
      .then((b) => (b.startRequests ?? [])[0]),

  /** The one `StartTerminalSession` request the modal sent. */
  theTabRequest: (backend: RecordingBackend) =>
    cy
      .wrap(backend)
      .should((b) => {
        expect(
          b.callsTo(TerminalSessionService.method.startTerminalSession),
          "one StartTerminalSession request",
        ).to.have.length(1);
      })
      .then((b) => b.callsTo(TerminalSessionService.method.startTerminalSession)[0]),

  assertNothingStarted(backend: RecordingBackend) {
    cy.wrap(backend).should((b) => {
      expect(b.startRequests ?? [], "streamed StartSession requests").to.have.length(0);
    });
  },
};
