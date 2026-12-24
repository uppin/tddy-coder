"""Compares the dependencies between the targets of packages/ with docs/dev/guides/flat-dependencies.md.

`edges` reads what Bazel says (the `genquery` //:flat_dependency_rules), `classes` and `allowlist` read
crates.json and allowlist.json, and `problems` says in plain words what breaks the rule and what to do
about it. Ported from tinker-studio `tools/flat-dependencies/guard.py`. Python 3.9+ standard library only.
"""

from __future__ import annotations

from typing import NamedTuple, Optional, Tuple

POLICY = "docs/dev/guides/flat-dependencies.md"
CLASSES_FILE = "tools/flat-dependencies/crates.json"
ALLOWLIST_FILE = "tools/flat-dependencies/allowlist.json"
LOCK = "MAY_STAY in tools/flat-dependencies/guard_test.py"

LEAF, INTERFACE, DEEP, WIRING = "library or contract", "interface", "deep module", "wiring node"
FOR_TESTS = "library for tests"
PRODUCTION, TEST_ONLY = "production", "test-only"

# The class of a row of crates.json, as the rule judges it.
CLASS_WORDS = {
    "library": LEAF,
    "contract": LEAF,
    "library_for_tests": FOR_TESTS,
    "interface": INTERFACE,
    "deep_module": DEEP,
    "wiring": WIRING,
    "wiring_tests_only": WIRING,
}
SUFFIX = "-interface"
API = ":api"
KINDS = {"P": PRODUCTION, "T": TEST_ONLY}
# Targets outside packages/ that hold no code: texts and files (the root package, //docs) and build tools.
TEXTS = ("//:", "//docs/")
TOOLS = ("//bazel:protoc",)


class Allowed(NamedTuple):
    """A row of the allowlist. `waits_for` names the open pull request that brings a crate of the edge onto Bazel."""

    row: str
    kind: str
    edge: Tuple[str, str]
    waits_for: Optional[str] = None


def crate_of(label):
    """The package of a label below packages/, or None when it is in no package there. A part of a crate is a
    package of its own (`tddy-daemon-rpc/sessions`); the subpackage `api/` belongs to its crate."""
    # TODO(flat-dependencies-policy): implement crate_of
    raise NotImplementedError("TODO(flat-dependencies-policy): implement crate_of")


def node_of(label):
    """What the rule judges as one: the target `api` of a package (`//packages/tddy-a/api:api` is `tddy-a:api`),
    or all else in the package (`tddy-a`)."""
    # TODO(flat-dependencies-policy): implement node_of
    raise NotImplementedError("TODO(flat-dependencies-policy): implement node_of")


def edges(lines):
    """The packages in Bazel's rules, and {(from, to): kind} for every edge that the rule judges.

    `from` and `to` are targets of this repository, in two packages. Of the edges inside a package it is those
    between two libraries of a program, and those from or to its API. An edge of a `*_test` rule or of a
    `testonly` target is test-only. An `alias` is a rule like any other: its edge goes to what it stands for.
    """
    # TODO(flat-dependencies-policy): implement edges
    raise NotImplementedError("TODO(flat-dependencies-policy): implement edges")


def by_crate(found):
    """{(node, other node): (kind, its edges between targets)}; test-only when only tests have it."""
    # TODO(flat-dependencies-policy): implement by_crate
    raise NotImplementedError("TODO(flat-dependencies-policy): implement by_crate")


def reached_from(crate, found):
    """Every package that `crate` depends on, directly or through others. What their tests alone have does not
    count, but what its own tests have does."""
    # TODO(flat-dependencies-policy): implement reached_from
    raise NotImplementedError("TODO(flat-dependencies-policy): implement reached_from")


def members(cargo_toml):
    """The workspace members of the root Cargo.toml, as packages below packages/ (`tddy-desktop/src-tauri`)."""
    # TODO(flat-dependencies-policy): implement members
    raise NotImplementedError("TODO(flat-dependencies-policy): implement members")


def classes(config):
    """[(package, class)] of crates.json, the package by its path below packages/; the class is None when its word
    is unknown."""
    # TODO(flat-dependencies-policy): implement classes
    raise NotImplementedError("TODO(flat-dependencies-policy): implement classes")


def allowlist(config):
    """The rows of allowlist.json as `Allowed`, the kind by the letter of the row."""
    # TODO(flat-dependencies-policy): implement allowlist
    raise NotImplementedError("TODO(flat-dependencies-policy): implement allowlist")


def problems(crates, found, class_rows, allowed_rows, may_stay, cargo_members=frozenset()):
    """What breaks the policy, one text each. Empty when all is well.

    `crates` are the packages Bazel has, `cargo_members` those of the Cargo workspace (a crate not on Bazel yet
    has a row too), and `may_stay` the lock: {(row, from, to)}.
    """
    # TODO(flat-dependencies-policy): implement problems
    raise NotImplementedError("TODO(flat-dependencies-policy): implement problems")
