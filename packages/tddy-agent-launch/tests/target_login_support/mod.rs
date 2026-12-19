// Shared by several test binaries; each uses a subset of it.
#![allow(dead_code)]

//! A throwaway login on this machine, standing for a target a session's agent runs on
//! (`#target-key` 1/3).
//!
//! Real OpenSSH tools do the work: `ssh-keygen` makes the keys and `ssh-agent` is the target's own
//! agent, holding what `ssh-add` gave it. Only `ssh -G` is stood in for: OpenSSH reads
//! `~/.ssh/config` from the passwd home and never from `$HOME`, so the real one would answer with
//! the test runner's own config. The stand-in prints the `identityfile` lines a test names, the
//! way `ssh -G` prints them, `~/` and all.
//!
//! Every path lives under one short directory in `/tmp`: a Unix socket path is limited to about
//! 104 bytes, and the platform's temp root on macOS alone is half of that. The agent is stopped by
//! the pid it reported when it started, and by nothing else.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::{
    ExecObserver, ExecOutput, ExecRequest, InteractiveCommand, LocalShell, RemoteShell,
    RemoteShellError, ShellAddress, StreamedExec,
};

/// The name the throwaway target is addressed by.
const TARGET_NAME: &str = "tk-target";

/// Whether a key is protected.
#[derive(Debug, Clone, Copy)]
pub enum Passphrase {
    None,
    Is(&'static str),
}

/// A login on this machine, its home and runtime directory its own.
pub struct ATargetLogin {
    root: tempfile::TempDir,
    passphrases: BTreeMap<String, Passphrase>,
    agent_pid: Option<u32>,
}

/// A fresh login: an empty home with an `~/.ssh` directory, an empty runtime directory, no keys,
/// no agent, and an ssh config naming no identity file.
pub fn a_target_login() -> ATargetLogin {
    let root = tempfile::Builder::new()
        .prefix("tk")
        .tempdir_in("/tmp")
        .expect("a short directory for the target login");
    let login = ATargetLogin {
        root,
        passphrases: BTreeMap::new(),
        agent_pid: None,
    };
    for (dir, mode) in [
        (login.home().join(".ssh"), 0o700),
        (login.runtime_dir(), 0o700),
        (login.bin(), 0o755),
    ] {
        std::fs::create_dir_all(&dir).expect("a directory of the target login");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode))
            .expect("the directory's mode is set");
    }
    write_executable(
        &login.login_shell(),
        "#!/bin/sh\n[ \"$1\" = -lc ] || exit 64\nexec /bin/sh -c \"$2\"\n",
    );
    login.whose_ssh_config_names(&[])
}

impl ATargetLogin {
    /// A key `name` in `~/.ssh`, made by `ssh-keygen`, with its `.pub` beside it.
    pub fn with_key(mut self, name: &str, passphrase: Passphrase) -> Self {
        let words = match passphrase {
            Passphrase::None => "",
            Passphrase::Is(words) => words,
        };
        run_ok(
            Command::new(the_tool("ssh-keygen"))
                .args(["-q", "-t", "ed25519", "-C", name, "-N", words, "-f"])
                .arg(self.home().join(".ssh").join(name)),
            "ssh-keygen makes the key",
        );
        self.passphrases.insert(name.to_string(), passphrase);
        self
    }

    /// The target's `ssh -G <host>` prints `identityfile <file>` for each of `files`, in order.
    pub fn whose_ssh_config_names(self, files: &[&str]) -> Self {
        let identity_lines: String = files
            .iter()
            .map(|file| format!("echo 'identityfile {file}'\n"))
            .collect();
        write_executable(
            &self.bin().join("ssh"),
            &format!(
                "#!/bin/sh\n\
                 case \" $* \" in *\" -G \"*) ;; *) echo 'only ssh -G is stood in for' >&2; exit 255;; esac\n\
                 echo 'user git'\n\
                 echo 'hostname github.com'\n\
                 {identity_lines}"
            ),
        );
        self
    }

    /// The target runs its own `ssh-agent`, at `$XDG_RUNTIME_DIR/ssh-agent.socket` — where a
    /// systemd user agent listens.
    pub fn running_an_agent(mut self) -> Self {
        let output = run_ok(
            Command::new(the_tool("ssh-agent"))
                .arg("-a")
                .arg(self.agent_socket()),
            "ssh-agent starts",
        );
        let printed = String::from_utf8_lossy(&output.stdout);
        let pid = printed
            .split(';')
            .find_map(|part| part.trim().strip_prefix("SSH_AGENT_PID="))
            .and_then(|pid| pid.parse().ok())
            .unwrap_or_else(|| panic!("ssh-agent reports its pid: {printed}"));
        self.agent_pid = Some(pid);
        self
    }

