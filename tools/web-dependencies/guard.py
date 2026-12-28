"""The dependency rule of the web packages, judged on Bazel's own rules.

What a web package ships depends on the type declarations (`:types`) of other web packages, never on
their code. Tests may use another package's code. The packages that make the bundles are the only
exception: they need the code to bundle it. Python 3.9+ standard library only.
"""

from __future__ import annotations

import json

# The packages that make a bundle of the others' code. The only exceptions, and there is no allowlist.
WIRING = frozenset({"tddy-web", "tddy-storybook"})

# The targets of another web package that a shipping target may name: the type declarations.
_DECLARATIONS = frozenset({"types", "declarations"})

# The rules that put a package into a node_modules directory. They name what the package holds.
_LINK_RULES = frozenset({"npm_package_store", "npm_package_store_internal"})


def web_packages(lines):
    """The packages directly below packages/ — the ones `tddy_web_package` builds targets for — from
    Bazel's `streamed_jsonproto` lines."""
    packages = set()
    for line in lines:
        rule = json.loads(line)["rule"]
        owner, _ = _split(rule["name"])
        if _is_web_package(owner):
            packages.add(owner.removeprefix("packages/"))
    return sorted(packages)


def _is_web_package(owner):
    """A package directly below packages/ is a web package; a part of one (`tddy-desktop/src-tauri`)
    and the root package are not."""
    return owner.startswith("packages/") and "/" not in owner.removeprefix("packages/")


def problems(lines):
    """One sentence for each target that breaks the rule: which target it is, what it uses, and what to use instead."""
    packages = set(web_packages(lines))
    found = []
    for line in lines:
        rule = json.loads(line)["rule"]
        name = rule["name"]
        owner, _ = _split(name)
        owner_package = owner.removeprefix("packages/") if _is_web_package(owner) else None
        for dep in rule.get("ruleInput", []):
            dep_owner, dep_target = _split(dep)
            if not _is_web_package(dep_owner):
                continue
            dep_package = dep_owner.removeprefix("packages/")
            if dep_package not in packages:
                continue
            if owner_package not in packages:
                # A node_modules link holds what the linked package makes of itself: its declarations.
                # A package that is not a web package (a Rust crate, the root) is nobody's business.
                if owner_package is None and rule["ruleClass"] in _LINK_RULES and dep_target != "declarations":
                    found.append(
                        f"The node_modules link {name} holds {dep}, which is not its declarations. "
                        f"Link //packages/{dep_package}:declarations."
                    )
                continue
            if dep_package == owner_package:
                continue
            if rule["ruleClass"].endswith("_test") or _is_testonly(rule) or owner_package in WIRING:
                continue
            if dep_target not in _DECLARATIONS:
                found.append(
                    f"{name} depends on the code {dep}. Depend on //packages/{dep_package}:types."
                )
    return found


def _split(label):
    """The package and the target of a label, without the `//`: `//a/b:c` is (`a/b`, `c`), `//a/b` is
    (`a/b`, `b`)."""
    without_scheme = label.removeprefix("//")
    if ":" in without_scheme:
        package, target = without_scheme.rsplit(":", 1)
        return package, target
    return without_scheme, without_scheme.rsplit("/", 1)[-1]


def _is_testonly(rule):
    return any(
        attribute.get("name") == "testonly" and attribute.get("booleanValue")
        for attribute in rule.get("attribute", [])
    )
