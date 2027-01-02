/**
 * Parsing + ordering helpers for a work queue's `work_queue_json` — the JSON-serialized `WorkQueue`
 * (`tddy_changeset::changeset::WorkQueue`) that every copy of a queue the daemon hands out carries:
 * `WatchWorkQueue`'s snapshots, `GetWorkQueue`, every mutation's answer, and the owning session's
 * `SessionEntry.workQueueJson`. Each copy carries the queue's `revision` (see `queueRevision.ts`).
 *
 * Field names are snake_case to match the Rust struct's default serde encoding (no `rename_all` on
 * `WorkQueue` / `WorkItem` — see `packages/tddy-changeset/src/changeset/work_queue.rs`).
 */

export interface PrStatus {
  phase: string;
  url?: string | null;
  error?: string | null;
}

/** Action-needed signal for a node (needs-repoint, has-conflicts, ready-to-merge, …). */
export interface PrInternalStatus {
  kind: string;
  note: string | null;
  source: string;
}

export interface WorkItem {
  itemId: string;
  title: string;
  description: string;
  branchSuggestion: string | null;
  branch: string | null;
  sessionId: string | null;
  parents: string[];
  prStatus: PrStatus | null;
  childState: string | null;
  /** Recipe the child session should be started with. Defaults to "tdd" when unset by the plan. */
  childRecipe: string;
  internalStatus: PrInternalStatus | null;
  /**
   * The node's persisted row position — the operator's reading order, which is a different fact from
   * the dependency graph and does not change when the graph does. `null` for a node the plan does not
   * order (a stack authored before display order existed), which falls back to topological order —
   * see `orderWorkItems`.
   */
  displayOrder: number | null;
  /** The existing PR assigned to this item (`#workqueue` 6/14); its head branch is the item's branch. */
  pr: AssignedPr | null;
  /** The tddy sessions linked to this item, in link order (`#workqueue` 6/14). */
  linkedSessions: LinkedSession[];
  /** Free-form tags on this item (`#workqueue` 7/14); the queue view filters by them. */
  labels: string[];
  /** Keyed markers with a short text and a tone (`#workqueue` 7/14). */
  badges: WorkItemBadge[];
  /**
   * `#queue-truth` 1/12: the signals tddy set on this item. Optional so fixtures written before
   * signals stay valid; `parseWorkQueue` always sets it.
   */
  signals?: WorkItemSignal[];
  /**
   * `#queue-truth` 9/12: the question the queue's owner put to the operator about this item, while
   * unanswered. Optional so fixtures written before questions stay valid; `parseWorkQueue` always sets it.
   */
  operatorQuestion?: OperatorQuestion | null;
  /** The files this item carries (`#workqueue` work item files); every session spawned for the item receives them. */
  files: WorkItemFile[];
  /**
   * `#pr-groups` 1/5: set on a **group** item — its members, each stack bottom first, then the free
   * ones. Optional so fixtures written before groups stay valid; `parseWorkQueue` always sets it.
   */
  group?: WorkItemGroup | null;
  /** `#pr-groups` 1/5: the group item this item is a member of. */
  memberOf?: string | null;
}

/** A group's members: its stacks in order, then its free members (item ids). */
export interface WorkItemGroup {
  stacks: GroupStack[];
  free: string[];
}

/** One stack of a group: GitHub's stack number when registered, its member ids bottom first. */
export interface GroupStack {
  number: number | null;
  members: string[];
}

/** One file a work item carries: its store name and the size the store recorded. */
export interface WorkItemFile {
  basename: string;
  sizeBytes: number;
}

export type BadgeTone = "info" | "success" | "warning" | "danger";

export interface WorkItemBadge {
  key: string;
  text: string;
  tone: BadgeTone;
}

/**
 * `#queue-truth` 1/12: state tddy itself keeps on an item (its session's lifecycle, later its PR,
 * limits, worktree, trunk and reports) — apart from the agent's badges, and never set by an agent.
 */
export interface WorkItemSignal {
  key: string;
  text: string;
  tone: BadgeTone;
  /** The daemon source that set it (`session-lifecycle`, …). */
  source: string;
  sinceUnixMs: number;
}

/** `#queue-truth` 9/12: a question to the operator, with the options it offers. */
export interface OperatorQuestion {
  question: string;
  options: QuestionOption[];
  /** The id of the option the owner recommends. */
  recommendation: string | null;
  rationale: string;
  askedBy: string;
}

export interface QuestionOption {
  id: string;
  label: string;
  detail: string;
}

export interface AssignedPr {
  number: number;
  url: string;
  headBranch: string;
}

export interface LinkedSession {
  sessionId: string;
  /** The daemon holding the session; empty for the queue's own host. */
  daemonInstanceId: string;
}

/**
 * `#queue-truth` 6/12: the limits the queue's owner set to hold a ready item back; a field that is
 * absent is no limit.
 */
export interface QueueLimits {
  ciSlots?: number;
  laneCap?: number;
  diskFloorBytes?: number;
}

export interface Stack {
  version: number;
  nodes: WorkItem[];
  /** The queue's limits; absent when none is set. */
  limits?: QueueLimits;
}

