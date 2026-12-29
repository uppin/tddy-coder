//! Static contract checks for the repo-root `install` script (systemd install flow).

use std::fs;
use std::path::Path;
use std::process::Command;

/// `bash -n` must accept the install script.
pub fn verify_syntax(path: &Path) {
    let path_str = path.to_str().expect("install path must be UTF-8");
    let status = Command::new("bash")
        .args(["-n", path_str])
        .status()
        .unwrap_or_else(|e| panic!("spawn bash -n for {path_str}: {e}"));
    assert!(
        status.success(),
        "bash -n install must exit 0 (syntax); got {:?}",
        status.code()
    );
}

/// Script must document and parse `--systemd` and reject invocation without it.
pub fn verify_requires_systemd_flag(contents: &str) {
    assert!(
        contents.contains("--systemd"),
        "install must reference --systemd"
    );
    assert!(
        contents.contains("want_systemd"),
        "install must gate on a --systemd flag (e.g. want_systemd)"
    );
    assert!(
        contents.contains("Usage: $0 --systemd") || contents.contains("Usage: ${0} --systemd"),
        "install usage must mention --systemd"
    );
}

/// Script must honor INSTALL_PREFIX, INSTALL_BIN_DIR, INSTALL_CONFIG_DIR, INSTALL_SYSTEMD_DIR,
/// INSTALL_WEB_BUNDLE_DIR, INSTALL_SUPERVISOR_SOCKET_PATH, INSTALL_DAEMON_SOCKET_PATH.
pub fn verify_env_override_references(contents: &str) {
    for name in [
        "INSTALL_PREFIX",
        "INSTALL_BIN_DIR",
        "INSTALL_CONFIG_DIR",
        "INSTALL_SYSTEMD_DIR",
        "INSTALL_WEB_BUNDLE_DIR",
        // The supervisor socket path appears in two places install writes (supervisor.yaml,
        // tddy-supervisor.socket), so it has to be overridable in one place. daemon.yaml carries
        // no copy: tddy-supervisor tells the daemon its socket through the environment.
        "INSTALL_SUPERVISOR_SOCKET_PATH",
        "INSTALL_DAEMON_SOCKET_PATH",
    ] {
        assert!(
            contents.contains(name),
            "install must reference {name} for path overrides"
        );
    }
}

/// Production installs require root unless testing mode is enabled.
pub fn verify_root_check(contents: &str) {
    assert!(
        contents.contains("id -u"),
        "install must check root via id -u"
    );
}

/// Testing / CI skip for systemctl and root.
pub fn verify_no_systemctl_support(contents: &str) {
    assert!(
        contents.contains("INSTALL_NO_SYSTEMCTL"),
        "install must support INSTALL_NO_SYSTEMCTL"
    );
}

/// Optional `--update-systemd-unit` rewrite of the unit files (preserve manual edits by default).
pub fn verify_update_systemd_unit_flag(contents: &str) {
    assert!(
        contents.contains("--update-systemd-unit"),
        "install must document --update-systemd-unit for replacing the unit file"
    );
    assert!(
        contents.contains("want_update_unit"),
        "install must gate the unit rewrite on a --update-systemd-unit flag (e.g. want_update_unit)"
    );
}

/// Optional `--user` installs a per-user systemd service: gated flag, `systemctl --user`, and a
/// user-manager `[Install]` target (default.target rather than multi-user.target).
pub fn verify_user_flag_support(contents: &str) {
    assert!(contents.contains("--user"), "install must accept --user");
    assert!(
        contents.contains("want_user"),
        "install must gate on a --user flag (e.g. want_user)"
    );
    assert!(
        contents.contains("systemctl --user"),
        "install --user must drive systemctl with --user"
    );
    assert!(
        contents.contains("WantedBy=default.target"),
        "install --user unit must target default.target (user manager)"
    );
}

/// Optional `--headless` installs without requiring or shipping the tddy-web bundle.
pub fn verify_headless_flag_support(contents: &str) {
    assert!(
        contents.contains("--headless"),
        "install must accept --headless"
    );
    assert!(
        contents.contains("want_headless"),
        "install must gate on a --headless flag (e.g. want_headless)"
    );
}

