import { useCallback, useEffect, useRef, useState } from "react";
import type { Client } from "@connectrpc/connect";
import { type ProjectEntry } from "tddy-client-web/gen/project_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { AccountsService } from "tddy-client-web/gen/accounts_pb";
import { HostService } from "tddy-client-web/gen/host_pb";
import {
  hostNotConnected,
  hostNotConnectedText,
  rpcFailureText,
  unservedService,
} from "tddy-client-web";
import { ProjectsScreen, type AssignableAccount } from "./ProjectsScreen";
import { useAuth, useDaemonClient, useDaemons, useHostConnector, useHostLabel, useSelectedDaemon } from "tddy-client-web";

/** How often the Projects screen re-reads the registry. */
export const POLL_INTERVAL_MS = 5000;

interface ProjectsRpcOptions {
  /** The selected daemon's `ProjectService` client; `null` when no wire reaches it. */
  client: Client<typeof ProjectService> | null;
  /** A client addressed to a chosen target host, resolved when the operator submits. */
  clientForHost: (instanceId: string) => Client<typeof ProjectService> | null;
  sessionToken: string;
  /** A host's display name — what a "not connected" error names (see `useHostLabel`). */
  hostLabel: (instanceId: string) => string;
  selectedInstanceId: string | null;
}

/**
 * Polls the project registry over the selected-daemon `client` (list/create), and wires the
 * add-to-host RPC over a client addressed to the **chosen target host** (`clientForHost`) so the
 * request reaches that daemon directly rather than double-hopping through the selected daemon.
 *
 * Every action returns a promise that rejects with the reason it failed — the daemon's refusal, or
 * {@link hostNotConnected} when `client` is `null` (no daemon selected / no wire reaches it) — so
 * the screen can say why next to the control that was used. A failed poll is kept in `loadError`
 * rather than leaving the list looking empty; the last good list stays shown beside it.
 *
 * Soft-deleted projects are listed only while `includeDeleted` is on; toggling it reads the
 * registry again at once. Only the latest read is applied, so an answer to the previous setting
 * that arrives late cannot overwrite the current one.
 */
