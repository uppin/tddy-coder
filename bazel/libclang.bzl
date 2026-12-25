"""`libclang`: pinned Debian Bullseye `libclang1-11` runtime bundle for `bindgen` (`libspa-sys`, `pipewire-sys`).

Chromium's prebuilt clang (`linux-x86_64`) and LLVM 21.1.8 (`linux-aarch64`) either omit `libclang.so` or are
1.8 GB; `bindgen` only needs a working `libclang.so` and Clang's builtin header directory (`stddef.h`, `stdarg.h`, ...).
This module extension downloads the pinned Debian Bullseye `.deb` closure per Linux architecture, unpacks them with
pure stdlib Python (`ar` + `tarfile`, no host `dpkg-deb`), creates `libclang.so -> libclang-11.so.1`, and exposes
`LIBCLANG_DIR` and `LIBCLANG_INCLUDE_DIR` Make variables via `//bazel:libclang`. On macOS nothing is fetched.
"""

_DEBIAN_BASE = "https://deb.debian.org/debian/"

# arch -> list of (repo-relative filename, sha256)
_DEBS = {
    "amd64": (
        "x86_64-linux-gnu",
        [
            ("pool/main/l/llvm-toolchain-11/libclang1-11_11.0.1-2_amd64.deb", "b8747a77dad92945934ab7bc40c921786a84c8cee85ef399837a1adf65b9b5d5"),
            ("pool/main/l/llvm-toolchain-11/libllvm11_11.0.1-2_amd64.deb", "eaff3c8dd6039af90b8b6bdbf33433e35d8c808a7aa195d0e3800ef5e61affff"),
            ("pool/main/l/llvm-toolchain-11/libclang-common-11-dev_11.0.1-2_amd64.deb", "d5d7f98096a32243e86caaacbcb83765919085e90e2673ad2206c19349f3d250"),
            ("pool/main/z/z3/libz3-4_4.8.10-1_amd64.deb", "7a38c2dd985eb9315857588ee06ff297e2b16de159dec85bd2777a43ebe9f458"),
            ("pool/main/libe/libedit/libedit2_3.1-20191231-2+b1_amd64.deb", "ac545f6ad10ba791aca24b09255ad1d6d943e6bc7c5511d5998e104aee51c943"),
            ("pool/main/libf/libffi/libffi7_3.3-6_amd64.deb", "30ca89bfddae5fa6e0a2a044f22b6e50cd17c4bc6bc850c579819aeab7101f0f"),
            ("pool/main/n/ncurses/libtinfo6_6.2+20201114-2+deb11u2_amd64.deb", "96ed58b8fd656521e08549c763cd18da6cff1b7801a3a22f29678701a95d7e7b"),
            ("pool/main/libx/libxml2/libxml2_2.9.10+dfsg-6.7+deb11u4_amd64.deb", "b29ea9026561ef0019a57b8b192bf08f725976cd1dddd3fc6bcf876840350989"),
            ("pool/main/i/icu/libicu67_67.1-7_amd64.deb", "2bf5c46254f527865bfd6368e1120908755fa57d83634bd7d316c9b3cfd57303"),
            ("pool/main/x/xz-utils/liblzma5_5.2.5-2.1~deb11u1_amd64.deb", "1c79a02415ca5ee7234ac60502fb33ee94fa70b02d1c329a6a14178f8329c435"),
            ("pool/main/libb/libbsd/libbsd0_0.11.3-1+deb11u1_amd64.deb", "6ec5a08a4bb32c0dc316617f4bbefa8654c472d1cd4412ab8995f3955491f4a8"),
            ("pool/main/libm/libmd/libmd0_1.0.3-3_amd64.deb", "9e425b3c128b69126d95e61998e1b5ef74e862dd1fc953d91eebcc315aea62ea"),
            ("pool/main/z/zlib/zlib1g_1.2.11.dfsg-2+deb11u2_amd64.deb", "03d2ab2174af76df6f517b854b77460fbdafc3dac0dca979317da67538159a3e"),
        ],
    ),
    "arm64": (
        "aarch64-linux-gnu",
        [
            ("pool/main/l/llvm-toolchain-11/libclang1-11_11.0.1-2_arm64.deb", "957e84b05c1eb795a08d79517a92e9aab565e14b48a81eb8130c5086da6338ae"),
            ("pool/main/l/llvm-toolchain-11/libllvm11_11.0.1-2_arm64.deb", "0f4d1c3e259e203cc25ca5e07a4f88a018a775bdbf4376f33b06c8ffb7bb688b"),
            ("pool/main/l/llvm-toolchain-11/libclang-common-11-dev_11.0.1-2_arm64.deb", "d1f4de3a486e5d1c1190f05396694be408ef9f5746289bf959186ed37ed8de87"),
            ("pool/main/z/z3/libz3-4_4.8.10-1_arm64.deb", "ae1ea58ecfdd4b5ec53d734e60ac2df37fddb11888b7730a19335f1a9b09f489"),
            ("pool/main/libe/libedit/libedit2_3.1-20191231-2+b1_arm64.deb", "43cbfd69ef591a66cfd06aedf930e3fc3c370b3a7ad514a33399d0e1a4d7343e"),
            ("pool/main/libf/libffi/libffi7_3.3-6_arm64.deb", "eb748e33ae4ed46f5a4c14b7a2a09792569f2029ede319d0979c373829ba1532"),
            ("pool/main/n/ncurses/libtinfo6_6.2+20201114-2+deb11u2_arm64.deb", "58027c991756930a2abb2f87a829393d3fdbfb76f4eca9795ef38ea2b0510e27"),
            ("pool/main/libx/libxml2/libxml2_2.9.10+dfsg-6.7+deb11u4_arm64.deb", "ccd9f449fa88827258bd51eeb8d5f6f33719df290f157c2b0be3c527a6ee45aa"),
            ("pool/main/i/icu/libicu67_67.1-7_arm64.deb", "776303db230b275d8a17dfe8f0012bf61093dfc910f0d51f175be36707686efe"),
            ("pool/main/x/xz-utils/liblzma5_5.2.5-2.1~deb11u1_arm64.deb", "d865bba41952c707b3fa3ae8cab4d4bd337ee92991d2aead66c925bf7cc48846"),
            ("pool/main/libb/libbsd/libbsd0_0.11.3-1+deb11u1_arm64.deb", "614d36d41b670955a75526865bd321703f2accb6e0c07ee4c283fbba12e494df"),
            ("pool/main/libm/libmd/libmd0_1.0.3-3_arm64.deb", "3c490cdcce9d25e702e6587b6166cd8e7303fce8343642d9d5d99695282a9e5c"),
            ("pool/main/z/zlib/zlib1g_1.2.11.dfsg-2+deb11u2_arm64.deb", "e3963985d1a020d67ffd4180e6f9c4b5c600b515f0c9d8fda513d7a0e48e63a1"),
        ],
    ),
}

