"""workspace_bin_dir: one directory holding binaries of several packages, each under the name the tests look it up by.

`tddy_workspace_bins::workspace_bin("<name>")` looks for `<name>` in the one directory `TDDY_WORKSPACE_BIN_DIR` names.
Under cargo that is `target/debug`; under Bazel a binary lives in its own package's output directory and a package's
binary is named after its target (`tddy-tools-cli`, not `tddy-tools`), so a test that starts binaries of several
packages (or one whose target is not named like its binary) is given a staged directory of symlinks instead.
"""

def _workspace_bin_dir_impl(ctx):
    links = []
    for target, name in ctx.attr.bins.items():
        executable = target[DefaultInfo].files_to_run.executable
        if executable == None:
            fail("workspace_bin_dir: %s is not an executable target" % target.label)
        link = ctx.actions.declare_file("%s/%s" % (ctx.label.name, name))
        ctx.actions.symlink(output = link, target_file = executable, is_executable = True)
        links.append(link)
    runfiles = ctx.runfiles(files = links)
    for target in ctx.attr.bins:
        runfiles = runfiles.merge(target[DefaultInfo].default_runfiles)
    return [DefaultInfo(files = depset(links), runfiles = runfiles)]

workspace_bin_dir = rule(
    implementation = _workspace_bin_dir_impl,
    attrs = {
        "bins": attr.label_keyed_string_dict(
            doc = "binary target -> the name it is staged under",
            cfg = "target",
            mandatory = True,
        ),
    },
    doc = "Stages `<name>/<bin>` symlinks to binaries of any packages in one directory, `<package>/<rule name>`.",
)
