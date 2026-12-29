/**
 * Acceptance tests: the dedicated Projects screen (`/projects`) lists projects grouped by host and
 * lets an operator add an existing project to another host (reusing its project id).
 *
 * Host selection is driven by the daemon-role participants in the common LiveKit room, so the
 * host-dependent behaviors are exercised against the presentational `ProjectsScreen` with an
 * explicit `daemons` prop; the RPC-wiring behaviors (list/create) are exercised against the
 * `ProjectsContent` container via the in-memory backend.
 *
 * PRD: docs/ft/web/projects-screen-multi-host.md.
 */

import { create, type MessageInitShape } from "@bufbuild/protobuf";
import React from "react";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { ProjectsContent } from "../../src/projects/ProjectsContent";
import { ConnectionProviderRegistry } from "tddy-client-web";
import { aClientsPortDouble, anAuthDouble } from "tddy-client-web/testkit";
import { aHostConnection } from "../support/rpc/hostConnections";
import { ProjectsScreen } from "../../src/projects/ProjectsScreen";
import { type ProjectEntry } from "tddy-client-web/gen/project_pb";
import {
  AddProjectToHostResponseSchema,
  CreateProjectResponseSchema,
  DeleteProjectResponseSchema,
  ProjectEntrySchema,
  ProjectService,
  SetProjectDefaultBranchResponseSchema,
  UpdateProjectResponseSchema,
} from "tddy-client-web/gen/project_pb";
import type { DaemonHost } from "tddy-client-web";
import { projectsScreenPage } from "../support/pages/projectsScreenPage";
import { listedBranches, listedProjects } from "../support/rpc/projectResponses";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const LOCAL_HOST = "workstation-1";
const REMOTE_HOST = "server-2";

const DAEMON_HOSTS: DaemonHost[] = [
  { instanceId: LOCAL_HOST, label: "workstation-1 (this daemon)" },
  { instanceId: REMOTE_HOST, label: "server-2 (this daemon)" },
];

function aProject(overrides: MessageInitShape<typeof ProjectEntrySchema>): ProjectEntry {
  return create(ProjectEntrySchema, {
    projectId: "proj-alpha",
    name: "alpha",
    gitUrl: "https://example.com/alpha.git",
    mainRepoPath: "/home/dev/repos/alpha",
    daemonInstanceId: LOCAL_HOST,
    mainBranchRef: "",
    defaultRemote: "",
    accounts: [],
    ...overrides,
  });
}

/** No-op branch loader for presentational tests that don't exercise the default-branch dropdown. */
const noBranches = () => Promise.resolve<{ branches: string[]; defaultRemote: string }>({ branches: [], defaultRemote: "" });

/**
 * In-memory backend pre-seeded with the RPCs `ProjectsContent` calls on startup. `branches` seeds
 * the default-branch dropdown; `setProjectDefaultBranch` mutates the local project state so a
 * refreshed list reflects the new default.
 */
function aProjectsBackend(
  projects: ProjectEntry[],
  branches: string[] = [],
  defaultRemote = "origin",
): InMemoryRpcBackend {
  const state = [...projects];
  return anInMemoryRpcBackend()
    .onUnary(ProjectService.method.listProjects, () => listedProjects(state))
    .onUnary(ProjectService.method.listProjectBranches, () => listedBranches(branches, defaultRemote))
    .onUnary(ProjectService.method.createProject, (req) => {
      const project = aProject({
        projectId: "proj-new",
        name: req.name,
        gitUrl: req.gitUrl,
        daemonInstanceId: LOCAL_HOST,
      });
      state.push(project);
      return create(CreateProjectResponseSchema, { project });
    })
    .onUnary(ProjectService.method.setProjectDefaultBranch, (req) => {
      for (const p of state) {
        if (p.projectId === req.projectId) p.mainBranchRef = req.mainBranchRef;
      }
      const project = state.find((p) => p.projectId === req.projectId)!;
      return create(SetProjectDefaultBranchResponseSchema, { project });
    })
    .onUnary(ProjectService.method.updateProject, (req) => {
      for (const p of state) {
        if (p.projectId !== req.projectId) continue;
        if (req.name !== "") p.name = req.name;
        if (req.gitUrl !== "") p.gitUrl = req.gitUrl;
        if (req.mainRepoPath !== "") p.mainRepoPath = req.mainRepoPath;
      }
      const project = state.find((p) => p.projectId === req.projectId)!;
      return create(UpdateProjectResponseSchema, { project });
    })
    .onUnary(ProjectService.method.deleteProject, (req) => {
      const at = state.findIndex((p) => p.projectId === req.projectId);
      if (at >= 0) state.splice(at, 1);
      return create(DeleteProjectResponseSchema);
    });
}

