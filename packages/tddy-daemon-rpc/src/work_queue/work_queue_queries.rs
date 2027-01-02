use crate::work_queue::project_stacks::next_free_node_id;
use crate::work_queue::project_stacks::referencing_sessions_by_stack;
use crate::work_queue::project_stacks::require_a_stack;
use crate::work_queue::project_stacks::store_status;
use crate::work_queue::project_stacks::summary_of;
use crate::work_queue::project_stacks::work_queue_target;
use crate::work_queue::project_stacks::WorkQueueTarget;
use crate::work_queue::WorkQueueRpcHandler;
use std::path::Path;
use tddy_changeset_format::changeset::WorkItem;
use tddy_changeset_format::session_lifecycle::{
    unified_session_dir_path, validate_session_id_segment,
};
use tddy_host_service_api::api::peer_forwarding::PeerForwarding;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::work_queue::{
    AddWorkItemRequest, AddWorkItemResponse, GetWorkQueueRequest, GetWorkQueueResponse,
    ListProjectWorkQueuesRequest, ListProjectWorkQueuesResponse, ReorderWorkItemRequest,
    ReorderWorkItemResponse, UnreachableWorkQueueHost, WorkQueueAddress, WorkQueueSummary,
};

impl WorkQueueRpcHandler {
    /// Append a planned PR to the stack at `address`, in this host's store.
    pub(super) fn add_work_item_to_store(
        &self,
        sessions_base: &Path,
        address: &WorkQueueAddress,
        req: &AddWorkItemRequest,
    ) -> Result<AddWorkItemResponse, Status> {
        let store = self.stack_store(sessions_base);
        let existing = store
            .read(&address.project_id, &address.queue_id)
            .map_err(store_status)?;
        for parent in &req.parents {
            if existing.stack.node(parent).is_none() {
                return Err(Status::invalid_argument(format!(
                    "dangling parent ref: {parent}"
                )));
            }
        }
        let node_id = next_free_node_id(&existing.stack);
        let branch_suggestion =
            (!req.branch_suggestion.trim().is_empty()).then(|| req.branch_suggestion.clone());
        let mut added: Option<WorkItem> = None;
        let updated = store
            .update(&address.project_id, &address.queue_id, |stack| {
                tddy_work_queue_rules::numbering::assign_missing_display_order(stack);
                let display_order = stack
                    .nodes
                    .iter()
                    .filter_map(|node| node.display_order)
                    .max()
                    .map_or(0, |highest| highest.saturating_add(1));
                let node = WorkItem {
                    node_id: node_id.clone(),
                    title: req.title.clone(),
                    description: req.description.clone(),
                    branch_suggestion,
                    parents: req.parents.clone(),
                    display_order: Some(display_order),
                    ..WorkItem::default()
                };
                stack.nodes.push(node.clone());
                added = Some(node);
            })
            .map_err(store_status)?;
        let added = added.ok_or_else(|| Status::internal("the added node was not recorded"))?;
        let work_queue_json =
            serde_json::to_string(&updated.stack).map_err(|e| Status::internal(e.to_string()))?;
        Ok(AddWorkItemResponse {
            work_queue_json,
            item_id: added.node_id,
        })
    }

