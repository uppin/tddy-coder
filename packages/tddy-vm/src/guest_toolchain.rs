//! What a Debian guest is given so that `./release` runs in it: the pinned bazelisk, `pkg-config`
//! and the checkout's Bazel config. Both [`crate::tddy_host`] and the VM testkit provision with it.

/// The bazelisk release every guest that runs `./release` installs. bazelisk then downloads the
/// Bazel that `.bazelversion` names.
pub const GUEST_BAZELISK_VERSION: &str = "v1.31.0";

/// SHA-256 of `bazelisk-linux-amd64` in [`GUEST_BAZELISK_VERSION`].
pub const GUEST_BAZELISK_SHA256_AMD64: &str =
    "37c6c243a5a0d2cb6a16a74012c108c47ae9eb5c0455251881e66e7f393a4ce1";

/// SHA-256 of `bazelisk-linux-arm64` in [`GUEST_BAZELISK_VERSION`].
pub const GUEST_BAZELISK_SHA256_ARM64: &str =
    "202bd85dfd6b427187ffa0cf4892dbae7796ddd37a66f69c75519260492c4aaf";

/// Where the guest's bazelisk is installed: on the nix-free `PATH` of `scripts/bazel-run.sh`.
pub const GUEST_BAZELISK_PATH: &str = "/usr/local/bin/bazelisk";

const BAZELISK_DOWNLOAD_URL: &str = "https://github.com/bazelbuild/bazelisk/releases/download";

/// Writes the guest checkout's `user.bazelrc`, turning on the repository's `ci` Bazel config: no
/// disk cache (it would hold a second copy of every output on the guest's disk; the output base
/// is what makes a later build incremental), download retries for a slirp connection that drops,
/// and the longer crate resolution timeout.
pub const GUEST_BAZEL_CONFIG_COMMAND: &str = "echo \"common --config=ci\" > user.bazelrc";

/// The shell command that gives a Debian guest what `./release` needs beyond its base image:
/// `pkg-config`, and the pinned bazelisk at [`GUEST_BAZELISK_PATH`].
///
/// Run as root. It is a subshell, so under `set -e` a download that does not match the pinned
/// SHA-256 ends the provisioning script and the bake fails. A guest that already holds the
/// pinned launcher downloads nothing. It contains no single quote, so it can be passed to
/// `sh -c` inside one pair of them.
pub fn release_prerequisites_command() -> String {
    format!(
        "( {{ command -v pkg-config >/dev/null || {{ apt-get update -qq && \
         apt-get install -y -qq pkg-config; }}; }} && \
         case \"$(dpkg --print-architecture)\" in \
         amd64) arch=amd64 sum={GUEST_BAZELISK_SHA256_AMD64} ;; \
         arm64) arch=arm64 sum={GUEST_BAZELISK_SHA256_ARM64} ;; \
         *) echo \"no pinned bazelisk for this architecture\" >&2; false ;; \
         esac && \
         {{ echo \"$sum  {GUEST_BAZELISK_PATH}\" | sha256sum --check --status 2>/dev/null || \
         {{ download=$(mktemp) && \
         curl -fsSL -o \"$download\" \
         {BAZELISK_DOWNLOAD_URL}/{GUEST_BAZELISK_VERSION}/bazelisk-linux-$arch && \
         echo \"$sum  $download\" | sha256sum --check - && \
         install -m 0755 \"$download\" {GUEST_BAZELISK_PATH} && \
         rm -f \"$download\"; }}; }} )"
    )
}
