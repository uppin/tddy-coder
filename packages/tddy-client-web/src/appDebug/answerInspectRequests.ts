/**
 * How the page answers the inspect requests on its attach stream (`#app-debug` n4): `ReadState`,
 * answered from the app state readers stores registered, and `QueryDom`, answered by a read-only
 * query in this window's document.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md.
 */

import { create } from "@bufbuild/protobuf";
import type { AnswerRequestRequest, WindowRequest } from "../gen/app_debug_pb";
import { DomBoxSchema, DomElementSchema, DomMatchesSchema, StateReadersSchema, StateValueSchema } from "../gen/app_debug_pb";
import { listDebugStateReaders, readDebugState } from "tddy-react-commons/debug";
import { queryDom } from "./domQuery";

/** The `answer` of an `AnswerRequestRequest` for an inspect request, or `undefined` for a request
 *  this module does not answer (another node's). */
export function answerInspectRequest(
  request: WindowRequest,
  document: Document,
): AnswerRequestRequest["answer"] | undefined {
  switch (request.body.case) {
    case "readState": {
      const read = request.body.value;
      if (read.name === "") {
        // An empty name lists the readers; the names are the whole answer.
        return {
          case: "stateReaders",
          value: create(StateReadersSchema, { names: [...listDebugStateReaders()] }),
        };
      }
      const state = readDebugState(read.name);
      if (!state) {
        return { case: "error", value: `no state reader named ${read.name} is registered` };
      }
      return {
        case: "stateValue",
        value: create(StateValueSchema, { name: state.name, json: state.json, truncated: state.truncated }),
      };
    }
    case "queryDom": {
      const query = request.body.value;
      const result = queryDom(document, {
        selector: query.selector,
        root: query.root || undefined,
        limit: query.limit,
        styles: query.styles,
      });
      return {
        case: "domMatches",
        value: create(DomMatchesSchema, {
          total: result.total,
          elements: result.elements.map((element) =>
            create(DomElementSchema, {
              tag: element.tag,
              id: element.id,
              classes: [...element.classes],
              attributes: { ...element.attributes },
              text: element.text,
              box: create(DomBoxSchema, {
                x: element.box.x,
                y: element.box.y,
                width: element.box.width,
                height: element.box.height,
              }),
              visible: element.visible,
              styles: { ...element.styles },
            }),
          ),
        }),
      };
    }
    default:
      // Another node's request, or none at all: not this module's to answer.
      return undefined;
  }
}