interface WireStackNode {
  node_id: string;
  title: string;
  description?: string;
  branch_suggestion?: string | null;
  branch?: string | null;
  session_id?: string | null;
  parents?: string[];
  pr_status?: PrStatus | null;
  child_state?: string | null;
  child_recipe?: string | null;
  internal_status?: PrInternalStatus | null;
  display_order?: number | null;
  pr?: { number: number; url: string; head_branch: string } | null;
  linked_sessions?: { session_id: string; daemon_instance_id?: string }[];
  labels?: string[];
  badges?: WorkItemBadge[];
  signals?: { key: string; text: string; tone: BadgeTone; source: string; since_unix_ms: number }[];
  operator_question?: {
    question: string;
    options?: { id: string; label: string; detail?: string }[];
    recommendation?: string | null;
    rationale?: string;
    asked_by?: string;
  } | null;
  files?: { basename: string; size_bytes: number }[];
  /** A group's members as the wire carries them — both legs optional. */
  group?: { stacks?: { number?: number | null; members?: string[] }[]; free?: string[] } | null;
  member_of?: string | null;
}

/** Normalize a wire node's `group` into a `WorkItemGroup`, `null` when the node is not a group. */
function readGroup(wire: WireStackNode["group"]): WorkItemGroup | null {
  if (!wire) return null;
  return {
    stacks: (wire.stacks ?? []).map((stack) => ({
      number: stack.number ?? null,
      members: stack.members ?? [],
    })),
    free: wire.free ?? [],
  };
}

interface WireStack {
  version?: number;
  nodes?: WireStackNode[];
  limits?: { ci_slots?: number | null; lane_cap?: number | null; disk_floor_bytes?: number | null } | null;
}

/** Parse a `work_queue_json` into a `Stack`. Empty/invalid input yields an empty stack. */
export function parseWorkQueue(workQueueJson: string | undefined | null): Stack {
  if (!workQueueJson) return { version: 0, nodes: [] };
  let parsed: WireStack;
  try {
    parsed = JSON.parse(workQueueJson) as WireStack;
  } catch {
    return { version: 0, nodes: [] };
  }
  const nodes = (parsed.nodes ?? []).map((n): WorkItem => ({
    itemId: n.node_id,
    title: n.title,
    description: n.description ?? "",
    branchSuggestion: n.branch_suggestion ?? null,
    branch: n.branch ?? null,
    sessionId: n.session_id ?? null,
    parents: n.parents ?? [],
    prStatus: n.pr_status ?? null,
    childState: n.child_state ?? null,
    childRecipe: n.child_recipe ?? "tdd",
    internalStatus: n.internal_status ?? null,
    // Position 0 is a real position, so an absent field is distinguished by type rather than by
    // falsiness: `?? null` would read the first row's own position as "this node has no position".
    displayOrder: typeof n.display_order === "number" ? n.display_order : null,
    pr: n.pr ? { number: n.pr.number, url: n.pr.url, headBranch: n.pr.head_branch } : null,
    linkedSessions: (n.linked_sessions ?? []).map((linked) => ({
      sessionId: linked.session_id,
      daemonInstanceId: linked.daemon_instance_id ?? "",
    })),
    labels: n.labels ?? [],
    badges: n.badges ?? [],
    signals: (n.signals ?? []).map((signal) => ({
      key: signal.key,
      text: signal.text,
      tone: signal.tone,
      source: signal.source,
      sinceUnixMs: signal.since_unix_ms,
    })),
    operatorQuestion: n.operator_question
      ? {
          question: n.operator_question.question,
          options: (n.operator_question.options ?? []).map((option) => ({
            id: option.id,
            label: option.label,
            detail: option.detail ?? "",
          })),
          recommendation: n.operator_question.recommendation ?? null,
          rationale: n.operator_question.rationale ?? "",
          askedBy: n.operator_question.asked_by ?? "",
        }
      : null,
    files: (n.files ?? []).map((file) => ({
      basename: file.basename,
      sizeBytes: file.size_bytes,
    })),
    group: readGroup(n.group),
    memberOf: n.member_of ?? null,
  }));
  return { version: parsed.version ?? 0, nodes, ...readLimits(parsed.limits) };
}

/** The queue's limits as the wire carries them; `{}` when none is set, so the field stays absent. */
function readLimits(limits: WireStack["limits"]): { limits?: QueueLimits } {
  if (!limits) return {};
  const read: QueueLimits = {};
  if (typeof limits.ci_slots === "number") read.ciSlots = limits.ci_slots;
  if (typeof limits.lane_cap === "number") read.laneCap = limits.lane_cap;
  if (typeof limits.disk_floor_bytes === "number") read.diskFloorBytes = limits.disk_floor_bytes;
  return Object.keys(read).length > 0 ? { limits: read } : {};
}

/**
 * Sort stack nodes into topological order — parents (roots) before their dependents.
 *
 * Simple repeated-pass algorithm: on each pass, collect every not-yet-placed node whose
 * `parents` are all already placed, appending them (preserving relative input order among
 * ties). Any node whose dependencies never resolve (cycle / missing parent) is appended at
 * the end in its original relative order, rather than dropped, so no planned PR silently
 * disappears from the list.
 */
export function topoSortWorkItems(nodes: WorkItem[]): WorkItem[] {
  const remaining = [...nodes];
  const placedIds = new Set<string>();
  const ordered: WorkItem[] = [];

  while (remaining.length > 0) {
    const ready = remaining.filter((n) => n.parents.every((p) => placedIds.has(p)));
    if (ready.length === 0) {
      // Cycle or dangling parent reference — append the rest as-is rather than looping forever.
      ordered.push(...remaining);
      break;
    }
    for (const node of ready) {
      ordered.push(node);
      placedIds.add(node.itemId);
      const idx = remaining.indexOf(node);
      remaining.splice(idx, 1);
    }
  }

  return ordered;
}
