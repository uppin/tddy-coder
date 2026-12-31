//! The one-call start against a real host script (#host-launch 3/5): a test-authored bash
//! script stands in for the tailored `tddy-start-session` a host could have, executed by a real
//! `LocalShell` through the real start path. It proves the daemon arm end to end: the script
//! runs once, the manifest's files land byte-exact in the worktree, the agent start follows
//! the file placement, and the daemon records the launched session from the result line.
//!
//! The script reads the framed manifest off stdin the way a tailored script would (header
//! lengths, base64 body, end marker), writes every file, then starts the agent — a fake `tmux`
//! on its path — and prints the result line. A marker file it appends proves the order: files
//! before the agent start, and a single run.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;

use pretty_assertions::assert_eq;
use tddy_agent_launch::launch_manifest::{
    launch_target_session, LaunchManifest, LaunchScriptResult, LaunchStartError,
    LegacyTargetLaunch, ManifestFile,
};
use tddy_remote_shell::LocalShell;

/// The legacy path, unreachable past the gate: the dispatch runs the script here.
struct NoLegacy;

#[async_trait::async_trait]
impl LegacyTargetLaunch for NoLegacy {
    async fn launch_legacy(
        &self,
        _manifest: &LaunchManifest,
    ) -> Result<LaunchScriptResult, LaunchStartError> {
        panic!("the one-call launch never takes the legacy path");
    }
}

fn write_executable(path: &std::path::Path, body: &str) {
    std::fs::write(path, body).expect("the test script is written");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("the test script is executable");
}