/** The Projects screen over `backend`: the selected host is `LOCAL_HOST`, signed in with a session token. */
function mountProjects(backend: InMemoryRpcBackend, clients = aClientsPortDouble(backend, { daemons: DAEMON_HOSTS, selectedInstanceId: LOCAL_HOST })) {
  return cy.mountWithClients(<ProjectsContent />, backend, {
    clients,
    auth: anAuthDouble({ sessionToken: "fake-token" }),
  });
}

/**
 * The same screen, with a host-connection provider that records every host it is asked to connect —
 * the port's counterpart of the RPC-server identity every LiveKit client used to be built for.
 */
function mountProjectsRecordingHostConnections(backend: InMemoryRpcBackend) {
  const double = aClientsPortDouble(backend, { daemons: DAEMON_HOSTS, selectedInstanceId: LOCAL_HOST });
  const targets: string[] = [];
  const connections = new ConnectionProviderRegistry();
  connections.register({
    id: "recording",
    connectHost: (hostId) => {
      targets.push(hostId);
      return aHostConnection(hostId).servingOver(backend.transport()).build();
    },
  });
  mountProjects(backend, { ...double, connections });
  return { targets };
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
});

// ---------------------------------------------------------------------------
// Container behaviors (RPC wiring)
// ---------------------------------------------------------------------------

it("renders a project present on two hosts as one card with a row per host", () => {
  // Given
  const backend = aProjectsBackend([
    aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST, mainRepoPath: "/home/dev/alpha" }),
    aProject({ projectId: "proj-alpha", daemonInstanceId: REMOTE_HOST, mainRepoPath: "/srv/alpha" }),
  ]);

  // When
  mountProjects(backend);

  // Then
  projectsScreenPage.card("proj-alpha").should("exist");
  projectsScreenPage
    .hostRowDaemonIds("proj-alpha")
    .should("deep.equal", [LOCAL_HOST, REMOTE_HOST]);
});

it("shows the project id on its card", () => {
  // Given
  const backend = aProjectsBackend([aProject({ projectId: "51777f55-9f23-47f1-a3e5-8997e2b036f2" })]);

  // When
  mountProjects(backend);

  // Then
  projectsScreenPage
    .cardProjectId("51777f55-9f23-47f1-a3e5-8997e2b036f2")
    .should("have.text", "51777f55-9f23-47f1-a3e5-8997e2b036f2");
});

it("creates a project from the screen and shows it after the list refreshes", () => {
  // Given
  const backend = aProjectsBackend([]);

  // When
  mountProjects(backend);
  projectsScreenPage.openCreateProjectForm();
  projectsScreenPage.fillAndSubmitCreateProjectForm({
    name: "beta",
    gitUrl: "https://example.com/beta.git",
  });

  // Then
  cy.wrap(backend).should((b) => {
    expect(b.callsTo(ProjectService.method.createProject)).to.have.length(1);
  });
  projectsScreenPage.card("proj-new").should("exist");
});

// ---------------------------------------------------------------------------
// Host selection (driven by the daemon-role participant list)
// ---------------------------------------------------------------------------

