"""The dependency rule of the web packages, judged on Bazel's own rules.

What a web package ships depends on the type declarations (`:types`) of other web packages, never on
their code. Tests may use another package's code. The packages that make the bundles are the only
exception: they need the code to bundle it. Python 3.9+ standard library only.
"""

from __future__ import annotations

# The packages that make a bundle of the others' code. The only exceptions, and there is no allowlist.
WIRING = frozenset({"tddy-web", "tddy-storybook"})


def web_packages(lines):
    """The packages below packages/ that declare a `:types` target, from Bazel's `streamed_jsonproto` lines."""
    raise NotImplementedError  # TODO(library-packages): implement


def problems(lines):
    """One sentence for each target that breaks the rule: which target it is, what it uses, and what to use instead."""
    raise NotImplementedError  # TODO(library-packages): implement
