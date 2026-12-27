//! Acceptance: tests that look their OS user up at the same time all get the same, whole answer.

#![cfg(unix)]

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use tddy_testing_commons::os_user::{os_user_named, this_os_user};

const TESTS_AT_ONCE: usize = 16;
const LOOKUPS_EACH: usize = 8_000;

#[test]
fn tests_that_look_up_their_user_at_once_all_get_the_same_answer() {
    // Given the user this process runs as, looked up with nothing else running
    let alone = this_os_user();

    // When many tests look it up at the same time, over and over
    let answers: BTreeSet<_> = std::thread::scope(|tests| {
        let lookups: Vec<_> = (0..TESTS_AT_ONCE)
            .map(|_| {
                tests.spawn(|| {
                    (0..LOOKUPS_EACH)
                        .map(|_| this_os_user())
                        .map(|user| (user.name, user.home))
                        .collect::<BTreeSet<_>>()
                })
            })
            .collect();
        lookups
            .into_iter()
            .flat_map(|lookup| lookup.join().expect("a lookup answers"))
            .collect()
    });

    // Then every one of them got that user
    assert_eq!(answers, BTreeSet::from([(alone.name, alone.home)]));
}

#[test]
fn the_user_looked_up_by_name_is_the_user_this_process_runs_as() {
    // Given the user this process runs as
    let alone = this_os_user();

    // When that account is looked up by name
    let by_name = os_user_named(&alone.name);

    // Then it is that account, whole
    assert_eq!(by_name, alone);
}

#[test]
fn an_account_nobody_has_panics_and_names_the_account() {
    // When an account that is in no passwd file is looked up by name
    let panic = std::panic::catch_unwind(|| os_user_named("no-such-account-in-any-passwd-file"));

    // Then the panic names that account
    let message = panic
        .err()
        .and_then(|payload| {
            payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        })
        .expect("the lookup panics");
    assert!(
        message.contains("no-such-account-in-any-passwd-file"),
        "unexpected panic message: {message}"
    );
}

#[test]
fn lookups_by_name_at_the_same_time_as_lookups_of_this_user_all_give_whole_right_answers() {
    // Given the user this process runs as
    let alone = this_os_user();

    // When lookups of it by uid and by name run at the same time, over and over
    let the_name = alone.name.clone();
    let answers: BTreeSet<_> = std::thread::scope(|tests| {
        let lookups: Vec<_> = (0..TESTS_AT_ONCE)
            .map(|round| {
                let name = the_name.clone();
                tests.spawn(move || {
                    (0..LOOKUPS_EACH)
                        .map(|_| {
                            if round % 2 == 0 {
                                this_os_user()
                            } else {
                                os_user_named(&name)
                            }
                        })
                        .map(|user| (user.name, user.home))
                        .collect::<BTreeSet<_>>()
                })
            })
            .collect();
        lookups
            .into_iter()
            .flat_map(|lookup| lookup.join().expect("a lookup answers"))
            .collect()
    });

    // Then every one of them got that user
    assert_eq!(answers, BTreeSet::from([(alone.name, alone.home)]));
}
