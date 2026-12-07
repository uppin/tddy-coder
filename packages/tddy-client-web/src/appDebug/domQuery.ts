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
  const limit = Math.min(query.limit && query.limit > 0 ? query.limit : DEFAULT_DOM_LIMIT, MAX_DOM_LIMIT);
  let matches: NodeListOf<Element>;
  try {
    const root = query.root ? document.querySelector(query.root) : document;
    // A root that matches nothing has no elements inside it to report.
    if (!root) return { total: 0, elements: [] };
    matches = root.querySelectorAll(query.selector);
  } catch (error) {
    // Engines disagree on the exception a bad selector throws (a DOMException named SyntaxError on
    // some); the documented contract is a `SyntaxError`, so it is re-thrown as one everywhere.
    throw new SyntaxError(error instanceof Error ? error.message : String(error));
  }

  const elements: DomElementReport[] = [];
  for (const element of Array.from(matches).slice(0, limit)) {
    elements.push(theElementReport(element, query.styles ?? []));
  }
  return { total: matches.length, elements };
}

/** One element's report: its shape, its text and attributes (redacted where they must not be
 *  inspectable), its box, its visibility and the computed-style properties the query named. */
function theElementReport(element: Element, requestedStyles: readonly string[]): DomElementReport {
  const redacted = element.closest("[data-debug-redact]") !== null;
  const box = element.getBoundingClientRect();
  return {
    tag: element.tagName.toLowerCase(),
    id: element.id,
    classes: [...element.classList],
    attributes: redacted ? {} : theAttributes(element),
    text: redacted ? "" : theText(element),
    box: { x: box.x, y: box.y, width: box.width, height: box.height },
    visible: theVisibility(element),
    styles: theStyles(element, requestedStyles),
  };
}

/** Every attribute, its value cut to the excerpt length — except a password input's `value`,
 *  which is never inspectable. */
function theAttributes(element: Element): Record<string, string> {
  const attributes: Record<string, string> = {};
  const password = element.tagName.toLowerCase() === "input" && element.getAttribute("type")?.toLowerCase() === "password";
  for (const attribute of element.attributes) {
    attributes[attribute.name] =
      password && attribute.name === "value" ? REDACTED : excerpt(attribute.value);
  }
  return attributes;
}

/** The element's own text, trimmed and cut to the excerpt length. */
function theText(element: Element): string {
  return excerpt((element.textContent ?? "").trim());
}

/** Cut `value` to the excerpt length. */
function excerpt(value: string): string {
  return value.slice(0, DOM_TEXT_EXCERPT);
}

/** Whether the element is shown: rendered (`display`) and not explicitly hidden (`visibility`). */
function theVisibility(element: Element): boolean {
  const style = theComputedStyle(element);
  if (!style) return true;
  return (
    style.display !== "none" &&
    style.visibility !== "hidden" &&
    style.visibility !== "collapse"
  );
}

/** The first `MAX_DOM_STYLES` requested properties, as the element computes them. */
function theStyles(element: Element, requestedStyles: readonly string[]): Record<string, string> {
  const computed = theComputedStyle(element);
  const styles: Record<string, string> = {};
  for (const name of requestedStyles.slice(0, MAX_DOM_STYLES)) {
    styles[name] = computed ? computed.getPropertyValue(name) : "";
  }
  return styles;
}

/** The element's computed style, or `undefined` where there is no window to compute it with. */
function theComputedStyle(element: Element): CSSStyleDeclaration | undefined {
  return typeof window === "undefined" ? undefined : window.getComputedStyle(element);
}
