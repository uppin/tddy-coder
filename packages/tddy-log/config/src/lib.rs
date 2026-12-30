//! The log sink's YAML configuration values: [`LogConfig`] and the selectors, policies,
//! outputs and rotation settings it names.
//!
//! A library of values so the crates that name a log section — the daemon's `daemon.yaml`, the
//! tddy-coder config — can hold one without depending on the log sink that applies it
//! (`tddy-log` reads and writes, this crate only describes).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

// -----------------------------------------------------------------------------
// Log config types (YAML-deserializable)
// -----------------------------------------------------------------------------

/// The level a process with no `log:` section logs at: what `rust_log` names, in any case, else
/// `Info`. The caller reads the variable.
#[must_use]
pub fn level_without_config(rust_log: Option<&str>) -> log::LevelFilter {
    rust_log
        .and_then(|name| name.parse().ok())
        .unwrap_or(log::LevelFilter::Info)
}

/// Top-level log configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LogConfig {
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub loggers: HashMap<String, LoggerDefinition>,
    pub default: DefaultLogPolicy,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policies: Vec<LogPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<LogRotation>,
}

/// Named logger: output target and optional format.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoggerDefinition {
    pub output: LogOutput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// Default policy when no selector matches.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultLogPolicy {
    #[serde(default = "default_level")]
    pub level: log::LevelFilter,
    pub logger: String,
}

fn default_level() -> log::LevelFilter {
    log::LevelFilter::Info
}

/// Per-selector policy (first match wins).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LogPolicy {
    pub selector: LogSelector,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<log::LevelFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logger: Option<String>,
}

/// Selector for matching log records.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum LogSelector {
    Target { target: String },
    ModulePath { module_path: String },
    Heuristic { heuristic: HeuristicSelector },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeuristicSelector {
    pub message_contains: String,
}

/// Output destination for log lines. [`LogOutput::Many`] fans one logger out to several
/// destinations at once, so a dev run can be visible on the terminal *and* recorded in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutput {
    Stderr,
    Stdout,
    File(PathBuf),
    Buffer,
    Mute,
    Many(Vec<LogOutput>),
}

impl LogOutput {
    /// Build a destination from a list, normalizing it: nested lists are flattened (so
    /// `[[stderr, x]]` is not a shape of its own), a destination repeated in the same list is
    /// kept only at its first position (writing one line twice to one file or one terminal has
    /// no use and reads as a logging bug), and a list that ends up with a single destination
    /// becomes that plain destination. Returns `None` for an empty list: "write nowhere" is
    /// spelled `mute`, so an empty list is a mistake rather than a silent way to say it.
    ///
    /// File paths are compared as written, not canonicalized — the files usually do not exist
    /// yet when a config is parsed.
    pub fn fan_out(destinations: Vec<LogOutput>) -> Option<LogOutput> {
        let mut flattened = Vec::with_capacity(destinations.len());
        for destination in destinations {
            match destination {
                LogOutput::Many(nested) => {
                    for inner in Self::flatten(nested) {
                        if !flattened.contains(&inner) {
                            flattened.push(inner);
                        }
                    }
                }
                single => {
                    if !flattened.contains(&single) {
                        flattened.push(single);
                    }
                }
            }
        }
        match flattened.len() {
            0 => None,
            1 => flattened.pop(),
            _ => Some(LogOutput::Many(flattened)),
        }
    }

    fn flatten(destinations: Vec<LogOutput>) -> Vec<LogOutput> {
        let mut flat = Vec::with_capacity(destinations.len());
        for destination in destinations {
            match destination {
                LogOutput::Many(nested) => flat.extend(Self::flatten(nested)),
                single => flat.push(single),
            }
        }
        flat
    }
}

impl<'de> Deserialize<'de> for LogOutput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum De {
            Str(String),
            File { file: PathBuf },
            Many(Vec<LogOutput>),
        }
        match De::deserialize(deserializer)? {
            De::Str(s) => match s.as_str() {
                "stderr" => Ok(LogOutput::Stderr),
                "stdout" => Ok(LogOutput::Stdout),
                "buffer" => Ok(LogOutput::Buffer),
                "mute" => Ok(LogOutput::Mute),
                _ => Err(serde::de::Error::custom(format!(
                    "unknown log output: {}",
                    s
                ))),
            },
            De::File { file } => Ok(LogOutput::File(file)),
            De::Many(destinations) => LogOutput::fan_out(destinations).ok_or_else(|| {
                serde::de::Error::custom(
                    "log output list is empty; use `mute` to discard log lines",
                )
            }),
        }
    }
}

impl Serialize for LogOutput {
    /// The inverse of the [`Deserialize`] impl above, so a config that is read and written back
    /// keeps the form an operator wrote: a bare name, `{ file: <path> }`, or a sequence of those.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            LogOutput::Stderr => serializer.serialize_str("stderr"),
            LogOutput::Stdout => serializer.serialize_str("stdout"),
            LogOutput::Buffer => serializer.serialize_str("buffer"),
            LogOutput::Mute => serializer.serialize_str("mute"),
            LogOutput::File(path) => {
                use serde::ser::SerializeStruct;
                let mut out = serializer.serialize_struct("LogOutput", 1)?;
                out.serialize_field("file", path)?;
                out.end()
            }
            LogOutput::Many(destinations) => {
                use serde::ser::SerializeSeq;
                let mut seq = serializer.serialize_seq(Some(destinations.len()))?;
                for destination in destinations {
                    seq.serialize_element(destination)?;
                }
                seq.end()
            }
        }
    }
}

/// Log rotation settings (startup rotation).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LogRotation {
    #[serde(default = "default_max_rotated")]
    pub max_rotated: usize,
    /// When non-empty, only these log file paths are rotated on startup. Paths are compared to
    /// [`LogOutput::File`] entries after normalizing when both exist (see [`paths_equal_for_rotation`]).
    /// When empty, every file output from `loggers` is rotated (backward compatible).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_paths: Vec<PathBuf>,
}

fn default_max_rotated() -> usize {
    5
}

/// Whether two log-file paths name the same file: equal as written, or equal once both
/// canonicalize (a rotation setting and an output are often spelled differently). The comparison
/// the startup rotation runs, so the setting and the outputs it filters cannot disagree about
/// which paths it covers.
#[must_use]
pub fn paths_equal_for_rotation(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

#[cfg(test)]
mod level_without_config_tests {
    use super::level_without_config;
    use log::LevelFilter;

    #[test]
    fn answers_the_level_that_rust_log_names() {
        for (name, level) in [
            ("off", LevelFilter::Off),
            ("error", LevelFilter::Error),
            ("warn", LevelFilter::Warn),
            ("info", LevelFilter::Info),
            ("debug", LevelFilter::Debug),
            ("trace", LevelFilter::Trace),
        ] {
            assert_eq!(level_without_config(Some(name)), level, "{name}");
        }
    }

    #[test]
    fn ignores_the_case_of_the_name() {
        // When
        let level = level_without_config(Some("DeBuG"));

        // Then
        assert_eq!(level, LevelFilter::Debug);
    }

    #[test]
    fn answers_info_for_a_word_that_names_no_level() {
        // When
        let level = level_without_config(Some("loud"));

        // Then
        assert_eq!(level, LevelFilter::Info);
    }

    #[test]
    fn answers_info_without_rust_log() {
        // When
        let level = level_without_config(None);

        // Then
        assert_eq!(level, LevelFilter::Info);
    }
}