it("adds a project to the selected host reusing the project's existing id", () => {
  // Given a project on the local host and both hosts available as daemons
  const onAddProjectToHost = cy.stub().as("addProjectToHost");
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={onAddProjectToHost}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // When
  projectsScreenPage.openAddToHost("proj-alpha");
  projectsScreenPage.addProjectToHost("proj-alpha", REMOTE_HOST);

  // Then
  cy.get("@addProjectToHost").should("have.been.calledWithMatch", {
    projectId: "proj-alpha",
    daemonInstanceId: REMOTE_HOST,
  });
});

it("offers only hosts that do not already host the project as add-to-host targets", () => {
  // Given the project already lives on the local host
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // When
  projectsScreenPage.openAddToHost("proj-alpha");

  // Then — only the remote host (not the already-hosting local host) is selectable
  projectsScreenPage.addToHostOptionValues("proj-alpha").should("deep.equal", [REMOTE_HOST]);
});

it("labels an add-to-host target that does not serve the page without the self-label suffix", () => {
  // Given every daemon advertising itself as "<id> (this daemon)", the page served by the local
  // host, and a project that lives only there
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST })]}
      daemons={DAEMON_HOSTS}
      servingInstanceId={LOCAL_HOST}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // When
  projectsScreenPage.openAddToHost("proj-alpha");

  // Then the remote target reads as its own name — it is not the daemon serving this page
  projectsScreenPage.addToHostOptionLabels("proj-alpha").should("deep.equal", [REMOTE_HOST]);
});

it("keeps the self-label suffix on the add-to-host target that serves the page", () => {
  // Given every daemon advertising itself as "<id> (this daemon)", the page served by the local
  // host, and a project that lives only on the remote host
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: REMOTE_HOST })]}
      daemons={DAEMON_HOSTS}
      servingInstanceId={LOCAL_HOST}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // When
  projectsScreenPage.openAddToHost("proj-alpha");

  // Then the serving daemon is the one target still called "this daemon"
  projectsScreenPage
    .addToHostOptionLabels("proj-alpha")
    .should("deep.equal", ["workstation-1 (this daemon)"]);
});

// ---------------------------------------------------------------------------
// Add to host — routing directly to the chosen host, clone location, base location
// ---------------------------------------------------------------------------

it("sends the add-to-host RPC directly to the chosen host's daemon", () => {
  // Given a project that lives only on the local host, with a remote host also available. The
  // selected daemon (which serves the screen) is the local host.
  const backend = aProjectsBackend([
    aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST }),
  ]).onUnary(ProjectService.method.addProjectToHost, () =>
    create(AddProjectToHostResponseSchema, {
      project: aProject({ projectId: "proj-alpha", daemonInstanceId: REMOTE_HOST }),
    }),
  );

  // When — the recording provider captures the host every client is connected for
  const { targets } = mountProjectsRecordingHostConnections(backend);
  projectsScreenPage.openAddToHost("proj-alpha");
  projectsScreenPage.addProjectToHost("proj-alpha", REMOTE_HOST);

  // Then — a connection was resolved for the chosen host itself (server-2), not only the selected
  // local daemon, and the add-to-host RPC names that host.
  cy.wrap(null).should(() => {
    expect(targets).to.include(REMOTE_HOST);
    const calls = backend.callsTo(ProjectService.method.addProjectToHost);
    expect(calls).to.have.length(1);
    expect(calls[0].daemonInstanceId).to.equal(REMOTE_HOST);
  });
});

it("adds the project to the chosen host at the entered clone location", () => {
  // Given a project on the local host and a remote host available as a target
  const onAddProjectToHost = cy.stub().as("addProjectToHost");
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={onAddProjectToHost}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // When
  projectsScreenPage.openAddToHost("proj-alpha");
  projectsScreenPage.addProjectToHostWithLocation("proj-alpha", REMOTE_HOST, "work/alpha");

  // Then — the chosen clone location travels with the add-to-host request as userRelativePath
  cy.get("@addProjectToHost").should("have.been.calledWithMatch", {
    projectId: "proj-alpha",
    daemonInstanceId: REMOTE_HOST,
    userRelativePath: "work/alpha",
  });
});

