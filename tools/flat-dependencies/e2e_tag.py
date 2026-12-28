"""Which tests carry the tag `e2e`, and which have to: exactly those of the packages with the class `e2e_rig`.

CI runs a tagged test when a program it starts changed (scripts/bazel-affected.ts). A test elsewhere links the code it
tests, so it is an integration test, whatever its name says. Python 3.9+ standard library only.
"""

from __future__ import annotations


def tags_of_tests(lines):
    """{label: its tags} for every test below packages/, from Bazel's rules as graph.py reads them."""
    raise NotImplementedError


def e2e_tag_problems(tests, class_rows):
    """Every test whose tag and class do not agree, one text each. `tests` is what `tags_of_tests` gives."""
    raise NotImplementedError
