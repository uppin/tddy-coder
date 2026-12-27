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
WIRE, RIG = "wire-protocol target", "e2e rig"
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
    "wire_protocol": WIRE,
    "e2e_rig": RIG,
}
SUFFIX = "-interface"
API = ":api"
KINDS = {"P": PRODUCTION, "T": TEST_ONLY}
# Targets outside packages/ that hold no code: texts and files (the root package, //docs) and build tools.
TEXTS = ("//:", "//docs/")
TOOLS = ("//bazel:protoc", "//bazel:rust-analyzer")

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


class Allowed(NamedTuple):
    """A row of the allowlist. `waits_for` names the open pull request that brings a crate of the edge onto Bazel."""

    row: str
    kind: str
    edge: Tuple[str, str]
    waits_for: Optional[str] = None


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
    """What the rule judges as one: the target `api` of a package (`//packages/tddy-a/api:api` is `tddy-a:api`),
    or all else in the package (`tddy-a`)."""
    split = _split(label)
    if split is None:
        return None
    package, target = split
    if target == "api" and package.split("/")[-1] == "api":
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


def classes(config):
    """[(package, class)] of crates.json, the package by its path below packages/; the class is None when its word
    is unknown."""
    rows = []
    for _, row in config["crates"].items():
        path = row.get("path", "")
        package = path[len("packages/") :] if path.startswith("packages/") else path
        rows.append((package, CLASS_WORDS.get(row.get("class"))))
    return rows


def allowlist(config):
    """The rows of allowlist.json as `Allowed`, the kind by the letter of the row."""
    rows = []
    for row in config["rows"]:
        rows.append(
            Allowed(row["row"], KINDS[row["row"][0]], (row["from"], row["to"]), row.get("waits_for"))
        )
    return rows


def _is_text_or_tool(label):
    """A target outside packages/ the guard sees through: texts, files and the build tools."""
    return label.startswith(TEXTS) or label in TOOLS or any(
        label == tool or label.startswith(tool + ":") or label.startswith(tool + "/") for tool in TOOLS
    )


def _holds(from_class, to_class, kind):
    """Whether a row may hold the edge: no row may hold an edge from a library, a contract, a library
    for tests or an interface to an implementation, an edge from a deep module to a wiring node, an
    edge of a program or library to a library for tests, or an edge of a wire-protocol target, of an e2e rig
    to anything but a wire-protocol target or a rig, or of a crate that is no rig to either."""
    if from_class in (LEAF, INTERFACE) and to_class in (DEEP, WIRING, FOR_TESTS):
        return False
    if from_class == DEEP and to_class == WIRING:
        return False
    if to_class == FOR_TESTS and kind == PRODUCTION:
        return False
    if from_class == WIRE:
        return False
    if from_class == RIG:
        return to_class in (WIRE, RIG) and kind != PRODUCTION
    if to_class in (WIRE, RIG):
        return False
    return True


