"""How `tddy-desktop`'s binaries and tests are linked on Linux: against the desktop sysroot.

WebKitGTK 4.1 and libsoup 3 are not in the Bullseye sysroot every other target links against
(`bazel/linux_desktop_sysroot.bzl`). Only the link needs them, so only the link gets the other sysroot: every crate
is compiled as for any other binary, and the desktop app shares the compiled crates of the programs it embeds.

`DESKTOP_LINK_FLAGS` goes to `rustc_flags`, after the toolchain's own `--sysroot`, and clang takes the last one.
`DESKTOP_LINK_FILES` goes to `compile_data`, which puts the sysroot into the sandbox of the link.
"""

def _sysroot(root):
    return ["--codegen=link-arg=--sysroot=" + root.workspace_root]

# `-ObjC` on macOS: libwebrtc (linked through `tddy-livekit`) puts Objective-C categories on
# `NSString` in a static archive; without it the linker leaves those objects out and WebRTC's
# H.264 setup dies at startup with `+[NSString stringForStdString:]: unrecognized selector`.
# `tddy-livekit`'s `build.rs` asks cargo for this, but rules_rust does not carry a build
# script's `rustc-link-arg` to a dependent binary's link, so the final links name it here.
_MACOS_OBJC = ["--codegen=link-arg=-ObjC"]

DESKTOP_LINK_FLAGS = select({
    "//bazel:linux_arm64": _sysroot(Label("@linux_desktop_sysroot_arm64//:all_files")),
    "//bazel:linux_x64": _sysroot(Label("@linux_desktop_sysroot_amd64//:all_files")),
    "//bazel:macos_aarch64": _MACOS_OBJC,
    "//bazel:macos_x86_64": _MACOS_OBJC,
    "//conditions:default": [],
})

DESKTOP_LINK_FILES = select({
    "//bazel:linux_arm64": ["@linux_desktop_sysroot_arm64//:all_files"],
    "//bazel:linux_x64": ["@linux_desktop_sysroot_amd64//:all_files"],
    "//conditions:default": [],
})
