//! The tests of the child-exit channel's interface types.
//!
//! `ChildExit`, `ExitSender`, `ExitReceiver`, `HolderGone` and `exit_channel` live in the
//! interface (`tddy_task_api::api`), which cannot carry tests of its own — an `:api` target is a
//! `rust_library` alone — so the channel's behaviour is proven here, through the implementation's
//! re-export.

#[cfg(test)]
mod tests {
    use crate::api::{exit_channel, ChildExit, HolderGone};

    #[tokio::test]
    async fn the_receiver_resolves_with_the_exit_its_holder_reported() {
        // Given
        let (holder, daemon) = exit_channel();

        // When
        holder.send(ChildExit::with_code(3));

        // Then
        assert_eq!(daemon.exited().await, Ok(ChildExit::with_code(3)));
    }

    #[tokio::test]
    async fn the_receiver_resolves_as_holder_gone_when_the_holder_drops_without_reporting() {
        // Given
        let (holder, daemon) = exit_channel();

        // When
        drop(holder);

        // Then
        assert_eq!(daemon.exited().await, Err(HolderGone));
    }
}
