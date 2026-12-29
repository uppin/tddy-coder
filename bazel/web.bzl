"""The web packages under Bazel.

`tddy_web_package` declares the targets of one JavaScript package:

- `:types` type-checks the production sources into `.d.ts` and nothing else: a type error fails the
  build, and the declarations are what a package that imports this one compiles against.
- `:declarations` adds the `package.json` to them. It is what a package that uses this one finds in
  its `node_modules`: Bazel links it there, so the compiler gets no other file of this package.
- `:code` holds the sources, the styles and a `package.json` whose exports carry a `types` entry per
  TypeScript file, the way a consumer of the compiled package sees it. Only the two packages that
  bundle the others may depend on it.
- `:code_for_tests` is `:code` plus the `:code_for_tests` of every package in `deps`. It is
  `testonly`, so Bazel refuses it to anything that ships.
- `:types_tests` type-checks the tests, the helpers, the Cypress specs and the support files, with
  the ambient types the package's tsconfig names. It emits nothing another target uses. A package
  whose tests are not type-clean names its backlog entry with `tests_not_type_checked` and has no
  such target.
- `:types_configs`, which `tddy_component_tests` declares, type-checks the Cypress, Vite and
  Playwright config files of the package with the ambient types of Node, which they run in.
- `:unit` runs the package's tests with the pinned bun and without Node. It writes JUnit XML to
  `XML_OUTPUT_FILE`, and fails when one of the package's test files did not run.

`tddy_web_bundle` declares the bundle of one package that bundles the others (today only the
tddy-web dashboard). It runs Vite once, as one action with declared inputs, and gives one output
directory named after the target: `//packages/tddy-web:dist` is the dashboard the production desktop
app embeds and the releases ship. The build id is served by the driver (bazel/web-bundle-driver.mjs)
from a hash over the declared sources, so the same sources give the same bundle and two builds share
their results.

`tddy_storybook_bundle` declares the static Storybook of the package that holds the stories:
`//packages/tddy-storybook:static`, one action of that package's bundle/driver.mjs.

Every target carries the tag `web`, which the Rust checks leave out and the `Web tests` check selects.
"""

load("@aspect_rules_js//js:defs.bzl", "js_library")
load("@aspect_rules_js//js:libs.bzl", "js_binary_lib", "js_lib_helpers")
load("@aspect_rules_js//js:providers.bzl", "JsInfo")
load("@aspect_rules_cypress//cypress:defs.bzl", "cypress_module_test")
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

# The compiler options of the config files (`:types_configs`). They run in Node, so they get no
# browser library; bun's ambient types bring Node's with them.
_CONFIG_COMPILER_OPTIONS = dict(_TYPESCRIPT["compilerOptions"], lib = ["ES2022"], types = ["bun"])

# The npm package that holds each ambient type the tsconfig of a package names for its tests.
_TEST_TYPE_PACKAGES = {
    "bun": "@types/bun",
    "cypress": "cypress",
}

# The tags of a type check. The check `Web lint` builds every target that has `types`.
_TYPE_CHECK = ["web", "types"]

# The packages that bundle the code of the others. They are the only ones `:code` is visible to
# beside its own package.
_WIRING = ["//packages/tddy-storybook:__pkg__", "//packages/tddy-web:__pkg__"]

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