/// `--desktop` installs the Tauri application instead of a systemd-managed daemon: it is its own
/// deployment, mutually exclusive with `--systemd`, it installs no unit and no service user, and it
/// renders `desktop.yaml.production` to the one file a release build reads.
pub fn verify_desktop_flag_support(contents: &str) {
    assert!(
        contents.contains("--desktop"),
        "install must accept --desktop"
    );
    assert!(
        contents.contains("want_desktop"),
        "install must gate on a --desktop flag (e.g. want_desktop)"
    );
    assert!(
        contents.contains("$0 --desktop") || contents.contains("${0} --desktop"),
        "install usage must mention --desktop, so an operator who runs the script bare is told \
         both deployments exist"
    );
    // A machine cannot host both: the service daemon and the application's own daemon would
    // contend for the same data directory and the same LiveKit identity.
    assert!(
        contents.contains("$want_systemd\" && \"$want_desktop")
            || contents.contains("\"$want_desktop\" && \"$want_systemd"),
        "install must reject --systemd and --desktop together"
    );
    assert!(
        contents.contains("desktop.yaml.production"),
        "install --desktop must render the desktop.yaml.production template"
    );
    // The release build reads exactly ~/.tddy/desktop.yaml and nothing else (see
    // packages/tddy-desktop/src-tauri/src/config_source.rs), so that is where the render lands.
    assert!(
        contents.contains("desktop.yaml"),
        "install --desktop must write the config as desktop.yaml"
    );
    assert!(
        contents.contains("INSTALL_TDDY_HOME"),
        "install --desktop must let INSTALL_TDDY_HOME relocate the application's home"
    );
    // The application's own process IS the daemon, so shipping a second daemon binary beside it
    // would install a service nothing starts.
    let desktop_binaries = contents
        .lines()
        .find(|l| l.trim_start().starts_with("DESKTOP_BINARIES="))
        .expect("install must declare a DESKTOP_BINARIES list for the --desktop install");
    for absent in ["tddy-daemon", "tddy-supervisor"] {
        assert!(
            !desktop_binaries.contains(absent),
            "install --desktop must not ship {absent}: the application hosts the daemon in its \
             own process ({desktop_binaries})"
        );
    }
    for present in [
        "tddy-coder",
        "tddy-tools",
        "tddy-sandbox-runner",
        "tddy-index-daemon",
    ] {
        assert!(
            desktop_binaries.contains(present),
            "install --desktop must ship {present} ({desktop_binaries})"
        );
    }
    // `./release --desktop` owns the build order — CLI binaries, then the tddy-web bundle, then the
    // Bazel production desktop binary and `scripts/bundle-desktop.sh`'s wrapping of it — because the
    // application embeds the bundle at build time. If the install grew its own copy of that sequence
    // the two would drift, and an app built by one path would carry a dashboard the other never
    // rebuilt.
    assert!(
        contents.contains("release\" --desktop") || contents.contains("release --desktop"),
        "install --desktop --build must delegate to ./release --desktop rather than repeating its \
         Bazel builds and its bundling itself"
    );
}

/// `desktop.yaml.production` must declare no `web_bundle_path:` — the application embeds its
/// dashboard at build time, so the key would name a directory nothing serves from.
///
/// It must declare `listen.web_port`, which is not the contradiction it looks like: the daemon binds
/// no TCP port, and the value names the loopback port a GitHub sign-in comes back on. Absent,
/// `tddy_daemon::runtime::build` refuses to assemble the daemon at all (`config.listen.web_port is
/// required`), so an install without it produces an application that cannot start.
///
/// Every placeholder it carries must be one `install` substitutes, or the installed config keeps a
/// literal `__NAME__` the daemon then reads as a path.
pub fn verify_desktop_config_template(install_contents: &str, desktop_yaml_production: &str) {
    assert!(
        !desktop_yaml_production
            .lines()
            .any(|l| l.trim_start().starts_with("web_bundle_path:")),
        "desktop.yaml.production must not declare web_bundle_path: the application embeds its \
         dashboard at build time"
    );
    assert!(
        desktop_yaml_production
            .lines()
            .any(|l| l.trim_start().starts_with("web_port:")),
        "desktop.yaml.production must declare listen.web_port: runtime::build refuses to assemble a \
         daemon without it, so the installed application would not start"
    );
    let mut rest = desktop_yaml_production;
    while let Some(start) = rest.find("__") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("__") else { break };
        let name = &after[..end];
        if name.chars().all(|c| c.is_ascii_uppercase() || c == '_') && !name.is_empty() {
            assert!(
                install_contents.contains(&format!("__{name}__")),
                "desktop.yaml.production carries the placeholder __{name}__, which install never \
                 substitutes: the rendered config would keep it literally"
            );
        }
        rest = &after[end + 2..];
    }
}

