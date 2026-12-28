"""The web packages of this repository against the dependency rule, and the rule on small graphs."""

from __future__ import annotations

import json
import os
import sys
import unittest
from pathlib import Path

HERE = Path(os.path.abspath(__file__)).parent
sys.path.insert(0, str(HERE))

import guard  # noqa: E402


def rule(name, kind, *inputs, testonly=False):
    attributes = [{"name": "testonly", "booleanValue": True}] if testonly else []
    return json.dumps(
        {"type": "RULE", "rule": {"name": name, "ruleClass": kind, "ruleInput": list(inputs), "attribute": attributes}}
    )


def a_web_package(name, *inputs):
    """The two targets every web package has; `inputs` are what its code depends on."""
    return [
        rule(f"//packages/{name}:types", "ts_project", *inputs),
        rule(f"//packages/{name}:code", "js_library", *inputs),
    ]


def files(variable):
    """The files an environment variable names, one for each list of packages."""
    return [Path(name) for name in os.environ[variable].split()]


class Repository(unittest.TestCase):
    def test_no_web_package_ships_with_a_dependency_on_anothers_code(self):
        lines = [line for file in files("RULES") for line in file.read_text().splitlines()]

        self.assertEqual(guard.problems(lines), [])

    def test_the_guard_reads_every_web_package(self):
        lines = [line for file in files("RULES") for line in file.read_text().splitlines()]
        with_bazel = [name for file in files("WEB_PACKAGES") for name in json.loads(file.read_text())]

        self.assertEqual(sorted(guard.web_packages(lines)), sorted(with_bazel))


class Rule(unittest.TestCase):
    def test_a_dependency_on_declarations_is_allowed(self):
        lines = a_web_package("tddy-ui-web") + a_web_package("tddy-chat-web", "//packages/tddy-ui-web:types")

        self.assertEqual(guard.problems(lines), [])

    def test_a_dependency_on_code_is_named_with_what_to_use_instead(self):
        lines = a_web_package("tddy-ui-web") + [
            rule("//packages/tddy-chat-web:types", "ts_project", "//packages/tddy-ui-web:code"),
        ]

        self.assertEqual(
            guard.problems(lines),
            [
                "//packages/tddy-chat-web:types depends on the code //packages/tddy-ui-web:code. "
                "Depend on //packages/tddy-ui-web:types."
            ],
        )

    def test_a_target_written_by_hand_is_judged_like_any_other(self):
        for target in ("//packages/tddy-ui-web:handmade", "//packages/tddy-ui-web:src/button.tsx"):
            with self.subTest(target):
                lines = a_web_package("tddy-ui-web") + a_web_package("tddy-chat-web") + [
                    rule("//packages/tddy-chat-web:shortcut", "filegroup", target),
                ]

                self.assertEqual(len(guard.problems(lines)), 1)

    def test_the_link_that_puts_a_package_in_node_modules_may_only_hold_its_declarations(self):
        """Every package reaches another one through such a link of the root package, so it is judged for all of them."""
        link = "//:.aspect_rules_js/node_modules/tddy-ui-web@0.0.0"
        for target, problems in (("//packages/tddy-ui-web:declarations", 0), ("//packages/tddy-ui-web:code", 1)):
            with self.subTest(target):
                lines = a_web_package("tddy-ui-web") + [rule(link, "npm_package_store_internal", target)]

                self.assertEqual(len(guard.problems(lines)), problems)

    def test_a_test_may_use_the_code_of_another_package(self):
        lines = a_web_package("tddy-ui-web") + a_web_package("tddy-chat-web") + [
            rule("//packages/tddy-chat-web:unit", "bun_test", "//packages/tddy-ui-web:code"),
            rule("//packages/tddy-chat-web:unit_code", "js_library", "//packages/tddy-ui-web:code", testonly=True),
        ]

        self.assertEqual(guard.problems(lines), [])

    def test_only_the_two_packages_that_make_bundles_may_use_code(self):
        self.assertEqual(guard.WIRING, {"tddy-web", "tddy-storybook"})
        for wiring in sorted(guard.WIRING):
            with self.subTest(wiring):
                lines = a_web_package("tddy-ui-web") + a_web_package(wiring, "//packages/tddy-ui-web:code")

                self.assertEqual(guard.problems(lines), [])

    def test_the_targets_of_one_package_may_use_each_other(self):
        lines = a_web_package("tddy-ui-web") + [
            rule("//packages/tddy-ui-web:all", "filegroup", "//packages/tddy-ui-web:code"),
        ]

        self.assertEqual(guard.problems(lines), [])

    def test_a_package_that_is_not_a_web_package_is_not_judged(self):
        lines = a_web_package("tddy-web") + [
            rule("//packages/tddy-desktop/src-tauri:app", "rust_binary", "//packages/tddy-web:dist"),
        ]

        self.assertEqual(guard.problems(lines), [])


if __name__ == "__main__":
    unittest.main()