def _only_file(target):
    """The one file or directory a target makes, as a path from the root of the runfiles tree."""
    files = target[DefaultInfo].files.to_list()
    if len(files) != 1:
        fail("%s: a path of a test is one file or directory, and this target makes %d" % (target.label, len(files)))
    return files[0].short_path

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
    # What the tests read from outside the package, files or the code of another package, as files
    # under their own paths in the runfiles tree.
    reads = depset(ctx.files.reads, transitive = [
        js_lib_helpers.gather_files_from_js_infos(
            targets = [read for read in ctx.attr.reads if JsInfo in read],
            include_sources = True,
            include_transitive_sources = True,
            include_types = False,
            include_transitive_types = False,
            include_npm_sources = False,
        ),
    ])
    runfiles = ctx.runfiles(
        files = [ctx.executable.bun, ctx.file.test_each] + ctx.files.reads + ctx.files.paths,
        transitive_files = depset(transitive = [code, reads]),
    )
    for data in ctx.attr.data:
        runfiles = runfiles.merge(data[DefaultInfo].default_runfiles)
    # The runner starts the tests in the package's directory.
    to_root = "../" * len(ctx.label.package.split("/"))
    return [
        DefaultInfo(executable = runner, runfiles = runfiles),
        RunEnvironmentInfo(environment = {name: to_root + _only_file(target) for target, name in ctx.attr.paths.items()}),
    ]

_bun_test = rule(
    implementation = _unit_impl,
    test = True,
    attrs = {
        "data": attr.label_list(providers = [JsInfo]),
        "paths": attr.label_keyed_string_dict(allow_files = True),
        "reads": attr.label_list(allow_files = True),
        "test_each": attr.label(default = "//scripts:test-each.ts", allow_single_file = True),
        "tests": attr.label_list(allow_files = True),
        "bun": attr.label(cfg = "exec", executable = True, allow_single_file = True),
        "_runner": attr.label(default = "//bazel:bun_test.sh.tpl", allow_single_file = True),
    },
)

def _node_modules_link(dep):
    """The link target that puts a web package into this package's node_modules."""
    return ":node_modules/" + native.package_relative_label(dep).package.removeprefix("packages/")

