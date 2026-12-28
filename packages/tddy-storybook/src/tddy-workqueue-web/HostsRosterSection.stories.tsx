import type { Meta, StoryObj } from "@storybook/react";
import { HostsRosterSection, type RosterHostRowView } from "tddy-workqueue-web";

// The Hosts section atop the Work Queue pane: a Coder workspace with a deadline, one starting with
// its live output, an SSH host (no lifecycle), an unreachable host, low disk, an empty roster, and
// the Add host picker.
// Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md

const NOW = Date.UTC(2026, 11, 4, 16, 30);
const GIB = 1024 ** 3;
const ALL_OPS = { start: true, stop: true, setShutdown: true, extendShutdown: true, cancelShutdown: true };
const NO_OPS = { start: false, stop: false, setShutdown: false, extendShutdown: false, cancelShutdown: false };

const devbox: RosterHostRowView = {
  hostId: "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox",
  label: "devbox (work)",
  kind: "coder",
  manual: false,
  viaSessionIds: ["child-a1b2c3d4", "child-e5f6a7b8"],
  reachable: true,
  unreachableReason: "",
  power: "running",
  shutdownAtUnixMs: NOW + 2 * 60 * 60 * 1000,
  operations: ALL_OPS,
  runningTask: null,
  disk: { freeBytes: 412 * GIB, totalBytes: 1024 * GIB, low: false, observedUnixMs: NOW - 60_000 },
  diskNeedsNewerDaemon: false,
};

const buildBox: RosterHostRowView = {
  ...devbox,
  hostId: "laptop/ssh/build-box",
  label: "build-box",
  kind: "ssh",
  manual: true,
  viaSessionIds: [],
  shutdownAtUnixMs: null,
  operations: NO_OPS,
  power: "unknown",
};

const noop = () => {};

const meta: Meta<typeof HostsRosterSection> = {
  title: "components/workqueue/HostsRosterSection",
  component: HostsRosterSection,
  args: {
    hosts: [devbox, buildBox],
    candidates: [],
    nowUnixMs: NOW,
    error: null,
    onAdd: noop,
    onRemove: noop,
    onStart: noop,
    onStop: noop,
    onExtend: noop,
    onCancelShutdown: noop,
    renderTaskOutput: (task: { taskId: string; daemonInstanceId: string }) =>
      <pre style={{ margin: 0 }}>task {task.taskId}: ==&gt; ⧗ Queued…</pre>,
  },
};

export default meta;

type Story = StoryObj<typeof HostsRosterSection>;

export const CoderRunningWithDeadline: Story = {};

export const StartingWithLiveOutput: Story = {
  args: {
    hosts: [
      { ...devbox, power: "starting", shutdownAtUnixMs: null, runningTask: { taskId: "t-1", daemonInstanceId: "laptop", kind: "host_start" } },
    ],
  },
};

export const SshHostWithoutActions: Story = { args: { hosts: [buildBox] } };

export const Unreachable: Story = {
  args: { hosts: [{ ...devbox, reachable: false, unreachableReason: "did not answer within 15 s" }] },
};

export const LowDisk: Story = {
  args: { hosts: [{ ...devbox, disk: { freeBytes: 12 * GIB, totalBytes: 100 * GIB, low: true, observedUnixMs: NOW - 45 * 60_000 } }] },
};

export const EmptyRoster: Story = { args: { hosts: [] } };

export const AddPickerOpen: Story = {
  args: {
    candidates: [
      { hostId: "workstation-b", label: "workstation-b", kind: "daemon" },
      { hostId: "laptop/vm/ci-runner", label: "ci-runner", kind: "vm" },
    ],
  },
};
