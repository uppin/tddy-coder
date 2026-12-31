//! `exec_tools.ExecToolService` — family L, served from this crate.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::exec_tools::{
    ApprovalRequest, ApprovalResponse, ConversationWorktreeRequest, ConversationWorktreeResponse,
    ExecToolService, ExecuteToolChunk, ExecuteToolRequest, ExecuteToolResponse,
    ListExecToolsRequest, ListExecToolsResponse, ListSessionToolCallsRequest,
    ListSessionToolCallsResponse,
};
use tddy_worktree_service_api::api::stream::MpscResultStream;

/// What the exec-tool RPCs need from the host process.
#[async_trait]
pub trait ExecToolHandler: Send + Sync {
    async fn execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<ExecuteToolResponse>, Status>;

    async fn stream_execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<MpscResultStream<ExecuteToolChunk>>, Status>;

    async fn list_exec_tools(
        &self,
        request: Request<ListExecToolsRequest>,
    ) -> Result<Response<ListExecToolsResponse>, Status>;

    async fn list_session_tool_calls(
        &self,
        request: Request<ListSessionToolCallsRequest>,
    ) -> Result<Response<ListSessionToolCallsResponse>, Status>;

    /// Hand a subagent conversation's work to the session worktree, or remove the conversation's
    /// worktree — the operations on a conversation worktree that are not tool calls.
    async fn conversation_worktree(
        &self,
        request: Request<ConversationWorktreeRequest>,
    ) -> Result<Response<ConversationWorktreeResponse>, Status>;

    /// Answer a headless coding agent's permission request, held open until the conversation
    /// answers it or it is denied.
    async fn request_approval(
        &self,
        request: Request<ApprovalRequest>,
    ) -> Result<Response<ApprovalResponse>, Status>;
}

/// Thin `ExecToolService` adapter over an [`ExecToolHandler`].
pub struct ExecToolServiceImpl<H> {
    host: Arc<H>,
}

impl<H> ExecToolServiceImpl<H> {
    #[must_use]
    pub fn new(host: Arc<H>) -> Self {
        Self { host }
    }
}

#[async_trait]
impl<H: ExecToolHandler + 'static> ExecToolService for ExecToolServiceImpl<H> {
    type StreamExecuteToolStream = MpscResultStream<ExecuteToolChunk>;

    async fn execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<ExecuteToolResponse>, Status> {
        self.host.execute_tool(request).await
    }

    async fn stream_execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<Self::StreamExecuteToolStream>, Status> {
        self.host.stream_execute_tool(request).await
    }

    async fn list_exec_tools(
        &self,
        request: Request<ListExecToolsRequest>,
    ) -> Result<Response<ListExecToolsResponse>, Status> {
        self.host.list_exec_tools(request).await
    }

    async fn list_session_tool_calls(
        &self,
        request: Request<ListSessionToolCallsRequest>,
    ) -> Result<Response<ListSessionToolCallsResponse>, Status> {
        self.host.list_session_tool_calls(request).await
    }

    async fn conversation_worktree(
        &self,
        request: Request<ConversationWorktreeRequest>,
    ) -> Result<Response<ConversationWorktreeResponse>, Status> {
        self.host.conversation_worktree(request).await
    }

    async fn request_approval(
        &self,
        request: Request<ApprovalRequest>,
    ) -> Result<Response<ApprovalResponse>, Status> {
        self.host.request_approval(request).await
    }
}
