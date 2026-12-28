"""The web packages under Bazel.

`tddy_web_package` declares the targets of one JavaScript package:

- `:types` type-checks the production sources into `.d.ts` and nothing else: a type error fails the
  build, and the declarations are what a package that imports this one compiles against.
- `:declarations` adds the `package.json` to them. It is what a package that uses this one finds in
  its `node_modules`: Bazel links it there, so the compiler gets no other file of this package.
- `:code` holds the sources, the styles and a `package.json` whose exports carry a `types` entry per
  TypeScript file, the way a consumer of the compiled package sees it.
- `:unit` runs the package's tests with the pinned bun and without Node. It writes JUnit XML to
  `XML_OUTPUT_FILE`, and fails when one of the package's test files did not run.

Every target carries the tag `web`, which the Rust checks leave out and the `Web tests` check selects.
"""

load("@aspect_rules_js//js:defs.bzl", "js_library")
load("@aspect_rules_js//js:libs.bzl", "js_lib_helpers")
load("@aspect_rules_js//js:providers.bzl", "JsInfo")
load("@npm//:defs.bzl", "npm_link_all_packages")
load("@aspect_rules_ts//ts:defs.bzl", "ts_project")

# The pinned bun of the execution platform (MODULE.bazel pins the four archives by checksum).
_BUN = select({
    "//bazel:linux_x86_64": "@bun_linux_x64//:bun",
    "//bazel:linux_aarch64": "@bun_linux_aarch64//:bun",
    "//bazel:macos_x86_64": "@bun_darwin_x64//:bun",
    "//bazel:macos_aarch64": "@bun_darwin_aarch64//:bun",
})

# The compiler options the sources type-check with: the ones the packages' tsconfig.json holds, with
# the ambient types of the test runner left out, which the production sources never touch.
_TYPESCRIPT = {
    "compilerOptions": {
        "esModuleInterop": True,
        "isolatedModules": True,
        "jsx": "react-jsx",
        "lib": ["ES2022", "DOM", "DOM.Iterable"],
        "module": "ESNext",
        "moduleResolution": "bundler",
        "skipLibCheck": True,
        "strict": True,
        "target": "ES2022",
        "types": [],
    },
}

def _package_json_impl(ctx):
    out = ctx.actions.declare_file("package.json")
    ctx.actions.run(
        arguments = ["-e", _TYPES_EXPORTS],
        env = {
            "PACKAGE_JSON": ctx.file.src.path,
            "TYPES_PACKAGE_JSON": out.path,
        },
        executable = ctx.executable.bun,
        inputs = [ctx.file.src],
        mnemonic = "TypesPackageJson",
        outputs = [out],
        progress_message = "Writing %s package.json with types exports" % ctx.label,
    )
    return [DefaultInfo(files = depset([out]))]

# Bazel's copy of the package manifest: every export of a TypeScript file carries the `types` entry
# a consumer reads first, and the manifest's own `types` goes, for the same reason.
_TYPES_EXPORTS = """
const manifest = JSON.parse(await Bun.file(process.env.PACKAGE_JSON).text());
const exports = {};
for (const [name, served] of Object.entries(manifest.exports ?? {})) {
  exports[name] =
    typeof served === "string" && /\\.tsx?$/.test(served)
      ? { types: served.replace(/\\.tsx?$/, ".d.ts"), default: served }
      : served;
}
manifest.exports = exports;
delete manifest.types;
await Bun.write(process.env.TYPES_PACKAGE_JSON, JSON.stringify(manifest, null, 2) + "\\n");
"""

web_package_json = rule(
    implementation = _package_json_impl,
    attrs = {
        "src": attr.label(allow_single_file = True, mandatory = True),
        "bun": attr.label(cfg = "exec", executable = True, allow_single_file = True),
    },
)

