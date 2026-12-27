"""One QEMU installation (`bin/` beside `share/qemu/`) out of the prebuilts of `rules_qemu`."""

def _qemu_installation_impl(ctx):
    out = ctx.actions.declare_directory(ctx.label.name)
    args = ctx.actions.args()
    args.add(out.path)
    args.add(ctx.file.data.path)
    args.add_all(ctx.files.binaries)
    ctx.actions.run_shell(
        inputs = ctx.files.binaries + [ctx.file.data],
        outputs = [out],
        arguments = [args],
        # A copy, not links: QEMU looks for its firmware in `../share/qemu` of the file it really runs from, and so
        # does `tddy_vm::qemu::resolve_uefi_code_path` from the one on PATH.
        command = """set -eu
out="$1"; data="$2"; shift 2
mkdir -p "$out/bin" "$out/share/qemu"
cp -L "$@" "$out/bin/"
cp -RL "$data/." "$out/share/qemu/"
chmod -R u+w "$out"
""",
        # Copied from an archive Bazel keeps anyway, so not worth a second copy in the shared cache.
        execution_requirements = {"no-cache": "1"},
        mnemonic = "QemuInstallation",
        progress_message = "Laying out QEMU",
    )
    return [DefaultInfo(files = depset([out]))]

qemu_installation = rule(
    implementation = _qemu_installation_impl,
    doc = "Copies the binaries into `<name>/bin` and the runtime data (firmware) into `<name>/share/qemu`.",
    attrs = {
        "binaries": attr.label_list(allow_files = True, mandatory = True),
        "data": attr.label(allow_single_file = True, mandatory = True),
    },
)
