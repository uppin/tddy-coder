/**
 * The question the queue's owner put to the operator about an item (`#queue-truth` 9/12): the
 * question, the reason for the recommendation, and each option as a button, the recommended one
 * marked. Choosing one sends the answer; the row leaves the waiting state on the next snapshot, and
 * the reason a refused answer gave is shown inline.
 *
 * Test ids: `work-item-operator-question-${itemId}` (the panel), `work-item-operator-option-${itemId}-${optionId}`
 * (each option, with `data-recommended` on the recommended one), `work-item-operator-recommended-${itemId}`
 * (the mark), `work-item-operator-answer-error-${itemId}`.
 */

import React from "react";
import { Button } from "tddy-ui-web";
import { useWorkItemLinks } from "./workItemLinks";
import type { WorkItem } from "./workQueue";

export interface WorkItemOperatorQuestionProps {
  node: WorkItem;
}

export function WorkItemOperatorQuestion({ node }: WorkItemOperatorQuestionProps): React.ReactElement | null {
  const links = useWorkItemLinks();
  const question = node.operatorQuestion;
  if (!question) return null;
  const answer = links?.onAnswerQuestion;
  const error = links?.errorByItemId[node.itemId];
  return (
    <div
      data-testid={`work-item-operator-question-${node.itemId}`}
      className="flex flex-col gap-2 rounded-md border border-amber-300 bg-amber-50 p-2 text-sm dark:border-amber-700 dark:bg-amber-950"
    >
      <p className="font-medium">{question.question}</p>
      {question.rationale && <p className="text-xs text-muted-foreground">{question.rationale}</p>}
      <div className="flex flex-wrap gap-2">
        {question.options.map((option) => {
          const recommended = option.id === question.recommendation;
          return (
            <Button
              key={option.id}
              data-testid={`work-item-operator-option-${node.itemId}-${option.id}`}
              data-recommended={recommended || undefined}
              size="sm"
              variant={recommended ? "default" : "outline"}
              disabled={!answer}
              title={option.detail || undefined}
              onClick={() => answer?.(node.itemId, option.id)}
            >
              {option.label}
              {recommended && (
                <span data-testid={`work-item-operator-recommended-${node.itemId}`} className="ml-1 text-xs">
                  (recommended)
                </span>
              )}
            </Button>
          );
        })}
      </div>
      {error && (
        <p data-testid={`work-item-operator-answer-error-${node.itemId}`} role="alert" className="text-xs text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
