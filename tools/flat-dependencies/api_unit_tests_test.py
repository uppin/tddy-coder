"""Every `:api` part of the repository has a unit test target, and the check on small graphs."""

from __future__ import annotations

import json
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(os.path.abspath(__file__)).parent))

from api_unit_tests import apis_without_unit_tests  # noqa: E402

AN_API = "//packages/tddy-one/api:api"


def rule(name, kind, *inputs):
    return json.dumps({"rule": {"name": name, "ruleClass": kind, "ruleInput": list(inputs)}})


class Repository(unittest.TestCase):
    def test_every_api_part_has_a_unit_test_target(self):
        lines = Path(os.environ["RULES"]).read_text().splitlines()

        self.assertTrue(any('/api:api"' in line for line in lines), "the query reads no `:api` part")
        self.assertEqual(apis_without_unit_tests(lines), [], "declare them with tddy_rust_api (bazel/rust.bzl)")


class Check(unittest.TestCase):
    def test_an_api_that_a_unit_test_compiles_is_no_problem(self):
        lines = [rule(AN_API, "rust_library"), rule("//packages/tddy-one/api:api-unit", "rust_test", AN_API)]

        self.assertEqual(apis_without_unit_tests(lines), [])

    def test_an_api_without_one_is_named(self):
        self.assertEqual(apis_without_unit_tests([rule(AN_API, "rust_library")]), [AN_API])

    def test_a_test_of_another_package_that_uses_the_api_does_not_count(self):
        lines = [rule(AN_API, "rust_library"), rule("//packages/tddy-one:tddy-one-unit", "rust_test", AN_API)]

        self.assertEqual(apis_without_unit_tests(lines), [AN_API])

    def test_a_library_that_is_no_api_is_left_alone(self):
        self.assertEqual(apis_without_unit_tests([rule("//packages/tddy-one:tddy-one", "rust_library")]), [])


if __name__ == "__main__":
    unittest.main()
