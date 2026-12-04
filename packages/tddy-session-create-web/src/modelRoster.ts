/**
 * NewSessionModal's harness ↔ model roster (n34): which served models the modal offers for a
 * session type — AGENTS.md § *Agents and models*: Claude models only in Claude Code, GPT only in
 * Codex, GLM only in Cursor, Composer only when chosen explicitly. A session type the roster does
 * not name keeps every model it serves.
 *
 * The roster is the modal's alone, by the operator's decision; the daemon serves and accepts any
 * model (docs/dev/todo/2026-12-03-daemon-side-model-roster.md).
 */

/** One model as `ListAgentModels` serves it. */
export interface RosterModel {
  id: string;
  label: string;
}

/** Cursor's model in this repo: offered whether or not `agent --list-models` lists it. */
export const CURSOR_ROSTER_MODEL: RosterModel = { id: "glm-5p3-flash", label: "GLM 5.3 Flash" };

export interface RosterOptions {
  /** The operator ticked **Use Composer**: Composer models join a Cursor session's list. */
  composer: boolean;
}

/** The models the modal offers a `sessionType` session, from what its agent `served`. */
export function rosterModels(
  sessionType: string,
  served: readonly RosterModel[],
  options: RosterOptions,
): RosterModel[] {
  // TODO(n34): implement — the contract is pinned by modelRoster.test.ts.
  void sessionType;
  void served;
  void options;
  throw new Error("TODO(n34): rosterModels is not implemented");
}

/** The model the modal preselects for `sessionType`, given the agent's own served default. */
export function rosterDefaultModel(sessionType: string, servedDefault: string): string {
  // TODO(n34): implement — the contract is pinned by modelRoster.test.ts.
  void sessionType;
  void servedDefault;
  throw new Error("TODO(n34): rosterDefaultModel is not implemented");
}

/** Whether the modal shows **Use Composer** for `sessionType` (Cursor only). */
export function offersComposerChoice(sessionType: string): boolean {
  // TODO(n34): implement — the contract is pinned by modelRoster.test.ts.
  void sessionType;
  throw new Error("TODO(n34): offersComposerChoice is not implemented");
}