/// The default installs the GitHub release binaries; `--from-build` alone retains installing
/// from this checkout's build, and `--build` (which runs `./release`) implies it.
pub fn verify_from_build_flag_support(contents: &str) {
    assert!(
        contents.contains("--from-build"),
        "install must accept --from-build"
    );
    assert!(
        contents.contains("want_from_build"),
        "install must gate on a --from-build flag (e.g. want_from_build)"
    );
    assert!(
        contents.contains("gh release download") || contents.contains("releases/download"),
        "install must download the release binaries from GitHub by default"
    );
    assert!(
        contents.contains("SHA256SUMS"),
        "install must verify the downloaded release against its SHA256SUMS"
    );
    assert!(
        contents.contains("INSTALL_RELEASE_DIR"),
        "install must name the INSTALL_RELEASE_DIR offline seam for the GitHub source"
    );
    assert!(
        contents.contains("no GitHub release binary available for this platform"),
        "install must error naming the platform when the GitHub release holds no binary for it"
    );
    assert!(
        contents.contains("help: build this checkout"),
        "install's no-binary error must carry help text naming the --from-build build instead"
    );
}

/// Optional `--build` runs the release script.
pub fn verify_build_flag_invokes_release(contents: &str) {
    assert!(contents.contains("--build"), "install must accept --build");
    assert!(
        contents.contains("/release") || contents.contains("./release"),
        "install --build must invoke ./release"
    );
}

/// `daemon.yaml.production` sets `web_bundle_path`; install must deploy `packages/tddy-web/dist`
/// there so the path exists after install (otherwise the daemon serves a missing directory).
pub fn verify_install_deploys_web_static_assets(
    install_contents: &str,
    daemon_yaml_production: &str,
) {
    let bundle_decl = daemon_yaml_production
        .lines()
        .find(|l| l.trim_start().starts_with("web_bundle_path:"))
        .expect("daemon.yaml.production must declare web_bundle_path");
    assert!(
        install_contents.contains("packages/tddy-web/dist")
            || install_contents.contains("tddy-web/dist"),
        "install must copy the built tddy-web bundle into web_bundle_path ({bundle_decl}); \
         otherwise that path is missing on disk and the daemon cannot serve static files"
    );
}

/// Install copies `codex-acp` from `node_modules` when present; mandatory only when daemon config
/// lists agent id `codex-acp` or `INSTALL_BUNDLE_CODEX_ACP=1`.
pub fn verify_install_conditional_codex_acp_bundling(install_contents: &str) {
    assert!(
        install_contents.contains("node_modules/@zed-industries/codex-acp-"),
        "install must resolve @zed-industries/codex-acp platform package under node_modules"
    );
    assert!(
        install_contents.contains("${BIN_DIR}/codex-acp")
            || install_contents.contains("{BIN_DIR}/codex-acp"),
        "install must install codex-acp into BIN_DIR when bundling"
    );
    assert!(
        install_contents.contains("codex_acp_bundling_mandatory")
            || install_contents.contains("INSTALL_BUNDLE_CODEX_ACP"),
        "install must gate mandatory codex-acp bundling on config or INSTALL_BUNDLE_CODEX_ACP"
    );
}

/// Names of the shell variables holding a path this script generates a file at.
const GENERATED_FILE_VARIABLES: [&str; 5] = [
    "CONFIG_FILE",
    "SUPERVISOR_CONFIG_FILE",
    "UNIT_PATH",
    "UNIT_SOCKET_PATH",
    "APPARMOR_PROFILE_PATH",
];

/// No generated file may be the target of a redirect: `> "$DEST"` truncates `$DEST` *before* the
/// content is produced, so a failure mid-write leaves a 0-byte file — which the deliberate
/// "keep an existing file" guards then preserve on every later install, with no way to repair it.
/// Each one is rendered to a temp file and moved into place instead.
pub fn verify_generated_files_are_never_truncated_in_place(contents: &str) {
    for variable in GENERATED_FILE_VARIABLES {
        for redirect in [format!(">\"${variable}\""), format!("> \"${variable}\"")] {
            assert!(
                !contents.contains(&redirect),
                "install must not redirect onto ${variable} ({redirect} truncates it before the \
                 content exists); render to a temp file and move it into place"
            );
        }
    }
    for helper in ["atomically_write()", "render_template()"] {
        assert!(
            contents.contains(helper),
            "install must generate every file through {helper}"
        );
    }
    assert!(
        contents.contains("mktemp") && contents.contains("mv -f"),
        "install's generated-file helpers must write a temp file and move it into place"
    );
}

