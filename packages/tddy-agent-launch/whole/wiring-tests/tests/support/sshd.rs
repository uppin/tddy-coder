//! A user-mode `sshd` on an ephemeral loopback port, serving one bare repository to one key.

use std::fs::File;
use std::net::{TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

const LOG_FILE: &str = "sshd.log";

/// What the client believes about the server's host key.
#[derive(Clone, Copy)]
pub enum HostTrust {
    /// Accepts the key unseen, so no host-key question is ever asked.
    Trusted,
    /// Has never seen the key and is told to ask — ssh then asks through its askpass helper.
    Unknown,
}

/// How the client's key relates to what the server will accept.
#[derive(Clone, Copy)]
enum KeyKind {
    PassphraseProtected(&'static str),
    Unprotected,
    UnprotectedButNotAuthorized,
}

pub struct SshdBuilder {
    key: KeyKind,
    trust: HostTrust,
}

pub fn an_sshd() -> SshdBuilder {
    SshdBuilder {
        key: KeyKind::Unprotected,
        trust: HostTrust::Trusted,
    }
}

impl SshdBuilder {
    pub fn authorizing_a_passphrase_protected_key(mut self, passphrase: &'static str) -> Self {
        self.key = KeyKind::PassphraseProtected(passphrase);
        self
    }

    pub fn rejecting_the_clients_unprotected_key(mut self) -> Self {
        self.key = KeyKind::UnprotectedButNotAuthorized;
        self
    }

    pub fn unknown_to_the_client(mut self) -> Self {
        self.trust = HostTrust::Unknown;
        self
    }

    pub fn started(self) -> SshdFixture {
        SshdFixture::start(self)
    }
}

pub struct SshdFixture {
    dir: tempfile::TempDir,
    connections: SshdPerConnection,
    key: PathBuf,
    trust: HostTrust,
    repo: PathBuf,
}

impl SshdFixture {
    fn start(builder: SshdBuilder) -> Self {
        let dir = tempfile::tempdir().expect("a directory for the sshd fixture");
        let root = dir.path();

        run(Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", ""])
            .arg("-f")
            .arg(root.join("hostkey")));

        let key_dir = root.join("client");
        std::fs::create_dir_all(&key_dir).expect("the client key directory");
        let key = key_dir.join("id_clone");
        let passphrase = match builder.key {
            KeyKind::PassphraseProtected(passphrase) => passphrase,
            KeyKind::Unprotected | KeyKind::UnprotectedButNotAuthorized => "",
        };
        run(Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", passphrase])
            .arg("-f")
            .arg(&key));

        let authorized = root.join("authorized_keys");
        match builder.key {
            KeyKind::UnprotectedButNotAuthorized => {
                // A different key is authorized, so the client's is valid but not welcome here.
                run(Command::new("ssh-keygen")
                    .args(["-q", "-t", "ed25519", "-N", ""])
                    .arg("-f")
                    .arg(root.join("someone-else")));
                std::fs::copy(root.join("someone-else.pub"), &authorized).expect("authorized_keys");
            }
            _ => {
                std::fs::copy(key.with_extension("pub"), &authorized).expect("authorized_keys");
            }
        }

        let repo = seed_a_bare_repository(root);

        let config = root.join("sshd_config");
        std::fs::write(
            &config,
            format!(
                "HostKey {host}\nAuthorizedKeysFile {authorized}\nUsePAM no\nStrictModes no\n\
                 PasswordAuthentication no\nKbdInteractiveAuthentication no\nLogLevel VERBOSE\n",
                host = root.join("hostkey").display(),
                authorized = authorized.display(),
            ),
        )
        .expect("sshd_config");
        let log = File::create(root.join(LOG_FILE)).expect("a log for the sshd fixture");
        let connections = SshdPerConnection::listening(config, log);

        Self {
            dir,
            connections,
            key,
            trust: builder.trust,
            repo,
        }
    }

    pub fn clone_url(&self) -> String {
        format!(
            "ssh://{}@127.0.0.1:{}{}",
            super::current_os_user(),
            self.connections.port,
            self.repo.display()
        )
    }

    /// The ssh arguments that make this server reachable by this key and nothing else — what a
    /// real host would have in the OS user's `~/.ssh/config`, passed on the command line because a
    /// test cannot edit the real home.
    pub fn client_ssh_args(&self) -> Vec<String> {
        let known_hosts = match self.trust {
            HostTrust::Trusted => "/dev/null".to_string(),
            HostTrust::Unknown => {
                let empty = self.dir.path().join("known_hosts");
                std::fs::write(&empty, "").expect("an empty known_hosts");
                empty.display().to_string()
            }
        };
        let strictness = match self.trust {
            HostTrust::Trusted => "no",
            HostTrust::Unknown => "ask",
        };
        [
            "-F".to_string(),
            "/dev/null".to_string(),
            "-i".to_string(),
            self.key.display().to_string(),
            "-o".to_string(),
            "IdentitiesOnly=yes".to_string(),
            "-o".to_string(),
            format!("StrictHostKeyChecking={strictness}"),
            "-o".to_string(),
            format!("UserKnownHostsFile={known_hosts}"),
        ]
        .into_iter()
        .collect()
    }

    /// `SHA256:…`, in the form `ssh-add -l` prints.
    pub fn key_fingerprint(&self) -> String {
        let out = Command::new("ssh-keygen")
            .args(["-lf"])
            .arg(self.key.with_extension("pub"))
            .output()
            .expect("ssh-keygen -l runs");
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .split_whitespace()
            .nth(1)
            .expect("a fingerprint column")
            .to_string()
    }

    pub fn key_file_name(&self) -> &str {
        self.key
            .file_name()
            .and_then(|n| n.to_str())
            .expect("a UTF-8 key file name")
    }

    /// What the server logged so far: why it refused or dropped a client, which the client is not told.
    pub fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join(LOG_FILE)).expect("the sshd fixture's log")
    }

    /// The commit the served repository is at.
    pub fn repo_head(&self) -> String {
        git_head(&self.repo)
    }
}

