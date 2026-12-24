"""Counts the lines of Rust code of every package, as docs/dev/guides/flat-dependencies.md § Size means them:
without blank lines and comments, and apart from tests.

    python3 tools/flat-dependencies/lines.py [<commit>] [<text that the package contains>...]

Without a commit it counts the files that Git knows in the working tree. A package is a directory below
`packages/` with a `Cargo.toml` or a `BUILD.bazel`; the sources of its `api/` are those of its target `:api`.

Ported from tinker-studio `tools/flat-dependencies/lines.py`. Python 3.9+ standard library only.
"""

import pathlib
import re
import subprocess
import sys

LIMIT = 10_000
NEAR = 9_000
ROOT_FILES = ("Cargo.toml", "BUILD.bazel")


def count(path, text):
    """(production lines, test lines) of a file; the path is relative to its package."""
    production = tests = 0
    parts = path.split("/")
    all_tests = "src" not in parts or parts[-1] == "tests.rs" or "tests" in parts[:-1]
    in_tests = False
    lines = [line.rstrip() for line in text.split("\n") if line.strip() and not line.lstrip().startswith("//")]
    for number, line in enumerate(lines):
        # rustfmt puts the brace that ends a module where the module starts.
        following = lines[number + 1] if number + 1 < len(lines) else ""
        starts = line == "#[cfg(test)]" and re.match(r"(pub.* )?mod \w+", following)
        if starts or in_tests or all_tests:
            tests += 1
        else:
            production += 1
        in_tests = bool(starts) or in_tests and line != "}" and not re.match(r"(pub.* )?mod \w+;", line)
    return production, tests


def packages(files):
    """{package: (production, tests)}. The sources in `api/` are those of the target `:api`: under Cargo
    they are a module of the package, under Bazel a target of their own."""
    roots = {str(pathlib.PurePosixPath(path).parent) for path in files if path.endswith(ROOT_FILES)}
    out = {}
    for path, text in files.items():
        root = next((str(p) for p in pathlib.PurePosixPath(path).parents if str(p) in roots), None)
        if not (path.endswith(".rs") and root):
            continue
        inside = path[len(root) + 1 :]
        if root.endswith("/api"):
            # packages/<crate>/api is a Bazel package of its own; its sources are src-less.
            name, inside = f"{root[: -len('/api')]}:api", f"src/{inside}"
        elif inside.startswith("api/"):
            name, inside = f"{root}:api", f"src/{inside[len('api/'):]}"
        else:
            name = root
        out[name] = tuple(map(sum, zip(out.get(name, (0, 0)), count(inside, text))))
    return out


def git(*arguments):
    return subprocess.run(["git", *arguments], check=True, capture_output=True, text=True).stdout


def files_of(commit):
    names = git("ls-tree", "-r", "--name-only", commit) if commit else git("ls-files")
    names = [name for name in names.splitlines() if name.startswith("packages/") and name.endswith((".rs", *ROOT_FILES))]
    if not commit:
        return {name: pathlib.Path(name).read_text() for name in names if pathlib.Path(name).exists()}
    return {name: git("show", f"{commit}:{name}") for name in names}


def main(arguments):
    commit = None
    if arguments and subprocess.run(["git", "rev-parse", "-q", "--verify", f"{arguments[0]}^{{commit}}"], capture_output=True).returncode == 0:
        commit, *arguments = arguments
    print("production    tests  package")
    for name, (production, tests) in sorted(packages(files_of(commit)).items(), key=lambda row: -max(row[1])):
        if all(text in name for text in arguments):
            over = "  over the limit" if max(production, tests) > LIMIT else "  near the limit" if production >= NEAR else ""
            print(f"{production:10}{tests:9}  {name}{over}")


if __name__ == "__main__":
    main(sys.argv[1:])