_EXTRACT_PY = r"""
import io, os, sys, tarfile

def extract_deb(deb_path, out_root):
    with open(deb_path, "rb") as f:
        if f.read(8) != b"!<arch>\n":
            raise ValueError(f"{deb_path} is not a valid ar/deb archive")
        while True:
            hdr = f.read(60)
            if not hdr:
                break
            name = hdr[:16].decode("ascii").strip().rstrip("/")
            size = int(hdr[48:58].decode("ascii").strip())
            data = f.read(size)
            if size % 2 == 1:
                f.read(1)
            if name.startswith("data.tar"):
                with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as tf:
                    tf.extractall(out_root)
                return
    raise ValueError(f"{deb_path} contained no data.tar.* member")

out_root = sys.argv[1]
triplet = sys.argv[2]
debs = sys.argv[3:]
os.makedirs(out_root, exist_ok=True)
for deb in debs:
    extract_deb(deb, out_root)

# Stage all shared libraries into a single flat `lib/` directory so `LIBCLANG_PATH` and
# `LD_LIBRARY_PATH` both resolve libclang.so and its DT_NEEDED closure cleanly.
flat_lib = os.path.join(out_root, "flat_lib")
os.makedirs(flat_lib, exist_ok=True)
for search_dir in [
    os.path.join(out_root, "lib", triplet),
    os.path.join(out_root, "usr", "lib", triplet),
    os.path.join(out_root, "usr", "lib", "llvm-11", "lib"),
]:
    if not os.path.isdir(search_dir):
        continue
    for entry in os.listdir(search_dir):
        if ".so" not in entry:
            continue
        src = os.path.join(search_dir, entry)
        dst = os.path.join(flat_lib, entry)
        if os.path.lexists(dst):
            continue
        if os.path.islink(src):
            target = os.readlink(src)
            if target.startswith("/"):
                target = os.path.basename(target)
            os.symlink(target, dst)
        elif os.path.isfile(src):
            os.symlink(os.path.relpath(src, flat_lib), dst)

libclang_link = os.path.join(flat_lib, "libclang.so")
if not os.path.lexists(libclang_link):
    os.symlink("libclang-11.so.1", libclang_link)

# Copy Clang builtin headers into `builtin_include/` (stable path for LIBCLANG_INCLUDE_DIR).
inc_src = os.path.join(out_root, "usr", "lib", "llvm-11", "lib", "clang", "11.0.1", "include")
inc_dst = os.path.join(out_root, "builtin_include")
if not os.path.lexists(inc_dst):
    os.symlink(os.path.relpath(inc_src, out_root), inc_dst)
"""

