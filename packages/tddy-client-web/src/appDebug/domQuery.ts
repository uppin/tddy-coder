/**
 * Read-only CSS/DOM queries for the app debug tools (`#app-debug` n4, decision D7, threat T9).
 * Nothing in the page is changed. Password inputs' values and `data-debug-redact` subtrees are
 * redacted.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

/** Elements a query with limit 0 returns. */
export const DEFAULT_DOM_LIMIT = 20;
/** The most elements one query returns. */
export const MAX_DOM_LIMIT = 50;
/** The most computed-style properties one query reports. */
export const MAX_DOM_STYLES = 20;
/** The longest text excerpt per element. */
export const DOM_TEXT_EXCERPT = 200;
/** What replaces a redacted value. */
export const REDACTED = "<redacted>";

export interface DomQuery {
  readonly selector: string;
  /** Query inside the first element this selector matches; empty or absent means the document. */
  readonly root?: string;
  readonly limit?: number;
  readonly styles?: readonly string[];
}

export interface DomElementReport {
  readonly tag: string;
  readonly id: string;
  readonly classes: readonly string[];
  readonly attributes: Readonly<Record<string, string>>;
  readonly text: string;
  readonly box: { readonly x: number; readonly y: number; readonly width: number; readonly height: number };
  readonly visible: boolean;
  readonly styles: Readonly<Record<string, string>>;
}

export interface DomQueryResult {
  readonly total: number;
  readonly elements: readonly DomElementReport[];
}

/** Run `query` against `document`. An invalid selector throws a `SyntaxError`. */
export function queryDom(document: Document, query: DomQuery): DomQueryResult {
  void document;
  void query;
  // TODO(inspect): implement
  throw new Error("TODO(inspect): implement queryDom");
}
