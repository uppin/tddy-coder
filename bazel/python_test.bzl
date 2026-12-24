"""Zero-external-dep Starlark test rule for running Python 3.9+ stdlib tests under Bazel 9.

Bazel 9 removed the native `py_test` builtin; using this thin wrapper avoids adding an external
`rules_python` dependency to MODULE.bazel while running hermetically against the host `python3`
on `CLEAN_PATH` (`/usr/bin/python3` on macOS and Linux).
"""

def _python_test_impl(ctx):
    script = ctx.file.main
    wrapper = ctx.actions.declare_file(ctx.label.name + ".sh")
    ctx.actions.write(
        output = wrapper,
        content = "#!/usr/bin/env bash\nset -euo pipefail\nexec python3 \"%s\" \"$@\"\n" % script.short_path,
        is_executable = True,
    )
    runfiles = ctx.runfiles(files = [script] + ctx.files.data)
    return [DefaultInfo(executable = wrapper, runfiles = runfiles)]

python_test = rule(
    implementation = _python_test_impl,
    attrs = {
        "main": attr.label(allow_single_file = [".py"], mandatory = True),
        "data": attr.label_list(allow_files = True),
    },
    test = True,
)
