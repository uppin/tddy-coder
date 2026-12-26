//! Acceptance: tests that look their OS user up at the same time all get the same, whole answer.

#![cfg(unix)]

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use tddy_testing_commons::os_user::this_os_user;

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
