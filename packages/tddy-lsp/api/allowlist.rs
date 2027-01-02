//! Language identity, launch specs, and the allow-list that gates which languages may
//! spawn a server. The two steps are deliberately separate: [`language_for_target_type`]
//! maps a build-target type to a [`LanguageId`] (pure), and [`LspAllowList`] decides policy
//! (which languages are permitted, and how to launch them).

use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;

use crate::api::root_settings::RootSettings;

/// A programming language, decoupled from any specific server binary.
///
/// Open rather than an enum: a built-in language and one an installed extension brings are told
/// apart by nothing but this name. Two ids are the same language exactly when their strings are
/// equal, whether either was spelled as a constant or read from a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LanguageId(Cow<'static, str>);

impl LanguageId {
    /// The built-in Rust language.
    pub const RUST: LanguageId = LanguageId(Cow::Borrowed("rust"));

    /// The language named `id`, as a manifest or a caller spells it.
    pub fn new(id: &str) -> Self {
        Self(Cow::Owned(id.to_string()))
    }

    /// The id as a string — also the LSP `languageId` unless a [`LaunchSpec`] says otherwise.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LanguageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How to launch a language server for one language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    /// Program to execute (PATH-resolved unless absolute).
    pub program: String,
    /// Arguments passed to the program.
    pub args: Vec<String>,
    /// Extra environment variables for the server process.
    pub env: Vec<(String, String)>,
    /// What the client advertises in the `initialize` handshake.
    ///
    /// A language server tailors its answers to this, and rust-analyzer in particular returns no
    /// code actions at all to a client that advertised no `codeAction` support — which is
    /// indistinguishable from a range that supports no refactoring. Empty by default, because
    /// the queries this registry was built for (definition, references, hover, symbols) need
    /// nothing declared.
    pub capabilities: Value,
    /// The server's own settings, sent as `initializationOptions` in the same handshake.
    ///
    /// Null by default, which leaves the server on its defaults.
    pub initialization_options: Value,
    /// The LSP `languageId` a document of this language is opened as.
    ///
    /// Empty from [`LaunchSpec::new`]; [`LspAllowList::allow`] fills an empty one with the id of the
    /// language it is allowed for, which is what a server of that language expects to be told.
    pub language_id: String,
    /// The settings a `workspace/configuration` request is answered from: each requested item gets
    /// the value at its `section` path (dot-separated) in here, the whole value for an item that
    /// names no section, and null where the path is absent.
    ///
    /// Null by default — every item answered null, which is what every server got before this
    /// field existed, and what Rust's launch still sends (`#reshape` extension-language-server, R4).
    pub workspace_configuration: Value,
    /// What makes `initialization_options` for the root a server is started at. `None` sends them as
    /// they are to every root.
    pub root_settings: Option<RootSettings>,
}

impl LaunchSpec {
    /// A launch spec for `program` with no args or extra env.
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
            capabilities: Value::Object(Default::default()),
            initialization_options: Value::Null,
            language_id: String::new(),
            workspace_configuration: Value::Null,
            root_settings: None,
        }
    }

    /// Start the server with `variables` in its environment, over the ones it inherits.
    pub fn with_env(mut self, variables: Vec<(String, String)>) -> Self {
        self.env = variables;
        self
    }

    /// Advertise `capabilities` in the `initialize` handshake.
    pub fn with_capabilities(mut self, capabilities: Value) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Send `options` as the handshake's `initializationOptions`.
    pub fn with_initialization_options(mut self, options: Value) -> Self {
        self.initialization_options = options;
        self
    }

    /// Answer the server's `workspace/configuration` requests from `settings`.
    pub fn with_workspace_configuration(mut self, settings: Value) -> Self {
        self.workspace_configuration = settings;
        self
    }

    /// Make `initialization_options` for each root with `settings`.
    pub fn with_root_settings(mut self, settings: RootSettings) -> Self {
        self.root_settings = Some(settings);
        self
    }

    /// Open documents as `language_id` rather than as the language's own id.
    pub fn with_language_id(mut self, language_id: impl Into<String>) -> Self {
        self.language_id = language_id.into();
        self
    }
}

/// The gate: only languages present here may spawn a server. Rust-only by default via
/// [`LspAllowList::rust_only`], but any language + [`LaunchSpec`] can be added.
#[derive(Debug, Clone, Default)]
pub struct LspAllowList {
    by_language: HashMap<LanguageId, LaunchSpec>,
}

impl LspAllowList {
    /// An empty allow-list — no language is permitted.
    pub fn new() -> Self {
        Self::default()
    }