    /// Move a node in the stack at `address`, in this host's store.
    pub(super) async fn reorder_work_item_in_store(
        &self,
        sessions_base: &Path,
        address: &WorkQueueAddress,
        node_id: &str,
        direction: &str,
        (actor_login, os_user): (&str, &str),
    ) -> Result<String, Status> {
        let up = match direction {
            "up" => true,
            "down" => false,
            other => {
                return Err(Status::invalid_argument(format!(
                    "unknown direction '{other}' — expected 'up' or 'down'"
                )))
            }
        };
        let store = self.stack_store(sessions_base);
        let before = store.read(&address.project_id, &address.queue_id).ok();
        let updated = store
            .update(&address.project_id, &address.queue_id, |stack| {
                tddy_work_queue_rules::numbering::assign_missing_display_order(stack);
                let order = stack.display_order();
                let Some(position) = order.iter().position(|id| id == node_id) else {
                    return;
                };
                let neighbour = if up {
                    position.checked_sub(1)
                } else {
                    position.checked_add(1)
                }
                .and_then(|index| order.get(index).cloned());
                let Some(neighbour) = neighbour else { return };
                let moved = stack.node(node_id).and_then(|n| n.display_order);
                let displaced = stack.node(&neighbour).and_then(|n| n.display_order);
                if let (Some(moved), Some(displaced)) = (moved, displaced) {
                    for node in &mut stack.nodes {
                        if node.node_id == node_id {
                            node.display_order = Some(displaced);
                        } else if node.node_id == neighbour {
                            node.display_order = Some(moved);
                        }
                    }
                }
            })
            .map_err(store_status)?;
        // An unknown node is refused rather than silently left unmoved.
        if updated.stack.node(node_id).is_none() {
            return Err(Status::not_found(format!("node '{node_id}' not found")));
        }
        if let Some(before) = before {
            super::move_activity::publish_reorder(
                self.notification_bus.as_ref(),
                &super::move_activity::MovedQueue {
                    queue_session_id: updated.owner_session_id(),
                    project_id: &address.project_id,
                    os_user,
                },
                node_id,
                &before.stack,
                &updated.stack,
                super::activity::Actor::User {
                    login: actor_login.to_string(),
                },
            )
            .await;
        }
        serde_json::to_string(&updated.stack).map_err(|e| Status::internal(e.to_string()))
    }

    /// `ListProjectWorkQueues`: this daemon's own stacks of the project, plus — unless the request is a
    /// peer's `this_host_only` copy — every eligible peer's, asked concurrently, with each peer that
    /// did not answer named in `unreachable_hosts`.
    pub(super) async fn list_project_work_queues_rpc(
        &self,
        request: Request<ListProjectWorkQueuesRequest>,
    ) -> Result<Response<ListProjectWorkQueuesResponse>, Status> {
        let req = request.into_inner();
        if req.project_id.trim().is_empty() {
            return Err(Status::invalid_argument("project_id is required"));
        }
        let os_user = self.authenticated_os_user(&req.session_token)?;
        let sessions_base = self.sessions_base(&os_user)?;
        let store = self.stack_store(&sessions_base);
        let records = store.list(req.project_id.trim()).map_err(store_status)?;
        let referencing = referencing_sessions_by_stack(&self.fs, &sessions_base);
        let local_id = self.local_instance_id();
        let mut stacks: Vec<WorkQueueSummary> = records
            .iter()
            .map(|record| {
                summary_of(
                    record,
                    &local_id,
                    referencing
                        .get(&record.queue_id)
                        .cloned()
                        .unwrap_or_default(),
                )
            })
            .collect();
        let mut unreachable_hosts: Vec<UnreachableWorkQueueHost> = Vec::new();
        if !req.this_host_only {
            let forward = ListProjectWorkQueuesRequest {
                session_token: req.session_token.clone(),
                project_id: req.project_id.clone(),
                this_host_only: true,
            };
            let peers: Vec<String> = self
                .peer_routing
                .eligible_instance_ids()
                .into_iter()
                .filter(|peer| peer != &local_id)
                .collect();
            let mut joins = tokio::task::JoinSet::new();
            for peer in peers {
                let routing = self.peer_routing.clone();
                let forward = forward.clone();
                joins.spawn(async move {
                    let answered = routing
                        .rpc_served_by_peer::<_, ListProjectWorkQueuesResponse>(
                            tddy_work_queue_api::api::rpc::WORK_QUEUE_SERVICE,
                            "ListProjectWorkQueues",
                            &peer,
                            &forward,
                        )
                        .await;
                    (peer, answered)
                });
            }
            while let Some(joined) = joins.join_next().await {
                match joined {
                    Ok((_, Ok(Some(answer)))) => stacks.extend(answer.stacks),
                    Ok((peer, Err(status))) => unreachable_hosts.push(UnreachableWorkQueueHost {
                        daemon_instance_id: peer,
                        reason: status.message().to_string(),
                    }),
                    Ok((_, Ok(None))) => {}
                    Err(_) => {}
                }
            }
        }
        Ok(Response::new(ListProjectWorkQueuesResponse {
            stacks,
            unreachable_hosts,
        }))
    }

