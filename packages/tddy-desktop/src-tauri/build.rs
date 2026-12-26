//! Tauri's build step: embed the configuration, and declare the commands the webview may call.
//!
//! Application commands go through the same ACL as plugin commands, so a command that is not named
//! here has no permission to grant and is refused at runtime. `capabilities/default.json` grants
//! the generated `allow-*` permissions to the dashboard window.
//!
//! Under Bazel the `OUT_DIR` has no Cargo `build` ancestor and the manifest directory is read-only,
//! so `tauri-build` runs in a writable staged copy and its outputs are copied back into `OUT_DIR`
//! (`src/build_staging.rs`). Under cargo it runs in place.

#[path = "src/build_staging.rs"]
mod build_staging;

use std::env;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    if !build_staging::needs_bazel_staging(&out_dir) {
        run_tauri_build();
        return;
    }
    let current_dir = env::current_dir().expect("build script working directory");
    let manifest_dir =
        current_dir.join(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = current_dir.join(out_dir);
    let staged = build_staging::stage_manifest_dir(&manifest_dir, &out_dir)
        .expect("stage tddy-desktop's manifest for tauri-build");
    env::set_current_dir(&staged.work_dir).expect("enter the staged manifest directory");
    env::set_var("OUT_DIR", &staged.staged_out_dir);
    run_tauri_build();
    env::set_var("OUT_DIR", &out_dir);
    env::set_current_dir(&current_dir).expect("return to the build script working directory");
    build_staging::copy_acl_outputs_back(&staged.staged_out_dir, &out_dir)
        .expect("copy tauri-build's outputs back into OUT_DIR");
    std::fs::remove_dir_all(out_dir.join(build_staging::STAGE_DIR_NAME))
        .expect("remove the tauri-build staging directory");
}

fn run_tauri_build() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "tddy_rpc_connect",
            "tddy_rpc_send",
            "tddy_rpc_disconnect",
            "tddy_dropped_files_describe",
            "tddy_dropped_file_read",
        ]),
    ))
    .expect("tauri-build failed")
}