it("shows the base clone location advertised by a hosting daemon", () => {
  // Given the local host advertises its base clone location
  const daemonsWithBase: DaemonHost[] = [
    { instanceId: LOCAL_HOST, label: "workstation-1 (this daemon)", reposBasePath: "repos" },
    { instanceId: REMOTE_HOST, label: "server-2 (this daemon)", reposBasePath: "srv/git" },
  ];
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", daemonInstanceId: LOCAL_HOST })]}
      daemons={daemonsWithBase}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={noBranches}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the hosting daemon's base location is surfaced on its host row
  projectsScreenPage.hostBaseLocation(LOCAL_HOST).should("contain.text", "repos");
});

// ---------------------------------------------------------------------------
// Default branch (main_branch_ref)
// ---------------------------------------------------------------------------

it("shows the project's stored default branch as the selected branch", () => {
  // Given a project whose stored default branch is origin/dev
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", mainBranchRef: "origin/dev" })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={() =>
        Promise.resolve({ branches: ["origin/master", "origin/main", "origin/dev"], defaultRemote: "origin" })
      }
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the dropdown shows the stored default as selected
  projectsScreenPage.defaultBranchValue("proj-alpha").should("equal", "origin/dev");
});

it("pre-selects origin/master when a project has no stored default and master exists", () => {
  // Given a legacy project (no stored default) whose remote has both master and main
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", mainBranchRef: "" })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={() =>
        Promise.resolve({ branches: ["origin/main", "origin/master", "origin/dev"], defaultRemote: "origin" })
      }
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the dropdown pre-selects origin/master (the live-resolution first choice)
  projectsScreenPage.defaultBranchValue("proj-alpha").should("equal", "origin/master");
});

it("pre-selects origin/main when a project has no stored default and no master exists", () => {
  // Given a legacy project whose remote has main but not master
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", mainBranchRef: "" })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={() => Promise.resolve({ branches: ["origin/dev", "origin/main"], defaultRemote: "origin" })}
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the dropdown pre-selects origin/main
  projectsScreenPage.defaultBranchValue("proj-alpha").should("equal", "origin/main");
});

it("offers every remote branch, including slash-containing names, as a selectable default", () => {
  // Given a project whose remote branches include a slash-containing name
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", mainBranchRef: "origin/main" })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={() =>
        Promise.resolve({ branches: ["origin/main", "origin/master", "origin/release/2025"], defaultRemote: "origin" })
      }
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the slash-containing branch is offered as a choice
  projectsScreenPage
    .defaultBranchOptionValues("proj-alpha")
    .should("deep.equal", ["origin/main", "origin/master", "origin/release/2025"]);
});

it("sets the project default branch to the chosen remote branch", () => {
  // Given a legacy project and a set of remote branches to choose from
  const backend = aProjectsBackend(
    [aProject({ projectId: "proj-alpha", mainBranchRef: "" })],
    ["origin/master", "origin/main", "origin/dev"],
  );

  // When — the operator chooses origin/dev as the default branch
  mountProjects(backend);
  projectsScreenPage.setDefaultBranch("proj-alpha", "origin/dev");

  // Then — SetProjectDefaultBranch is called with the chosen ref for that project
  cy.wrap(backend).should((b) => {
    const calls = b.callsTo(ProjectService.method.setProjectDefaultBranch);
    expect(calls).to.have.length(1);
    expect(calls[0].projectId).to.equal("proj-alpha");
    expect(calls[0].mainBranchRef).to.equal("origin/dev");
  });
  // The page object reads the selection once (`.then` does not retry), so first wait for the refreshed list.
  projectsScreenPage.defaultBranchSelect("proj-alpha").should("have.value", "origin/dev");
  projectsScreenPage.defaultBranchValue("proj-alpha").should("equal", "origin/dev");
});