#[tokio::test]
async fn a_host_script_places_the_manifest_and_starts_the_agent_in_one_call() {
    // Given a scratch home holding the host's installed start script, a worktree, and a
    // marker file the script appends — plus a fake tmux on the script's own path
    let scratch = tempfile::tempdir().expect("a scratch directory for the host");
    let home = scratch.path().join("home");
    let bin = home.join(".tddy/bin");
    let work = scratch.path().join("work");
    let marker = scratch.path().join("marker.log");
    let manifest_json = scratch.path().join("manifest.json");
    let fakebin = scratch.path().join("fakebin");
    for dir in [&bin, &work, &fakebin] {
        std::fs::create_dir_all(dir).expect("a directory of the scratch host");
    }
    write_executable(
        &fakebin.join("tmux"),
        &format!(
            "#!/bin/sh\necho \"tmux-started $*\" >> '{}'\n",
            marker.display()
        ),
    );
    // Newlines are explicit below: a `\`-continued Rust string strips the next line's
    // leading whitespace, which would de-indent the Python block.
    let decode = concat!(
        "import json,sys,os\n",
        "manifest=json.load(open(sys.argv[1]))\n",
        "work=sys.argv[2]\n",
        "marker=sys.argv[3]\n",
        "log=open(marker,\"a\")\n",
        "log.write(\"session: %s\\n\" % manifest[\"session_id\"])\n",
        "log.write(\"worktree: %s\\n\" % manifest[\"worktree_path\"])\n",
        "log.write(\"argv: %s\\n\" % \" \".join(manifest[\"agent_argv\"]))\n",
        "log.close()\n",
        "for f in manifest[\"files\"]:\n",
        "    p=f[\"path\"] if os.path.isabs(f[\"path\"]) else os.path.join(work,f[\"path\"])\n",
        "    os.makedirs(os.path.dirname(p),exist_ok=True)\n",
        "    open(p,\"w\").write(f[\"contents\"])\n",
        "    import os\n",
        "    os.chmod(p,0o755 if f.get(\"executable\") else 0o644)\n",
    );
    let script = format!(
        "#!/bin/sh\n\
         set -eu\n\
         command -v python3 >/dev/null || {{ echo 'the test host has no python3' >&2; exit 99; }}\n\
         echo \"run\" >> '{marker}'\n\
         {{\n\
           IFS=' ' read -r tag json_len body_len\n\
           body=\"\"\n\
           while IFS= read -r line; do\n\
             case \"$line\" in *TDDY-MANIFEST-END*) break;; esac\n\
             body=\"$body$line\"\n\
           done\n\
         }}\n\
         printf '%s' \"$body\" | tr -d '\\r' | base64 -d > '{manifest}'\n\
         python3 - '{manifest}' '{work}' '{marker}' <<'PYEOF'\n\
         {decode}\
         PYEOF\n\
         echo \"files-placed\" >> '{marker}'\n\
         '{faketmux}' new-session -d -s tddy-session-9\n\
         echo \"agent-started $$\" >> '{marker}'\n\
         printf '{{\"tmux_session\":\"tddy-session-9\",\"agent_pid\":%s}}\\n' \"$$\"\n",
        marker = marker.display(),
        manifest = manifest_json.display(),
        work = work.display(),
        faketmux = fakebin.join("tmux").display(),
        decode = decode,
    );
    write_executable(&bin.join("tddy-start-session"), &script);

    // And a manifest built the way the launch site builds it: the slot files at the paths
    // the agent is told, the session pointer and its wrapper at their target-absolute
    // session-home paths, the agent's argv and environment, the worktree and session id
    let prompt = "build the thing\nwith a second line — quotes \"hi\", ünicode\n";
    let settings = "{\"hooks\": [\"pre\"]}\n";
    let deep = "deep\n";
    let session_home = scratch.path().join("home/.tddy/sessions/session-9");
    let manifest = LaunchManifest {
        session_id: "session-9".to_string(),
        worktree_path: work.to_string_lossy().into_owned(),
        files: vec![
            ManifestFile {
                path: work.join(".tddy/prompt.md").to_string_lossy().into_owned(),
                contents: prompt.to_string(),
                executable: false,
            },
            ManifestFile {
                path: work
                    .join(".tddy/settings.json")
                    .to_string_lossy()
                    .into_owned(),
                contents: settings.to_string(),
                executable: false,
            },
            ManifestFile {
                path: work
                    .join(".tddy/nested/deep.txt")
                    .to_string_lossy()
                    .into_owned(),
                contents: deep.to_string(),
                executable: false,
            },
            ManifestFile {
                path: session_home
                    .join("session.json")
                    .to_string_lossy()
                    .into_owned(),
                contents: "{\"socket\": null}".to_string(),
                executable: false,
            },
            ManifestFile {
                path: session_home
                    .join("bin/tddy-tools")
                    .to_string_lossy()
                    .into_owned(),
                contents: "#!/bin/sh\nexec 'tddy-tools' --session-file 'session.json' \"$@\"\n"
                    .to_string(),
                executable: true,
            },
        ],
        agent_argv: vec!["claude".to_string(), "--print".to_string()],
        environment: [("TDDY_SESSION".to_string(), "session-9".to_string())]
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
        expected_script_sha256: tddy_host_roster_scripts::launch_script_sha256(&script),
        worktree_scripts: vec![],
    };
    let installed = manifest.expected_script_sha256.clone();

    // When the session is started through the real start path, `~` resolving to the
    // scratch home so the installed script is the one that runs
    // (One test in this file: no other test shares this process's `HOME`.)
    let previous_home = std::env::var_os("HOME");
    std::env::set_var("HOME", &home);
    let outcome = launch_target_session(
        &LocalShell::new(),
        &manifest,
        Some(&installed),
        false,
        &NoLegacy,
        false,
    )
    .await;
    match &previous_home {
        Some(home) => std::env::set_var("HOME", home),
        None => std::env::remove_var("HOME"),
    }

    // Then the daemon recorded the launched session from the script's result line
    let result = outcome.expect("the start succeeds");
    assert_eq!(result.tmux_session, "tddy-session-9");
    let pid = result
        .agent_pid
        .expect("the script reports its agent's pid");

    // And the script ran once, read the manifest, placed the files, and only then started
    // the agent — in that order
    let marks = std::fs::read_to_string(&marker).expect("the marker is read");
    assert_eq!(
        marks.lines().collect::<Vec<_>>(),
        vec![
            "run",
            "session: session-9",
            format!("worktree: {}", work.display()).as_str(),
            "argv: claude --print",
            "files-placed",
            "tmux-started new-session -d -s tddy-session-9",
            format!("agent-started {pid}").as_str(),
        ],
        "{marks}"
    );

    // And every file landed byte-exact where the agent is told
    assert_eq!(
        std::fs::read(work.join(".tddy/prompt.md")).expect("the prompt lands"),
        prompt.as_bytes()
    );
    assert_eq!(
        std::fs::read(work.join(".tddy/settings.json")).expect("the settings land"),
        settings.as_bytes()
    );
    assert_eq!(
        std::fs::read(work.join(".tddy/nested/deep.txt")).expect("the nested file lands"),
        deep.as_bytes()
    );
    // And the session pointer and its wrapper landed at their absolute session-home paths —
    // never in the worktree — the wrapper installed executable
    assert_eq!(
        std::fs::read(session_home.join("session.json")).expect("the pointer lands"),
        b"{\"socket\": null}"
    );
    assert!(!work.join(".tddy/session.json").exists());
    assert_eq!(
        std::fs::metadata(session_home.join("bin/tddy-tools"))
            .expect("the wrapper lands")
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
}
