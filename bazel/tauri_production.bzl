"""The Tauri crates as the production Tddy Desktop build reaches them.

The `custom-protocol` variants the annotations in MODULE.bazel define inside crate_universe's
generated repositories (canonical labels: the main repository's mapping exposes only `@crates`).
Everything else keeps the resolved target, so the development and production builds share one
compilation of every other crate.
"""

_PRODUCTION_THIRD_PARTY = {
    "@crates//:tauri": "@@rules_rust++crate+crates__tauri-2.12.5//:tauri_production",
    "@crates//:tauri-plugin-notification": "@@rules_rust++crate+crates__tauri-plugin-notification-2.8.0//:tauri_plugin_notification_production",
    "@crates//:tauri-plugin-opener": "@@rules_rust++crate+crates__tauri-plugin-opener-2.5.5//:tauri_plugin_opener_production",
}

def swap_to_production_tauri(deps):
    """`deps` with every development Tauri crate replaced by its `custom-protocol` variant."""
    swapped = []
    for dep in deps:
        replacement = _PRODUCTION_THIRD_PARTY.get(str(dep))
        swapped.append(replacement if replacement != None else dep)
    return swapped
