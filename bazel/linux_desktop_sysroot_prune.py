"""Turns the unpacked Ubuntu packages of `linux_desktop_sysroot.bzl` into a sysroot Bazel can use.

    python3 -I linux_desktop_sysroot_prune.py <sysroot> <triplet>

It keeps what a compile, a link, `pkgconf` and a test's dynamic loader read, makes every symlink relative
and inside the sysroot, and lays out two directories beside it:

- `pkgconf/`: the `pkgconf` program and its one library, run by the `pkg-config` wrapper;
- `runtime/`: a symlink to every shared library a test may load, without the C and C++ runtimes,
  which stay the host's (the host's loader must run with the host's glibc).
"""

import os
import re
import shutil
import sys

KEPT = ("lib", "lib64", "usr/include", "usr/lib", "usr/share/pkgconfig", "usr/bin/pkgconf")

# Inside the kept trees: nothing a build or a test reads, and names Bazel cannot label.
DROPPED = re.compile(r"^(usr/)?lib/(systemd|udev|python3[^/]*)(/|$)|/(perl-base|perl)(/|$)")
UNLABELLABLE = re.compile(r'[*?"\\:]|[^\x20-\x7e]')
BAZEL_FILES = {"BUILD", "BUILD.bazel", "MODULE.bazel", "REPO.bazel", "WORKSPACE", "WORKSPACE.bazel"}

# Shipped by glibc and GCC: the host's are used at test time.
HOST_RUNTIME = re.compile(
    r"^(ld-linux.*|lib(c|m|mvec|pthread|dl|rt|resolv|anl|util|BrokenLocale|thread_db|memusage|pcprofile"
    r"|SegFault|c_malloc_debug|nss_[a-z]+|gcc_s|stdc\+\+)\.so.*|libc-.*\.so|libnsl\.so\.1)$"
)


def kept(path):
    return any(path == keep or path.startswith(keep + "/") or keep.startswith(path + "/") for keep in KEPT)


def remove(path):
    if os.path.isdir(path) and not os.path.islink(path):
        shutil.rmtree(path)
    else:
        os.remove(path)


def prune(root):
    for directory, subdirectories, files in os.walk(root, topdown=True):
        for name in list(subdirectories) + files:
            full = os.path.join(directory, name)
            path = os.path.relpath(full, root)
            if (
                not kept(path)
                or DROPPED.search(path)
                or UNLABELLABLE.search(name)
                or name in BAZEL_FILES
            ):
                remove(full)
                if name in subdirectories:
                    subdirectories.remove(name)


def symlinks(root):
    for directory, subdirectories, files in os.walk(root):
        for name in subdirectories + files:
            full = os.path.join(directory, name)
            if os.path.islink(full):
                yield full


def relink(root):
    """Absolute targets point into the sysroot; a link to a directory above it would loop a glob."""
    for link in list(symlinks(root)):
        target = os.readlink(link)
        # Extraction may already have rebased an absolute target onto the sysroot directory.
        if target.startswith(root + "/"):
            target = target[len(root) :]
        if target.startswith("/"):
            target = os.path.relpath(os.path.join(root, target.lstrip("/")), os.path.dirname(link))
            os.remove(link)
            os.symlink(target, link)
    for link in list(symlinks(root)):
        resolved = os.path.realpath(link)
        inside = resolved.startswith(root + "/")
        loops = os.path.dirname(link).startswith(resolved + "/") or os.path.dirname(link) == resolved
        if not inside or loops or not os.path.exists(link):
            os.remove(link)


def stage_pkgconf(root, triplet):
    staged = os.path.join(root, "pkgconf")
    os.mkdir(staged)
    shutil.copy2(os.path.join(root, "usr/bin/pkgconf"), os.path.join(staged, "pkgconf"))
    library = os.path.realpath(os.path.join(root, "usr/lib", triplet, "libpkgconf.so.3"))
    shutil.copy2(library, os.path.join(staged, "libpkgconf.so.3"))


def stage_runtime(root, triplet):
    runtime = os.path.join(root, "runtime")
    os.mkdir(runtime)
    # `pulseaudio/` holds a library libpulse names by an absolute RUNPATH.
    for directory in ("usr/lib/" + triplet, "lib/" + triplet, "usr/lib/%s/pulseaudio" % triplet):
        full = os.path.join(root, directory)
        if not os.path.isdir(full):
            continue
        for name in sorted(os.listdir(full)):
            source = os.path.join(full, name)
            # Only versioned names are loaded at run time; `libfoo.so` is the linker's.
            if ".so." not in name or HOST_RUNTIME.match(name) or not os.path.isfile(source):
                continue
            staged = os.path.join(runtime, name)
            if not os.path.lexists(staged):
                os.symlink(os.path.relpath(source, runtime), staged)


def main(root, triplet):
    root = os.path.realpath(root)
    for name in os.listdir(root):
        if name not in ("lib", "lib64", "usr"):
            remove(os.path.join(root, name))
    prune(root)
    relink(root)
    stage_pkgconf(root, triplet)
    stage_runtime(root, triplet)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
