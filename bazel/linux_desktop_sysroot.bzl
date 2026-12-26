"""`linux_desktop_sysroot`: the Linux sysroot `tddy-desktop` builds against, and nothing else does.

WebKitGTK 4.1, libsoup 3 and JavaScriptCoreGTK 4.1 are not in the Bullseye sysroot every other target
uses. This extension assembles a second sysroot from the Ubuntu 22.04 packages pinned in
`bazel/linux-desktop-packages.json`, one repository per architecture: `linux_desktop_sysroot_amd64` and
`linux_desktop_sysroot_arm64`. Each package entry is `{"name", "version", "url", "sha256"}`.
"""

def _linux_desktop_sysroot_impl(_module_ctx):
    # TODO(desktop-linux): implement
    fail("linux_desktop_sysroot is not implemented")

linux_desktop_sysroot = module_extension(
    implementation = _linux_desktop_sysroot_impl,
    doc = "Declares linux_desktop_sysroot_{amd64,arm64} from bazel/linux-desktop-packages.json.",
)
