"""rust-analyzer for tests that drive it: the pinned Rust release's own component, one per host platform.

`tddy_rust_crate(test_rust_analyzer = True)` gives the tests `@rust_analyzer_<triple>//:rust-analyzer` as
data and names it in `TDDY_TOOLCHAIN_RUST_ANALYZER`. The version is the one `MODULE.bazel` pins for rustc:
rust-analyzer's proc-macro server speaks to that compiler and no other.
"""

# The Rust release both the toolchain and rust-analyzer come from.
RUST_ANALYZER_VERSION = ""

# Host triple → SHA-256 of static.rust-lang.org/dist/rust-analyzer-<version>-<triple>.tar.xz.
RUST_ANALYZER_SHA256 = {}

def _rust_analyzer_impl(_module_ctx):
    # TODO(rust-analyzer-tests): implement
    fail("rust_analyzer is not implemented")

rust_analyzer = module_extension(
    implementation = _rust_analyzer_impl,
    doc = "Declares rust_analyzer_<triple> for every triple of RUST_ANALYZER_SHA256.",
)