it("pre-selects <remote>/master for a project whose default remote is not origin", () => {
  // Given a project whose daemon-resolved default remote is `upstream` (no stored default), so the
  // picker offers `upstream/*` names and the heuristic must use that remote, not `origin`
  cy.mount(
    <ProjectsScreen
      projects={[aProject({ projectId: "proj-alpha", mainBranchRef: "" })]}
      daemons={DAEMON_HOSTS}
      onCreateProject={cy.stub()}
      onAddProjectToHost={cy.stub()}
      onSetDefaultBranch={cy.stub()}
      loadProjectBranches={() =>
        Promise.resolve({ branches: ["upstream/main", "upstream/master", "upstream/dev"], defaultRemote: "upstream" })
      }
      accounts={[]}
      onSetProjectAccounts={cy.stub()}
      loadHostGithubCli={cy.stub()}
    />,
  );

  // Then — the dropdown pre-selects upstream/master (the live-resolution first choice for that remote)
  projectsScreenPage.defaultBranchValue("proj-alpha").should("equal", "upstream/master");
});

// ---------------------------------------------------------------------------
// Edit + delete (project edit/update)
// ---------------------------------------------------------------------------

it("saves an edited name and git URL and shows the refreshed row", () => {
  // Given
  const backend = aProjectsBackend([aProject({ projectId: "proj-alpha" })]);
  mountProjects(backend);

  // When
  projectsScreenPage.openEdit("proj-alpha");
  projectsScreenPage.editProject("proj-alpha", "alpha-renamed", "https://example.com/moved.git");

  // Then — UpdateProject carried the edited fields, and the refreshed card shows them
  cy.wrap(backend).should((b) => {
    const calls = b.callsTo(ProjectService.method.updateProject);
    expect(calls).to.have.length(1);
    expect(calls[0].projectId).to.equal("proj-alpha");
    expect(calls[0].name).to.equal("alpha-renamed");
    expect(calls[0].gitUrl).to.equal("https://example.com/moved.git");
  });
  projectsScreenPage.editName("proj-alpha").should("have.value", "alpha-renamed");
});

it("moves one host's checkout path with a local-only UpdateProject addressed at that host", () => {
  // Given a project on the local host
  const backend = aProjectsBackend([aProject({ projectId: "proj-alpha" })]);
  mountProjects(backend);

  // When
  projectsScreenPage.openEdit("proj-alpha");
  projectsScreenPage.moveCheckout("proj-alpha", LOCAL_HOST, "/home/dev/repos/alpha-moved");

  // Then — the path edit went to the host's own daemon with local_only, never fanned out
  cy.wrap(backend).should((b) => {
    const calls = b.callsTo(ProjectService.method.updateProject);
    expect(calls).to.have.length(1);
    expect(calls[0].localOnly).to.equal(true);
    expect(calls[0].mainRepoPath).to.equal("/home/dev/repos/alpha-moved");
    expect(calls[0].gitUrl).to.equal("");
  });
});

it("deletes a project only after the inline confirmation", () => {
  // Given
  const backend = aProjectsBackend([aProject({ projectId: "proj-alpha" })]);
  mountProjects(backend);

  // When — confirming without opening first is impossible: the confirmation holds the button
  projectsScreenPage.openDelete("proj-alpha");
  projectsScreenPage.confirmDelete("proj-alpha");

  // Then — DeleteProject was sent for that project
  cy.wrap(backend).should((b) => {
    const calls = b.callsTo(ProjectService.method.deleteProject);
    expect(calls).to.have.length(1);
    expect(calls[0].projectId).to.equal("proj-alpha");
  });
  // And the deleted project left the live list
  projectsScreenPage.card("proj-alpha").should("not.exist");
});

it("keeps the project when the delete confirmation is cancelled", () => {
  // Given
  const backend = aProjectsBackend([aProject({ projectId: "proj-alpha" })]);
  mountProjects(backend);

  // When
  projectsScreenPage.openDelete("proj-alpha");
  projectsScreenPage.cancelDelete("proj-alpha");

  // Then
  cy.wrap(backend).should((b) => {
    expect(b.callsTo(ProjectService.method.deleteProject)).to.have.length(0);
  });
  projectsScreenPage.card("proj-alpha").should("exist");
});