def _unit_impl(ctx):
    runner = ctx.actions.declare_file(ctx.label.name + ".sh")
    package_prefix = ctx.label.package + "/"
    # The files the runner accounts for: the test files, whose suite the report names. The helpers
    # they preload (test-utils) run inside them, and the report holds no suite of their own.
    suites = [
        file.short_path.removeprefix(package_prefix)
        for file in ctx.files.tests
        if file.short_path.endswith(".test.ts") or file.short_path.endswith(".test.tsx")
    ]
    ctx.actions.expand_template(
        is_executable = True,
        output = runner,
        substitutions = {
            "{BUN}": ctx.executable.bun.short_path,
            "{PACKAGE}": ctx.label.package,
            "{TEST_FILES}": " ".join(suites),
        },
        template = ctx.file._runner,
    )
    # The code of the packages, without the declarations: a test runs, and does not compile.
    code = js_lib_helpers.gather_files_from_js_infos(
        targets = ctx.attr.data,
        include_sources = True,
        include_transitive_sources = True,
        include_types = False,
        include_transitive_types = False,
        include_npm_sources = True,
    )
    runfiles = ctx.runfiles(files = [ctx.executable.bun, ctx.file.test_each], transitive_files = code)
    for data in ctx.attr.data:
        runfiles = runfiles.merge(data[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = runner, runfiles = runfiles)]

_bun_test = rule(
    implementation = _unit_impl,
    test = True,
    attrs = {
        "data": attr.label_list(providers = [JsInfo]),
        "test_each": attr.label(default = "//:scripts/test-each.ts", allow_single_file = True),
        "tests": attr.label_list(allow_files = True),
        "bun": attr.label(cfg = "exec", executable = True, allow_single_file = True),
        "_runner": attr.label(default = "//bazel:bun_test.sh.tpl", allow_single_file = True),
    },
)

def tddy_web_package(name, deps = [], npm_deps = [], test_deps = [], npm_test_deps = [], test_data = []):
    """Declares the targets of one web package: `:types`, `:code` and `:unit`. Each carries the tag `web`.

    Args:
      name: the package's name in `package.json`.
      deps: the web packages it uses, by label of their package; it compiles against their `:types`.
      npm_deps: the npm packages its code uses.
      test_deps: the web packages only its tests use, by label of their package.
      npm_test_deps: the npm packages only its tests use.
      test_data: files its tests read that are outside the package.
    """
    npm_link_all_packages(name = "node_modules")
    web_package_json(name = "package_json", src = "package.json", bun = _BUN, tags = ["web"])

    npm = [":node_modules/" + dep for dep in npm_deps]
    # The link of another web package is its build directory. It holds the declarations, and the code
    # only where a target depends on `:code` as well.
    links = [":node_modules/" + native.package_relative_label(dep).package.removeprefix("packages/") for dep in deps]
    only_tests = ["src/**/*.test.ts", "src/**/*.test.tsx", "src/test-utils/**"]
    sources = native.glob(
        ["src/**/*.ts", "src/**/*.tsx"],
        exclude = only_tests + ["src/**/*.stories.ts", "src/**/*.stories.tsx"],
        allow_empty = True,
    )

    ts_project(
        name = "types",
        srcs = sources,
        declaration = True,
        emit_declaration_only = True,
        supports_workers = 0,
        tags = ["web"],
        tsconfig = _TYPESCRIPT,
        visibility = ["//visibility:public"],
        deps = links + npm,
    )

    js_library(
        name = "declarations",
        srcs = [":package_json"],
        tags = ["web"],
        visibility = ["//visibility:public"],
        deps = [":types"],
    )

    js_library(
        name = "code",
        srcs = sources + native.glob(["src/**/*.css"], allow_empty = True) + [":package_json"],
        tags = ["web"],
        visibility = ["//visibility:public"],
        deps = [dep + ":code" for dep in deps] + links + npm,
    )

    # The tests, and what only they need, so that `:code` does not hand it to the packages that use this
    # one. A `js_library` copies its files next to the package's node_modules. bun looks for a package
    # there, and not beside the file in the checkout, where only `bun install` puts one.
    tests = native.glob(only_tests + ["test-utils/**"], allow_empty = True)
    js_library(
        name = "unit_code",
        testonly = True,
        srcs = tests + native.glob(["bunfig.toml"], allow_empty = True),
        data = test_data,
        tags = ["web"],
        deps = [dep + ":code" for dep in test_deps] + [":node_modules/" + dep for dep in npm_test_deps],
    )

    _bun_test(
        name = "unit",
        bun = _BUN,
        data = [":code", ":unit_code"],
        tags = ["web"],
        tests = tests,
    )