def tddy_web_package(
        name,
        deps = [],
        npm_deps = [],
        test_deps = [],
        npm_test_deps = [],
        test_data = [],
        test_types = ["bun"],
        tests_not_type_checked = None,
        tests_not_in_tsconfig = False,
        dev_scripts = [],
        source_dirs = ["src", "scripts"],
        unit_paths = {},
        unit_tags = []):
    """Declares the targets of one web package: `:types`, `:code`, `:code_for_tests`, `:types_tests` and `:unit`. Each carries the tag `web`.

    Args:
      name: the package's name in `package.json`.
      deps: the web packages it uses, by label of their package; it compiles against their `:types`.
      npm_deps: the npm packages its code uses.
      test_deps: the web packages only its tests use, by label of their package.
      npm_test_deps: the npm packages only its tests use.
      test_data: what its tests read that is outside the package — files, or the code of another
        package (`:code_for_tests`) when a test reads that package's sources as files; the type
        check of the tests reads it too.
      test_types: the ambient types its tsconfig names for the tests; each maps to an npm package.
      tests_not_type_checked: the `docs/dev/todo/` record of a package whose tests are not type-clean
        today; it gets no `:types_tests`.
      tests_not_in_tsconfig: the package's tsconfig does not include its tests (they are not
        type-checked today), so it gets no `:types_tests`.
      dev_scripts: command-line tools of the package that a developer runs with bun. They ship with
        nothing and use bun's types, so they are type-checked with the tests.
      source_dirs: the folders of the production sources.
      unit_paths: what `:unit` finds by an environment variable, by variable name: the label of a
        target that makes one file or directory, such as a program or a bundle. The variable holds
        its path from the package's directory, where the tests run.
      unit_tags: further tags of `:unit`.
    """
    npm_link_all_packages(name = "node_modules")
    web_package_json(name = "package_json", src = "package.json", bun = _BUN, tags = ["web"])

    # The link of another web package is its build directory. It holds the declarations, and the code
    # only where a target depends on `:code` as well.
    links = [_node_modules_link(dep) for dep in deps]
    test_links = [_node_modules_link(dep) for dep in test_deps]
    only_tests = [
        "src/**/*.test.ts",
        "src/**/*.test.tsx",
        "src/test-utils/**",
        "scripts/**/*.test.ts",
        "scripts/**/*.test.tsx",
    ]
    sources = native.glob(
        [folder + "/**/*." + suffix for folder in source_dirs for suffix in ["ts", "tsx"]],
        exclude = only_tests + dev_scripts + ["src/**/*.stories.ts", "src/**/*.stories.tsx"],
        allow_empty = True,
    )

    ts_project(
        name = "types",
        srcs = sources,
        declaration = True,
        emit_declaration_only = True,
        supports_workers = 0,
        tags = _TYPE_CHECK,
        tsconfig = _TYPESCRIPT,
        visibility = ["//visibility:public"],
        deps = _without_duplicates(links + npm_links(npm_deps)),
    )

    js_library(
        name = "declarations",
        srcs = [":package_json"],
        tags = ["web"],
        visibility = ["//visibility:public"],
        deps = [":types"],
    )

    # The code, and what only the tests of the packages that use this one may reach: `:code` of the
    # packages in `deps` is for the bundlers alone, `:code_for_tests` is for tests. The tsconfig goes
    # with it: Vite reads the nearest tsconfig.json from every source file it compiles, and its
    # compiler options (the field semantics among them) change the output. Without it here, a bundle
    # built from the build tree compiles the sources differently than the checkout does.
    js_library(
        name = "code",
        srcs = sources + native.glob(["src/**/*.css", "tsconfig.json"], allow_empty = True) + [":package_json"],
        tags = ["web"],
        visibility = _WIRING,
        deps = _without_duplicates(links + npm_links(npm_deps)),
    )

    js_library(
        name = "code_for_tests",
        testonly = True,
        tags = ["web"],
        visibility = ["//visibility:public"],
        deps = [":code"] + [dep + ":code_for_tests" for dep in deps],
    )

    # The tests, and what only they need, so that `:code` does not hand it to the packages that use
    # this one. A `js_library` copies its files next to the package's node_modules. bun looks for a
    # package there, and not beside the file in the checkout, where only `bun install` puts one.
    tests = native.glob(only_tests + ["test-utils/**"], allow_empty = True)

    if tests_not_type_checked == None and not tests_not_in_tsconfig and tests:
        type_test_npm = npm_links(npm_deps + npm_test_deps + _npm_type_packages(test_types))
        _type_check(
            name = "types_tests",
            srcs = sources + tests + dev_scripts + native.glob(
                [
                    "src/**/*.stories.ts",
                    "src/**/*.stories.tsx",
                    "cypress/**/*.ts",
                    "cypress/**/*.tsx",
                    ".storybook/**/*.ts",
                    ".storybook/**/*.tsx",
                ],
                allow_empty = True,
            ),
            tsconfig = {"compilerOptions": _test_compiler_options(test_types)},
            deps = _without_duplicates(links + test_links + test_data + type_test_npm),
        )

    if not tests:
        return

    js_library(
        name = "unit_code",
        testonly = True,
        srcs = tests + native.glob(
            [
                "bunfig.toml",
                "cypress/**/*.ts",
                "cypress/**/*.tsx",
                # The Storybook's own test renders the stories with its preview.
                ".storybook/**/*.ts",
                ".storybook/**/*.tsx",
                "src/**/*.stories.ts",
                "src/**/*.stories.tsx",
            ],
            allow_empty = True,
        ),
        tags = ["web"],
        deps = _without_duplicates(npm_links(npm_test_deps) + test_links),
    )

    # The one way code of another package reaches a test: `:code_for_tests` of this package and of
    # the packages in `test_deps`.
    _bun_test(
        name = "unit",
        bun = _BUN,
        data = [":code_for_tests"] + [dep + ":code_for_tests" for dep in test_deps] + [":unit_code"],
        paths = {label: variable for variable, label in unit_paths.items()},
        reads = test_data,
        tags = ["web"] + unit_tags,
        tests = tests,
    )

