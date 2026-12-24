#!/usr/bin/env python3
"""Acceptance and unit tests for the flat-dependency policy guard.

Covers every rule in docs/dev/guides/flat-dependencies.md:
- 100% workspace crate classification coverage
- Allowed and forbidden edges across all 5 classes (library, testonly, interface, deep_module, wiring)
- Per-target enforcement inside a single Bazel package
- Shrink-only baseline allowlist (stale entry detection + no new entries)
- 10,000-line production and test package caps (and frozen legacy ceilings)
"""
from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Dict, List

# Ensure sibling guard.py is importable whether invoked directly or from Bazel runfiles.
_THIS_DIR = Path(__file__).resolve().parent
if str(_THIS_DIR) not in sys.path:
    sys.path.insert(0, str(_THIS_DIR))

import guard  # noqa: E402


def _a_rule(
    name: str,
    rule_class: str = "rust_library",
    deps: List[str] | None = None,
    proc_macro_deps: List[str] | None = None,
) -> Dict:
    """Build a streamed_jsonproto RULE object matching `bazel query --output=streamed_jsonproto`."""
    attrs = []
    if deps is not None:
        attrs.append({"name": "deps", "type": "LABEL_LIST", "stringListValue": list(deps)})
    if proc_macro_deps is not None:
        attrs.append(
            {
                "name": "proc_macro_deps",
                "type": "LABEL_LIST",
                "stringListValue": list(proc_macro_deps),
            }
        )
    return {
        "type": "RULE",
        "rule": {
            "name": name,
            "ruleClass": rule_class,
            "attribute": attrs,
        },
    }


def _sample_crates_config() -> Dict:
    return {
        "schema_version": 1,
        "classes": ["library", "testonly", "interface", "deep_module", "wiring"],
        "crates": {
            "tddy-fs": {"path": "packages/tddy-fs", "class": "library", "note": "leaf"},
            "tddy-alpha": {"path": "packages/tddy-alpha", "class": "deep_module", "note": "impl A"},
            "tddy-beta": {"path": "packages/tddy-beta", "class": "deep_module", "note": "impl B"},
            "tddy-app": {"path": "packages/tddy-app", "class": "wiring", "note": "root"},
            "tddy-testkit": {"path": "packages/tddy-testkit", "class": "testonly", "note": "tests"},
        },
        "target_overrides": {
            "//packages/tddy-beta:bin-tddy-beta": {
                "class": "wiring",
                "reason": "executable entrypoint wiring tddy-beta",
            }
        },
    }


def _empty_allowlist() -> Dict:
    return {
        "schema_version": 1,
        "max_prod_lines_default": 10000,
        "max_test_lines_default": 10000,
        "edge_violations": [],
        "size_caps": {},
    }


