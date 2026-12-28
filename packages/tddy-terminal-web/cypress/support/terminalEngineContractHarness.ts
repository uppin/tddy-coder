/**
 * The harness the `TerminalEngine` contract suites run on: an engine opened into a fixed-size
 * container attached to the test document, with every listener recorded for later assertions.
 */

import type {
  EngineDisposable,
  TerminalEngine,
  TerminalEngineFactory,
  TerminalEngineOptions,
  TerminalEngineSize,
} from "../../src/engine/TerminalEngine";

const SCREEN_ROWS = 10;
const SCREEN_COLS = 80;

export const DEFAULT_OPTIONS: TerminalEngineOptions = {
  cols: SCREEN_COLS,
  rows: SCREEN_ROWS,
  fontSize: 14,
  scrollback: 1000,
};

/** `count` numbered lines (`line 0` … `line <count-1>`), each ending in CRLF. */
export function numberedLines(count: number): string {
  return Array.from({ length: count }, (_, i) => `line ${i}\r\n`).join("");
}

/** Records every value a listener receives, for later assertions. */
export class Recorder<T> {
  readonly values: T[] = [];
  readonly listener = (value: T): void => {
    this.values.push(value);
  };
}

/** An engine opened into a fixed-size container attached to the test document. */
export class OpenEngine {
  private readonly subscriptions: EngineDisposable[] = [];
  readonly data = new Recorder<string>();
  readonly resizes = new Recorder<TerminalEngineSize>();
  readonly bells = new Recorder<void>();
  readonly titles = new Recorder<string>();
  readonly scrolls = new Recorder<number>();
  readonly bufferChanges = new Recorder<boolean>();

  constructor(
    readonly engine: TerminalEngine,
    readonly container: HTMLElement,
  ) {
    this.subscriptions.push(
      engine.onData(this.data.listener),
      engine.onResize(this.resizes.listener),
      engine.onBell(() => this.bells.listener(undefined)),
      engine.onTitleChange(this.titles.listener),
      engine.onScroll(this.scrolls.listener),
      engine.onBufferChange(this.bufferChanges.listener),
    );
  }

  /** Writes and yields once the engine has taken the output in (its buffer shows `untilText`). */
  write(data: string, untilText?: string): Cypress.Chainable<OpenEngine> {
    cy.then(() => this.engine.write(data));
    if (untilText !== undefined) {
      cy.wrap<OpenEngine>(this, { log: false }).should((open) => {
        expect(open.lineTexts().join("\n")).to.contain(untilText);
      });
    }
    return cy.wrap<OpenEngine>(this, { log: false });
  }

  /** Writes `count` numbered lines and waits for the last one to land. */
  writeNumberedLines(count: number): Cypress.Chainable<OpenEngine> {
    return this.write(numberedLines(count), `line ${count - 1}`);
  }

  lineTexts(): string[] {
    return this.engine.readLines().map((line) => line.text);
  }

  dispose(): void {
    for (const subscription of this.subscriptions) subscription.dispose();
    this.engine.dispose();
    this.container.remove();
  }
}

export function anOpenEngine(
  makeEngine: TerminalEngineFactory,
  overrides: Partial<TerminalEngineOptions> = {},
): Cypress.Chainable<OpenEngine> {
  return cy.document().then((doc) => {
    const container = doc.createElement("div");
    container.style.width = "800px";
    container.style.height = "240px";
    doc.body.appendChild(container);
    const engine = makeEngine({ ...DEFAULT_OPTIONS, ...overrides });
    return cy.wrap(engine.open(container), { log: false }).then(() => new OpenEngine(engine, container));
  });
}

/** Asserts on the engine until the expectation holds (engines may apply writes asynchronously). */
export function eventually(open: OpenEngine, expectation: (open: OpenEngine) => void): void {
  cy.wrap(open, { log: false }).should(expectation);
}
