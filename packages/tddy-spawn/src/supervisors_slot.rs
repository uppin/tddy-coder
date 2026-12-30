//! The supervisors this process was given by its binary: what reaches `tddy-supervisor`.

use std::sync::{Arc, OnceLock};

use tddy_supervisor_api::api::calls::Supervisors;

static SUPERVISORS: OnceLock<Arc<dyn Supervisors>> = OnceLock::new();

/// An implementation was already installed in this process; the first one stays.
#[derive(Debug)]
pub struct SupervisorsAlreadyInstalled;

impl std::fmt::Display for SupervisorsAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the supervisor client is already installed")
    }
}

impl std::error::Error for SupervisorsAlreadyInstalled {}

/// Nothing installed an implementation in this process.
#[derive(Debug)]
pub struct NoSupervisors;

impl std::fmt::Display for NoSupervisors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no supervisor client is installed in this process")
    }
}

impl std::error::Error for NoSupervisors {}

/// Hand this process's way of reaching a supervisor to the spawn subsystem.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation.
/// Until it is called, every supervised operation fails with [`NoSupervisors`]; nothing is spawned
/// locally instead.
pub fn install_supervisors(
    supervisors: Arc<dyn Supervisors>,
) -> Result<(), SupervisorsAlreadyInstalled> {
    SUPERVISORS
        .set(supervisors)
        .map_err(|_| SupervisorsAlreadyInstalled)
}

/// The installed implementation.
pub fn supervisors() -> Result<Arc<dyn Supervisors>, NoSupervisors> {
    SUPERVISORS.get().cloned().ok_or(NoSupervisors)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::NoSupervisors;
    use crate::supervisor_client::connect_supervisor;

    #[tokio::test]
    async fn reaching_a_supervisor_with_nothing_installed_names_the_socket_and_the_install() {
        // Given a process that installed no supervisor client
        let socket = Path::new("/run/tddy-supervisor.sock");

        // When
        let refused = connect_supervisor(socket)
            .await
            .expect_err("nothing was installed to reach it with");

        // Then
        assert_eq!(
            format!("{refused:#}"),
            format!(
                "could not reach tddy-supervisor at /run/tddy-supervisor.sock: {NoSupervisors}"
            )
        );
    }
}