    /// The target's agent holds key `name`, unlocked with its passphrase by `ssh-add`.
    pub fn whose_agent_holds(self, name: &str) -> Self {
        let words = match self.passphrases.get(name) {
            Some(Passphrase::Is(words)) => *words,
            Some(Passphrase::None) => "",
            None => panic!("no key {name} was made"),
        };
        let askpass = self.root.path().join("askpass");
        write_executable(&askpass, "#!/bin/sh\nprintf '%s\\n' \"$TK_PASSPHRASE\"\n");
        run_ok(
            Command::new(the_tool("ssh-add"))
                .arg(self.home().join(".ssh").join(name))
                .env("SSH_AUTH_SOCK", self.agent_socket())
                .env("SSH_ASKPASS", &askpass)
                .env("SSH_ASKPASS_REQUIRE", "force")
                .env("DISPLAY", "none")
                .env("TK_PASSPHRASE", words)
                .stdin(std::process::Stdio::null()),
            "ssh-add loads the key",
        );
        self
    }

    /// Key `name`'s files are removed from `~/.ssh` — an identity held only by the agent.
    pub fn without_key_files(self, name: &str) -> Self {
        let private = self.home().join(".ssh").join(name);
        std::fs::remove_file(&private).expect("the private key is removed");
        std::fs::remove_file(private.with_extension("pub")).expect("the public key is removed");
        self
    }

    /// The shell a session reaches this login through.
    pub fn shell(&self) -> ALoginShell {
        ALoginShell {
            local: Arc::new(LocalShell::new()),
            environment: format!(
                "HOME={home}; XDG_RUNTIME_DIR={run}; PATH={path}; SHELL={shell}; \
                 export HOME XDG_RUNTIME_DIR PATH SHELL; unset SSH_AUTH_SOCK; ",
                home = quoted(&self.home()),
                run = quoted(&self.runtime_dir()),
                path = quoted_str(&format!(
                    "{}:{}:/usr/bin:/bin",
                    self.bin().display(),
                    the_tool("ssh-keygen")
                        .parent()
                        .expect("the OpenSSH tools live in a directory")
                        .display()
                )),
                shell = quoted(&self.login_shell()),
            ),
        }
    }

    /// How a refusal names this target.
    pub fn address(&self) -> String {
        TARGET_NAME.to_string()
    }

    /// Key `name`'s private file, as the target's shell spells it.
    pub fn key_path(&self, name: &str) -> String {
        self.home()
            .join(".ssh")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    /// Where the target's agent listens.
    pub fn agent_socket(&self) -> String {
        self.runtime_dir()
            .join("ssh-agent.socket")
            .to_string_lossy()
            .into_owned()
    }

    /// Where an agent started on the target by hand — or by tddy, when the target had none —
    /// listens: `~/.ssh/agent.sock`.
    pub fn hand_started_agent_socket(&self) -> String {
        self.home()
            .join(".ssh/agent.sock")
            .to_string_lossy()
            .into_owned()
    }

    /// Where `~/.ssh/tddy-agent.sock` leads, if it exists.
    pub fn stable_link(&self) -> Option<String> {
        std::fs::read_link(self.home().join(".ssh/tddy-agent.sock"))
            .ok()
            .map(|to| to.to_string_lossy().into_owned())
    }

    fn home(&self) -> PathBuf {
        self.root.path().join("h")
    }

    fn runtime_dir(&self) -> PathBuf {
        self.root.path().join("r")
    }

    fn bin(&self) -> PathBuf {
        self.root.path().join("b")
    }

    fn login_shell(&self) -> PathBuf {
        self.root.path().join("login-shell")
    }
}

impl Drop for ATargetLogin {
    fn drop(&mut self) {
        if let Some(pid) = self.agent_pid {
            // Only the agent this login started, by the pid it reported.
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
        // And the agent tddy started on the target, by the pid it recorded there.
        if let Ok(pid) = std::fs::read_to_string(self.home().join(".ssh/tddy-agent.pid")) {
            let pid = pid.trim();
            if !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit()) {
                let _ = Command::new("kill").arg(pid).status();
            }
        }
    }
}

/// This machine as the target, every command run inside the login's environment.
pub struct ALoginShell {
    local: Arc<LocalShell>,
    environment: String,
}

impl ALoginShell {
    fn inside(&self, command: &str) -> String {
        format!("{}{command}", self.environment)
    }
}

#[async_trait]
impl RemoteShell for ALoginShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("ssh", TARGET_NAME)
    }

    async fn exec(&self, mut request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        request.command = self.inside(&request.command);
        self.local.exec(request).await
    }

    async fn exec_observed(
        &self,
        mut request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        request.command = self.inside(&request.command);
        self.local.exec_observed(request, observer).await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.local.exec_streamed(&self.inside(command)).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.local.interactive(&self.inside(command))
    }
}

/// Where this machine keeps the OpenSSH tool `name` (the dev shell's).
fn the_tool(name: &str) -> PathBuf {
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("command -v {name}"))
        .output()
        .expect("a shell runs on this host");
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    assert!(!path.is_empty(), "{name} is on this machine's PATH");
    PathBuf::from(path)
}

fn run_ok(command: &mut Command, what: &str) -> std::process::Output {
    let output = command.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        output.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn write_executable(path: &Path, script: &str) {
    std::fs::write(path, script).expect("the script is written");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("the script is executable");
}

fn quoted(path: &Path) -> String {
    quoted_str(&path.to_string_lossy())
}

fn quoted_str(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
