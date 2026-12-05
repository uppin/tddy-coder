import React from "react";
import { ChannelKindProto, type TaskInfo } from "tddy-client-web/gen/tasks_pb";
import { TaskChannelOutput } from "./TaskChannelOutput";
import { TaskLogView } from "./TaskLogView";
import { useAppLocation } from "tddy-client-web";
import { PARAM_CHANNEL } from "tddy-client-web";

interface TaskOutputPaneProps {
  task: TaskInfo | null;
  sessionToken: string;
}

export function TaskOutputPane({ task, sessionToken }: TaskOutputPaneProps) {
  // The open channel tab is `?channel=`, so a link points at the exact output the operator meant.
  const { location, setParams } = useAppLocation();
  const activeChannelId = location.params[PARAM_CHANNEL] ?? "0";

  if (!task) {
    return (
      <div
        data-testid="tasks-output-pane-empty"
        className="flex-1 flex items-center justify-center text-muted-foreground text-sm"
      >
        Select a task to view output
      </div>
    );
  }

  const channels = task.channels ?? [];
  const effectiveChannelId = channels.find((c) => c.channelId === activeChannelId)
    ? activeChannelId
    : (channels[0]?.channelId ?? "0");

  return (
    <div
      data-testid="tasks-output-pane"
      className="flex-1 flex flex-col min-w-0 overflow-hidden"
    >
      {channels.length > 0 && (
        <div className="flex border-b border-border px-2 pt-2 gap-1">
          {channels.map((ch) => (
            <button
              key={ch.channelId}
              data-testid={`tasks-channel-tab-${task.taskId}-${ch.channelId}`}
              className={`px-3 py-1 text-xs rounded-t border ${
                ch.channelId === effectiveChannelId
                  ? "bg-background border-border border-b-transparent"
                  : "bg-muted border-transparent text-muted-foreground"
              }`}
              onClick={() => setParams({ [PARAM_CHANNEL]: ch.channelId })}
            >
              {ch.name}
            </button>
          ))}
        </div>
      )}
      {channels.find((ch) => ch.channelId === effectiveChannelId)?.kind ===
      ChannelKindProto.CHANNEL_KIND_LOG ? (
        <TaskLogView taskId={task.taskId} />
      ) : (
        <TaskChannelOutput
          taskId={task.taskId}
          channelId={effectiveChannelId}
          sessionToken={sessionToken}
        />
      )}
    </div>
  );
}
