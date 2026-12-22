/**
 * Acceptance: NewSessionModal's Shell kind (n34) starts a `workspace` session — in the home
 * directory, a new worktree or an existing one, on a daemon or a derived host — and then opens a
 * Bash or tmux tab on it. A tab that fails to open leaves the session started and says why.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (7)
 */

import {
  DEVBOX_TARGET,
  EXISTING_WORKTREE,
  SSH_DEVBOX,
  STARTED_SESSION,
  WORKSTATION,
  aModalWorld,
  mountTheModal,
} from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

describe("NewSessionModal — Shell", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("a Shell start in the home directory starts a workspace there and opens a Bash tab", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("shell");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({ sessionType: request.sessionType, homeDirectory: request.homeDirectory }).to.deep.equal({
        sessionType: "workspace",
        homeDirectory: true,
      });
    });
    modal.theTabRequest(backend).then((request) => {
      expect({ sessionId: request.sessionId, kind: request.kind, wrappers: request.wrappers.length }).to.deep.equal({
        sessionId: STARTED_SESSION,
        kind: "",
        wrappers: 0,
      });
    });
    cy.get("@onHandedOff").should("have.been.calledOnce");
  });

  it("a Shell start on a new worktree sends the branch and opens a tmux tab named as typed", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("shell");
    modal.chooseShellDirectory("new-worktree");
    modal.typeBranch("spike/shell");
    modal.chooseShellTerminal("tmux");
    modal.typeTmuxName("scratch");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({
        sessionType: request.sessionType,
        branchWorktreeIntent: request.branchWorktreeIntent,
        newBranchName: request.newBranchName,
        homeDirectory: request.homeDirectory,
      }).to.deep.equal({
        sessionType: "workspace",
        branchWorktreeIntent: "new_branch_from_base",
        newBranchName: "spike/shell",
        homeDirectory: false,
      });
    });
    modal.theTabRequest(backend).then((request) => {
      expect({ kind: request.kind, tmuxSession: request.tmuxSession }).to.deep.equal({
        kind: "tmux-new",
        tmuxSession: "scratch",
      });
    });
  });

  it("a Shell start on an existing worktree sends its path", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("shell");
    modal.chooseShellDirectory("existing-worktree");
    modal.chooseExistingWorktree(EXISTING_WORKTREE);

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({ sessionType: request.sessionType, repoPath: request.repoPath }).to.deep.equal({
        sessionType: "workspace",
        repoPath: EXISTING_WORKTREE,
      });
    });
  });

  it("a Shell start on a derived host sends the target and opens the tab wrapped in it", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("shell");
    modal.chooseHost(SSH_DEVBOX);

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({ daemonInstanceId: request.daemonInstanceId, target: request.target }).to.deep.equal({
        daemonInstanceId: WORKSTATION,
        target: DEVBOX_TARGET,
      });
    });
    modal.theTabRequest(backend).then((request) => {
      expect(request.wrappers.map((w) => w.kind)).to.deep.equal(["target"]);
    });
  });

  it("a Shell start whose tab fails still hands the session over and says why", () => {
    // Given
    mountTheModal(aModalWorld({ tabRefusal: "tmux is not installed on this host" }));
    modal.chooseKind("shell");
    modal.chooseShellTerminal("tmux");

    // When
    modal.start();

    // Then
    cy.get("@onHandedOff").should("have.been.calledOnce");
    cy.get("@onNotice").should(
      "have.been.calledOnceWith",
      Cypress.sinon.match(/tmux is not installed on this host/),
    );
  });
});
