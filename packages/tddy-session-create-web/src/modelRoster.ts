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

/** The session types whose models the roster filters, and the family each offers. */
const ROSTER: Record<string, (id: string) => boolean> = {
  "claude-cli": isClaudeModel,
  "codex-cli": (id) => id.startsWith("gpt-"),
  "cursor-cli": (id) => id.startsWith("glm-"),
};

function isClaudeModel(id: string): boolean {
  return id.startsWith("claude-") || ["opus", "sonnet", "haiku", "fable"].includes(id);
}

/** The models the modal offers a `sessionType` session, from what its agent `served`. */
export function rosterModels(
  sessionType: string,
  served: readonly RosterModel[],
  options: RosterOptions,
): RosterModel[] {
  const family = ROSTER[sessionType];
  if (family === undefined) return [...served];
  if (sessionType === "cursor-cli") {
    // `agent --list-models` omits the TUI model today
    // (docs/dev/todo/2026-11-24-cursor-model-list-lacks-tui-models.md): offer it always, first,
    // and never twice.
    const models = [CURSOR_ROSTER_MODEL, ...served.filter((m) => m.id !== CURSOR_ROSTER_MODEL.id && family(m.id))];
    return options.composer ? [...models, ...served.filter((m) => m.id.startsWith("composer-"))] : models;
  }
  return served.filter((m) => family(m.id));
}

/** The model the modal preselects for `sessionType`, given the agent's own served default. */
export function rosterDefaultModel(sessionType: string, servedDefault: string): string {
  return sessionType === "cursor-cli" ? CURSOR_ROSTER_MODEL.id : servedDefault;
}

/** Whether the modal shows **Use Composer** for `sessionType` (Cursor only). */
export function offersComposerChoice(sessionType: string): boolean {
  return sessionType === "cursor-cli";
}