/// Placeholder values are data, not `sed` syntax: `#` (the delimiter) aborted the write and `&`
/// expanded to the whole match, so a socket path containing either produced an empty or a wrongly
/// rendered config. Substitution must not go through `sed`.
pub fn verify_placeholder_substitution_does_not_use_sed(contents: &str) {
    assert!(
        !contents.contains("sed -e \"s#__"),
        "install must not substitute placeholders with sed: a `#` in a value ends the expression \
         and an `&` expands to the whole match"
    );
}

/// The AppArmor profile is generated like every other file — an existing one is kept — and a
/// failing `apparmor_parser -r` (no AppArmor LSM on the host) must not abort an otherwise complete
/// install under `set -e`.
pub fn verify_apparmor_profile_is_guarded_and_its_reload_is_not_fatal(contents: &str) {
    assert!(
        contents.contains("if [[ -f \"$APPARMOR_PROFILE_PATH\" ]]"),
        "install must keep an existing AppArmor profile instead of overwriting operator edits"
    );
    let reload = contents
        .lines()
        .find(|line| line.contains("apparmor_parser -r \"$APPARMOR_PROFILE_PATH\""))
        .expect("install must reload the AppArmor profile it wrote");
    let reload = reload.trim_start();
    assert!(
        reload.starts_with("if ") || reload.starts_with("elif "),
        "install must handle a failing apparmor_parser instead of letting set -e abort a \
         half-completed install; got: {reload}"
    );
}

/// `Type=simple` makes `systemctl restart` succeed as soon as fork/exec does, so install must
/// observe the unit as active before reporting success — otherwise a crash-looping supervisor and a
/// healthy one are indistinguishable, and the legacy daemon unit is already disabled by then.
pub fn verify_supervisor_unit_is_verified_active(contents: &str) {
    assert!(
        contents.contains("systemctl is-active"),
        "install must check the supervisor unit's state after starting it"
    );
    assert!(
        contents.contains("verify_unit_running tddy-supervisor \"$UNIT_SETTLE_SAMPLES\""),
        "install must sample tddy-supervisor's state across a settle window before reporting done"
    );
}

/// An inherited `tddy-daemon.socket` keeps listening on the very path the supervisor is about to
/// bind, and `disable` neither disarms a listening socket nor survives a `preset-all`. The socket
/// must be disarmed before the service, and both must be masked, not just disabled.
pub fn verify_legacy_daemon_units_are_masked_socket_first(contents: &str) {
    let declaration = contents
        .lines()
        .find(|line| line.starts_with("LEGACY_DAEMON_UNITS="))
        .expect("install must declare LEGACY_DAEMON_UNITS");
    let socket = declaration.find("tddy-daemon.socket").unwrap_or_else(|| {
        panic!("LEGACY_DAEMON_UNITS must list tddy-daemon.socket: {declaration}")
    });
    let service = declaration.find("tddy-daemon.service").unwrap_or_else(|| {
        panic!("LEGACY_DAEMON_UNITS must list tddy-daemon.service: {declaration}")
    });
    assert!(
        socket < service,
        "tddy-daemon.socket must be disarmed before tddy-daemon.service, or a connect() in between \
         re-activates the legacy daemon: {declaration}"
    );
    assert!(
        contents.contains("systemctl mask \"$unit\""),
        "install must mask the legacy units: disable only drops the WantedBy symlink"
    );
    assert!(
        !contents.contains("systemctl disable --now"),
        "install must stop, disable and mask each legacy unit individually (socket first), not \
         `disable --now` them in declaration order"
    );
}

/// The unit-file heredocs are unquoted so `${...}` expands — which means a backtick or `$(` inside
/// one is executed while the unit is being written, and lands in the file as its output.
pub fn verify_unit_templates_contain_no_command_substitution(contents: &str) {
    for terminator in ["UNIT", "SOCKET"] {
        let body = contents
            .split_once(&format!("<<{terminator}\n"))
            .and_then(|(_, after)| after.split_once(&format!("\n{terminator}\n")))
            .map(|(body, _)| body)
            .unwrap_or_else(|| {
                panic!("install must write its unit file from a <<{terminator} heredoc")
            });
        for substitution in ["`", "$("] {
            assert!(
                !body.contains(substitution),
                "the <<{terminator} heredoc must not contain {substitution}: the heredoc is \
                 unquoted, so it would be executed and its output written into the unit file"
            );
        }
    }
}

