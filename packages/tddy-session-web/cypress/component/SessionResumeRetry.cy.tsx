/**
 * A failed resume retries itself on the claim's back-off, says why, and can be stopped.
 *
 * Work item n59 (point 5): the session "Resume" button used to give no sign a resume was running,
 * and a failed resume was a dead end — one rejection, and the operator had to notice and click
 * again. Now the button spins while an attempt runs, and while a resume fails the cycle re-fires
 * the attempt on the same capped exponential back-off with jitter the terminal claim uses,
 * showing the current error and when the next attempt is due, until it lands, the selection
 * changes, or the operator cancels it.
 *
 * Feature: `docs/ft/web/session-drawer.md` (Resume CTA).
 *
 * Timing is pinned with `cy.clock` (and `Math.random` stubbed, so the jitter contributes nothing
 * and the waits below are the bare back-off), so every wait is exact and nothing waits in real time.
 */

import React from "react";
import { useResumeRetryCycle, ResumeButton, ResumeRetryNotice } from "../../src";
import { sessionsMainResumeBtn } from "../support/testIds";
import { TEST_IDS, byTestId } from "../support/testIds";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const SESSION_ID = "resume-retry-session-0000-0000-0000-000000000001";
const NEXT_SESSION_ID = "resume-retry-session-0000-0000-0000-000000000002";
const RESUME_FAILURE = "Resume failed: the daemon refused the resume";

type ResumeStep = "fail" | "hang" | "succeed";

/** A resume that answers as the script's successive steps say; the last step repeats. */
function aScriptedResume(script: ResumeStep[]) {
  let index = 0;
  let attempts = 0;
  const resume = (sessionId: string): Promise<void> => {
    attempts += 1;
    const step = script[Math.min(index, script.length - 1)];
    index += 1;
    if (step === "hang") return new Promise<void>(() => undefined);
    if (step === "fail") return Promise.reject(new Error(RESUME_FAILURE));
    return Promise.resolve();
  };
  return { resume, attempts: () => attempts };
}

// ---------------------------------------------------------------------------
// Harness + fluent driver
// ---------------------------------------------------------------------------

/** The real cycle behind the real resume button and notice — the shape the drawer's screen
 *  renders them in. */
function ResumeHarness({
  resume,
  sessionId,
  nextSessionId,
}: {
  resume: (sessionId: string) => Promise<void>;
  sessionId: string;
  nextSessionId?: string;
}) {
  const [current, setCurrent] = React.useState(sessionId);
  const cycle = useResumeRetryCycle(resume, current);
  return (
    <>
      <ResumeButton
        testId={sessionsMainResumeBtn(current)}
        resuming={cycle.running}
        onResume={() => cycle.start(current)}
      />
      {nextSessionId !== undefined && (
        <button
          data-testid={TEST_IDS.resumeRetrySwitchSession}
          onClick={() => setCurrent(nextSessionId)}
        >
          Switch session
        </button>
      )}
      {cycle.error !== null && (
        <ResumeRetryNotice
          error={cycle.error}
          nextAttemptInSeconds={cycle.nextAttemptInSeconds}
          onCancel={cycle.cancel}
        />
      )}
    </>
  );
}

function aResumingScreen(resume: (sessionId: string) => Promise<void>, nextSessionId?: string) {
  const resumeBtn = () => byTestId(sessionsMainResumeBtn(SESSION_ID));

  return {
    mount() {
      cy.mount(<ResumeHarness resume={resume} sessionId={SESSION_ID} nextSessionId={nextSessionId} />);
      return this;
    },
    clickResume() {
      resumeBtn().click();
      return this;
    },
    /** The button is spinning — a resume attempt is running, and clicking again does nothing. */
    expectTheButtonToSpin() {
      resumeBtn().should("be.disabled").and("have.attr", "data-resuming", "true");
      return this;
    },
    /** The button is idle — no attempt is running. */
    expectTheButtonToBeIdle() {
      resumeBtn().should("not.be.disabled").and("not.have.attr", "data-resuming");
      return this;
    },
    /** The notice shows the current error and, when a retry is scheduled, when it is due. */
    expectTheNoticeToSay(error: string, dueIn: string | null) {
      byTestId(TEST_IDS.resumeRetryNotice).should("be.visible");
      byTestId(TEST_IDS.resumeRetryError).should("have.text", error);
      if (dueIn === null) {
        byTestId(TEST_IDS.resumeRetryCountdown).should("not.exist");
      } else {
        byTestId(TEST_IDS.resumeRetryCountdown).should("have.text", dueIn);
      }
      return this;
    },
    expectNoNotice() {
      byTestId(TEST_IDS.resumeRetryNotice).should("not.exist");
      return this;
    },
    cancel() {
      byTestId(TEST_IDS.resumeRetryCancelBtn).click();
      return this;
    },
    switchSession() {
      byTestId(TEST_IDS.resumeRetrySwitchSession).click();
      return this;
    },
  };
}

