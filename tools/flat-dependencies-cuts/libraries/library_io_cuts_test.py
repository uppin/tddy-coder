"""Pin test for Split PR 2: libraries and contracts do no I/O (flat-dependency policy).

Checks all 3 remaining forbidden ("no row may hold") library/contract -> deep_module edges
after tddy-log, tddy-graph, tddy-usage, and tddy-process-capture were reclassified as deep modules
in #1357. Reads Cargo.toml and live Bazel rules (via genquery :library_io_rules). Python 3.9+ stdlib only.

Run with:
    bazel test //tools/flat-dependencies-cuts/libraries:library_io_cuts_test
"""

from __future__ import annotations

import json
import os
import re
import unittest
from pathlib import Path


def repo_root() -> Path:
    cargo_toml = os.environ.get("WORKSPACE_CARGO_TOML")
    if cargo_toml:
        return Path(cargo_toml).resolve().parent
    return Path(__file__).resolve().parents[3]


def cargo_dep_sections(crate: str, target: str) -> list[str]:
    """Return every Cargo.toml section of `crate` that declares `target`."""
    path = repo_root() / "packages" / crate / "Cargo.toml"
    section = None
    found: list[str] = []
    dep_re = re.compile(r"^" + re.escape(target) + r"\s*=")
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            section = line.strip("[]").strip()
            continue
        if section and dep_re.match(line):
            found.append(section)
    return found


def load_bazel_edges() -> dict[tuple[str, str], list[tuple[str, str, str]]]:
    """Map (from_crate, to_crate) -> list of (kind, rule_name, input_label)."""
    rules_path = os.environ.get("RULES")
    if not rules_path:
        return {}
    edges: dict[tuple[str, str], list[tuple[str, str, str]]] = {}
    for raw in Path(rules_path).read_text(encoding="utf-8").splitlines():
        if not raw.strip():
            continue
        rec = json.loads(raw)
        if rec.get("type") != "RULE":
            continue
        rule = rec["rule"]
        name = rule["name"]
        if not name.startswith("//packages/"):
            continue
        fc = name[len("//packages/"):].split(":", 1)[0]
        if fc.endswith("/api"):
            fc = fc[:-4]
        is_testonly = any(a.get("name") == "testonly" and a.get("booleanValue") for a in rule.get("attribute", []))
        kind = "T" if (rule["ruleClass"].endswith("_test") or is_testonly) else "P"
        for inp in rule.get("ruleInput", []):
            if not inp.startswith("//packages/"):
                continue
            tc = inp[len("//packages/"):].split(":", 1)[0]
            if tc.endswith("/api"):
                tc = tc[:-4]
            if tc == fc:
                continue
            edges.setdefault((fc, tc), []).append((kind, name, inp))
    return edges


class LibraryIoCutsPin(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.bazel_edges = load_bazel_edges()

    def assert_edge_cut_everywhere(self, frm: str, to: str) -> None:
        """A library or contract must not depend on a deep module in production OR tests."""
        problems: list[str] = []
        sections = cargo_dep_sections(frm, to)
        if sections:
            problems.append(f"Cargo.toml of {frm} still names {to} in section(s): {', '.join(sections)}")

        bz = self.bazel_edges.get((frm, to), [])
        if bz:
            sample = "; ".join(f"{r} -> {inp} ({k})" for k, r, inp in bz[:4])
            problems.append(f"Bazel BUILD.bazel of {frm} still has edge to {to}: {sample}")

        if problems:
            self.fail(f"Forbidden library/contract edge {frm} -> {to} is not cut:\n  - " + "\n  - ".join(problems))

    # 1. tddy-limits (library) must not depend on tddy-fs (deep_module), even in tests
    def test_01_tddy_limits_does_not_depend_on_tddy_fs(self) -> None:
        self.assert_edge_cut_everywhere("tddy-limits", "tddy-fs")

    # 2. tddy-workflow (contract) must not depend on tddy-fs (deep_module), in production or tests
    def test_02_tddy_workflow_does_not_depend_on_tddy_fs(self) -> None:
        self.assert_edge_cut_everywhere("tddy-workflow", "tddy-fs")

    # 3. tddy-rpc (library) must not depend on tddy-metrics (deep_module), in production or tests
    def test_03_tddy_rpc_does_not_depend_on_tddy_metrics(self) -> None:
        self.assert_edge_cut_everywhere("tddy-rpc", "tddy-metrics")


if __name__ == "__main__":
    unittest.main()
