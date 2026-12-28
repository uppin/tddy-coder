//! Unit tests: `SandboxBuilder` assembling a [`SandboxPlan`].
//!
//! The plan is an explicit, auditable description of everything a jailed process is allowed to
//! touch: `build()` adds no implicit defaults and runs no filesystem or subprocess detection — so
//! these tests are pure: a builder in, a plan or a refusal out.
//!
//! The builder itself is the interface's (`tddy-sandbox/api`); these tests reach it through this
//! crate's re-exports, where it has always lived.

use std::collections::BTreeMap;
use std::path::PathBuf;
use tddy_sandbox::{
    CopySpec, MountSpec, ReadReason, ReadSpec, SandboxBuilder, SecretSource, SecretSpec,
    SymlinkSpec,
};

fn a_builder() -> SandboxBuilder {
    SandboxBuilder::new(
        "/tmp/tddy-builder-test",
        "/tmp/tddy-builder-test/.work",
        "/tmp/tddy-builder-test/out",
        vec!["/bin/echo".into(), "hi".into()],
    )
    .profile_path("/tmp/tddy-builder-test/profile.sb")
}

#[test]
fn carries_a_declared_writable_mount_into_the_plan() {
    // Given
    let builder = a_builder().mount(MountSpec::read_write("/Users/me/proj"));

    // When
    let plan = builder.build().expect("plan must build");

    // Then
    assert_eq!(plan.mounts, vec![MountSpec::read_write("/Users/me/proj")]);
}

#[test]
fn rejects_a_mount_with_a_relative_host_path() {
    // Given
    let builder = a_builder().mount(MountSpec::read_only("relative/proj"));

    // When
    let err = builder
        .build()
        .expect_err("relative mount host must be rejected");

    // Then
    assert!(
        err.to_string().contains("must be absolute"),
        "unexpected error: {err}"
    );
}

#[test]
fn builds_a_plan_with_only_the_reads_the_caller_declared() {
    // Given — exactly one declared read, nothing implicit
    let builder = a_builder().read(ReadSpec::subpath("/usr/lib", ReadReason::SystemLibs));

    // When
    let plan = builder.build().expect("plan must build");

    // Then — the plan carries that read and no others
    assert_eq!(
        plan.reads,
        vec![ReadSpec::subpath("/usr/lib", ReadReason::SystemLibs)]
    );
}

/// An empty-host read (e.g. from a bare binary name whose parent path is "") must never survive
/// into the plan: it renders as `(subpath "")` — rejected by macOS `sandbox-exec` — and, as an
/// enclosing subpath, would shadow every other read in the allow-list (every path starts with
/// "").
#[test]
fn drops_an_empty_host_read_and_does_not_let_it_shadow_others() {
    // Given — a real read plus a bogus empty-host exec subpath (as binary_exec_reads once emitted)
    let builder = a_builder()
        .read(ReadSpec::subpath("/usr/lib", ReadReason::SystemLibs))
        .read(ReadSpec::subpath("", ReadReason::BinaryDeps).executable());

    // When
    let plan = builder.build().expect("plan must build");

    // Then — the empty-host read is gone and the real read was not shadowed away
    assert!(
        plan.reads.iter().all(|r| !r.host.as_os_str().is_empty()),
        "empty-host read must be dropped: {:?}",
        plan.reads
    );
    assert!(
        plan.reads
            .iter()
            .any(|r| r.host == std::path::Path::new("/usr/lib")),
        "the real read must survive: {:?}",
        plan.reads
    );
}

#[test]
fn deduplicates_reads_with_the_same_host_and_kind() {
    // Given — the same read declared twice
    let builder = a_builder()
        .read(ReadSpec::subpath("/usr/lib", ReadReason::SystemLibs))
        .read(ReadSpec::subpath("/usr/lib", ReadReason::Toolchain));

    // When
    let plan = builder.build().expect("plan must build");

    // Then — collapsed to a single rule
    assert_eq!(plan.reads.len(), 1);
    assert_eq!(plan.reads[0].host, PathBuf::from("/usr/lib"));
}

#[test]
fn drops_a_read_shadowed_by_an_enclosing_subpath() {
    // Given — a child subpath fully contained by an enclosing subpath
    let builder = a_builder()
        .read(ReadSpec::subpath("/usr/lib", ReadReason::SystemLibs))
        .read(ReadSpec::subpath("/usr", ReadReason::SystemLibs));

    // When
    let plan = builder.build().expect("plan must build");

    // Then — only the enclosing subpath survives
    assert_eq!(
        plan.reads,
        vec![ReadSpec::subpath("/usr", ReadReason::SystemLibs)]
    );
}

#[test]
fn rejects_a_copy_whose_destination_is_outside_the_writable_jail_tree() {
    // Given — a copy whose destination escapes the jail tree
    let builder = a_builder().copy(CopySpec {
        src: PathBuf::from("/etc/hosts"),
        dest: PathBuf::from("/etc/evil"),
        optional: false,
        mode: None,
    });

    // When
    let err = builder
        .build()
        .expect_err("copy outside the tree must be rejected");

    // Then
    assert!(
        err.to_string().contains("outside the writable jail tree"),
        "unexpected error: {err}"
    );
}

#[test]
fn rejects_a_symlink_whose_link_is_outside_the_jail_tree() {
    // Given — a symlink whose link path escapes the jail tree
    let builder = a_builder().symlink(SymlinkSpec {
        link: PathBuf::from("/usr/local/bin/claude"),
        target: PathBuf::from("/tmp/tddy-builder-test/.work/home/.local/bin/claude"),
    });

    // When
    let err = builder
        .build()
        .expect_err("symlink outside the tree must be rejected");

    // Then
    assert!(
        err.to_string().contains("outside the writable jail tree"),
        "unexpected error: {err}"
    );
}

#[test]
fn records_a_declared_secret_without_placing_its_value_in_the_env_map() {
    // Given — a secret declared alongside ordinary env vars
    let mut vars = BTreeMap::new();
    vars.insert(
        "HOME".to_string(),
        "/tmp/tddy-builder-test/.work/home".to_string(),
    );
    let builder = a_builder().env_map(vars).secret(
        "CLAUDE_CODE_OAUTH_TOKEN",
        SecretSource::Value("sk-ant-oat01-SECRET".to_string()),
    );

    // When
    let plan = builder.build().expect("plan must build");

    // Then — the secret is recorded, but its value never lands in the env var map
    assert_eq!(
        plan.env.secrets,
        vec![SecretSpec {
            env_name: "CLAUDE_CODE_OAUTH_TOKEN".to_string(),
            source: SecretSource::Value("sk-ant-oat01-SECRET".to_string()),
        }]
    );
    assert!(
        plan.env
            .vars
            .values()
            .all(|v| !v.contains("sk-ant-oat01-SECRET")),
        "secret value must not appear in env vars: {:?}",
        plan.env.vars
    );
}