function expectAttempts(fake: { attempts(): number }, count: number) {
  cy.wrap(null).should(() => expect(fake.attempts(), "resume attempts").to.equal(count));
}

function expectStillAttempts(fake: { attempts(): number }, count: number) {
  cy.wait(0);
  expectAttempts(fake, count);
}

beforeEach(() => {
  cy.viewport(1280, 900);
  cy.stub(Math, "random").returns(0.5);
});

// ---------------------------------------------------------------------------
// While a resume runs, the button says so
// ---------------------------------------------------------------------------

it("shows a spinner and disables the Resume button while a resume runs", () => {
  // Given — a resume that never lands (the operator is answering its passphrase question, say)
  cy.clock();
  const fake = aScriptedResume(["hang"]);
  const screen = aResumingScreen(fake.resume);

  // When — Resume is clicked
  screen.mount().clickResume();

  // Then — the button spins and cannot be clicked again while the attempt runs
  screen.expectTheButtonToSpin();
});

// ---------------------------------------------------------------------------
// While a resume fails, the cycle retries it and says where it stands
// ---------------------------------------------------------------------------

it("retries a failed resume after 1 then 2 seconds, saying the error and when the next attempt is due", () => {
  // Given — a resume that keeps failing
  cy.clock();
  const fake = aScriptedResume(["fail", "fail", "fail"]);
  const screen = aResumingScreen(fake.resume);

  // When — Resume is clicked, and the first attempt fails
  screen.mount().clickResume();

  // Then — the button is idle again, and the notice says why the resume failed and that the
  // retry is due in 1 s
  screen.expectTheButtonToBeIdle();
  screen.expectTheNoticeToSay(RESUME_FAILURE, "retrying in 1s");
  expectAttempts(fake, 1);

  // And the next attempt lands 1 s after the first, then 2 s after that
  cy.tick(999);
  expectStillAttempts(fake, 1);
  cy.tick(1);
  expectAttempts(fake, 2);
  screen.expectTheNoticeToSay(RESUME_FAILURE, "retrying in 2s");
  cy.tick(1_999);
  expectStillAttempts(fake, 2);
  cy.tick(1);
  expectAttempts(fake, 3);
});

it("clears the notice once a resume lands", () => {
  // Given — a resume that failed once and lands on the retry
  cy.clock();
  const fake = aScriptedResume(["fail", "succeed"]);
  const screen = aResumingScreen(fake.resume);
  screen.mount().clickResume();
  screen.expectTheNoticeToSay(RESUME_FAILURE, "retrying in 1s");

  // When — the retry fires and succeeds
  cy.tick(1_000);

  // Then — the notice is gone, the button is idle, and nothing more is attempted
  screen.expectNoNotice();
  screen.expectTheButtonToBeIdle();
  cy.tick(60_000);
  expectStillAttempts(fake, 2);
});

it("stops retrying when the operator cancels the cycle", () => {
  // Given — a resume that keeps failing, its cycle waiting for the next attempt
  cy.clock();
  const fake = aScriptedResume(["fail", "fail", "fail"]);
  const screen = aResumingScreen(fake.resume);
  screen.mount().clickResume();
  screen.expectTheNoticeToSay(RESUME_FAILURE, "retrying in 1s");

  // When — the operator cancels the cycle
  screen.cancel();

  // Then — the notice goes and no further attempt fires
  screen.expectNoNotice();
  cy.tick(60_000);
  expectStillAttempts(fake, 1);
});

it("stops its retry cycle when another session is selected", () => {
  // Given — a resume that keeps failing, its cycle waiting for the next attempt
  cy.clock();
  const fake = aScriptedResume(["fail", "fail", "fail"]);
  const screen = aResumingScreen(fake.resume, NEXT_SESSION_ID);
  screen.mount().clickResume();
  screen.expectTheNoticeToSay(RESUME_FAILURE, "retrying in 1s");

  // When — the selection moves to another session
  screen.switchSession();

  // Then — the cycle does not follow: the notice goes and no further attempt fires
  screen.expectNoNotice();
  cy.tick(60_000);
  expectStillAttempts(fake, 1);
});
