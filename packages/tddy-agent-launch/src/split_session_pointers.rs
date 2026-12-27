//! A split session's pointer, placed with #829's machinery ([`crate::cli_session_pointer`]): the
//! host's [`SplitSessionPointers`] port (`#agent-tools 25/28`).
//!
//! A split agent runs on this host, in its context dir, so its pointer is always on this host: the
//! bounded ssh path of an ssh session's pointer is never taken here.

use std::path::Path;

use crate::cli_session_pointer::{
    place_session_pointer_locally, remove_pointer_file, removing_session_pointer_on_exit,
    session_pointer_path, PlacedSessionPointer, PointerHost,
};
use tddy_cli_sessions::cli_session_manager::ExitHook;
use tddy_core::session_pointer::SessionPointer;
use tddy_rpc::Status;
use tddy_session_split::split_ports::SplitSessionPointers;

/// [`SplitSessionPointers`] on this host: [`crate::cli_session_pointer::place_session_pointer_locally`]
/// and [`crate::cli_session_pointer::removing_session_pointer_on_exit`].
pub struct HostSplitSessionPointers {
    /// The filesystem the pointer is placed and removed through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SplitSessionPointers for HostSplitSessionPointers {
    fn place(
        &self,
        pointer: &SessionPointer,
        session_dir: &Path,
        real_tddy_tools: &Path,
        on_exit: Option<ExitHook>,
    ) -> Result<Option<ExitHook>, Status> {
        let path = place_session_pointer_locally(&*self.fs, pointer, session_dir, real_tddy_tools)?;
        let placed = PlacedSessionPointer {
            bin_dir: Some(crate::cli_session_pointer::session_tools_bin_dir(
                session_dir,
            )),
            path,
            host: PointerHost::Local,
        };
        Ok(removing_session_pointer_on_exit(
            self.fs.clone(),
            on_exit,
            Some(placed),
            false,
        ))
    }

    fn remove(&self, session_dir: &Path) {
        remove_pointer_file(&*self.fs, &session_pointer_path(session_dir));
    }
}

#[cfg(test)]
mod split_session_pointers_tests;