_BUILD = """\
package(default_visibility = ["//visibility:public"])

filegroup(
    name = "files",
    srcs = glob(["flat_lib/**", "lib/**", "usr/**", "builtin_include/**"]),
)
"""

def _libclang_repo_impl(rctx):
    arch = rctx.attr.arch
    triplet, entries = _DEBS[arch]
    deb_paths = []
    for i, (filename, sha256) in enumerate(entries):
        local = "debs/%d_%s" % (i, filename.rsplit("/", 1)[1])
        rctx.download(
            url = [_DEBIAN_BASE + filename],
            output = local,
            sha256 = sha256,
        )
        deb_paths.append(local)
    res = rctx.execute(["python3", "-c", _EXTRACT_PY, ".", triplet] + deb_paths)
    if res.return_code != 0:
        fail("failed to extract libclang .deb bundle for %s:\n%s\n%s" % (arch, res.stdout, res.stderr))
    rctx.file("BUILD.bazel", _BUILD)

_libclang_repo = repository_rule(
    implementation = _libclang_repo_impl,
    attrs = {"arch": attr.string(mandatory = True)},
)

def _libclang_ext_impl(_mctx):
    _libclang_repo(name = "libclang_linux_x64", arch = "amd64")
    _libclang_repo(name = "libclang_linux_arm64", arch = "arm64")

libclang = module_extension(implementation = _libclang_ext_impl)

def _libclang_dir_impl(ctx):
    if ctx.attr.archive == None:
        return [
            DefaultInfo(files = depset([])),
            platform_common.TemplateVariableInfo({
                "LIBCLANG_DIR": "",
                "LIBCLANG_INCLUDE_DIR": "",
            }),
        ]
    files = ctx.attr.archive[DefaultInfo].files
    so_markers = [f for f in files.to_list() if f.path.endswith("/flat_lib/libclang.so")]
    inc_markers = [f for f in files.to_list() if f.path.endswith("/builtin_include/stddef.h")]
    if len(so_markers) != 1:
        fail("expected exactly one flat_lib/libclang.so in libclang bundle, found %d" % len(so_markers))
    if len(inc_markers) != 1:
        fail("expected exactly one builtin_include/stddef.h in libclang bundle, found %d" % len(inc_markers))
    return [
        DefaultInfo(files = files),
        platform_common.TemplateVariableInfo({
            "LIBCLANG_DIR": so_markers[0].dirname,
            "LIBCLANG_INCLUDE_DIR": inc_markers[0].dirname,
        }),
    ]

libclang_dir = rule(
    implementation = _libclang_dir_impl,
    attrs = {"archive": attr.label(default = None)},
    doc = "Exposes pinned Linux `libclang.so` runtime files plus `LIBCLANG_DIR` and `LIBCLANG_INCLUDE_DIR` Make variables.",
)
