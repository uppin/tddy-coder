"""The web packages under Bazel: declarations, code and unit tests of one package."""

def tddy_web_package(name, deps = [], npm_deps = [], test_deps = [], npm_test_deps = [], test_data = []):
    """Declares the targets of one web package. Each carries the tag `web`.

    `:types` holds the package's `.d.ts` files, `:code` its sources, and `:unit` runs its unit tests.

    Args:
      name: the package's name in `package.json`.
      deps: the web packages it uses, by label of their package; it compiles against their `:types`.
      npm_deps: the npm packages its code uses.
      test_deps: the web packages only its tests use, by label of their package.
      npm_test_deps: the npm packages only its tests use.
      test_data: files its tests read that are outside the package.
    """

    # TODO(npm-rules): implement
    fail("tddy_web_package is not implemented: " + name)
