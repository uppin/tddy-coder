//! Which target a shell reaches, and the deadline a call carries by default.

use std::fmt;
use std::time::Duration;

/// The deadline an [`ExecRequest`](crate::ExecRequest) carries unless it is given one.
pub const DEFAULT_EXEC_DEADLINE: Duration = Duration::from_secs(60);

/// Which target a shell reaches, for errors and logs: the transport's tag and the target's name
/// as that transport knows it (an ssh `Host` alias).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShellAddress {
    /// The transport, e.g. `ssh`. A string, not an enum: a later transport adds its own tag
    /// without changing this type.
    pub transport: String,
    /// The target's name on that transport.
    pub name: String,
}

impl ShellAddress {
    pub fn new(transport: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            transport: transport.into(),
            name: name.into(),
        }
    }
}

impl fmt::Display for ShellAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} target {}", self.transport, self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn an_address_reads_as_its_transport_and_target() {
        // Given
        let address = ShellAddress::new("ssh", "buildbox");

        // When
        let shown = address.to_string();

        // Then
        assert_eq!(shown, "ssh target buildbox");
    }
}
