"""Zero-external-dep Starlark test rule for running Python 3.9+ stdlib tests under Bazel 9.

Bazel 9 removed the native `py_test` builtin; using this thin wrapper avoids adding an external
`rules_python` dependency to MODULE.bazel while running against the host `python3` on `CLEAN_PATH`
(`/usr/bin/python3` on macOS and Linux). `env` values may name `data` with `$(rootpath ...)`.
"""

def _python_test_impl(ctx):
    script = ctx.file.main
    wrapper = ctx.actions.declare_file(ctx.label.name + ".sh")
    exports = "".join([
        "export %s=%s\n" % (key, shell_quote(ctx.expand_location(value, ctx.attr.data)))
        for key, value in sorted(ctx.attr.env.items())
    ])
    ctx.actions.write(
        output = wrapper,
        content = "#!/usr/bin/env bash\nset -euo pipefail\n%sexec python3 \"%s\" \"$@\"\n" % (exports, script.short_path),
        is_executable = True,
    )
    runfiles = ctx.runfiles(files = [script] + ctx.files.data + ctx.files.deps)
    return [DefaultInfo(executable = wrapper, runfiles = runfiles)]

def shell_quote(text):
    return "'" + text.replace("'", "'\\''") + "'"

python_test = rule(
    implementation = _python_test_impl,
    attrs = {
        "main": attr.label(allow_single_file = [".py"], mandatory = True),
        "deps": attr.label_list(allow_files = [".py"], doc = "Python modules the test imports, beside it."),
        "data": attr.label_list(allow_files = True),
        "env": attr.string_dict(doc = "Environment of the test; values may use $(rootpath <label in data>)."),
    },
    test = True,
)