def problems(crates, found, class_rows, allowed_rows, may_stay, cargo_members=frozenset()):
    """What breaks the policy, one text each. Empty when all is well.

    `crates` are the packages Bazel has, `cargo_members` those of the Cargo workspace (a crate not on Bazel yet
    has a row too), and `may_stay` the lock: {(row, from, to)}.
    """
    out = []

    by_package = {}
    for package, class_ in class_rows:
        by_package.setdefault(package, []).append(class_)
    rowed = set(by_package)

    for package in sorted(set(crates) | set(cargo_members)):
        if package not in rowed:
            out.append(
                "%s has no class: every package needs exactly one row in %s. Declare it there, "
                "with the reason when it corrects one." % (package, CLASSES_FILE)
            )
    for package, class_ in class_rows:
        if package not in crates and package not in cargo_members:
            out.append(
                "%s names a class row, but there is no such crate: no package below packages/ and no "
                "Cargo member is %s. Correct the name." % (package, package)
            )
    for package, class_ in class_rows:
        if class_ is None:
            out.append(
                "%s has a class word none that the guard knows. Correct the class in %s."
                % (package, CLASSES_FILE)
            )
    for package, class_ in class_rows:
        names_interface = package.endswith(SUFFIX)
        if (class_ == INTERFACE and not names_interface) or (names_interface and class_ != INTERFACE):
            out.append(
                "%s is an interface crate but no interface, or names one but is none, and no others. "
                "Correct the name or the class: an interface is a target `api` or a crate "
                "`tddy-<module>-interface` with the class `interface`." % package
            )
    first = {package: rows[0] for package, rows in by_package.items()}
    for package, rows in sorted(by_package.items()):
        if len(rows) > 1:
            out.append(
                "%s has more than one row in %s: every package has exactly one class. Delete the rows "
                "that do not hold." % (package, CLASSES_FILE)
            )
    seen_interface_bases = set()
    for package, class_ in class_rows:
        if class_ == INTERFACE and package.endswith(SUFFIX) and package not in seen_interface_bases:
            seen_interface_bases.add(package)
            base = package[: -len(SUFFIX)]
            if not (len(by_package.get(base, [])) == 1 and by_package[base][0] == DEEP):
                out.append(
                    "%s is an interface crate, but %s, which is no deep module: an interface crate "
                    "needs the deep module it is the interface of. Correct the class." % (package, base)
                )

    by = by_crate(found)
    rows_by_edge = {}
    for row in allowed_rows:
        rows_by_edge.setdefault((row.edge[0], row.edge[1], row.kind), []).append(row)
    matched_invalid = []

    for (from_node, to_node), (kind, target_edges) in by.items():
        if from_node is None:
            continue
        if to_node is None:
            from_class = first.get(from_node.split(":")[0])
            if from_class is None or from_class == WIRING:
                continue
            for source, target in target_edges:
                if not _is_text_or_tool(target):
                    out.append(
                        "%s -> %s: the guard cannot see what is behind it. A target outside packages/ "
                        "is refused below a wiring node, except the texts and files of the root package "
                        "and of //docs and the build tools //bazel:protoc and //bazel:rust-analyzer." % (source, target)
                    )
            continue
        from_crate = from_node.split(":")[0]
        to_crate = to_node.split(":")[0]
        if to_crate not in crates:
            out.append(
                "Add packages/%s to FLAT_DEPENDENCY_PACKAGES in the root BUILD.bazel: %s names a package "
                "the guard does not read." % (to_crate, target_edges[0][1])
            )
            continue
        from_class = first.get(from_crate)
        to_class = first.get(to_crate)
        if from_class is None or to_class is None:
            continue
        if from_node.endswith(API):
            from_class = INTERFACE
        if to_node.endswith(API):
            to_class = INTERFACE
        targets = "".join("\n    %s -> %s" % (source, target) for source, target in target_edges)
        if from_node == to_node:
            if from_class == DEEP:
                for source, target in target_edges:
                    if source != target:
                        out.append(
                            "%s -> %s is an edge between two targets of %s that both implement something. "
                            "They are one target, or one of them is a library in a package of its own, or "
                            "they meet at an :api (%s § The rule)." % (source, target, from_node, POLICY)
                        )
            continue
        forbidden = None
        from_name = "interface" if from_node.endswith(API) else from_class
        to_name = "interface" if to_node.endswith(API) else to_class
        ending = ", in its tests only." if kind == TEST_ONLY else "."
        if from_class == RIG:
            if to_class not in (WIRE, RIG):
                forbidden = (
                    "%s (%s) depends on %s (%s)%s An e2e rig depends on wire-protocol targets and other rigs only. "
                    "A test that needs a crate is an integration test: name and place it as one."
                    % (from_node, from_name, to_node, to_name, ending)
                )
            elif kind == PRODUCTION:
                out.append(
                    "Set `testonly = True` on every target of %s: %s (%s) has the edge%s, and an e2e rig is "
                    "testonly, so Bazel refuses a program or a library that depends on it."
                    % (from_crate, from_node, from_name, targets)
                )
                continue
        elif from_class == WIRE:
            forbidden = (
                "%s (%s) depends on %s (%s)%s A wire-protocol target depends on no crate of this repository."
                % (from_node, from_name, to_node, to_name, ending)
            )
        elif to_class in (WIRE, RIG):
            forbidden = (
                "%s (%s) depends on %s (%s)%s Only an e2e rig may depend on an e2e rig or its wire protocol."
                % (from_node, from_name, to_node, to_name, ending)
            )
        elif to_class == FOR_TESTS:
            if kind != TEST_ONLY:
                forbidden = (
                    "%s -> %s is an edge of a program or a library to a library for tests. Libraries and "
                    "contracts only: depend on one, or move the target to a wiring package."
                    % (from_node, to_node)
                )
            else:
                continue
        elif to_class == WIRING:
            if from_class != WIRING:
                forbidden = (
                    "%s (%s) depends on %s (%s)%s Only a wiring node may depend on a wiring node."
                    % (from_node, from_name, to_node, to_name, ending)
                )
        elif from_class == WIRING:
            pass
        elif from_class == FOR_TESTS:
            if kind == PRODUCTION:
                out.append(
                    "Set `testonly = True` on every target of %s: %s (%s) has the edge%s, and a library "
                    "for tests is testonly, so Bazel refuses a program or a library that depends on it."
                    % (from_crate, from_node, from_name, targets)
                )
                continue
            elif to_class not in (LEAF, FOR_TESTS):
                forbidden = "%s (%s) depends on %s (%s)%s A library for tests may be used by tests for libraries and contracts only." % (
                    from_node,
                    from_name,
                    to_node,
                    to_name,
                    ending,
                )
        elif from_class == LEAF:
            if to_class != LEAF:
                forbidden = (
                    "%s (%s) depends on %s (%s)%s A library or contract depends on libraries and "
                    "contracts only: a type that one needs belongs to a library. Do not add the edge: "
                    "the allowlist cannot permit it." % (from_node, from_name, to_node, to_name, ending)
                )
        elif from_class == INTERFACE:
            if to_class not in (LEAF, INTERFACE):
                forbidden = "%s (%s) depends on %s (%s)%s An interface depends on libraries, contracts and other interfaces only." % (
                    from_node,
                    from_name,
                    to_node,
                    to_name,
                    ending,
                )
        elif from_class == DEEP:
            if to_class not in (LEAF, INTERFACE):
                forbidden = "%s (%s) depends on %s (%s)%s A deep module may use the interface of another. Do not add the edge to the implementation." % (
                    from_node,
                    from_name,
                    to_node,
                    to_name,
                    ending,
                )
        if forbidden is None:
            continue
        rows = rows_by_edge.get((from_crate, to_crate, kind), [])
        holdable = [row for row in rows if _holds(from_class, to_class, kind)]
        if holdable:
            continue
        out.append(forbidden + targets)
        for row in rows:
            if row not in matched_invalid:
                matched_invalid.append(row)

    for row in matched_invalid:
        reasons = []
        from_class = first.get(row.edge[0])
        to_class = first.get(row.edge[1])
        if from_class in (LEAF, INTERFACE) and to_class in (DEEP, WIRING, FOR_TESTS):
            reasons.append("from a %s to an implementation" % from_class)
        if from_class == DEEP and to_class == WIRING:
            reasons.append("from a deep module to a wiring node")
        if to_class == FOR_TESTS and row.kind == PRODUCTION:
            reasons.append("of a program or library to a library for tests")
        if from_class == WIRE:
            reasons.append("from a wire-protocol target to a crate of this repository")
        if from_class == RIG and to_class not in (WIRE, RIG):
            reasons.append("from an e2e rig to a crate that is no wire-protocol target or rig")
        if from_class == RIG and to_class in (WIRE, RIG) and row.kind == PRODUCTION:
            reasons.append("of an e2e rig that is not testonly")
        if to_class in (WIRE, RIG) and from_class != RIG:
            reasons.append("to a wire-protocol target or an e2e rig from a crate that is no rig")
        reason = "; ".join(reasons) or "that breaks no rule it may hold"
        out.append(
            "%s of the allowlist cannot permit the edge %s -> %s: no row may hold an edge %s. Cut the "
            "edge before the guard can pass." % (row.row, row.edge[0], row.edge[1], reason)
        )

    forbidden_pairs = set()
    for (from_node, to_node), (kind, _) in by.items():
        if from_node is None or to_node is None:
            continue
        if from_node.endswith(API) or to_node.endswith(API):
            continue
        from_crate = from_node.split(":")[0]
        to_crate = to_node.split(":")[0]
        if to_crate not in crates or from_node == to_node:
            continue
        from_class = first.get(from_crate)
        to_class = first.get(to_crate)
        if from_class is None or to_class is None:
            continue
        if _edge_forbidden(from_class, to_class, kind):
            forbidden_pairs.add((from_crate, to_crate, kind))
    for row in allowed_rows:
        if row in matched_invalid:
            continue
        if (row.edge[0], row.edge[1], row.kind) in forbidden_pairs:
            continue
        if row.waits_for and (row.edge[0] not in crates or row.edge[1] not in crates):
            continue
        out.append(
            "%s of the allowlist permits no edge. Delete the row%s."
            % (
                row.row,
                " and its MAY_STAY line in %s" % LOCK,
            )
        )

    for row in allowed_rows:
        if (row.row, row.edge[0], row.edge[1]) not in may_stay:
            out.append(
                "The list may only shrink: %s (%s -> %s) is on the allowlist but no longer in %s. A new "
                "row is forbidden; cut the edge instead." % (row.row, row.edge[0], row.edge[1], LOCK)
            )
    for row, from_crate, to_crate in sorted(may_stay):
        if not any(
            allowed.row == row and allowed.edge == (from_crate, to_crate) for allowed in allowed_rows
        ):
            out.append(
                "(%s, %s, %s) is no longer on the allowlist. Delete the MAY_STAY line in %s."
                % (row, from_crate, to_crate, LOCK)
            )
    return out


def _edge_forbidden(from_class, to_class, kind):
    """Whether the pair breaks the rule whatever row stands: the judgement of `problems` without rows."""
    if from_class == WIRE:
        return True
    if from_class == RIG:
        return to_class not in (WIRE, RIG) or kind == PRODUCTION
    if to_class in (WIRE, RIG):
        return True
    if to_class == WIRING:
        return from_class != WIRING
    if from_class == WIRING:
        return False
    if to_class == FOR_TESTS:
        return kind != TEST_ONLY
    if from_class == FOR_TESTS:
        if kind == PRODUCTION:
            return True
        return to_class not in (LEAF, FOR_TESTS)
    if from_class == LEAF:
        return to_class != LEAF
    if from_class == INTERFACE:
        return to_class not in (LEAF, INTERFACE)
    if from_class == DEEP:
        return to_class not in (LEAF, INTERFACE)
    return False
