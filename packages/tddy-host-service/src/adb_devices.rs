//! The Android devices and emulators `adb devices -l` lists (`#remote-deploy` 2/9).

use std::path::PathBuf;

/// One line of `adb devices -l`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    /// The serial adb addresses it by, e.g. `emulator-5554`.
    pub serial: String,
    /// `device`, `offline`, `unauthorized`, … as adb reports it.
    pub state: String,
    /// The `model:` field, underscores as adb prints them; `None` when adb gives none.
    pub model: Option<String>,
}

/// Lists this host's adb devices. An `Err` is a host where they cannot be listed (no `adb`).
pub trait AdbDeviceLister: Send + Sync {
    fn devices(&self) -> Result<Vec<AdbDevice>, String>;
}

/// Parse `adb devices -l` output: the header line and blank lines are skipped.
pub fn parse_adb_devices(stdout: &str) -> Vec<AdbDevice> {
    // TODO(deploy-targets): implement
    let _ = stdout;
    todo!("deploy-targets: parse_adb_devices")
}

/// The production [`AdbDeviceLister`]: runs `<adb> devices -l`.
#[derive(Debug, Clone)]
pub struct AdbCommandLister {
    adb: PathBuf,
}

impl AdbCommandLister {
    /// `adb` is the binary to run — a bare `adb` resolves on `PATH`.
    pub fn new(adb: PathBuf) -> Self {
        Self { adb }
    }
}

impl AdbDeviceLister for AdbCommandLister {
    fn devices(&self) -> Result<Vec<AdbDevice>, String> {
        // TODO(deploy-targets): implement — run `<adb> devices -l`, stdin null, and parse.
        let _ = &self.adb;
        todo!("deploy-targets: AdbCommandLister::devices")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_adb_devices_reads_serial_state_and_model() {
        // Given
        let stdout = "List of devices attached\n\
            emulator-5554          device product:sdk_gphone64_arm64 model:Pixel_8 device:emu64a transport_id:1\n\
            R58M123ABC             unauthorized usb:1-1 transport_id:2\n\
            emulator-5556          offline transport_id:3\n\n";

        // When
        let devices = parse_adb_devices(stdout);

        // Then
        assert_eq!(
            devices,
            vec![
                AdbDevice {
                    serial: "emulator-5554".to_string(),
                    state: "device".to_string(),
                    model: Some("Pixel_8".to_string()),
                },
                AdbDevice {
                    serial: "R58M123ABC".to_string(),
                    state: "unauthorized".to_string(),
                    model: None,
                },
                AdbDevice {
                    serial: "emulator-5556".to_string(),
                    state: "offline".to_string(),
                    model: None,
                },
            ]
        );
    }
}
