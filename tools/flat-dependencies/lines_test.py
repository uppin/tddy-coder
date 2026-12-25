import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(os.path.abspath(__file__)).parent))

import lines  # noqa: E402


class Counting(unittest.TestCase):
    def test_blank_lines_and_comments_do_not_count(self):
        self.assertEqual(lines.count("src/lib.rs", "//! What it is.\n\nfn a() {\n    // why\n    b(); // so\n}\n"), (3, 0))

    def test_a_test_module_in_a_source_file_counts_as_tests(self):
        text = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn b() {}\n}\n\nfn c() {}\n"

        self.assertEqual(lines.count("src/lib.rs", text), (2, 5))

    def test_a_test_module_in_a_file_of_its_own_counts_where_it_is_declared_and_there(self):
        self.assertEqual(lines.count("src/lib.rs", "fn a() {}\n#[cfg(test)]\nmod tests;\n"), (1, 2))
        self.assertEqual(lines.count("src/a/tests.rs", "fn b() {}\n"), (0, 1))
        self.assertEqual(lines.count("src/tests/a.rs", "fn b() {}\n"), (0, 1))

    def test_everything_under_tests_counts_as_tests(self):
        self.assertEqual(lines.count("tests/boundary/main.rs", "fn a() {}\n"), (0, 1))

    def test_a_package_inside_another_is_counted_on_its_own_and_its_api_apart(self):
        files = {
            "packages/tddy-a/Cargo.toml": "",
            "packages/tddy-a/src/lib.rs": "fn a() {}\n",
            "packages/tddy-a/api/BUILD.bazel": "",
            "packages/tddy-a/api/mod.rs": "pub trait Port {}\n",
            "packages/tddy-a/part/Cargo.toml": "",
            "packages/tddy-a/part/src/lib.rs": "fn b() {}\nfn c() {}\n",
        }

        self.assertEqual(
            lines.packages(files),
            {"packages/tddy-a": (1, 0), "packages/tddy-a:api": (1, 0), "packages/tddy-a/part": (2, 0)},
        )


if __name__ == "__main__":
    unittest.main()
