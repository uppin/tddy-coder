//! The flag and settings-file slots: `tool_allow`, `tool_deny` and `permission_prompt`.

use std::path::Path;

use crate::spec::slot_shapes::FlagSlot;

/// `slot.flag` before each of `values`, in order: `[--allowedTools, a, --allowedTools, b]` — one
/// flag per entry, as the hand-built launch passed them.
pub fn render_flag_per_value(slot: &FlagSlot, values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|value| [slot.flag.clone(), value.clone()])
        .collect()
}

/// JSON bytes for a [`crate::SettingsPermissionsSlot`] file: enables `altScreenMode`, trusts
/// `workdir`, and records `allow` / `deny` permission patterns.
pub fn render_settings_permissions_json(
    workdir: &Path,
    allow: &[String],
    deny: &[String],
) -> Vec<u8> {
    let payload = serde_json::json!({
        "altScreenMode": "always",
        "trustedWorkspaces": [workdir.to_string_lossy()],
        "permissions": {
            "allow": allow,
            "deny": deny,
        },
    });
    serde_json::to_vec_pretty(&payload)
        .expect("settings permissions JSON serialization cannot fail")
}
