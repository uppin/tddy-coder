//! What a test does when the host lacks what it needs.

/// The environment variable naming the capabilities this host was said to offer, comma-separated.
const OFFERS_VARIABLE: &str = "TDDY_HOST_OFFERS";

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Run,
    Skip,
    Fail,
}

fn decide(offers: Option<&str>, capability: &str, available: bool) -> Decision {
    if available {
        Decision::Run
    } else if offers.is_some_and(|names| names.split(',').any(|name| name.trim() == capability)) {
        Decision::Fail
    } else {
        Decision::Skip
    }
}

/// Whether the test can go on: `true` when the host has the capability.
///
/// Without it, the test panics if [`OFFERS_VARIABLE`] names the capability. Otherwise this prints
/// `SKIP: <missing>`, which `scripts/bazel-skips.sh` reads, and returns `false`.
pub fn host_offers(capability: &str, available: bool, missing: &str) -> bool {
    let offers = std::env::var(OFFERS_VARIABLE).ok();
    match decide(offers.as_deref(), capability, available) {
        Decision::Run => true,
        Decision::Skip => {
            eprintln!("SKIP: {missing}");
            false
        }
        Decision::Fail => {
            panic!("the host was said to offer '{capability}', but cannot create a jail: {missing}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capability_the_host_has_runs_the_test_whether_or_not_it_was_named() {
        assert_eq!(decide(Some("cgroups"), "cgroups", true), Decision::Run);
        assert_eq!(decide(None, "cgroups", true), Decision::Run);
    }

    #[test]
    fn a_missing_capability_the_host_was_said_to_offer_fails_the_test() {
        assert_eq!(
            decide(Some("host-tools,cgroups"), "cgroups", false),
            Decision::Fail
        );
    }

    #[test]
    fn a_missing_capability_that_is_not_named_skips_the_test() {
        assert_eq!(
            decide(Some("host-tools,host-root"), "cgroups", false),
            Decision::Skip
        );
    }

    #[test]
    fn a_missing_capability_skips_the_test_when_the_variable_is_unset() {
        assert_eq!(decide(None, "cgroups", false), Decision::Skip);
    }

    #[test]
    fn a_name_that_is_only_a_prefix_of_a_listed_one_is_not_offered() {
        assert_eq!(decide(Some("cgroups-v2"), "cgroups", false), Decision::Skip);
    }
}
