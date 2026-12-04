import type { NewSessionKind } from "./newSessionKind";
import { DEFAULT_NEW_SESSION_KIND, NEW_SESSION_KINDS } from "./newSessionKind";

/** The `localStorage` key the modal remembers its last-started kind under, per browser. */
export const LAST_USED_KIND_KEY = "tddy.newSessionModal.kind";

/** The slice of `Storage` the memory needs; `null` when the browser offers none. */
export type KindStorage = Pick<Storage, "getItem" | "setItem">;

function isKind(value: string | null): value is NewSessionKind {
  return value !== null && (NEW_SESSION_KINDS as readonly string[]).includes(value);
}

/**
 * The kind the modal preselects: the one last started from it in this browser, or
 * {@link DEFAULT_NEW_SESSION_KIND} when none was, when the stored value names no kind, or when the
 * storage cannot be read (a private window, blocked site data).
 */
export function readLastUsedKind(storage: KindStorage | null): NewSessionKind {
  try {
    const stored = storage?.getItem(LAST_USED_KIND_KEY) ?? null;
    return isKind(stored) ? stored : DEFAULT_NEW_SESSION_KIND;
  } catch {
    return DEFAULT_NEW_SESSION_KIND;
  }
}

/** Remembers `kind` as the last one started. A storage that cannot be written is ignored. */
export function rememberLastUsedKind(storage: KindStorage | null, kind: NewSessionKind): void {
  try {
    storage?.setItem(LAST_USED_KIND_KEY, kind);
  } catch {
    // A private window's or blocked site data's storage refuses writes; the memory is a
    // convenience, never a start's precondition.
  }
}
