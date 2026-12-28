"""Which `:api` parts no unit test compiles. Their in-crate tests would run nowhere, and the lint would not see them.

Python 3.9+ standard library only.
"""

from __future__ import annotations

import json

from graph import API, node_of


def apis_without_unit_tests(lines):
    """The labels of the `:api` libraries without a `rust_test` in their package, from Bazel's rules as graph.py reads
    them. A test in another package takes the library too, but not the tests inside it."""
    rules = [json.loads(line)["rule"] for line in lines]
    apis = {
        rule["name"]
        for rule in rules
        if rule.get("ruleClass") == "rust_library" and (node_of(rule["name"]) or "").endswith(API)
    }
    tested = {
        label
        for rule in rules
        if rule.get("ruleClass") == "rust_test"
        for label in rule.get("ruleInput", [])
        if label.partition(":")[0] == rule["name"].partition(":")[0]
    }
    return sorted(apis - tested)
