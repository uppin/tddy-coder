"""The targets of packages/ and the edges between them, as Bazel and the Cargo workspace have them.

What guard.py judges; nothing here knows a class or a row. Python 3.9+ standard library only.
"""

from __future__ import annotations

PRODUCTION, TEST_ONLY = "production", "test-only"
# The target `api` of a package is a node of its own.
API = ":api"
# The targets of an `api/` package that are that node: the library and its in-crate unit tests, both
# declared by `tddy_rust_api` (bazel/rust.bzl).
_API_TARGETS = frozenset({"api", "api-unit"})

# Rule classes the guard reads edges from and to. A binary is judged as its package when it is the
# source; as a target it is dropped, because the query cannot tell a `data` runfile from a `deps`
# edge and a test that starts another package's binary is no edge between implementations. Files,
# build scripts and generated rules are no target the rule judges either. A filegroup is: the tests
# read the sibling's sources through its `<crate>-cargo-files`, and the allowlist holds `T` rows for
# exactly those test-only edges.
SOURCE_KINDS = frozenset(
    {"rust_library", "rust_test", "rust_binary", "alias", "cargo_build_script", "rust_proc_macro"}
)
TARGET_KINDS = frozenset({"rust_library", "rust_test", "alias", "filegroup"})


def _split(label):
    """(package, target) of a label below packages/, or None when it is in no package there."""
    if not label.startswith("//packages/"):
        return None
    rest = label[len("//packages/") :]
    package, _, target = rest.partition(":")
    return package, target


def crate_of(label):
    """The package of a label below packages/, or None when it is in no package there. A part of a crate is a
    package of its own (`tddy-daemon-rpc/sessions`); the subpackage `api/` belongs to its crate."""
    split = _split(label)
    if split is None:
        return None
    package, _ = split
    parts = package.split("/")
    if parts and parts[-1] == "api":
        parts = parts[:-1]
    crate = "/".join(parts)
    return crate or None


def _is_file_target(target):
    """A target name with a slash or a dot names a file, never a rule."""
    return "/" in target or "." in target


def node_of(label):
    """What the rule judges as one: the target `api` of a package with its own unit tests (`//packages/tddy-a/api:api`
    and `:api-unit` are `tddy-a:api`), or all else in the package (`tddy-a`)."""
    split = _split(label)
    if split is None:
        return None
    package, target = split
    if target in _API_TARGETS and package.split("/")[-1] == "api":
        return crate_of(label) + API
    return crate_of(label)


def _kind_of(rule):
    """Production, unless the rule is a test or a testonly target."""
    if rule.get("ruleClass") == "rust_test":
        return TEST_ONLY
    for attribute in rule.get("attribute", []):
        if attribute.get("name") == "testonly" and attribute.get("booleanValue"):
            return TEST_ONLY
    return PRODUCTION


def edges(lines):
    """The packages in Bazel's rules, and {(from, to): kind} for every edge that the rule judges.

    `from` and `to` are targets of this repository, in two packages. Of the edges inside a package it is those
    between two libraries of a program, and those from or to its API. An edge of a `*_test` rule or of a
    `testonly` target is test-only. An `alias` is a rule like any other: its edge goes to what it stands for.
    """
    import json

    rules = {}
    order = []
    for line in lines:
        rule = json.loads(line)["rule"]
        name = rule["name"]
        if crate_of(name) is None:
            continue
        rules[name] = rule
        order.append(name)
    crates = {crate_of(name) for name in order}

    found = {}
    for name in order:
        rule = rules[name]
        if rule.get("ruleClass") not in SOURCE_KINDS:
            continue
        kind = _kind_of(rule)
        from_node = node_of(name)
        from_crate = crate_of(name)
        plain_lib = rule.get("ruleClass") == "rust_library" and kind == PRODUCTION
        for input in rule.get("ruleInput", []):
            if input.startswith("@") or input == name:
                continue
            split = _split(input)
            if split is None:
                if crate_of(name) is not None:
                    found[(name, input)] = kind
                continue
            _, target = split
            if _is_file_target(target):
                continue
            to_crate = crate_of(input)
            to_node = node_of(input)
            to_kind = rules[input].get("ruleClass") if input in rules else None
            if to_crate != from_crate:
                if to_kind is not None and to_kind not in TARGET_KINDS:
                    continue
                found[(name, input)] = kind
            elif to_node != from_node:
                if to_kind is not None and to_kind not in TARGET_KINDS:
                    continue
                if to_kind == "filegroup" and to_crate == from_crate:
                    continue
                found[(name, input)] = kind
            elif plain_lib and (to_kind is None or to_kind in ("rust_library", "alias")):
                found[(name, input)] = kind
    return crates, found


def by_crate(found):
    """{(node, other node): (kind, its edges between targets)}; test-only when only tests have it."""
    kinds = {}
    lists = {}
    for (source, target), kind in found.items():
        key = (node_of(source), node_of(target))
        kinds.setdefault(key, set()).add(kind)
        lists.setdefault(key, []).append((source, target))
    return {
        key: (PRODUCTION if PRODUCTION in kinds[key] else TEST_ONLY, lists[key]) for key in kinds
    }


def reached_from(crate, found):
    """Every package that `crate` depends on, directly or through others. What their tests alone have does not
    count, but what its own tests have does."""
    by = by_crate(found)
    reached = set()
    visited = {crate}
    queue = [crate]
    while queue:
        node = queue.pop(0)
        for (from_node, to_node), (kind, _) in by.items():
            if from_node != node or to_node is None:
                continue
            package = to_node.split(":")[0]
            if package == crate:
                continue
            if kind == TEST_ONLY and node != crate:
                continue
            if package not in reached:
                reached.add(package)
                if to_node not in visited:
                    visited.add(to_node)
                    queue.append(to_node)
    return reached


def members(cargo_toml):
    """The workspace members of the root Cargo.toml, as packages below packages/ (`tddy-desktop/src-tauri`)."""
    found = set()
    lines = cargo_toml.splitlines()
    i = 0
    while i < len(lines):
        code = lines[i].split("#", 1)[0]
        if code.strip().startswith("members") and "=" in code:
            buf = code.split("=", 1)[1]
            while "]" not in buf and i + 1 < len(lines):
                i += 1
                buf += " " + lines[i].split("#", 1)[0]
            if "[" not in buf:
                break
            for part in buf.split("[", 1)[1].split("]")[0].split(","):
                part = part.strip().strip('"').strip("'")
                if part.startswith("packages/"):
                    found.add(part[len("packages/") :])
            break
        i += 1
    return found
