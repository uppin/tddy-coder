//! A session's roster entries: automatic ones merged per host with the sessions they came from,
//! manual ones kept in `host-roster.yaml`, any entry removable, a removed automatic entry never
//! returning on its own, unknown ids and other people's sessions refused.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

mod support;

use pretty_assertions::assert_eq;
use support::*;
use tddy_host_roster_api::api::roster_values::{
    RosterEntry, RosterError, RosterHostKind, RosterOrigin,
};
use tddy_host_roster_api::api::session_roster::SessionHostsRoster;

fn ids(entries: &[RosterEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.host_id.as_str()).collect()
}

#[tokio::test]
async fn a_roster_lists_its_own_host_and_each_child_and_queue_item_host_once_with_the_sessions_it_came_from(
) {
    // Given — the session runs on the laptop; two children run on the devbox; a queue item on the laptop too
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![
                an_auto_host(LAPTOP, RosterHostKind::Daemon, SESSION),
                an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a"),
                an_auto_host(DEVBOX, RosterHostKind::Coder, "child-b"),
                an_auto_host(LAPTOP, RosterHostKind::Daemon, "queue-item-session"),
            ],
        ),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default(),
    );

    // When
    let entries = world
        .roster()
        .entries(&ada(), SESSION)
        .await
        .expect("the roster is listed");

    // Then
    assert_eq!(ids(&entries), vec![LAPTOP, DEVBOX]);
    assert_eq!(
        entries[1].origin,
        RosterOrigin::Auto {
            via_sessions: vec!["child-a".to_string(), "child-b".to_string()]
        }
    );
    assert_eq!(
        entries[0].origin,
        RosterOrigin::Auto {
            via_sessions: vec![SESSION.to_string(), "queue-item-session".to_string()]
        }
    );
}

#[tokio::test]
async fn a_manually_added_host_is_listed_as_manual_and_survives_a_new_roster_over_the_same_session_dir(
) {
    // Given
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default().knowing(BUILD_BOX, "build-box", RosterHostKind::Ssh),
        TheLifecycles::default(),
        TheDisks::default(),
    );
    let added = world
        .roster()
        .add(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the host is added");

    // When — a new roster (a daemon restart) over the same dirs
    let entries = world
        .roster()
        .entries(&ada(), SESSION)
        .await
        .expect("the roster is listed");

    // Then
    assert_eq!(added.origin, RosterOrigin::Manual { added_unix_ms: T0 });
    assert_eq!(
        entries,
        vec![RosterEntry {
            host_id: BUILD_BOX.to_string(),
            label: "build-box".to_string(),
            kind: RosterHostKind::Ssh,
            origin: RosterOrigin::Manual { added_unix_ms: T0 },
        }]
    );
    assert!(
        world.session_dir().join("host-roster.yaml").exists(),
        "kept in the session dir"
    );
}

#[tokio::test]
async fn a_removed_automatic_entry_stays_hidden_when_another_child_lands_on_that_host() {
    // Given — the devbox is on the roster because of child-a, and is removed
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
        ),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default(),
    );
    let roster = world.roster();
    assert!(
        roster
            .remove(&ada(), SESSION, DEVBOX)
            .await
            .expect("removed"),
        "it was there"
    );

    // When — another child starts on the devbox
    world.sessions.set(
        SESSION,
        vec![
            an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a"),
            an_auto_host(DEVBOX, RosterHostKind::Coder, "child-c"),
        ],
    );
    let entries = roster
        .entries(&ada(), SESSION)
        .await
        .expect("the roster is listed");

    // Then
    assert!(
        entries.is_empty(),
        "the removed host stays off the roster: {entries:?}"
    );
}

#[tokio::test]
async fn adding_a_removed_automatic_host_manually_brings_it_back() {
    // Given
    let world = a_roster_world(
        TheSessions::default().with(
            SESSION,
            vec![an_auto_host(DEVBOX, RosterHostKind::Coder, "child-a")],
        ),
        TheDirectory::default().knowing(DEVBOX, "devbox (work)", RosterHostKind::Coder),
        TheLifecycles::default(),
        TheDisks::default(),
    );
    let roster = world.roster();
    roster
        .remove(&ada(), SESSION, DEVBOX)
        .await
        .expect("removed");

    // When
    roster
        .add(&ada(), SESSION, DEVBOX)
        .await
        .expect("added back");
    let entries = roster
        .entries(&ada(), SESSION)
        .await
        .expect("the roster is listed");

    // Then
    assert_eq!(ids(&entries), vec![DEVBOX]);
    assert_eq!(
        entries[0].origin,
        RosterOrigin::Manual { added_unix_ms: T0 }
    );
}

#[tokio::test]
async fn the_roster_port_answers_what_the_roster_itself_answers() {
    // Given a roster with a host added by hand
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default().knowing(BUILD_BOX, "build-box", RosterHostKind::Ssh),
        TheLifecycles::default(),
        TheDisks::default(),
    );
    let roster = world.roster();
    roster
        .add(&ada(), SESSION, BUILD_BOX)
        .await
        .expect("the host is added");

    // When the entries are read through the port the host tools work the roster by
    let port: &dyn SessionHostsRoster = &roster;
    let through_the_port = port
        .entries(&ada(), SESSION)
        .await
        .expect("the port lists the roster");

    // Then they are what the roster's own method answers
    let own = roster
        .entries(&ada(), SESSION)
        .await
        .expect("the roster is listed");
    assert_eq!(through_the_port.len(), 1);
    assert_eq!(through_the_port, own);
}

#[tokio::test]
async fn adding_an_unknown_host_id_is_refused_naming_it() {
    // Given
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default(),
    );

    // When
    let refused = world
        .roster()
        .add(&ada(), SESSION, "laptop/ssh/nowhere")
        .await;

    // Then
    assert_eq!(
        refused,
        Err(RosterError::UnknownHost("laptop/ssh/nowhere".to_string()))
    );
}

#[tokio::test]
async fn a_caller_whose_sessions_do_not_hold_the_session_is_refused() {
    // Given — the session is ada's; bob asks
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default().knowing(BUILD_BOX, "build-box", RosterHostKind::Ssh),
        TheLifecycles::default(),
        TheDisks::default(),
    );

    // When
    let refused = world.roster().add(&bob(), SESSION, BUILD_BOX).await;

    // Then
    assert_eq!(
        refused,
        Err(RosterError::NoSuchSession(SESSION.to_string()))
    );
}

#[tokio::test]
async fn a_session_held_only_by_the_filesystem_port_has_a_roster() {
    // Given — a session dir that exists in the port's filesystem, not on the real disk
    let world = a_roster_world(
        TheSessions::default(),
        TheDirectory::default(),
        TheLifecycles::default(),
        TheDisks::default(),
    );
    let fs = tddy_fs_testing::mem_fs();
    fs.create_dir_all(&world.base.path().join("ada/sessions/held-in-memory"))
        .expect("the session dir");

    // When
    let entries = world
        .roster_on(fs)
        .entries(&ada(), "held-in-memory")
        .await
        .expect("the roster is listed");

    // Then
    assert_eq!(ids(&entries), Vec::<&str>::new());
}
