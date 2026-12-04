import type { NewSessionKind } from "./newSessionKind";

/** The `localStorage` key the modal remembers its last-started kind under, per browser. */
export const LAST_USED_KIND_KEY = "tddy.newSessionModal.kind";

/** The slice of `Storage` the memory needs; `null` when the browser offers none. */
export type KindStorage = Pick<Storage, "getItem" | "setItem">;

/**
 * The kind the modal preselects: the one last started from it in this browser, or
 * {@link DEFAULT_NEW_SESSION_KIND} when none was, when the stored value names no kind, or when the
 * storage cannot be read (a private window, blocked site data).
 */
export function readLastUsedKind(storage: KindStorage | null): NewSessionKind {
  // TODO(n34): implement — the contract is pinned by lastUsedKind.test.ts.
  void storage;
  throw new Error("TODO(n34): readLastUsedKind is not implemented");
}

/** Remembers `kind` as the last one started. A storage that cannot be written is ignored. */
export function rememberLastUsedKind(storage: KindStorage | null, kind: NewSessionKind): void {
  // TODO(n34): implement — the contract is pinned by lastUsedKind.test.ts.
  void storage;
  void kind;
  throw new Error("TODO(n34): rememberLastUsedKind is not implemented");
}
