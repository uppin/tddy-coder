"""`cmake`: the cmake of the registered `rules_foreign_cc` toolchain, for a build script that spawns a bare `cmake`.

`rules_foreign_cc` (MODULE.bazel) registers Kitware's prebuilt cmake for the execution platform. A third-party build
script that runs `Command::new("cmake")` looks it up on `PATH` and ignores `CMAKE`, so the toolchain's own
`$(execpath ...)` is no use to it: this rule exposes the *directory* holding that binary as the make variable
`CMAKE_DIR`, and stages the whole cmake tree (its `share/` modules sit beside `bin/`) as the rule's files. No cmake
comes from nix or from the host's `PATH`.
"""

load("@rules_foreign_cc//toolchains/native_tools:native_tools_toolchain.bzl", "tool_targets")

_CMAKE_TOOLCHAIN = "@rules_foreign_cc//toolchains:cmake_toolchain"

def _cmake_impl(ctx):
    data = ctx.toolchains[_CMAKE_TOOLCHAIN].data
    files = depset(transitive = [t[DefaultInfo].files for t in tool_targets(data)])
    binaries = [f for f in files.to_list() if f.path.endswith("/bin/cmake")]
    if len(binaries) != 1:
        fail("the cmake toolchain holds %d files named bin/cmake, want exactly one (a preinstalled or noop cmake is not hermetic)" % len(binaries))
    return [
        DefaultInfo(files = files),
        platform_common.TemplateVariableInfo({"CMAKE_DIR": binaries[0].dirname}),
    ]

cmake = rule(
    implementation = _cmake_impl,
    toolchains = [_CMAKE_TOOLCHAIN],
)
