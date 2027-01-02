//! A derived host, named by its id, resolved for a caller into what a start is addressed with
//! (`#remote-shell` 11/11).
//!
//! The orchestrator's `start_session` tool names a derived host by the `id` the start options
//! listed. The daemon turns that id back into the host's parent and its `SessionTarget` by listing
//! the derived hosts **for the caller** — the same sources, the same vault — so an agent can only
//! ever start on a host the caller could have chosen in the New-session form, and never composes
//! a target of its own.
//!
//! Resolution lists this daemon's derived hosts for the caller and picks the one the id names.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-16-remote-shell-orchestrator-target-start.md

use async_trait::async_trait;
use tddy_host_service_api::api::caller_hosts::{
    CallerHosts, DerivedHostResolutionError, ResolvedDerivedHost,
};
use tddy_rpc::{Code, Request, Response, Status};
use tddy_service_interface::proto::host::{
    HostService, ListDerivedHostsRequest, ListDerivedHostsResponse, ListSshConfigHostsRequest,
    ListSshConfigHostsResponse, ProbeOutcome,
};

use super::HostServiceImpl;

impl HostServiceImpl {
    /// The derived host `id` names, for the caller `session_token` signs in: its parent and its
    /// target, or why it is not one the caller can start on.
    ///
    /// Lists this daemon's derived hosts for the caller — SSH aliases from the operator's config,
    /// Coder workspaces from the caller's own vault — and picks the one whose `id` matches.
    pub async fn resolve_derived_host(
        &self,
        session_token: &str,
        id: &str,
    ) -> Result<ResolvedDerivedHost, DerivedHostResolutionError> {
        let answer = HostService::list_derived_hosts(
            self,
            Request::direct(ListDerivedHostsRequest {
                session_token: session_token.to_string(),
                daemon_instance_id: String::new(),
            }),
        )
        .await
        .map_err(|status| {
            if status.code == Code::Unauthenticated {
                DerivedHostResolutionError::Unauthenticated
            } else {
                DerivedHostResolutionError::Listing(status.message().to_string())
            }
        })?
        .into_inner();
        if answer.outcome == ProbeOutcome::Failed as i32 {
            let reason = if answer.failure_reason.is_empty() {
                "the derived hosts could not be listed".to_string()
            } else {
                answer.failure_reason
            };
            return Err(DerivedHostResolutionError::Listing(reason));
        }
        let listed: Vec<String> = answer.hosts.iter().map(|host| host.id.clone()).collect();
        let Some(host) = answer.hosts.into_iter().find(|host| host.id == id) else {
            return Err(DerivedHostResolutionError::Unknown {
                id: id.to_string(),
                listed,
            });
        };
        if !host.usable {
            return Err(DerivedHostResolutionError::Unusable {
                id: host.id,
                reason: host.unusable_reason,
            });
        }
        match host.target {
            Some(target) => Ok(ResolvedDerivedHost {
                parent_instance_id: host.parent_instance_id,
                target,
            }),
            None => Err(DerivedHostResolutionError::Unusable {
                id: host.id,
                reason: "the host lists no target a session can start on".to_string(),
            }),
        }
    }
}

#[async_trait]
impl CallerHosts for HostServiceImpl {
    async fn list_ssh_config_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListSshConfigHostsResponse, Status> {
        HostService::list_ssh_config_hosts(
            self,
            Request::direct(ListSshConfigHostsRequest {
                session_token: session_token.to_string(),
                daemon_instance_id: String::new(),
            }),
        )
        .await
        .map(Response::into_inner)
    }

    async fn list_derived_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListDerivedHostsResponse, Status> {
        HostService::list_derived_hosts(
            self,
            Request::direct(ListDerivedHostsRequest {
                session_token: session_token.to_string(),
                daemon_instance_id: String::new(),
            }),
        )
        .await
        .map(Response::into_inner)
    }

    async fn resolve_derived_host(
        &self,
        session_token: &str,
        id: &str,
    ) -> Result<ResolvedDerivedHost, DerivedHostResolutionError> {
        HostServiceImpl::resolve_derived_host(self, session_token, id).await
    }
}
