/**
 * Acceptance: what each agent kind of NewSessionModal (n34) starts — Coding, Orchestrator and Main
 * checkout — and the More options hand-off to the New-session form.
 *
 * In-memory ConnectRPC backend; the start requests are read off the recording backend.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (4–6, 9)
 */

import { create } from "@bufbuild/protobuf";
import { AgentInfoSchema, CatalogService, ListAgentsResponseSchema } from "tddy-client-web/gen/catalog_pb";
import { OrchestratorDefaultsSchema } from "tddy-client-web/gen/project_pb";
import {
  DEVBOX_TARGET,
  MODAL_PROJECT,
  PRIMARY_CHECKOUT,
  SERVER,
  SSH_DEVBOX,
  STARTED_SESSION,
  WORKSTATION,
  aModalWorld,
  mountTheModal,
} from "../support/rpc/newSessionModalBackend";
import { newSessionModalPage as modal } from "../support/pages/newSessionModalPage";

describe("NewSessionModal — Coding", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("a Coding start sends the chosen agent, model, effort, provider, branch and prompt", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("coding");
    modal.chooseAgent("claude-cli");
    modal.chooseModel("sonnet");
    modal.chooseEffort("high");
    modal.chooseProvider("acct-bedrock");
    modal.typeBranch("fix/flaky-test");
    modal.write("Fix the flaky test");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({
        sessionType: request.sessionType,
        model: request.model,
        effort: request.effort,
        providerAccountId: request.providerAccountId,
        branchWorktreeIntent: request.branchWorktreeIntent,
        newBranchName: request.newBranchName,
        initialPrompt: request.initialPrompt,
        projectId: request.projectId,
        sessionRole: request.sessionRole,
      }).to.deep.equal({
        sessionType: "claude-cli",
        model: "sonnet",
        effort: "high",
        providerAccountId: "acct-bedrock",
        branchWorktreeIntent: "new_branch_from_base",
        newBranchName: "fix/flaky-test",
        initialPrompt: "Fix the flaky test",
        projectId: MODAL_PROJECT,
        sessionRole: "",
      });
    });
    cy.get("@onStarted").should("have.been.calledOnceWith", STARTED_SESSION);
  });

  it("a Coding start on a derived host sends its target, on the daemon it is derived from", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("coding");
    modal.chooseHost(SSH_DEVBOX);
    modal.write("Fix the flaky test");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({ daemonInstanceId: request.daemonInstanceId, target: request.target }).to.deep.equal({
        daemonInstanceId: WORKSTATION,
        target: DEVBOX_TARGET,
      });
    });
  });

  it("More options hands the Coding values to the New-session form", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("coding");
    modal.chooseAgent("codex-cli");
    modal.typeBranch("fix/flaky-test");
    modal.write("Fix the flaky test");

    // When
    modal.moreOptions();

    // Then
    cy.get("@onMoreOptions").should("have.been.calledOnceWith", {
      sessionType: "codex-cli",
      projectId: MODAL_PROJECT,
      daemonInstanceId: WORKSTATION,
      model: "gpt-5.3-codex",
      initialPrompt: "Fix the flaky test",
      branchIntent: "new_branch_from_base",
      newBranchName: "fix/flaky-test",
    });
    modal.assertNothingStarted(backend);
  });
});

describe("NewSessionModal — Orchestrator", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("an Orchestrator start sends the orchestrator role and the chosen capable agent", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("orchestrator");
    modal.chooseAgent("claude-cli");
    modal.write("Plan the next stack");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({
        sessionRole: request.sessionRole,
        sessionType: request.sessionType,
        initialPrompt: request.initialPrompt,
        repoPath: request.repoPath,
        target: request.target,
      }).to.deep.equal({
        sessionRole: "orchestrator",
        sessionType: "claude-cli",
        initialPrompt: "Plan the next stack",
        repoPath: "",
        target: undefined,
      });
    });
  });

  it("the Orchestrator kind lists an agent that cannot be held read-only as disabled with the reason", () => {
    // When
    mountTheModal(aModalWorld());
    modal.chooseKind("orchestrator");

    // Then
    modal.agentOption("codex-cli").should("be.disabled");
    modal.agentReason("codex-cli").should("contain.text", "read-only");
  });

  it("the Orchestrator kind offers daemons only, never a derived host", () => {
    // When
    mountTheModal(aModalWorld());
    modal.chooseKind("orchestrator");

    // Then
    modal.offeredHosts().should("deep.equal", [WORKSTATION, SERVER]);
  });

  it("the Orchestrator kind pre-fills the project's saved defaults for the host", () => {
    // When
    mountTheModal(aModalWorld({ projectRow: { orchestratorDefaults: { model: "sonnet", effort: "high", providerAccountId: "" } as never } }));
    modal.chooseKind("orchestrator");

    // Then
    modal.modelSelect().should("have.value", "sonnet");
    modal.effortSelect().should("have.value", "high");
  });

  it("the Orchestrator kind pre-selects the saved sessionType when the host serves it", () => {
    // Given a host serving Claude and Antigravity as project_home_main agents, and saved sessionType
    const backend = aModalWorld({
      projectRow: {
        orchestratorDefaults: create(OrchestratorDefaultsSchema, {
          model: "",
          effort: "",
          providerAccountId: "",
          sessionType: "antigravity-cli",
        }),
      },
    }).onUnary(CatalogService.method.listAgents, () =>
      create(ListAgentsResponseSchema, {
        agents: [
          create(AgentInfoSchema, {
            id: "claude",
            label: "Claude Code",
            sessionType: "claude-cli",
            capabilities: ["hooks", "managed_workflow", "project_home_main"],
            effortLevels: ["low", "high"],
          }),
          create(AgentInfoSchema, {
            id: "antigravity",
            label: "Antigravity",
            sessionType: "antigravity-cli",
            capabilities: ["hooks", "managed_workflow", "project_home_main", "operator_notify"],
            effortLevels: ["medium", "high"],
          }),
        ],
        sessionTypes: [],
      }),
    );

    // When
    mountTheModal(backend);
    modal.chooseKind("orchestrator");

    // Then
    modal.agentSelect().should("have.value", "antigravity-cli");
  });
});

describe("NewSessionModal — Main checkout", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("a Main checkout start sends the project's primary checkout as its directory and no branch", () => {
    // Given
    const backend = aModalWorld();
    mountTheModal(backend);
    modal.chooseKind("main-checkout");
    modal.chooseAgent("claude-cli");
    modal.write("Bump the lockfile");

    // When
    modal.start();

    // Then
    modal.theStartRequest(backend).then((request) => {
      expect({
        sessionType: request.sessionType,
        repoPath: request.repoPath,
        projectId: request.projectId,
        branchWorktreeIntent: request.branchWorktreeIntent,
        newBranchName: request.newBranchName,
        sessionRole: request.sessionRole,
        target: request.target,
      }).to.deep.equal({
        sessionType: "claude-cli",
        repoPath: PRIMARY_CHECKOUT,
        projectId: MODAL_PROJECT,
        branchWorktreeIntent: "",
        newBranchName: "",
        sessionRole: "",
        target: undefined,
      });
    });
  });

  it("a Main checkout refusal names the session holding the checkout", () => {
    // Given
    mountTheModal(
      aModalWorld({
        startRefusal: `the project's primary checkout ${PRIMARY_CHECKOUT} is held by session s-holder (lockfile bump)`,
      }),
    );
    modal.chooseKind("main-checkout");
    modal.write("Bump the lockfile");

    // When
    modal.start();

    // Then
    modal.error().should("contain.text", "s-holder");
  });
});
