"""Compares the dependencies between the targets of packages/ with docs/dev/guides/flat-dependencies.md.

`edges` (graph.py) reads what Bazel says (the `genquery` //:flat_dependency_rules), `classes` and `allowlist` read
crates.json and the row files of allowlist/, and `problems` says in plain words what breaks the rule and what to do
about it. Ported from tinker-studio `tools/flat-dependencies/guard.py`. Python 3.9+ standard library only.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import NamedTuple, Optional, Tuple

from graph import API, PRODUCTION, TEST_ONLY, by_crate, crate_of, edges, members, node_of, reached_from

POLICY = "docs/dev/guides/flat-dependencies.md"
CLASSES_FILE = "tools/flat-dependencies/crates.json"
ALLOWLIST_DIRECTORY = "tools/flat-dependencies/allowlist"
LOCK = "LOCKED_ROWS in tools/flat-dependencies/guard_test.py"

LEAF, INTERFACE, DEEP, WIRING = "library or contract", "interface", "deep module", "wiring node"
FOR_TESTS = "library for tests"
WIRE, RIG = "wire-protocol target", "e2e rig"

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
KINDS = {"P": PRODUCTION, "T": TEST_ONLY}
# Targets outside packages/ that hold no code: texts and files (the root package, //docs) and tools.
TEXTS = ("//:", "//docs/")
TOOLS = ("//bazel:protoc", "//bazel:ripgrep", "//bazel:rust-analyzer", "//bazel:zsh")
# The dashboard bundle: files a wiring node embeds or serves. The packages it is made from are read by
# //tools/web-dependencies, not here.
WEB_BUNDLE = "//packages/tddy-web:dist"


class Allowed(NamedTuple):
    """A row of the allowlist. `waits_for` names the open pull request that brings a crate of the edge onto Bazel."""

    row: str
    kind: str
    edge: Tuple[str, str]
    waits_for: Optional[str] = None


def classes(config):
    """[(package, class)] of crates.json, the package by its path below packages/; the class is None when its word
    is unknown."""
    rows = []
    for _, row in config["crates"].items():
        path = row.get("path", "")
        package = path[len("packages/") :] if path.startswith("packages/") else path
        rows.append((package, CLASS_WORDS.get(row.get("class"))))
    return rows


def row_files(directory):
    """The rows of the allowlist directory, one file per row: every *.json in it, sorted by its row, the README
    ignored. A file whose name is not its row's is an error."""
    rows = []
    for path in sorted(Path(directory).glob("*.json")):
        row = json.loads(path.read_text(encoding="utf-8"))
        if path.name != row["row"] + ".json":
            raise ValueError(
                "%s holds the row %s: a row file is named after its row, %s.json" % (path, row["row"], row["row"])
            )
        rows.append(row)
    return {"rows": rows}


def allowlist(config):
    """The rows that `row_files` read as `Allowed`, the kind by the letter of the row."""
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


def _keeps_out_of_a_rig(from_class, to_class, kind):
    """Whether the edge leads to a rig or its wire protocol and may not: only a rig may depend on them, and the
    tests of a wiring node on a rig."""
    if to_class not in (WIRE, RIG) or from_class == RIG:
        return False
    return not (to_class == RIG and from_class == WIRING and kind == TEST_ONLY)


def _holds(from_class, to_class, kind):
    """Whether a row may hold the edge: no row may hold an edge from a library, a contract, a library
    for tests or an interface to an implementation, an edge from a deep module to a wiring node, an
    edge of a program or library to a library for tests, any edge of a wire-protocol target, an edge of
    an e2e rig that is not testonly or leads to anything but a wire-protocol target or a rig, or an edge
    to either that `_keeps_out_of_a_rig`."""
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
    return not _keeps_out_of_a_rig(from_class, to_class, kind)


def problems(crates, found, class_rows, allowed_rows, may_stay, cargo_members=frozenset()):
    """What breaks the policy, one text each. Empty when all is well.

    `crates` are the packages Bazel has, `cargo_members` those of the Cargo workspace (a crate not on Bazel yet
    has a row too), and `may_stay` the frozen lock LOCKED_ROWS of guard_test.py: {(row, from, to)}.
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
                        "and of //docs and the tools //bazel:protoc, //bazel:ripgrep, //bazel:rust-analyzer and //bazel:zsh." % (source, target)
                    )
            continue
        from_crate = from_node.split(":")[0]
        to_crate = to_node.split(":")[0]
        if all(target == WEB_BUNDLE for _, target in target_edges):
            if first.get(from_crate) != WIRING:
                out.append("%s -> %s: Only a wiring node may embed the web bundle (%s § The guard)." % (*target_edges[0], POLICY))
            continue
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
        elif _keeps_out_of_a_rig(from_class, to_class, kind):
            forbidden = (
                "%s (%s) depends on %s (%s)%s Only an e2e rig may depend on an e2e rig or its wire protocol. The tests "
                "of a wiring node may use a rig."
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
        if _keeps_out_of_a_rig(from_class, to_class, row.kind):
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
            "%s of the allowlist permits no edge. Delete the row file %s/%s.json."
            % (row.row, ALLOWLIST_DIRECTORY, row.row)
        )

    for row in allowed_rows:
        if (row.row, row.edge[0], row.edge[1]) not in may_stay:
            out.append(
                "The list may only shrink: %s (%s -> %s) is on the allowlist but not in %s. A new "
                "row is forbidden; cut the edge instead." % (row.row, row.edge[0], row.edge[1], LOCK)
            )
    return out


def _edge_forbidden(from_class, to_class, kind):
    """Whether the pair breaks the rule whatever row stands: the judgement of `problems` without rows."""
    if from_class == WIRE:
        return True
    if from_class == RIG:
        return to_class not in (WIRE, RIG) or kind == PRODUCTION
    if to_class in (WIRE, RIG):
        return _keeps_out_of_a_rig(from_class, to_class, kind)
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