/// Orchestration: syntax + static contracts (used by integration tests).
pub fn verify_install_script_contracts(path: &Path, daemon_yaml_production_path: &Path) {
    verify_syntax(path);
    let contents =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    verify_requires_systemd_flag(&contents);
    verify_env_override_references(&contents);
    verify_root_check(&contents);
    verify_no_systemctl_support(&contents);
    verify_update_systemd_unit_flag(&contents);
    verify_from_build_flag_support(&contents);
    verify_build_flag_invokes_release(&contents);
    verify_user_flag_support(&contents);
    verify_headless_flag_support(&contents);
    verify_desktop_flag_support(&contents);
    let prod = fs::read_to_string(daemon_yaml_production_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", daemon_yaml_production_path.display()));
    verify_install_deploys_web_static_assets(&contents, &prod);
    verify_install_conditional_codex_acp_bundling(&contents);
    verify_generated_files_are_never_truncated_in_place(&contents);
    verify_placeholder_substitution_does_not_use_sed(&contents);
    verify_apparmor_profile_is_guarded_and_its_reload_is_not_fatal(&contents);
    verify_supervisor_unit_is_verified_active(&contents);
    verify_legacy_daemon_units_are_masked_socket_first(&contents);
    verify_unit_templates_contain_no_command_substitution(&contents);
    let desktop_prod = fs::read_to_string(
        daemon_yaml_production_path
            .parent()
            .expect("daemon.yaml.production must live in the repo root")
            .join("desktop.yaml.production"),
    )
    .expect("read desktop.yaml.production");
    verify_desktop_config_template(&contents, &desktop_prod);
}

#[cfg(test)]
mod granular_tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_install_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("install")
    }

    fn read_repo_install() -> String {
        let p = repo_install_path();
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
    }

    fn repo_daemon_yaml_production_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("daemon.yaml.production")
    }

    fn read_repo_daemon_yaml_production() -> String {
        let p = repo_daemon_yaml_production_path();
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
    }

    #[test]
    fn install_bash_syntax_granular() {
        verify_syntax(&repo_install_path());
    }

    #[test]
    fn install_requires_systemd_flag_granular() {
        verify_requires_systemd_flag(&read_repo_install());
    }

    #[test]
    fn install_env_overrides_granular() {
        verify_env_override_references(&read_repo_install());
    }

    #[test]
    fn install_root_check_granular() {
        verify_root_check(&read_repo_install());
    }

    #[test]
    fn install_no_systemctl_granular() {
        verify_no_systemctl_support(&read_repo_install());
    }

    #[test]
    fn install_overwrite_systemd_unit_granular() {
        verify_update_systemd_unit_flag(&read_repo_install());
    }

    #[test]
    fn install_build_flag_granular() {
        verify_build_flag_invokes_release(&read_repo_install());
    }

    #[test]
    fn install_user_flag_granular() {
        verify_user_flag_support(&read_repo_install());
    }

    #[test]
    fn install_headless_flag_granular() {
        verify_headless_flag_support(&read_repo_install());
    }

    #[test]
    fn install_desktop_flag_granular() {
        verify_desktop_flag_support(&read_repo_install());
    }

    #[test]
    fn desktop_template_names_the_signin_callback_port_and_no_unsubstituted_placeholder() {
        // Given
        let script = read_repo_install();
        let template = std::fs::read_to_string(
            repo_install_path()
                .parent()
                .expect("install must live in the repo root")
                .join("desktop.yaml.production"),
        )
        .expect("read desktop.yaml.production");

        // Then
        verify_desktop_config_template(&script, &template);
    }

    #[test]
    fn install_deploys_web_bundle_granular() {
        verify_install_deploys_web_static_assets(
            &read_repo_install(),
            &read_repo_daemon_yaml_production(),
        );
    }

    #[test]
    fn install_conditional_codex_acp_granular() {
        verify_install_conditional_codex_acp_bundling(&read_repo_install());
    }

    #[test]
    fn never_truncates_a_generated_file_before_its_content_exists() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_generated_files_are_never_truncated_in_place(&script);
    }

    #[test]
    fn substitutes_placeholders_without_sed_so_a_value_is_never_read_as_syntax() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_placeholder_substitution_does_not_use_sed(&script);
    }

    #[test]
    fn keeps_an_existing_apparmor_profile_and_survives_a_failing_reload() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_apparmor_profile_is_guarded_and_its_reload_is_not_fatal(&script);
    }

    #[test]
    fn refuses_to_report_success_until_the_supervisor_unit_is_observed_active() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_supervisor_unit_is_verified_active(&script);
    }

    #[test]
    fn disarms_the_legacy_daemon_socket_before_its_service_and_masks_both() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_legacy_daemon_units_are_masked_socket_first(&script);
    }

    #[test]
    fn writes_unit_files_without_executing_anything_from_their_templates() {
        // Given / When
        let script = read_repo_install();

        // Then
        verify_unit_templates_contain_no_command_substitution(&script);
    }
}
