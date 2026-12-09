// Throwaway probe: does an aborted client call run a held server generator's finally?
// FIXME(debug): temporary, delete before commit
import { createRouterTransport, createClient } from "@connectrpc/connect";
import {
  ResumeSessionEventSchema,
  ResumeSessionResponseSchema,
  ResumeMode,
  SessionService,
  StartPhaseSchema,
  StartPhase_Step,
  StartPhase_Boundary,
} from "tddy-client-web/gen/session_pb";
import { create } from "@bufbuild/protobuf";

let letGo = false;

const transport = createRouterTransport((router) => {
  router.service(SessionService, {
    streamResumeSession: async function* (_req, ctx) {
      try {
        yield create(ResumeSessionEventSchema, {
          event: {
            case: "phase",
            value: create(StartPhaseSchema, { step: StartPhase_Step.REATTACH, boundary: StartPhase_Boundary.BEGIN }),
          },
        });
        await new Promise<void>((resolve) => {
          ctx.signal.addEventListener("abort", () => resolve(), { once: true });
          console.log("handler waiting on ctx.signal");
        });
        console.log("handler observed ctx.signal abort");
      } finally {
        letGo = true;
        console.log("generator finally ran");
      }
    },
  });
});

const client = createClient(SessionService, transport);
const controller = new AbortController();
(async () => {
  try {
    for await (const event of client.streamResumeSession(
      { sessionToken: "t", sessionId: "s", mode: ResumeMode.RESUME },
      { signal: controller.signal },
    )) {
      console.log("event", event.event.case);
    }
    console.log("stream ended cleanly");
  } catch (e) {
    console.log("stream threw:", String(e));
  }
})();

setTimeout(() => {
  console.log("aborting");
  controller.abort();
}, 100);
setTimeout(() => {
  console.log("letGo =", letGo);
  process.exit(letGo ? 0 : 1);
}, 600);
