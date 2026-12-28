"""`zsh`: one pinned Debian `zsh-static` package, a static zsh binary for tests.

The target back-channel suite of `tddy-agent-launch` runs a child's report command under zsh — the
login shell of a Coder target, which runs a pipeline's last element in the current shell — and
nothing declares a host zsh. The repository downloads the pinned Debian package instead, so a host
without zsh runs the suite. On macOS the system's `/bin/zsh` is used (`//bazel:zsh` selects a
checked-in script there).
"""

_BUILD = """\
package(default_visibility = [])

# The pinned zsh binary, for tests only (the product runs the login shell it finds): only //bazel of the
# main repository may name it.
filegroup(
    name = "binary",
    srcs = ["usr/bin/zsh-static"],
    testonly = True,
    visibility = ["@@//bazel:__pkg__"],
)
"""

def _zsh_repo_impl(rctx):
    rctx.download_and_extract(
        url = [rctx.attr.url],
        sha256 = rctx.attr.sha256,
        type = "deb",
    )
    rctx.extract("data.tar.xz")
    rctx.file("BUILD.bazel", _BUILD)

zsh = repository_rule(
    implementation = _zsh_repo_impl,
    attrs = {
        "url": attr.string(mandatory = True),
        "sha256": attr.string(mandatory = True),
    },
    doc = "Downloads one Debian `zsh-static` package and exposes its binary as the filegroup `binary`.",
)