function useProjectsRpc({
  client,
  clientForHost,
  sessionToken,
  hostLabel,
  selectedInstanceId,
}: ProjectsRpcOptions) {
  const [projects, setProjects] = useState<ProjectEntry[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const latestRead = useRef(0);

  const connected = useCallback((): Client<typeof ProjectService> => {
    if (!client) throw hostNotConnected(hostLabel(selectedInstanceId ?? ""));
    return client;
  }, [client, hostLabel, selectedInstanceId]);

  const loadProjects = useCallback(() => {
    if (!client) {
      setLoadError(hostNotConnectedText(hostLabel(selectedInstanceId ?? "")));
      return;
    }
    const read = ++latestRead.current;
    client
      .listProjects({ sessionToken, includeDeleted })
      .then((res) => {
        if (read !== latestRead.current) return;
        setProjects(res.projects);
        setLoadError(null);
      })
      .catch((e: unknown) => {
        if (read === latestRead.current) setLoadError(rpcFailureText(e));
      });
  }, [client, sessionToken, hostLabel, selectedInstanceId, includeDeleted]);

  useEffect(() => {
    loadProjects();
    const id = setInterval(loadProjects, POLL_INTERVAL_MS);
    return () => clearInterval(id);
  }, [loadProjects]);

  const createProject = useCallback(
    async (input: { name: string; gitUrl: string; userRelativePath: string }) => {
      await connected().createProject({ sessionToken, ...input });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  const addProjectToHost = useCallback(
    async (input: {
      projectId: string;
      name: string;
      gitUrl: string;
      daemonInstanceId: string;
      userRelativePath: string;
    }) => {
      const target = clientForHost(input.daemonInstanceId);
      if (!target) throw hostNotConnected(hostLabel(input.daemonInstanceId));
      await target.addProjectToHost({ sessionToken, mainBranchRef: "", ...input });
      loadProjects();
    },
    [clientForHost, hostLabel, sessionToken, loadProjects],
  );

  const setDefaultBranch = useCallback(
    async (input: { projectId: string; mainBranchRef: string; daemonInstanceId: string }) => {
      await connected().setProjectDefaultBranch({ sessionToken, ...input });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  const loadProjectBranches = useCallback(
    async (input: { projectId: string; daemonInstanceId: string }): Promise<{ branches: string[]; defaultRemote: string }> => {
      const res = await connected().listProjectBranches({ sessionToken, ...input });
      return { branches: res.branches, defaultRemote: res.defaultRemote };
    },
    [connected, sessionToken],
  );

  const setProjectAccounts = useCallback(
    async (input: {
      projectId: string;
      accounts: { provider: string; accountId: string }[];
      localGh: boolean;
      daemonInstanceId: string;
    }) => {
      await connected().setProjectAccounts({ sessionToken, ...input });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  const restoreProject = useCallback(
    async (projectId: string) => {
      await connected().restoreProject({ sessionToken, projectId });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  /** Save the logical project's name and git URL; the daemon fans the edit out to every host. */
  const updateProject = useCallback(
    async (input: { projectId: string; name: string; gitUrl: string }) => {
      await connected().updateProject({ sessionToken, ...input });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  /** Move one host's checkout: a per-host edit, addressed at that host alone (`local_only`). */
  const moveProjectCheckout = useCallback(
    async (input: {
      projectId: string;
      name: string;
      mainRepoPath: string;
      daemonInstanceId: string;
    }) => {
      const target = clientForHost(input.daemonInstanceId);
      if (!target) throw hostNotConnected(hostLabel(input.daemonInstanceId));
      await target.updateProject({
        sessionToken,
        projectId: input.projectId,
        name: input.name,
        mainRepoPath: input.mainRepoPath,
        localOnly: true,
      });
      loadProjects();
    },
    [clientForHost, hostLabel, sessionToken, loadProjects],
  );

  const deleteProject = useCallback(
    async (projectId: string) => {
      await connected().deleteProject({ sessionToken, projectId });
      loadProjects();
    },
    [connected, sessionToken, loadProjects],
  );

  return {
    projects,
    loadError,
    includeDeleted,
    setIncludeDeleted,
    restoreProject,
    createProject,
    addProjectToHost,
    setDefaultBranch,
    loadProjectBranches,
    setProjectAccounts,
    updateProject,
    moveProjectCheckout,
    deleteProject,
  };
}

/**
 * Why the vault's accounts could not be read. A daemon with no `auth_storage` registers no
 * AccountsService at all, so its router's "Unknown service" is said as the config that is missing.
 */
function accountsFailureText(error: unknown): string {
  if (unservedService(error) === AccountsService.typeName) {
    return "Accounts are not enabled on this host — its daemon config sets no auth_storage, so there is no credential vault to assign accounts from.";
  }
  return rpcFailureText(error);
}

/**
 * The accounts the caller's vault holds, flattened from `ListAccounts`' provider groups. A locked or
 * absent vault yields no assignable accounts — the Accounts screen is where those states are
 * explained — but a failed read is returned as `error`, so empty pickers say why. No client is not
 * reported here: the project list already says the host is not connected. What one client read is
 * dropped when the client changes or goes away: it is another host's answer, or a stale one.
 */
function useAssignableAccounts(sessionToken: string): { accounts: AssignableAccount[]; error: string | null } {
  const client = useDaemonClient(AccountsService);
  const [accounts, setAccounts] = useState<AssignableAccount[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setAccounts([]);
    setError(null);
  }, [client]);

  useEffect(() => {
    if (!client) return;
    let current = true;
    client
      .listAccounts({ sessionToken })
      .then((res) => {
        if (!current) return;
        setError(null);
        setAccounts(
          res.providers.flatMap((group) =>
            group.accounts.map((a) => ({
              provider: group.provider,
              accountId: a.accountId,
              label: a.label,
            })),
          ),
        );
      })
      .catch((e: unknown) => {
        if (current) setError(accountsFailureText(e));
      });
    return () => {
      current = false;
    };
  }, [client, sessionToken]);

  return { accounts, error };
}

/**
 * Data container for the dedicated Projects screen (`/projects`). RPC wiring lives in
 * {@link useProjectsRpc}, over the daemon-level RPC client of the selected host (`useDaemonClient`,
 * see `SelectedDaemonProvider`). The selectable hosts are the **daemon-role** participants
 * currently in the common LiveKit room, sourced from the same shared context (`useDaemons`); only
 * daemons own projects, so coder/browser participants are never offered as hosts.
 */
export function ProjectsContent() {
  const { sessionToken } = useAuth();
  const client = useDaemonClient(ProjectService);
  const daemons = useDaemons();
  const connectHost = useHostConnector();
  // Address the chosen target host directly — the target is only known when the operator submits,
  // so the client is resolved here through the connection registry rather than by a render-time
  // `useDaemonClientFor` hook.
  const clientForHost = useCallback(
    (instanceId: string): Client<typeof ProjectService> | null =>
      connectHost(instanceId)?.clientFor(ProjectService) ?? null,
    [connectHost],
  );
  const { selectedInstanceId, servingInstanceId } = useSelectedDaemon();
  // A host's display name — what a "not connected" error names. Stable across directory updates,
  // so the project poll is not restarted on every participant event.
  const hostLabel = useHostLabel();
  const { accounts, error: accountsLoadError } = useAssignableAccounts(sessionToken ?? "");
  const hostClient = useDaemonClient(HostService);
  // Each host is asked about its own `gh`: the serving daemon relays to `daemonInstanceId`.
  const loadHostGithubCli = useCallback(
    async (input: { daemonInstanceId: string; githubHostname: string }) => {
      if (!hostClient) throw new Error("no daemon selected to ask about the host's gh");
      const res = await hostClient.getHostTooling({ sessionToken: sessionToken ?? "", ...input });
      if (!res.githubCli) throw new Error("the host's tooling report carries no gh state");
      return res.githubCli;
    },
    [hostClient, sessionToken],
  );
  const {
    projects,
    loadError,
    includeDeleted,
    setIncludeDeleted,
    restoreProject,
    createProject,
    addProjectToHost,
    setDefaultBranch,
    loadProjectBranches,
    setProjectAccounts,
    updateProject,
    moveProjectCheckout,
    deleteProject,
  } = useProjectsRpc({
    client,
    clientForHost,
    sessionToken: sessionToken ?? "",
    hostLabel,
    selectedInstanceId,
  });

  return (
    <>
      <ProjectsScreen
        projects={projects}
        loadError={loadError}
        accountsLoadError={accountsLoadError}
        daemons={daemons}
        servingInstanceId={servingInstanceId}
        onCreateProject={createProject}
        onAddProjectToHost={addProjectToHost}
        onSetDefaultBranch={setDefaultBranch}
        loadProjectBranches={loadProjectBranches}
        accounts={accounts}
        onSetProjectAccounts={setProjectAccounts}
        loadHostGithubCli={loadHostGithubCli}
        showDeleted={includeDeleted}
        onShowDeletedChange={setIncludeDeleted}
        onRestoreProject={restoreProject}
        onUpdateProject={updateProject}
        onMoveProjectCheckout={moveProjectCheckout}
        onDeleteProject={deleteProject}
      />
    </>
  );
}
