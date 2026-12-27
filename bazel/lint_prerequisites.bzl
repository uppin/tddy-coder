"""What the lint of a Rust target needs compiled: its dependencies, and the target itself only if it is a library.

`scripts/bazel-changed.ts build` asks for the output group `lint_prerequisites` of everything it lints and tests next.
Clippy checks a crate against its compiled dependencies, and a test program links the same ones.
"""

load("@rules_rust//rust:rust_common.bzl", "rust_common")

def _lint_prerequisites_impl(target, _ctx):
    if rust_common.crate_info in target:
        crate = target[rust_common.crate_info]
    elif rust_common.test_crate_info in target:
        crate = target[rust_common.test_crate_info].crate
    else:
        return []
    is_library = not crate.is_test and crate.type != "bin"
    files = [crate.output] if is_library else []
    for dep in depset(transitive = [crate.deps, crate.proc_macro_deps]).to_list():
        if dep.crate_info:
            files.append(dep.crate_info.output)
        if dep.build_info:
            files += [file for file in [dep.build_info.out_dir, dep.build_info.rustc_env, dep.build_info.flags] if file]
    return [OutputGroupInfo(lint_prerequisites = depset(files))]

lint_prerequisites = aspect(
    implementation = _lint_prerequisites_impl,
    doc = "Adds the output group `lint_prerequisites`: the compiled dependencies of a Rust target, and a library itself.",
)
