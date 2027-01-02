//! `SetWorkQueueLimits` (`#queue-truth` 6/12): the limits that hold a ready item back — CI slots, the
//! lane cap and a disk floor. An owner write that replaces the whole set; a set with no limit in it
//! clears them. The holds themselves are written onto the items by the daemon's readiness refresh.

use super::WorkQueueRpcHandler;
use tddy_changeset_format::changeset::QueueLimits;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::work_queue::{SetWorkQueueLimitsRequest, WorkItemLinksResponse};
use tddy_work_queue_rules::readiness_holds;

impl WorkQueueRpcHandler {
    pub(super) async fn set_work_queue_limits_rpc(
        &self,
        request: Request<SetWorkQueueLimitsRequest>,
    ) -> Result<Response<WorkItemLinksResponse>, Status> {
        let req = request.into_inner();
        let call = self.link_call(&req.session_token, req.queue.as_ref())?;
        if let Some(answered) = self
            .forward_addressed::<_, WorkItemLinksResponse>(
                "SetWorkQueueLimits",
                &call.address.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }
        let limits = QueueLimits {
            ci_slots: req.ci_slots,
            lane_cap: req.lane_cap,
            disk_floor_bytes: req.disk_floor_bytes,
        };
        let answered = self.edit_queue(
            &call,
            |queue| {
                readiness_holds::set_limits(queue, limits);
                Ok::<(), std::convert::Infallible>(())
            },
            |never| match never {},
        )?;
        // New limits can hold or release items at once: their holds are evaluated again.
        if let Some(refresh) = self.holds_refresh.get() {
            refresh
                .refresh_holds(&call.os_user, &call.address.queue_id)
                .await;
        }
        Ok(answered)
    }
}
