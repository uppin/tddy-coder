/**
 * Page object for the Projects screen (`/projects`) acceptance tests.
 *
 * All raw selectors live here; test bodies call named methods.
 * No raw `cy.get(...)` in test files — only these named helpers.
 */

import {
  byTestId,
  projectCard,
  projectCardId,
  projectHostRow,
  projectAddToHostToggle,
  projectAddToHostSelect,
  projectAddToHostSubmit,
  projectAddToHostUserRelativePath,
  projectHostBaseLocation,
  projectDefaultBranchSelect,
  projectAccountRow,
  projectAccountSelect,
  projectLocalGhToggle,
  projectHostGh,
  projectCardError,
  projectDeletedCard,
  projectRestore,
  projectRestoreError,
  projectEditToggle,
  projectEditName,
  projectEditGitUrl,
  projectEditSave,
  projectEditPath,
  projectEditPathSave,
  projectDelete,
  projectDeleteConfirmYes,
  projectDeleteCancel,
  TEST_IDS,
} from "../testIds";

export const projectsScreenPage = {
  // ---------------------------------------------------------------------------
  // Screen root + project cards
  // ---------------------------------------------------------------------------

  /** The Projects screen root. */
  screen: (options?: Parameters<typeof cy.get>[1]) =>
    byTestId(TEST_IDS.projectsScreen, { timeout: 5000, ...options }),

  /** The list container for project cards. */
  list: (options?: Parameters<typeof cy.get>[1]) =>
    byTestId(TEST_IDS.projectsList, { timeout: 5000, ...options }),

  /** A single project card for the given logical project id. */
  card: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectCard(projectId), { timeout: 5000, ...options }),

  /** The project id shown on a project card. */
  cardProjectId: (projectId: string) => byTestId(projectCardId(projectId), { timeout: 5000 }),

  /** One host row (per hosting daemon) inside a project card. */
  hostRow: (
    projectId: string,
    daemonInstanceId: string,
    options?: Parameters<typeof cy.get>[1],
  ) => byTestId(projectHostRow(projectId, daemonInstanceId), { timeout: 5000, ...options }),

  /** The daemon-instance ids of every host row rendered for a project, in DOM order. */
  hostRowDaemonIds: (projectId: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .card(projectId)
      .find(`[data-testid^='project-host-row-${projectId}-']`)
      .then(($rows) =>
        [...$rows].map((el) =>
          el.getAttribute("data-testid")!.replace(`project-host-row-${projectId}-`, ""),
        ),
      ),

  // ---------------------------------------------------------------------------
  // Add to host
  // ---------------------------------------------------------------------------

  /** Opens the add-to-host control for a project. */
  openAddToHost(projectId: string) {
    byTestId(projectAddToHostToggle(projectId)).click();
  },

  /** The target-host `<select>` for a project. */
  addToHostSelect: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectAddToHostSelect(projectId), { timeout: 5000, ...options }),

  /** The daemon-instance ids offered as add-to-host targets, in option order. */
  addToHostOptionValues: (projectId: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .addToHostSelect(projectId)
      .find("option")
      .then(($opts) => [...$opts].map((el) => (el as HTMLOptionElement).value)),

  /** The labels the add-to-host targets are shown with, in option order. */
  addToHostOptionLabels: (projectId: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .addToHostSelect(projectId)
      .find("option")
      .then(($opts) => [...$opts].map((el) => (el as HTMLOptionElement).text)),

  /** Select a target host and submit the add-to-host action for a project. */
  addProjectToHost(projectId: string, daemonInstanceId: string) {
    byTestId(projectAddToHostSelect(projectId)).select(daemonInstanceId);
    byTestId(projectAddToHostSubmit(projectId)).click();
  },

  /** The optional clone-location input inside the add-to-host control. */
  addToHostUserRelativePathInput: (
    projectId: string,
    options?: Parameters<typeof cy.get>[1],
  ) => byTestId(projectAddToHostUserRelativePath(projectId), { timeout: 5000, ...options }),

  /** Select a target host, type a clone-location relative path, and submit the add-to-host action. */
  addProjectToHostWithLocation(projectId: string, daemonInstanceId: string, relativePath: string) {
    byTestId(projectAddToHostSelect(projectId)).select(daemonInstanceId);
    byTestId(projectAddToHostUserRelativePath(projectId)).clear().type(relativePath);
    byTestId(projectAddToHostSubmit(projectId)).click();
  },

  /** A host's advertised base clone location (`repos_base_path`) rendered in the Projects screen. */
  hostBaseLocation: (daemonInstanceId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectHostBaseLocation(daemonInstanceId), { timeout: 5000, ...options }),

  // ---------------------------------------------------------------------------
  // Default branch
  // ---------------------------------------------------------------------------

  /** The default-branch (`main_branch_ref`) dropdown for a project. */
  defaultBranchSelect: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectDefaultBranchSelect(projectId), { timeout: 5000, ...options }),

  /** The currently selected default-branch value for a project. */
  defaultBranchValue: (projectId: string): Cypress.Chainable<string> =>
    projectsScreenPage
      .defaultBranchSelect(projectId)
      .find("option:selected")
      .then(($opt) => (($opt[0] as HTMLOptionElement)?.value ?? "")),

  /** The remote-branch values offered in the default-branch dropdown, in option order. */
  defaultBranchOptionValues: (projectId: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .defaultBranchSelect(projectId)
      .find("option")
      .then(($opts) => [...$opts].map((el) => (el as HTMLOptionElement).value)),

  /** Choose a remote branch as the project's default branch (the dropdown submits on change). */
  setDefaultBranch(projectId: string, mainBranchRef: string) {
    byTestId(projectDefaultBranchSelect(projectId)).select(mainBranchRef);
  },

  // ---------------------------------------------------------------------------
  // Edit + delete
  // ---------------------------------------------------------------------------

  /** Opens a project card's Edit form. */
  openEdit(projectId: string) {
    byTestId(projectEditToggle(projectId)).click();
  },

  /** The Edit form's project-name field. */
  editName: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectEditName(projectId), options),

  /** The Edit form's git-URL field. */
  editGitUrl: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectEditGitUrl(projectId), options),

  /** Types a new name and git URL and saves the Edit form. */
  editProject(projectId: string, name: string, gitUrl: string) {
    byTestId(projectEditName(projectId)).clear().type(name);
    byTestId(projectEditGitUrl(projectId)).clear().type(gitUrl);
    byTestId(projectEditSave(projectId)).click();
  },

  /** Types a new checkout path for one host and submits the move. */
  moveCheckout(projectId: string, daemonInstanceId: string, mainRepoPath: string) {
    byTestId(projectEditPath(projectId, daemonInstanceId)).clear().type(mainRepoPath);
    byTestId(projectEditPathSave(projectId, daemonInstanceId)).click();
  },

  /** Opens the delete confirmation on a project card. */
  openDelete(projectId: string) {
    byTestId(projectDelete(projectId)).click();
  },

  /** Confirms the soft delete. */
  confirmDelete(projectId: string) {
    byTestId(projectDeleteConfirmYes(projectId)).click();
  },

  /** Cancels the delete confirmation. */
  cancelDelete(projectId: string) {
    byTestId(projectDeleteCancel(projectId)).click();
  },

  // ---------------------------------------------------------------------------
  // Account assignments
  // ---------------------------------------------------------------------------

  /** One provider's assignment row on a project card. */
  accountRow: (projectId: string, provider: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectAccountRow(projectId, provider), { timeout: 5000, ...options }),

  /** The account `<select>` for a project at one provider. */
  accountSelect: (projectId: string, provider: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectAccountSelect(projectId, provider), { timeout: 5000, ...options }),

  /** The providers a project offers assignment rows for, in DOM order. */
  accountRowProviders: (projectId: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .card(projectId)
      .find(`[data-testid^='project-account-row-${projectId}-']`)
      .then(($rows) =>
        [...$rows].map((el) =>
          el.getAttribute("data-testid")!.replace(`project-account-row-${projectId}-`, ""),
        ),
      ),

  /** The account id currently selected for a project at one provider ("" when unassigned). */
  assignedAccountId: (projectId: string, provider: string): Cypress.Chainable<string> =>
    projectsScreenPage
      .accountSelect(projectId, provider)
      .find("option:selected")
      .then(($opt) => ($opt[0] as HTMLOptionElement)?.value ?? ""),

  /** The account ids offered for a project at one provider, in option order. */
  accountOptionValues: (projectId: string, provider: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .accountSelect(projectId, provider)
      .find("option")
      .then(($opts) => [...$opts].map((el) => (el as HTMLOptionElement).value)),

  /** The labels offered for a project at one provider, in option order. */
  accountOptionLabels: (projectId: string, provider: string): Cypress.Chainable<string[]> =>
    projectsScreenPage
      .accountSelect(projectId, provider)
      .find("option")
      .then(($opts) => [...$opts].map((el) => el.textContent ?? "")),

  /** Assign an account to a project at one provider (the dropdown submits on change). */
  assignAccount(projectId: string, provider: string, accountId: string) {
    byTestId(projectAccountSelect(projectId, provider)).select(accountId);
  },

  // ---------------------------------------------------------------------------
  // Local gh
  // ---------------------------------------------------------------------------

  /** The Local gh checkbox on a project card. */
  localGhToggle: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectLocalGhToggle(projectId), { timeout: 5000, ...options }),

  /** Turn Local gh on for a project (the checkbox submits on change). */
  turnLocalGhOn(projectId: string) {
    byTestId(projectLocalGhToggle(projectId)).check();
  },

  /** What a Local gh project's host row says about that host's `gh`. */
  hostGhState: (projectId: string, daemonInstanceId: string): Cypress.Chainable<string> =>
    byTestId(projectHostGh(projectId, daemonInstanceId), { timeout: 5000 }).invoke("text"),

  // ---------------------------------------------------------------------------
  // Create project
  // ---------------------------------------------------------------------------

  /** The create-project form (absent once closed). */
  createProjectForm: () => byTestId(TEST_IDS.projectsCreateProjectForm),

  /** The create-project name input. */
  newProjectNameInput: () => byTestId(TEST_IDS.projectsNewProjectName),

  /** The create-project submit button. */
  createProjectSubmit: () => byTestId(TEST_IDS.projectsCreateProjectSubmit),

  /** Why the last create failed. */
  createProjectError: () => byTestId(TEST_IDS.projectsCreateProjectError, { timeout: 5000 }),

  /** Why the project list could not be loaded. */
  loadError: () => byTestId(TEST_IDS.projectsLoadError, { timeout: 5000 }),

  /** Why the assignable accounts could not be loaded. */
  accountsLoadError: () => byTestId(TEST_IDS.projectsAccountsLoadError, { timeout: 5000 }),

  /** Why a project card's last action or load failed. */
  cardError: (projectId: string) => byTestId(projectCardError(projectId), { timeout: 5000 }),

  /** Opens the create-project form. */
  openCreateProjectForm() {
    byTestId(TEST_IDS.projectsCreateProjectToggle).click();
  },

  /** Fill and submit the create-project form (name + git URL; optional relative path). */
  fillAndSubmitCreateProjectForm(options: {
    name: string;
    gitUrl: string;
    userRelativePath?: string;
  }) {
    byTestId(TEST_IDS.projectsNewProjectName).clear().type(options.name);
    byTestId(TEST_IDS.projectsNewProjectGitUrl).clear().type(options.gitUrl);
    if (options.userRelativePath) {
      byTestId(TEST_IDS.projectsNewProjectUserRelativePath)
        .clear()
        .type(options.userRelativePath);
    }
    byTestId(TEST_IDS.projectsCreateProjectSubmit).click();
  },

  // ---------------------------------------------------------------------------
  // Deleted projects
  // ---------------------------------------------------------------------------

  /** Ticks (or unticks) "Show deleted projects". */
  setShowDeleted(on: boolean) {
    const box = byTestId(TEST_IDS.projectsShowDeleted, { timeout: 5000 });
    if (on) box.check();
    else box.uncheck();
  },

  /** A soft-deleted project's card. */
  deletedCard: (projectId: string, options?: Parameters<typeof cy.get>[1]) =>
    byTestId(projectDeletedCard(projectId), { timeout: 5000, ...options }),

  restore(projectId: string) {
    byTestId(projectRestore(projectId), { timeout: 5000 }).should("not.be.disabled").click();
  },

  restoreError: (projectId: string) => byTestId(projectRestoreError(projectId), { timeout: 5000 }),
};
