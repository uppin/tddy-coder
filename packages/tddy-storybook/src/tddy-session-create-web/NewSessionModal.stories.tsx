import type { Meta, StoryObj } from "@storybook/react";
import type { ReactElement } from "react";
import { fireEvent, waitFor } from "@testing-library/react";
import { HandedOffStartsProvider, NewSessionModal, StartPassphraseProvider } from "tddy-session-create-web";
import type { KindStorage, NewSessionKind } from "tddy-session-create-web";
import { aDaemonWorld, inDaemonWorld, PROJECT_TDDY, SSH_ALIAS_HOST, WORKSTATION, type DaemonWorldOptions } from "./fixtures/daemonWorld";

/**
 * **NewSessionModal** (n34) as it renders against a daemon world serving Claude Code, Codex and
 * Cursor with their specs' current metadata (`fixtures/daemonWorld.tsx`). One story per kind, plus
 * the loading, no-agents, error, refused and kind-disabled states — the launcher the project
 * header's "+" opens over the drawer.
 *
 * A kind story opens on its kind the way a returning operator sees it: the modal's last-used-kind
 * memory preselects it. The stories pass a `kindStorage` stand-in instead of the browser's
 * `localStorage`, which would remember whatever a previous story (or visitor) started.
 */

interface ModalStoryArgs {
  world: DaemonWorldOptions;
  /** The kind the modal opens on, via the last-used-kind memory. Absent: Orchestrator, the default. */
  kind?: NewSessionKind;
  /** The drawer's selected host. Default: the workstation daemon. */
  selectedInstanceId?: string;
}

/** A `KindStorage` that answers `kind` — the modal's memory as a returning operator's browser holds it. */
function kindStorageFor(kind: NewSessionKind): KindStorage {
  return { getItem: () => kind, setItem: () => undefined };
}

/** Stories never clone, so the passphrase slot renders nothing. */
const NoPassphrasePrompt = () => null;

function renderModal({ world, kind, selectedInstanceId = WORKSTATION }: ModalStoryArgs): ReactElement {
  return inDaemonWorld(
    <StartPassphraseProvider prompt={NoPassphrasePrompt}>
    <div style={{ height: 900, width: 760, position: "relative" }}>
      <HandedOffStartsProvider>
      <NewSessionModal
        projectId={PROJECT_TDDY}
        daemonInstanceId={selectedInstanceId}
        sessionToken="story-token"
        onHandedOff={() => {}}
        onNotice={() => {}}
        onClose={() => {}}
        onMoreOptions={() => {}}
        kindStorage={kind !== undefined ? kindStorageFor(kind) : null}
      />
      </HandedOffStartsProvider>
    </div>
    </StartPassphraseProvider>,
    aDaemonWorld(world),
    selectedInstanceId,
  );
}

const meta: Meta<ModalStoryArgs> = {
  title: "tddy-session-create-web/NewSessionModal",
  render: renderModal,
  args: {},
};

export default meta;

type Story = StoryObj<ModalStoryArgs>;

/** A Coding start: any served agent, roster-filtered model, effort, provider, branch, host or target. */
export const Coding: Story = { args: { kind: "coding" } };

/** The kind the "+" has always started: an orchestrator, pre-filled from the project's saved defaults. */
export const Orchestrator: Story = {};

/** A writable session on the project's primary checkout, on a daemon. */
export const MainCheckout: Story = { args: { kind: "main-checkout" } };

/** A Shell start: a workspace session in the home directory, with a Bash tab to open after it. */
export const ShellHome: Story = { args: { kind: "shell" } };

/** `ListAgents` has not answered yet. */
export const LoadingAgents: Story = { args: { world: { agentsPending: true } } };

/** The host serves no coding agent: the Orchestrator kind is disabled and says why. */
export const NoCodingAgents: Story = { args: { world: { agents: [] } } };

/** `ListAgents` failed: the modal says so above the controls. */
export const AgentsUnavailable: Story = {
  args: { world: { agentsFailure: "catalog unavailable: daemon is restarting" } },
};

/** A derived host (the SSH alias): the kinds a target cannot serve are disabled, with their reasons. */
export const KindDisabledOnATarget: Story = { args: { selectedInstanceId: SSH_ALIAS_HOST } };

/** The daemon refused the start: the reason shows under the prompt, and every value is kept. */
export const StartRefused: Story = {
  args: { world: { startRefusal: "branch fix/flaky-test already belongs to session sess-42" } },
  play: async ({ canvasElement }) => {
    const input = canvasElement.querySelector('[data-testid="new-session-modal-input"]');
    if (!(input instanceof HTMLTextAreaElement)) throw new Error("the prompt box is not mounted");
    fireEvent.change(input, { target: { value: "Ship the release" } });
    const start = canvasElement.querySelector('[data-testid="new-session-modal-start"]');
    if (!(start instanceof HTMLButtonElement)) throw new Error("the start control is not mounted");
    await waitFor(() => {
      if (start.disabled) throw new Error("start still disabled");
    });
    fireEvent.click(start);
    await waitFor(() => {
      if (canvasElement.querySelector('[data-testid="new-session-modal-error"]') === null) {
        throw new Error("the refusal has not appeared yet");
      }
    });
  },
};
