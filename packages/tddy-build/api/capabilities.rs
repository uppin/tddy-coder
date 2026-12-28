//! Build lifecycle modes + resolution of a target's BSP metadata (capabilities / tags / languages)
//! from its declared fields, falling back to derivation from `config.type`.

use crate::api::manifest::{BuildTarget, TargetCapabilities};

/// The build lifecycle operation being requested for a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildMode {
    Compile,
    Test,
    Run,
}

impl BuildMode {
    /// Lowercase label, used in capability-rejection messages.
    pub fn label(&self) -> &'static str {
        match self {
            BuildMode::Compile => "compile",
            BuildMode::Test => "test",
            BuildMode::Run => "run",
        }
    }
}

/// A target's resolved BSP metadata: declared values win, else derived from `config.type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMeta {
    pub tags: Vec<String>,
    pub languages: Vec<String>,
    pub capabilities: TargetCapabilities,
}

/// Type-derived defaults for a target, before author-declared overrides are applied.
struct Derived {
    tags: Vec<String>,
    languages: Vec<String>,
    capabilities: TargetCapabilities,
}

/// Derive metadata from `config.type` (or empty defaults when there is no config).
fn derive_from_type(target: &BuildTarget) -> Derived {
    let empty = Derived {
        tags: Vec::new(),
        languages: Vec::new(),
        capabilities: TargetCapabilities::default(),
    };
    let Some(config) = target.config.as_ref() else {
        return empty;
    };
    let caps = |compile, test, run| TargetCapabilities {
        compile,
        test,
        run,
        debug: false,
    };
    match config.r#type.as_str() {
        "rust_binary" => Derived {
            tags: vec!["application".to_string()],
            languages: vec!["rust".to_string()],
            capabilities: caps(true, true, true),
        },
        "rust_library" => Derived {
            tags: vec!["library".to_string()],
            languages: vec!["rust".to_string()],
            capabilities: caps(true, true, false),
        },
        "typescript" => Derived {
            tags: Vec::new(),
            languages: vec!["typescript".to_string()],
            capabilities: caps(true, true, true),
        },
        "docker_image" | "buildroot_image" | "qemu_disk_image" => Derived {
            tags: vec!["application".to_string()],
            languages: Vec::new(),
            capabilities: caps(true, false, false),
        },
        "script" => Derived {
            tags: Vec::new(),
            languages: Vec::new(),
            capabilities: caps(true, false, false),
        },
        // `tool` / `group` are structural: no capabilities, tags, or languages.
        _ => empty,
    }
}

/// Resolve a target's tags/languages/capabilities. Author-declared fields take precedence; anything
/// omitted is derived from `config.type` (`rust_binary`/`rust_library`/`typescript`/`docker_image`/…).
pub fn resolve_target_metadata(target: &BuildTarget) -> ResolvedMeta {
    let derived = derive_from_type(target);
    ResolvedMeta {
        tags: if target.tags.is_empty() {
            derived.tags
        } else {
            target.tags.clone()
        },
        languages: if target.languages.is_empty() {
            derived.languages
        } else {
            target.languages.clone()
        },
        capabilities: target.capabilities.unwrap_or(derived.capabilities),
    }
}
