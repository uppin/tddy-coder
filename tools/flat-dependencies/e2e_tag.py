"""Which tests carry the tag `e2e`, and which have to: exactly those of the packages with the class `e2e_rig`.

CI runs a tagged test when a program it starts changed (scripts/bazel-affected.ts). A test elsewhere links the code it
tests, so it is an integration test, whatever its name says. Python 3.9+ standard library only.
"""

from __future__ import annotations

import json

from graph import crate_of
from guard import CLASSES_FILE, RIG

TAG = "e2e"


def _tags_of(rule):
    for attribute in rule.get("attribute", []):
        if attribute.get("name") == "tags":
            return set(attribute.get("stringListValue", []))
    return set()


def tags_of_tests(lines):
    """{label: its tags} for every test below packages/, from Bazel's rules as graph.py reads them."""
    rules = [json.loads(line)["rule"] for line in lines]
    return {
        rule["name"]: _tags_of(rule)
        for rule in rules
        if rule.get("ruleClass", "").endswith("_test") and crate_of(rule["name"]) is not None
    }


def e2e_tag_problems(tests, class_rows):
    """Every test whose tag and class do not agree, one text each. `tests` is what `tags_of_tests` gives."""
    rigs = {package for package, class_ in class_rows if class_ == RIG}
    out = []
    for label, tags in sorted(tests.items()):
        package = crate_of(label)
        if package in rigs and TAG not in tags:
            out.append(
                "%s has no tag `%s`, so CI does not run it when a program it starts changed. Set `e2e_rig = True` on "
                "the tddy_rust_crate of %s." % (label, TAG, package)
            )
        if package not in rigs and TAG in tags:
            out.append(
                "%s has the tag `%s`, and %s is no e2e rig in %s. Take the tag away: a test that links the code it "
                "tests is an integration test." % (label, TAG, package, CLASSES_FILE)
            )
    return out
