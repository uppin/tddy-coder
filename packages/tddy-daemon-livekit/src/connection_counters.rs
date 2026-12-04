//! What the daemon's LiveKit rooms tell its metrics: reconnect phases, joins, and how many rooms are
//! open. The Desktop log of 2026-12-04 showed ~300 reconnects an hour — recovered by grepping, because
//! nothing counted them.

use std::sync::Arc;

use livekit::prelude::RoomEvent;
use tddy_metrics::{DaemonMetrics, ReconnectPhase};

/// The reconnect phase `event` reports, if it is one.
#[must_use]
pub fn reconnect_phase_of(event: &RoomEvent) -> Option<ReconnectPhase> {
    // TODO(connection-series): implement — Reconnecting, Reconnected, Disconnected.
    let _ = event;
    None
}

/// The rooms this daemon has open, kept in `tddy_livekit_rooms_connected`.
pub struct OpenRooms {
    metrics: Option<Arc<DaemonMetrics>>,
}

/// Held while one room is open; dropping it closes the room in the count.
pub struct OpenRoom {
    _rooms: Arc<OpenRooms>,
}

impl OpenRooms {
    #[must_use]
    pub fn new(metrics: Option<Arc<DaemonMetrics>>) -> Arc<Self> {
        Arc::new(Self { metrics })
    }

    /// Count one more open room until the returned guard is dropped.
    #[must_use]
    pub fn opened(self: &Arc<Self>) -> OpenRoom {
        // TODO(connection-series): implement — increment, set the gauge; decrement on drop.
        let _ = &self.metrics;
        OpenRoom {
            _rooms: Arc::clone(self),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{reconnect_phase_of, OpenRooms};
    use livekit::prelude::RoomEvent;
    use livekit::DisconnectReason;
    use std::sync::Arc;
    use tddy_metrics::{DaemonMetrics, ReconnectPhase};

    fn rooms_connected(metrics: &DaemonMetrics) -> Option<String> {
        metrics
            .encode()
            .lines()
            .find(|l| l.starts_with("tddy_livekit_rooms_connected "))
            .map(|l| l.rsplit(' ').next().unwrap_or_default().to_string())
    }

    #[test]
    fn room_events_map_to_their_reconnect_phases() {
        // Given the SDK's three connection events and an unrelated one
        let events = [
            RoomEvent::Reconnecting,
            RoomEvent::Reconnected,
            RoomEvent::Disconnected {
                reason: DisconnectReason::UnknownReason,
            },
            RoomEvent::Connected {
                participants_with_tracks: Vec::new(),
            },
        ];

        // When
        let phases: Vec<Option<ReconnectPhase>> = events.iter().map(reconnect_phase_of).collect();

        // Then
        assert_eq!(
            phases,
            vec![
                Some(ReconnectPhase::Reconnecting),
                Some(ReconnectPhase::Reconnected),
                Some(ReconnectPhase::Disconnected),
                None,
            ]
        );
    }

    #[test]
    fn rooms_connected_follows_the_open_rooms() {
        // Given
        let metrics = Arc::new(DaemonMetrics::new("1.2.3"));
        let rooms = OpenRooms::new(Some(Arc::clone(&metrics)));

        // When two rooms open and one closes
        let first = rooms.opened();
        let _second = rooms.opened();
        let while_two = rooms_connected(&metrics);
        drop(first);

        // Then
        assert_eq!(
            (while_two, rooms_connected(&metrics)),
            (Some("2".to_string()), Some("1".to_string()))
        );
    }
}