/// A loopback listener that gives each connection to an `sshd -i` of its own.
///
/// `sshd` cannot be told to take a free port, and a port found for it can go to another program before
/// it binds. This listener is bound once and kept, so the port is the fixture's from the start and a
/// client never has to wait for the server to come up.
struct SshdPerConnection {
    port: u16,
    stopping: Arc<AtomicBool>,
    accepting: Option<JoinHandle<Vec<Child>>>,
}

impl SshdPerConnection {
    fn listening(config: PathBuf, log: File) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("an ephemeral port");
        let port = listener.local_addr().expect("its address").port();
        let stopping = Arc::new(AtomicBool::new(false));
        let accepting = std::thread::spawn({
            let stopping = Arc::clone(&stopping);
            move || {
                let mut servers = Vec::new();
                for connection in listener.incoming() {
                    let connection = connection.expect("a client of the sshd fixture");
                    if stopping.load(Ordering::SeqCst) {
                        break;
                    }
                    servers.push(serve(connection, &config, &log));
                }
                servers
            }
        });
        Self {
            port,
            stopping,
            accepting: Some(accepting),
        }
    }
}

impl Drop for SshdPerConnection {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // Wakes the accept this stops.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        let servers = self.accepting.take().and_then(|thread| thread.join().ok());
        for mut server in servers.into_iter().flatten() {
            let _ = server.kill();
            let _ = server.wait();
        }
    }
}

fn serve(connection: TcpStream, config: &Path, log: &File) -> Child {
    let input = OwnedFd::from(connection.try_clone().expect("the connection, for reading"));
    Command::new(sshd_binary())
        .args(["-i", "-e", "-f"])
        .arg(config)
        .stdin(input)
        .stdout(OwnedFd::from(connection))
        .stderr(log.try_clone().expect("the log, for one more server"))
        .spawn()
        .expect("sshd starts")
}

/// The commit a checkout is at.
pub fn git_head(repo: &Path) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git rev-parse runs");
    assert!(out.status.success(), "{} has no HEAD", repo.display());
    String::from_utf8(out.stdout)
        .expect("UTF-8")
        .trim()
        .to_string()
}

fn seed_a_bare_repository(root: &Path) -> PathBuf {
    let bare = root.join("served.git");
    let seed = root.join("seed");
    run(tddy_workspace_bins::git_stub::command()
        .args(["init", "-q", "--bare"])
        .arg(&bare));
    run(tddy_workspace_bins::git_stub::command()
        .args(["init", "-q"])
        .arg(&seed));
    run(tddy_workspace_bins::git_stub::command()
        .arg("-C")
        .arg(&seed)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "seed",
        ]));
    run(tddy_workspace_bins::git_stub::command()
        .arg("-C")
        .arg(&seed)
        .args(["push", "-q"])
        .arg(&bare)
        .arg("HEAD:refs/heads/main"));
    // A bare repo's HEAD names a branch; point it at the one just pushed.
    run(tddy_workspace_bins::git_stub::command()
        .arg("-C")
        .arg(&bare)
        .args(["symbolic-ref", "HEAD", "refs/heads/main"]));
    bare
}

/// `sshd` is not on a user's `PATH` on most systems; its usual homes are searched in order.
fn sshd_binary() -> PathBuf {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain([PathBuf::from("/usr/sbin"), PathBuf::from("/usr/local/sbin")])
        .map(|dir| dir.join("sshd"))
        .find(|candidate| candidate.is_file())
        .expect("an `sshd` binary (OpenSSH server) on PATH or in /usr/sbin — the nix dev shell provides one")
}

fn run(command: &mut Command) {
    let status = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("the fixture command starts");
    assert!(status.success(), "fixture command failed: {command:?}");
}
