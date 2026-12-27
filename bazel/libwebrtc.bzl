"""`libwebrtc`: the prebuilt libwebrtc that `webrtc-sys` links, pinned, for a build script that reads `LK_CUSTOM_WEBRTC`.

`webrtc-sys-build` downloads a prebuilt libwebrtc from LiveKit's `rust-sdks` release when `LK_CUSTOM_WEBRTC` does not
name a directory, and a Bazel action has no network. So the four host archives are pinned here by SHA-256 and fetched
by the module extension below, and `//bazel:libwebrtc` hands the one for the execution platform to the build script as
`WEBRTC_DIR` (see `MODULE.bazel`, the `webrtc-sys` annotation).

`WEBRTC_TAG` is the tag `webrtc-sys-build` hard-codes (its `WEBRTC_TAG`) in the version `WEBRTC_SYS_BUILD_VERSION`
names. `scripts/libwebrtc-pin.test.ts` fails when `Cargo.lock` locks another version: read the tag again, then change both.
"""

load("@bazel_tools//tools/build_defs/repo:http.bzl", "http_archive")

WEBRTC_SYS_BUILD_VERSION = "0.3.21"
WEBRTC_TAG = "webrtc-a545de4"

_RELEASE = "https://github.com/livekit/rust-sdks/releases/download/%s/%s"

# repository name → (release asset, SHA-256 of that zip as the release's asset metadata reports it).
# The zip unpacks to one directory named like the asset without `webrtc-` and `.zip` (`mac-arm64-release/`: `webrtc.ninja`,
# `include/`, `lib/libwebrtc.a`).
_ARCHIVES = {
    "libwebrtc_linux_arm64": ("webrtc-linux-arm64-release.zip", "e87dff71422c5cb1470f6cf00ecc4ad6964e746c5039831b7206b946b5d13c5f"),
    "libwebrtc_linux_x64": ("webrtc-linux-x64-release.zip", "2ece73b9a72a2cacd73d0c62ac3a414e202f37885c3c8f49dddb43c1443ac0bd"),
    "libwebrtc_mac_arm64": ("webrtc-mac-arm64-release.zip", "153a1f1a268b812b4a501deda6505037f29481691efec52be817f560ff09e206"),
    "libwebrtc_mac_x64": ("webrtc-mac-x64-release.zip", "c53d7d20277f7729956854f1268c372360f08732520136b559034eedae0980a2"),
}

_BUILD = """\
package(default_visibility = ["//visibility:public"])

# Everything: `webrtc.ninja` marks the archive root for `//bazel:libwebrtc`; `include/` is what the C++ bridge compiles against.
filegroup(
    name = "files",
    srcs = glob(["**"]),
)
"""

def _libwebrtc_impl(_module_ctx):
    for name, (asset, sha256) in _ARCHIVES.items():
        http_archive(
            name = name,
            urls = [_RELEASE % (WEBRTC_TAG, asset)],
            sha256 = sha256,
            strip_prefix = asset[len("webrtc-"):-len(".zip")],
            build_file_content = _BUILD,
        )

libwebrtc = module_extension(implementation = _libwebrtc_impl)

def _libwebrtc_dir_impl(ctx):
    files = ctx.attr.archive[DefaultInfo].files
    markers = [f for f in files.to_list() if f.basename == "webrtc.ninja"]
    if len(markers) != 1:
        fail("the libwebrtc archive holds %d files named webrtc.ninja, want exactly one" % len(markers))
    return [
        DefaultInfo(files = files),
        platform_common.TemplateVariableInfo({"WEBRTC_DIR": markers[0].dirname}),
    ]

libwebrtc_dir = rule(
    implementation = _libwebrtc_dir_impl,
    attrs = {"archive": attr.label(mandatory = True)},
    doc = "The prebuilt libwebrtc of one platform: its files, and the make variable `WEBRTC_DIR`, the archive root (what `LK_CUSTOM_WEBRTC` names).",
)
