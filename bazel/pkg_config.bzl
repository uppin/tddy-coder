"""`pkg_config`: a sysroot's `pkg-config` wrapper and the files it reads, plus the `DESKTOP_PKG_CONFIG` Make variable
(the wrapper's execroot path) that a third-party build script's `PKG_CONFIG` names. Empty where `files` is unset.
"""

def _pkg_config_impl(ctx):
    files = ctx.files.files
    program = ""
    if files:
        programs = [f for f in files if f.basename == "pkg-config"]
        if len(programs) != 1:
            fail("expected exactly one pkg-config wrapper, found %d" % len(programs))
        program = programs[0].path
    return [
        DefaultInfo(files = depset(files)),
        platform_common.TemplateVariableInfo({"DESKTOP_PKG_CONFIG": program}),
    ]

pkg_config = rule(
    implementation = _pkg_config_impl,
    attrs = {"files": attr.label(default = None)},
)
