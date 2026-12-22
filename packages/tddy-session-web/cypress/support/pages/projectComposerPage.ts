/**
 * Page object for starting a session from the drawer (n34): the "+" on a project header, the New
 * session modal it opens over the session pane, and the `StartSession` calls the daemon double
 * recorded.
 *
 * All raw selectors and wire inspection live here; test bodies call named methods.
 *
 * Feature: docs/ft/web/session-drawer.md § New session modal
 */

import type { InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { SessionService } from "tddy-client-web/gen/session_pb";
import {
  TEST_IDS,
  byTestId,
  sessionsDrawerProjectGroupHeader,
  sessionsDrawerProjectNew,
  newSessionModalKind,
} from "../testIds";

/** How long a lookup waits for something the screen renders after an RPC answers. */
const RENDER_WAIT = { timeout: 5000 };

/** `#/…` with nothing after the path but an optional query. */
const hashIs = (path: string) => new RegExp(`^#${path}(\\?|$)`);

/** A daemon double recording the unary calls it answered. */
type RecordingBackend = Pick<InMemoryRpcBackend, "callsTo">;

export const projectComposerPage = {
  // ---------------------------------------------------------------------------
  // Drawer
  // ---------------------------------------------------------------------------

  groupHeader: (projectId: string) => byTestId(sessionsDrawerProjectGroupHeader(projectId), RENDER_WAIT),

  plus: (projectId: string) => byTestId(sessionsDrawerProjectNew(projectId), RENDER_WAIT),

  /** Presses the "+" on `projectId`'s header. */
  openComposerFor(projectId: string) {
    projectComposerPage.plus(projectId).click();
  },

  // ---------------------------------------------------------------------------
  // The modal
  // ---------------------------------------------------------------------------

  /** The dialog the "+" opened, over the session pane. */
  dialog: () => byTestId(TEST_IDS.newSessionModalDialog, RENDER_WAIT),

  box: () => byTestId(TEST_IDS.newSessionModalInput, RENDER_WAIT),

  error: () => byTestId(TEST_IDS.newSessionModalError, RENDER_WAIT),

  write(text: string) {
    projectComposerPage.box().type(text);
  },

  /** Picks the kind of session the modal starts. */
  chooseKind(kind: "coding" | "orchestrator" | "main-checkout" | "shell") {
    byTestId(newSessionModalKind(kind), RENDER_WAIT).click();
  },

  /** Names the Coding start's branch. */
  typeBranch(name: string) {
    byTestId(TEST_IDS.newSessionModalBranchInput, RENDER_WAIT).type(name);
  },

  /** Picks an effort level from the modal's effort control (the New-session form's own). */
  chooseEffort(level: string) {
    byTestId(TEST_IDS.createSessionEffortSelect, RENDER_WAIT).select(level);
  },

  send() {
    byTestId(TEST_IDS.newSessionModalStart, RENDER_WAIT).should("not.be.disabled").click();
  },

  // ---------------------------------------------------------------------------
  // Where the screen is
  // ---------------------------------------------------------------------------

  assertAtComposerFor(projectId: string) {
    cy.location("hash").should("match", hashIs(`/sessions/project/${projectId}/new`));
  },

  assertSessionSelected(sessionId: string) {
    cy.location("hash").should("match", hashIs(`/sessions/${sessionId}`));
  },

  // ---------------------------------------------------------------------------
  // What the daemon was asked
  // ---------------------------------------------------------------------------

  /** Asserts `backend` was sent exactly one `StartSession`, carrying at least `expected`. */
  assertStartedOnce(backend: RecordingBackend, expected: Record<string, unknown>) {
    cy.wrap(backend).should((b) => {
      const calls = b.callsTo(SessionService.method.startSession);
      expect(calls, "one StartSession request").to.have.length(1);
      expect(calls[0]).to.include(expected);
    });
  },
};