    /// `GetWorkQueue`: the stack at `stack`, forwarded to the daemon the address names when that
    /// is a peer.
    pub(super) async fn get_work_queue_rpc(
        &self,
        request: Request<GetWorkQueueRequest>,
    ) -> Result<Response<GetWorkQueueResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.authenticated_os_user(&req.session_token)?;
        let address = req
            .stack
            .clone()
            .ok_or_else(|| Status::invalid_argument("a stack address is required"))?;
        let WorkQueueTarget::Address(address) = work_queue_target(Some(&address), "")? else {
            unreachable!("a validated address resolves to an address")
        };
        if let Some(answered) = self
            .forward_addressed::<_, GetWorkQueueResponse>(
                "GetWorkQueue",
                &address.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }
        let sessions_base = self.sessions_base(&os_user)?;
        let store = self.stack_store(&sessions_base);
        let record = store
            .read(&address.project_id, &address.queue_id)
            .map_err(store_status)?;
        let referencing = referencing_sessions_by_stack(&self.fs, &sessions_base);
        let summary = summary_of(
            &record,
            &self.local_instance_id(),
            referencing
                .get(&record.queue_id)
                .cloned()
                .unwrap_or_default(),
        );
        let work_queue_json =
            serde_json::to_string(&record.stack).map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(GetWorkQueueResponse {
            summary: Some(summary),
            work_queue_json,
        }))
    }
    /// `ReorderWorkItem`: move one work item up or down the operator's reading order (the body of the
    /// handler's method, kept here so `ports.rs` does not grow).
    pub(super) async fn reorder_work_item_rpc(
        &self,
        request: Request<ReorderWorkItemRequest>,
    ) -> Result<Response<ReorderWorkItemResponse>, Status> {
        let req = request.into_inner();
        let (github_user, os_user) = self.authenticated_user(&req.session_token)?;
        let target = work_queue_target(req.stack.as_ref(), &req.session_id)?;
        if let Some(answered) = self
            .forward_if_addressed::<_, ReorderWorkItemResponse>("ReorderWorkItem", &target, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }
        if req.item_id.trim().is_empty() {
            return Err(Status::invalid_argument("node_id is required"));
        }
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(&os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        if let WorkQueueTarget::Address(address) = &target {
            let work_queue_json = self
                .reorder_work_item_in_store(
                    &sessions_base,
                    address,
                    req.item_id.trim(),
                    req.direction.trim(),
                    (&github_user, &os_user),
                )
                .await?;
            return Ok(Response::new(ReorderWorkItemResponse { work_queue_json }));
        }
        let WorkQueueTarget::Session(session_id) = &target else {
            unreachable!("work_queue_target yields an address or a session")
        };
        validate_session_id_segment(session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;
        let session_dir = unified_session_dir_path(&sessions_base, session_id);
        require_a_stack(&self.fs, &session_dir)?;

        let before = tddy_changeset_api::api::store::read_session_stack(
            std::sync::Arc::clone(&self.fs),
            &session_dir,
        )
        .ok()
        .flatten();
        let engine = self
            .work_queue_engine
            .get()
            .map_err(Status::failed_precondition)?;
        let moved = engine
            .move_work_item(
                &tddy_work_queue_api::api::items::SessionWorkQueue {
                    fs: std::sync::Arc::clone(&self.fs),
                    session_dir: &session_dir,
                },
                req.item_id.trim(),
                req.direction.trim(),
            )
            .map_err(Status::invalid_argument)?;
        if let (Some(before), Ok(metadata)) = (
            before,
            tddy_changeset_api::api::session_metadata::read_session_metadata_on(
                self.fs.as_ref(),
                &session_dir,
            ),
        ) {
            super::move_activity::publish_reorder(
                self.notification_bus.as_ref(),
                &super::move_activity::MovedQueue {
                    queue_session_id: session_id,
                    project_id: &metadata.project_id,
                    os_user: &os_user,
                },
                req.item_id.trim(),
                &before,
                &moved,
                super::activity::Actor::User { login: github_user },
            )
            .await;
        }

        // The same serializer `ListSessions` enrichment uses, so the response's `work_queue_json` is
        // the exact wire shape `PrStackScreen`'s `parseWorkQueue` already reads.
        let work_queue_json = self.session_records.work_queue_json(&session_dir);
        Ok(Response::new(ReorderWorkItemResponse { work_queue_json }))
    }
}