# How many specs one group runs: measured on tddy-hosts-web (25 specs) as groups of 5, 10 and 25
# (docs/dev/guides/bazel.md, "The web packages"). scripts/web-component-groups.ts cuts the groups with
# the same number.
COMPONENT_GROUP_SIZE = 10

def _component_dep_name(dep):
    """The target name of a package label: `//packages/x` and `//packages/x:x` both give `x`."""
    return dep.split(":")[-1].split("/")[-1]

# What the `cypress:component` script of every package sets.
_COMPONENT_ENV = {
    "CYPRESS_DISABLE_REACT_COMPILER": "1",
    "ELECTRON_EXTRA_LAUNCH_ARGS": "--disable-gpu --no-sandbox",
}

def tddy_component_tests(name, deps = [], npm_deps = [], extra_npm = [], helpers = [], scripts = ["//scripts:vite-prebundle"], data = [], env = {}, tags = [], config_srcs = [], config_npm = []):
    """Declares one component test per group of the package's Cypress specs (`component-<n>`), and `:types_configs`.

    `:types_configs` type-checks `cypress.config.ts`, `vite.config.ts` and `config_srcs` with the
    ambient types of Node, which is what these files run in. It carries the tag `types`.

    One group is one Cypress process: it starts Vite and the browser once and runs the group's
    specs, each group through the driver bazel/web-component-driver.mjs. A group never mixes
    packages, so a change of one spec reruns one group. Every target carries the tags `web` and
    `component`; the check `Web tests` leaves them out (`--test_tag_filters=web,-component`).

    Args:
      name: the package's name, for documentation only; the targets are `component-<n>`.
      deps: the web packages whose code the specs reach, by label of their package.
      npm_deps: the npm packages the specs, the support files and the Vite config resolve.
      extra_npm: links of npm packages that a package in `deps` imports from its own sources and
        its `npm_deps` does not name, by label of the link, as `//packages/tddy-ui-web:node_modules/shadcn`.
      helpers: testonly targets of other packages that the specs import by a relative path, as
        labels, as `//packages/tddy-terminal-web:cypress_drivers`.
      scripts: the targets of `scripts/` that `vite.config.ts` imports; every Vite config imports
        scripts/vite-prebundle.
      data: further files the run reads, such as a program a spec's Cypress task starts.
      env: further environment of the test; `$(rootpath <label>)` names a file of `data`, relative
        to the root of the runfiles tree.
      tags: further tags of every group. With `requires-network` a group is not tagged
        `block-network`: it reaches a server outside its sandbox.
      config_srcs: further config files of the package, and what a config imports from the package
        by a relative path.
      config_npm: npm packages and web packages, by name, that only the configs import.
    """
    network = [] if "requires-network" in tags else ["block-network"]
    specs = sorted(native.glob(["cypress/component/**/*.cy.ts", "cypress/component/**/*.cy.tsx"], allow_empty = True))
    support = native.glob(["cypress/support/**"], allow_empty = True)
    configs = ["cypress.config.ts", "vite.config.ts", "tsconfig.json"]
    code = [":code_for_tests"] + [dep + ":code_for_tests" for dep in deps]
    # The link that puts a used package into this package's node_modules, where the specs and the
    # Vite config import it from. The link lives in this package; `npm_link_all_packages` in
    # tddy_web_package declared one for every web package of the workspace.
    links = [":node_modules/" + _component_dep_name(dep) for dep in deps]

    _type_check(
        name = "types_configs",
        srcs = ["cypress.config.ts", "vite.config.ts"] + config_srcs,
        tsconfig = {"compilerOptions": _CONFIG_COMPILER_OPTIONS},
        deps = _without_duplicates(links + scripts + npm_links(["cypress"] + npm_deps + config_npm) + ["//:node_modules/@types/bun"]),
    )

    for index in range(0, len(specs), COMPONENT_GROUP_SIZE):
        group = specs[index:index + COMPONENT_GROUP_SIZE]
        # The files reach the test through a library of their own: the tag `block-network` also
        # marks the copy actions of the target that carries it, which would then conflict with the
        # copies `:code` makes of the same files.
        files = "component-%d_files" % (index // COMPONENT_GROUP_SIZE + 1)
        js_library(
            name = files,
            srcs = group + support + configs,
            tags = ["web"],
            testonly = True,
        )
        cypress_module_test(
            name = "component-%d" % (index // COMPONENT_GROUP_SIZE + 1),
            runner = "//bazel:web-component-driver",
            cypress = ":node_modules/cypress",
            chdir = native.package_name(),
            # `cypress` is in `data` twice when the package names it in `npm_deps`: once as the
            # link, once as the program the test rule brings. A label list refuses duplicates.
            data = _without_duplicates([":" + files] + scripts + code + links + extra_npm + helpers + data + npm_links(npm_deps) + ["//bazel:bun", "//bazel:web-component-port"]),
            disable_sandbox = False,
            env = dict(
                dict(_COMPONENT_ENV, **env),
                COMPONENT_SPECS = " ".join([file.removeprefix(native.package_name() + "/") for file in group]),
                # The driver hands itself over to the pinned bun before it runs Cypress.
                COMPONENT_BUN = "$(location //bazel:bun)",
            ),
            # The bun of the runfiles tree: a file of an external repository, which rules_js would
            # otherwise insist on copying into this package's output tree.
            no_copy_to_bin = ["//bazel:bun"],
            tags = ["web", "component"] + network + tags,
            # A group runs Vite, the browser and its specs; ten of them take minutes.
            timeout = "long",
        )

def tddy_storybook_specs(name, specs, storybook, deps = [], npm_deps = []):
    """Declares one test that runs a package's end-to-end specs against the built Storybook.

    One Cypress process runs the specs, through the driver bazel/web-component-driver.mjs, which
    serves the Storybook on 127.0.0.1. The package's `cypress.storybook.config.ts` configures the run;
    list it in `config_srcs` of `tddy_component_tests` so that it is type-checked. The test carries
    the tags `web` and `component`, so it runs in the `Web test shard` jobs
    (scripts/web-component-groups.ts names it) and not in `Web tests`.

    Args:
      name: the target name.
      specs: the spec files, relative to the package.
      storybook: the `tddy_storybook_bundle` the specs visit. It is built by its own action, never in the test.
      deps: the web packages whose code the specs and the support files import, by label of their package.
      npm_deps: the npm packages they resolve, beside `cypress`.
    """

    # A library of their own, for the reason the component groups have one.
    files = name + "_files"
    js_library(
        name = files,
        srcs = specs + native.glob(["cypress/support/**"]) + ["cypress.storybook.config.ts", "tsconfig.json"],
        tags = ["web"],
        testonly = True,
    )
    cypress_module_test(
        name = name,
        runner = "//bazel:web-component-driver",
        cypress = ":node_modules/cypress",
        chdir = native.package_name(),
        data = _without_duplicates(
            [":" + files, ":code_for_tests", storybook, "//bazel:bun", "//bazel:web-component-port"] +
            [dep + ":code_for_tests" for dep in deps] +
            [":node_modules/" + _component_dep_name(dep) for dep in deps] +
            npm_links(npm_deps),
        ),
        disable_sandbox = False,
        env = {
            "COMPONENT_SPECS": " ".join(specs),
            "COMPONENT_BUN": "$(location //bazel:bun)",
            "ELECTRON_EXTRA_LAUNCH_ARGS": _COMPONENT_ENV["ELECTRON_EXTRA_LAUNCH_ARGS"],
            "STORYBOOK_STATIC": "$(rootpath %s)" % storybook,
        },
        no_copy_to_bin = ["//bazel:bun"],
        tags = ["web", "component", "block-network"],
        # A browser and its specs, on a runner that runs other tests beside it.
        timeout = "moderate",
    )

def _bundle_inputs(ctx):
    """The declared files of a bundle action."""

    # Everything the `:code` targets make and carry: the sources and declarations Vite reads, and
    # the node_modules they put next to them. A file under a node_modules directory is an npm or a
    # linked workspace package, not a source: it is an input of the action, and the build id does
    # not hash it — the lock pins its content, and a lock change is a change of the build, not of
    # the sources.
    return depset(ctx.files.srcs + list(ctx.files.code), transitive = [
        js_lib_helpers.gather_files_from_js_infos(
            targets = ctx.attr.code,
            include_sources = True,
            include_transitive_sources = True,
            include_types = False,
            include_transitive_types = False,
            include_npm_sources = True,
        ),
        depset(ctx.files.npm),
    ]).to_list()

def _web_bundle_impl(ctx):
    dist = ctx.actions.declare_directory(ctx.label.name)
    manifest = ctx.actions.declare_file(ctx.label.name + "-inputs.txt")

    everything = _bundle_inputs(ctx)
    hashed = sorted([file for file in everything if "node_modules" not in file.path.split("/")], key = lambda file: (file.short_path, file.path))
    ctx.actions.write(manifest, "".join(["%s\t%s\n" % (file.short_path, file.path) for file in hashed]))

    # The tree Vite works in is the packages' build directory under the output tree, where the
    # copies of the sources and the node_modules links are. The entry document and the config are
    # among the sources as copies too (`tddy_web_bundle` makes them), so the config's own imports
    # resolve from there, the way they do in the checkout.
    args = ctx.actions.args()
    args.add("--manifest", manifest.path)
    js_binary_lib.run_binary_action(
        ctx,
        arguments = [args],
        env = {"NODE_ENV": "production"},
        executable = ctx.attr.driver[DefaultInfo].files_to_run,
        inputs = depset([manifest], transitive = [depset(everything)]),
        mnemonic = "ViteBundle",
        outputs = [dist],
        progress_message = "Bundling %s" % ctx.label,
        tools = [ctx.attr.driver[DefaultInfo].files_to_run],
    )
    return [DefaultInfo(files = depset([dist]))]

_web_bundle = rule(
    implementation = _web_bundle_impl,
    attrs = {
        "code": attr.label_list(providers = [JsInfo], mandatory = True),
        "driver": attr.label(
            cfg = "exec",
            default = "//bazel:web-bundle-driver",
            executable = True,
        ),
        "npm": attr.label_list(allow_files = True),
        "srcs": attr.label_list(allow_files = True),
    },
)

def tddy_web_bundle(name, code, srcs = [], npm = [], tags = ["web"], visibility = ["//visibility:public"]):
    """Declares the Vite bundle of a package that bundles the others, as one output directory.

    Args:
      name: the target name; the output directory is named after it.
      code: the `:code` of the package and of every web package its sources reach, directly or not.
        `:code` does not hand on the `:code` of others, so every one is named; a missing one fails
        the build rather than shrink the bundle.
      srcs: the files beside the sources that the build reads: the entry document, the Vite config
        and everything it imports from outside the packages.
      npm: the node_modules links the build tools need that the packages' `:code` does not carry.
      tags: the tags of the target; `web` always, so the Rust checks leave it out.
      visibility: who may name the target.
    """
    # Vite reads the entry document and its config beside the copies of the sources. A library makes
    # these copies with the same action as every other copy of a source file, so a component test
    # that takes the Vite config does not conflict with the bundle.
    beside = [src for src in srcs if src in ["index.html", "vite.config.ts"]]
    js_library(
        name = name + "_config",
        srcs = beside,
        tags = tags,
    )
    _web_bundle(
        name = name,
        code = code,
        npm = npm,
        srcs = [src for src in srcs if src not in beside] + [":" + name + "_config"],
        tags = tags,
        visibility = visibility,
    )

def _storybook_bundle_impl(ctx):
    static = ctx.actions.declare_directory(ctx.label.name)
    args = ctx.actions.args()
    args.add("--root", "%s/%s" % (ctx.bin_dir.path, ctx.label.package))
    args.add("--out", static.path)
    js_binary_lib.run_binary_action(
        ctx,
        arguments = [args],
        env = {"NODE_ENV": "production"},
        executable = ctx.attr.driver[DefaultInfo].files_to_run,
        execution_requirements = {"block-network": "1"},
        inputs = depset(_bundle_inputs(ctx)),
        mnemonic = "StorybookBuild",
        outputs = [static],
        progress_message = "Building the Storybook %s" % ctx.label,
        tools = [ctx.attr.driver[DefaultInfo].files_to_run],
    )
    return [DefaultInfo(files = depset([static]))]

_storybook_bundle = rule(
    implementation = _storybook_bundle_impl,
    attrs = {
        "code": attr.label_list(providers = [JsInfo], mandatory = True),
        "driver": attr.label(cfg = "exec", executable = True, mandatory = True),
        "npm": attr.label_list(allow_files = True),
        "srcs": attr.label_list(allow_files = True),
    },
)

def tddy_storybook_bundle(name, code, srcs, driver, npm = [], tags = ["web"], visibility = ["//visibility:public"]):
    """Declares the static Storybook of the package that holds the stories, as one output directory.

    Args:
      name: the target name; the output directory is named after it.
      code: the `:code` of the package and of every web package its stories reach, directly or not.
      srcs: the files beside the sources that the build reads: the stories, the Storybook
        configuration and everything it imports from outside the packages.
      driver: the program that runs Storybook's `build`: `--root <package directory> --out <directory>`.
      npm: the node_modules links the build tools need that the packages' `:code` does not carry.
      tags: the tags of the target; `web` always, so the Rust checks leave it out.
      visibility: who may name the target.
    """
    # The build reads copies in the output tree. A library makes them with the same action as every
    # other copy of these files, so it does not conflict with the unit tests that take them.
    js_library(
        name = name + "_sources",
        srcs = srcs,
        tags = tags,
    )
    _storybook_bundle(
        name = name,
        code = code,
        driver = driver,
        npm = npm,
        srcs = [":" + name + "_sources"],
        tags = tags,
        visibility = visibility,
    )

def npm_links(names):
    """The link targets of npm packages, by name in `package.json`."""
    return [":node_modules/" + name for name in names]

def _type_check(name, **kwargs):
    """Type-checks files that no other target uses the output of.

    A plain build of a `ts_project` that emits nothing does not run the compiler: the check is in its
    output group `typecheck`. The target of this name asks for that group, so building it is the check.

    Args:
      name: the target to build.
      **kwargs: what `ts_project` takes: the files, their dependencies and the compiler options.
    """
    ts_project(
        name = name + "_tsc",
        no_emit = True,
        supports_workers = 0,
        tags = ["web"],
        testonly = True,
        **kwargs
    )
    native.filegroup(
        name = name,
        srcs = [":" + name + "_tsc"],
        output_group = "typecheck",
        tags = _TYPE_CHECK,
        testonly = True,
        visibility = ["//visibility:public"],
    )

def _without_duplicates(labels):
    """The labels once each: a package can be in `deps` and `npm_test_deps` at once."""
    return list({label: None for label in labels}.keys())

def _npm_type_packages(test_types):
    """The npm packages of the ambient types the tests are type-checked with."""
    unknown = [kind for kind in test_types if kind not in _TEST_TYPE_PACKAGES]
    if unknown:
        fail("tddy_web_package: unknown test type(s) %s; the known ones are %s" % (unknown, sorted(_TEST_TYPE_PACKAGES.keys())))
    return [_TEST_TYPE_PACKAGES[kind] for kind in test_types]

def _test_compiler_options(test_types):
    """The production compiler options with the ambient types of the tests added."""
    options = dict(_TYPESCRIPT["compilerOptions"])
    options["types"] = list(test_types)
    return options