    /// Permit `language`, launching it with `spec`.
    ///
    /// A spec that names no `languageId` opens its documents as `language`'s own id.
    pub fn allow(&mut self, language: LanguageId, mut spec: LaunchSpec) -> &mut Self {
        if spec.language_id.is_empty() {
            spec.language_id = language.as_str().to_string();
        }
        self.by_language.insert(language, spec);
        self
    }

    /// Whether a server may be spawned for `language`.
    pub fn is_allowed(&self, language: &LanguageId) -> bool {
        self.by_language.contains_key(language)
    }

    /// The launch spec for `language`, if permitted.
    pub fn launch_spec(&self, language: &LanguageId) -> Option<&LaunchSpec> {
        self.by_language.get(language)
    }

    /// The default production allow-list: Rust via `rust-analyzer` on PATH.
    pub fn rust_only() -> Self {
        let mut allow = Self::new();
        allow.allow(
            LanguageId::RUST,
            LaunchSpec::new("rust-analyzer")
                .with_initialization_options(rust_analyzer_settings())
                .with_env(rust_analyzer_environment()),
        );
        allow
    }
}

/// The settings every rust-analyzer is started with, as its `initializationOptions`.
///
/// Cache priming is off. When priming ends rust-analyzer 1.94.1 frees memory, which cancels whatever
/// is running, its own diagnostics of an open document included, without anything having changed. A
/// query cancelled inside a cycle is then refused with `ContentModified` until the next edit (its
/// log says `Propagating panic for cycle head that panicked in an earlier execution in that
/// revision`), so no client can wait it out. Unprimed caches are filled by the first query that
/// needs them.
pub fn rust_analyzer_settings() -> Value {
    json!({ "cachePriming": { "enable": false } })
}

/// The variables every rust-analyzer is started with.
///
/// `MALLOC_ARENA_MAX` is glibc's: it gives a process up to eight memory pools per core, and what one
/// thread freed is not reused by another pool's. With two, rust-analyzer 1.94.1 held 14 to 22% less
/// memory on generated workspaces of 24 to 48 crates, in the same time. Where the C library is not glibc, as on macOS, nothing reads
/// it and nothing changes.
pub fn rust_analyzer_environment() -> Vec<(String, String)> {
    vec![("MALLOC_ARENA_MAX".to_string(), "2".to_string())]
}

/// Map a build-target `config.type` to the language whose server should serve it.
///
/// `rust_binary` / `rust_library` → [`LanguageId::RUST`]; unknown types → `None`.
pub fn language_for_target_type(type_name: &str) -> Option<LanguageId> {
    match type_name {
        "rust_binary" | "rust_library" => Some(LanguageId::RUST),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_rust_server_is_started_with_two_memory_pools() {
        // Given the default allow-list
        let allow = LspAllowList::rust_only();

        // When its Rust launch is read
        let launch = allow
            .launch_spec(&LanguageId::RUST)
            .expect("Rust is allowed");

        // Then glibc is told to keep two pools
        assert_eq!(
            launch.env,
            [("MALLOC_ARENA_MAX".to_string(), "2".to_string())]
        );
    }

    #[test]
    fn rust_binary_target_type_maps_to_the_rust_language() {
        // Given a Rust binary build-target type
        let target_type = "rust_binary";

        // When we resolve its language
        let language = language_for_target_type(target_type);

        // Then it is Rust
        assert_eq!(language, Some(LanguageId::RUST));
    }

    #[test]
    fn rust_library_target_type_maps_to_the_rust_language() {
        // Given a Rust library build-target type
        let target_type = "rust_library";

        // When we resolve its language
        let language = language_for_target_type(target_type);

        // Then it is Rust
        assert_eq!(language, Some(LanguageId::RUST));
    }

    #[test]
    fn an_unknown_target_type_maps_to_no_language() {
        // Given a target type with no language server
        let target_type = "docker";

        // When we resolve its language
        let language = language_for_target_type(target_type);

        // Then there is none
        assert_eq!(language, None);
    }

    #[test]
    fn the_default_rust_server_is_told_not_to_prime_its_caches() {
        // Given the default allow-list
        let allow = LspAllowList::rust_only();

        // When rust-analyzer is launched from it
        let spec = allow
            .launch_spec(&LanguageId::RUST)
            .expect("rust is allowed");

        // Then it is told to leave its caches unprimed
        assert_eq!(
            spec.initialization_options.pointer("/cachePriming/enable"),
            Some(&Value::Bool(false))
        );
    }

    #[test]
    fn the_default_allow_list_permits_rust() {
        // Given the default production allow-list
        let allow = LspAllowList::rust_only();

        // When we ask whether Rust is permitted
        let permitted = allow.is_allowed(&LanguageId::RUST);

        // Then it is
        assert!(permitted, "expected the default allow-list to permit Rust");
    }
}