class FlatDependenciesGuardTest(unittest.TestCase):
    def test_rejects_unclassified_workspace_crate(self) -> None:
        # Given a workspace with a crate missing from crates.json
        crates_cfg = _sample_crates_config()
        members = [
            ("tddy-fs", "packages/tddy-fs"),
            ("tddy-alpha", "packages/tddy-alpha"),
            ("tddy-beta", "packages/tddy-beta"),
            ("tddy-app", "packages/tddy-app"),
            ("tddy-testkit", "packages/tddy-testkit"),
            ("tddy-unclassified", "packages/tddy-unclassified"),
        ]

        # When crate coverage is checked
        errors = guard.check_crate_coverage(members, crates_cfg)

        # Then the unclassified crate is reported
        self.assertTrue(
            any("tddy-unclassified" in err for err in errors),
            f"expected unclassified crate error, got: {errors}",
        )

    def test_allows_deep_module_depending_on_api_and_library(self) -> None:
        # Given a valid flat graph: deep_module -> library + other module's :api, and wiring joining both
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-fs:tddy-fs", deps=[]),
            _a_rule("//packages/tddy-alpha/api:api", deps=["//packages/tddy-fs:tddy-fs"]),
            _a_rule(
                "//packages/tddy-alpha:tddy-alpha",
                deps=["//packages/tddy-alpha/api:api", "//packages/tddy-fs:tddy-fs"],
            ),
            _a_rule(
                "//packages/tddy-beta:tddy-beta",
                deps=["//packages/tddy-alpha/api:api", "//packages/tddy-fs:tddy-fs"],
            ),
            _a_rule(
                "//packages/tddy-app:tddy-app",
                deps=["//packages/tddy-alpha:tddy-alpha", "//packages/tddy-beta:tddy-beta"],
            ),
        ]

        # When the graph is checked with an empty allowlist
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then zero violations are reported
        self.assertEqual(errors, [])

    def test_rejects_unallowlisted_deep_module_to_deep_module_edge(self) -> None:
        # Given deep_module tddy-beta depending directly on deep_module tddy-alpha
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=[]),
            _a_rule("//packages/tddy-beta:tddy-beta", deps=["//packages/tddy-alpha:tddy-alpha"]),
        ]

        # When the graph is checked
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the impl-to-impl edge is rejected naming both targets
        self.assertEqual(len(errors), 1, f"expected 1 violation, got: {errors}")
        self.assertIn("//packages/tddy-beta:tddy-beta", errors[0])
        self.assertIn("//packages/tddy-alpha:tddy-alpha", errors[0])

    def test_rejects_intra_package_deep_module_to_deep_module_edge(self) -> None:
        # Given two non-api implementation targets inside the SAME Bazel package
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-alpha:helper_impl", deps=[]),
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=["//packages/tddy-alpha:helper_impl"]),
        ]

        # When the graph is checked (the rule holds per Bazel target, inside one package too)
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the intra-package impl-to-impl edge is rejected
        self.assertEqual(len(errors), 1, f"expected 1 intra-package violation, got: {errors}")
        self.assertIn("//packages/tddy-alpha:helper_impl", errors[0])

    def test_allows_intra_package_wiring_binary_override(self) -> None:
        # Given a deep_module package whose bin-* target is explicitly classified as `wiring`
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-alpha/api:api", deps=[]),
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=["//packages/tddy-alpha/api:api"]),
            _a_rule("//packages/tddy-beta:tddy-beta", deps=["//packages/tddy-alpha/api:api"]),
            _a_rule(
                "//packages/tddy-beta:bin-tddy-beta",
                rule_class="rust_binary",
                deps=["//packages/tddy-beta:tddy-beta", "//packages/tddy-alpha:tddy-alpha"],
            ),
        ]

        # When checked
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the wiring binary may join implementations while the library stays flat
        self.assertEqual(errors, [])

    def test_rejects_interface_depending_on_deep_module(self) -> None:
        # Given an :api interface target reaching into a deep_module implementation
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=[]),
            _a_rule("//packages/tddy-beta/api:api", deps=["//packages/tddy-alpha:tddy-alpha"]),
        ]

        # When checked
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the interface -> deep_module violation is rejected
        self.assertEqual(len(errors), 1, f"expected 1 interface violation, got: {errors}")
        self.assertIn("//packages/tddy-beta/api:api", errors[0])

    def test_rejects_library_depending_on_deep_module(self) -> None:
        # Given a leaf library depending on a deep_module
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=[]),
            _a_rule("//packages/tddy-fs:tddy-fs", deps=["//packages/tddy-alpha:tddy-alpha"]),
        ]

        # When checked
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the library -> deep_module violation is rejected
        self.assertEqual(len(errors), 1, f"expected 1 library violation, got: {errors}")
        self.assertIn("//packages/tddy-fs:tddy-fs", errors[0])

    def test_rejects_production_depending_on_testonly(self) -> None:
        # Given a wiring or deep_module target depending on a testonly library
        crates_cfg = _sample_crates_config()
        rules = [
            _a_rule("//packages/tddy-testkit:tddy-testkit", deps=[]),
            _a_rule("//packages/tddy-app:tddy-app", deps=["//packages/tddy-testkit:tddy-testkit"]),
        ]

        # When checked
        errors = guard.check_graph_edges(rules, crates_cfg, _empty_allowlist())

        # Then the production -> testonly violation is rejected
        self.assertEqual(len(errors), 1, f"expected 1 testonly violation, got: {errors}")
        self.assertIn("//packages/tddy-testkit:tddy-testkit", errors[0])

    def test_allows_baseline_allowlisted_edge_and_rejects_stale_allowlist_entry(self) -> None:
        # Given a baseline allowlist with one active violation and one already-resolved stale entry
        crates_cfg = _sample_crates_config()
        allowlist = _empty_allowlist()
        allowlist["edge_violations"] = [
            {"from": "//packages/tddy-beta:tddy-beta", "to": "//packages/tddy-alpha:tddy-alpha"},
            {"from": "//packages/tddy-alpha:tddy-alpha", "to": "//packages/tddy-beta:tddy-beta"},
        ]
        rules = [
            _a_rule("//packages/tddy-alpha:tddy-alpha", deps=[]),
            _a_rule("//packages/tddy-beta:tddy-beta", deps=["//packages/tddy-alpha:tddy-alpha"]),
        ]

        # When checked
        errors = guard.check_graph_edges(rules, crates_cfg, allowlist)

        # Then the active allowlisted edge is accepted, and the stale entry fails so the allowlist shrinks
        self.assertEqual(len(errors), 1, f"expected 1 stale-allowlist error, got: {errors}")
        self.assertIn("stale", errors[0].lower())
        self.assertIn("//packages/tddy-alpha:tddy-alpha", errors[0])

    def test_rejects_new_allowlist_entry_against_base_allowlist(self) -> None:
        # Given a base allowlist and a candidate allowlist that adds a new edge entry
        base = _empty_allowlist()
        candidate = _empty_allowlist()
        candidate["edge_violations"] = [
            {"from": "//packages/tddy-beta:tddy-beta", "to": "//packages/tddy-alpha:tddy-alpha"}
        ]

        # When shrink-only compliance is checked
        errors = guard.check_allowlist_shrink_only(base, candidate)

        # Then the newly added allowlist entry is rejected
        self.assertEqual(len(errors), 1, f"expected 1 shrink-only error, got: {errors}")
        self.assertIn("//packages/tddy-beta:tddy-beta", errors[0])

    def test_rejects_package_exceeding_10000_prod_or_test_lines(self) -> None:
        # Given a package over 10,000 production lines and another over 10,000 test lines
        measured = {
            "tddy-fs": (1200, 800),
            "tddy-alpha": (10001, 500),
            "tddy-beta": (500, 10001),
        }

        # When size caps are checked with an empty ceiling allowlist
        errors = guard.check_size_caps(measured, _empty_allowlist())

        # Then both over-budget packages are rejected
        self.assertEqual(len(errors), 2, f"expected 2 size-cap errors, got: {errors}")
        joined = "\n".join(errors)
        self.assertIn("tddy-alpha", joined)
        self.assertIn("tddy-beta", joined)

    def test_rejects_grandfathered_package_growing_or_stale_size_cap(self) -> None:
        # Given two grandfathered packages: one grew by 1 line past its ceiling, one shrank <= 10,000
        allowlist = _empty_allowlist()
        allowlist["size_caps"] = {
            "tddy-alpha": {"max_prod_lines": 15000, "max_test_lines": 10000},
            "tddy-beta": {"max_prod_lines": 12000, "max_test_lines": 10000},
        }
        measured = {
            "tddy-alpha": (15001, 2000),
            "tddy-beta": (9900, 3000),
        }

        # When size caps are checked
        errors = guard.check_size_caps(measured, allowlist)

        # Then both the grown ceiling and the now-stale ceiling fail
        self.assertEqual(len(errors), 2, f"expected 2 ceiling errors, got: {errors}")
        self.assertTrue(any("tddy-alpha" in e for e in errors))
        self.assertTrue(any("tddy-beta" in e and "stale" in e.lower() for e in errors))

    def test_workspace_tables_are_well_formed_json(self) -> None:
        # Given the committed crates.json and allowlist.json beside guard.py
        crates = json.loads((_THIS_DIR / "crates.json").read_text(encoding="utf-8"))
        allowlist = json.loads((_THIS_DIR / "allowlist.json").read_text(encoding="utf-8"))

        # Then both load cleanly with expected schema versions and 136 classified crates
        self.assertEqual(crates["schema_version"], 1)
        self.assertEqual(allowlist["schema_version"], 1)
        self.assertEqual(len(crates["crates"]), 136)


if __name__ == "__main__":
    unittest.main()
