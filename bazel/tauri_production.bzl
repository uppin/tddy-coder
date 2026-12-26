"""The Tauri crates as the production Tddy Desktop build reaches them.

The `custom-protocol` variants the annotations in MODULE.bazel define inside crate_universe's
generated repositories (canonical labels: the main repository's mapping exposes only `@crates`).
Everything else keeps the resolved target, so the development and production builds share one
compilation of every other crate.

Matched by the target name crate_universe generates for the crate (its package version included,
which is how `@crates` names them), not by the repository's canonical prefix — that carries the
rules_rust version, and a label's `str()` under bzlmod is canonical.
"""

_PRODUCTION_THIRD_PARTY_SUFFIXES = {
    "tauri-2.12.5:tauri-2.12.5": "@@rules_rust++crate+crates__tauri-2.12.5//:tauri_production",
    "tauri-plugin-notification-2.8.0:tauri-plugin-notification-2.8.0": "@@rules_rust++crate+crates__tauri-plugin-notification-2.8.0//:tauri_plugin_notification_production",
    "tauri-plugin-opener-2.5.5:tauri-plugin-opener-2.5.5": "@@rules_rust++crate+crates__tauri-plugin-opener-2.5.5//:tauri_plugin_opener_production",
}

def swap_to_production_tauri(deps):
    """`deps` with every development Tauri crate replaced by its `custom-protocol` variant."""
    swapped = []
    for dep in deps:
        sdep = str(dep)
        replacement = None
        for suffix, production in _PRODUCTION_THIRD_PARTY_SUFFIXES.items():
            if sdep.endswith("/" + suffix):
                replacement = production
                break
        swapped.append(replacement if replacement != None else dep)
    if swapped == deps:
        fail("swap_to_production_tauri matched nothing: " +
             "the dependency lists of crate_universe's generated rules moved; " +
             "re-copy the mapping in bazel/tauri_production.bzl from the generated BUILD files")
    return swapped
