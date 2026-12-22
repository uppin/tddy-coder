"""`protoc`: the protoc executable of the registered proto toolchain, as a single file.

`toolchains_protoc` (MODULE.bazel) registers a prebuilt protoc per execution platform; this rule hands
that file to a build script, which reads it as `PROTOC` (prost-build honours it). No protoc comes from
nix or from `PATH`.
"""

_PROTO_TOOLCHAIN = "@rules_proto//proto:toolchain_type"

def _protoc_impl(ctx):
    protoc = ctx.toolchains[_PROTO_TOOLCHAIN].proto.proto_compiler.executable
    return [DefaultInfo(files = depset([protoc]))]

protoc = rule(
    implementation = _protoc_impl,
    toolchains = [_PROTO_TOOLCHAIN],
)
