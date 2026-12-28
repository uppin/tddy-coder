"""The web packages under Bazel.

`tddy_web_package` declares the three targets of one JavaScript package:

- `:types` type-checks the production sources into `.d.ts` and nothing else: a type error fails the
  build, and the declarations are what a package that imports this one compiles against.
- `:code` holds the sources, the styles and a `package.json` whose exports carry a `types` entry per
  TypeScript file, the way a consumer of the compiled package sees it.
- `:unit` runs the package's tests with the pinned bun: no Node and no network, JUnit XML to
  `XML_OUTPUT_FILE`, and a run that misses one of the package's test files fails.

Every target carries the tag `web`, which the Rust checks leave out and the `Web tests` check selects.
"""

load("@aspect_rules_js//js:defs.bzl", "js_library")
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

# The target a `deps` entry names a web package by: `:types` for what compiles against it, `:code`
# for what runs it.
def _types_of(dep):
    label = str(dep)
    return label if ":" in label else label + ":types"

def _code_of(dep):
    label = str(dep)
    return label if ":" in label else label + ":code"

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
    runfiles = ctx.runfiles(files = [ctx.executable.bun, ctx.file.bunfig, ctx.file.test_each] + ctx.files.tests + ctx.files.sources)
    for data in ctx.attr.data:
        runfiles = runfiles.merge(data[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = runner, runfiles = runfiles)]

_bun_test = rule(
    implementation = _unit_impl,
    test = True,
    attrs = {
        "bunfig": attr.label(allow_single_file = True, mandatory = True),
        "data": attr.label_list(),
        "sources": attr.label_list(allow_files = True),
        "test_each": attr.label(default = "//:scripts/test-each.ts", allow_single_file = True),
        "tests": attr.label_list(allow_files = True),
        "bun": attr.label(cfg = "exec", executable = True, allow_single_file = True),
        "_runner": attr.label(default = "//bazel:bun_test.sh.tpl", allow_single_file = True),
    },
)

def tddy_web_package(name, npm_deps = [], deps = []):
    """The three targets of one web package.

    Args:
        name: the package's directory name; `:types`, `:code` and `:unit` are its targets.
        npm_deps: the npm packages the sources import, by name, resolved to this package's own
            node_modules.
        deps: the web packages the sources import, by label; `:types` compiles against their
            `:types`, never their `:code`.
    """
    npm_link_all_packages(name = "node_modules")
    web_package_json(name = "package_json", src = "package.json", bun = _BUN)

    # The production sources of the package: what its exports serve, without its tests, the helpers
    # only its tests preload, and its stories.
    production = native.glob(
        ["src/**/*.ts", "src/**/*.tsx"],
        exclude = [
            "src/**/*.test.ts",
            "src/**/*.test.tsx",
            "src/**/*.stories.ts",
            "src/**/*.stories.tsx",
            "src/test-utils/**",
        ],
        allow_empty = True,
    )
    # The sources of the tests: the test files, the helpers they sit beside, and the preload the
    # package's own bunfig.toml names.
    tests = native.glob(
        [
            "src/**/*.test.ts",
            "src/**/*.test.tsx",
            "src/test-utils/**",
            "test-utils/**",
        ],
        allow_empty = True,
    )

    ts_project(
        name = "types",
        srcs = production,
        declaration = True,
        deps = [_types_of(dep) for dep in deps] + [":node_modules/%s" % dep for dep in npm_deps],
        emit_declaration_only = True,
        supports_workers = 0,
        tags = ["web"],
        tsconfig = _TYPESCRIPT,
    )

    js_library(
        name = "code",
        srcs = production + native.glob(["src/**/*.css"], allow_empty = True) + [":package_json"],
        deps = [_code_of(dep) for dep in deps] + [":node_modules/%s" % dep for dep in npm_deps],
        tags = ["web"],
        visibility = ["//visibility:public"],
    )

    _bun_test(
        name = "unit",
        bun = _BUN,
        bunfig = "bunfig.toml",
        data = [":code"] + deps,
        sources = production,
        tags = ["web"],
        tests = tests,
    )
