"""`linux_sysroot`: the pinned Chromium Debian Bullseye sysroot for Linux build scripts that need system headers/libs.

`bazel_cc_hermetic` already downloads `debian_bullseye_amd64` / `debian_bullseye_arm64` for the Linux C/C++ toolchain
(`MODULE.bazel`); those sysroots bundle `libpipewire-0.3` (`0.3.65`), `libspa-0.2`, `libxcb`, `libX11`, `libglib-2.0`,
and glibc/libstdc++. This rule exposes the sysroot's files and two Make variables (`SYSROOT_DIR` and `SYSROOT_TRIPLET`)
to third-party build scripts (`libspa-sys`, `pipewire-sys`) so they bypass host `pkg-config` completely via
`SYSTEM_DEPS_*_NO_PKG_CONFIG=1`. On non-Linux hosts `archive` is empty and no Linux sysroot is fetched.
"""

def _linux_sysroot_impl(ctx):
    if ctx.attr.archive == None:
        return [
            DefaultInfo(files = depset([])),
            platform_common.TemplateVariableInfo({
                "SYSROOT_DIR": "",
                "SYSROOT_TRIPLET": "",
            }),
        ]
    files = ctx.attr.archive[DefaultInfo].files
    suffix = "/usr/include/pipewire-0.3/pipewire/version.h"
    markers = [f for f in files.to_list() if f.path.endswith(suffix)]
    if len(markers) != 1:
        fail("expected exactly one %s in linux_sysroot, found %d" % (suffix, len(markers)))
    sysroot_dir = markers[0].path[:-len(suffix)]
    return [
        DefaultInfo(files = files),
        platform_common.TemplateVariableInfo({
            "SYSROOT_DIR": sysroot_dir,
            "SYSROOT_TRIPLET": ctx.attr.triplet,
        }),
    ]

linux_sysroot = rule(
    implementation = _linux_sysroot_impl,
    attrs = {
        "archive": attr.label(default = None),
        "triplet": attr.string(default = ""),
    },
    doc = "Exposes a pinned Linux sysroot's files plus `SYSROOT_DIR` and `SYSROOT_TRIPLET` Make variables.",
)
