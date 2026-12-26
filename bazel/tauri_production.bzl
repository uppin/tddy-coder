"""The Tauri crates as the production Tddy Desktop build reaches them.

Two halves:

- `tauri_production_variant` runs inside crate_universe's generated BUILD files (the additive build
  file content the annotations in MODULE.bazel add): it reads the generated rule with
  `native.existing_rule` and declares the variant next to it — the same attributes, `custom-protocol`
  added to the features, the one dependency swapped to its own production variant, and the crate
  name kept. Nothing of `tauri` and `tauri-macros` is copied: a Tauri version bump or a feature
  someone turns on in Cargo.toml is picked up by the variant the same way it is by the development
  rule, and a dependency list that moves breaks the build loudly instead of quietly diverging.
  The two plugins stay copies — their `deps` is a `select()` composite, which
  `native.existing_rule` returns opaque, with nothing a macro can rewrite one label inside — and
  are pinned against the resolution by `scripts/tauri-production-copies.test.ts`.

- `swap_to_production_tauri` runs in the main repository (`packages/tddy-desktop/src-tauri/BUILD.bazel`)
  and replaces the development Tauri crates in the production library's dependency lists with the
  variants. Everything else keeps the resolved target, so the development and production builds
  share one compilation of every other crate.

Matched by the target name crate_universe generates for the crate (its package version included,
which is how `@crates` names them), not by the repository's canonical prefix — that carries the
rules_rust version, and a label's `str()` under bzlmod is canonical.
"""

load("@rules_rust//rust:defs.bzl", "rust_library", "rust_proc_macro")

# The attributes the generated crate_universe rules carry and the variants mirror. A select() value
# (the `target_compatible_with` of every rule, the platform part of the Tauri crates' `deps`) is
# passed through exactly as `native.existing_rule` returns it: Bazel accepts it back unchanged.
_MIRRORED_ATTRS = [
    "deps",
    "proc_macro_deps",
    "compile_data",
    "crate_features",
    "crate_root",
    "edition",
    "rustc_env_files",
    "rustc_flags",
    "srcs",
    "tags",
    "target_compatible_with",
    "version",
]

def _swap(values, mapping):
    """`values` with every label named in `mapping` replaced by its mapped label.

    `values` is a plain dependency list (`native.existing_rule` returns list attributes as tuples);
    anything else (a `select()` Bazel keeps opaque) is returned unchanged — `mapping` names only
    plain-list entries, and a swapped dependency moving into a `select()` is a mapping that no
    longer matches, which `tauri_production_variant` reports.
    """
    if type(values) not in ("list", "tuple"):
        return values
    swapped = []
    for dep in values:
        replacement = mapping.get(str(dep))
        swapped.append(replacement if replacement != None else dep)
    if type(values) == "tuple":
        return tuple(swapped)
    return swapped

def tauri_production_variant(name, kind, feature = None, dep_map = {}, swapped_attrs = None):
    """Declare the production variant of the crate_universe rule in this package.

    Called from the crate_universe-generated BUILD files, after the generated rule it mirrors: it
    reads that rule with `native.existing_rule` and declares `name` with the same attributes,
    `feature` added to `crate_features`, the dependencies of every attribute named in
    `swapped_attrs` remapped through `dep_map`, and the crate name the original compiles as (not
    the variant's target name, which every consumer would otherwise import).

    Args:
        name: the variant's target name; the mirrored rule is this name without `_production`.
        kind: the rule class of the mirrored rule: `"library"` or `"proc_macro"`.
        feature: the crate feature the production build adds (`custom-protocol`), or None for a
            variant that only swaps a dependency (the plugins).
        dep_map: exact dependency label → its production replacement, as `native.existing_rule`
            returns the label (canonical under bzlmod: `@@rules_rust++crate+crates__…`).
        swapped_attrs: which dependency attributes `dep_map` applies to (`deps` for the plugins,
            `proc_macro_deps` for `tauri`); defaults to `deps` when a `dep_map` is given.
    """
    original = name[:-len("_production")]
    source = native.existing_rule(original)
    if source == None:
        fail("tauri_production_variant: no rule named %s in this package; " % original +
             "crate_universe's generated BUILD file changed — update the annotation in MODULE.bazel")

    attrs = {}
    for attr in _MIRRORED_ATTRS:
        if attr in source:
            value = source[attr]
            # An empty attribute is the attribute's default: dropping it keeps the variant equal to
            # the generated rule (and to the copies it replaces) instead of naming defaults the
            # generated rule never wrote.
            if value in ([], {}, ()) or value == "":
                continue
            attrs[attr] = value

    if swapped_attrs == None:
        swapped_attrs = ["deps"] if dep_map else []

    for attr in swapped_attrs:
        if attr not in attrs:
            fail("tauri_production_variant: %s has no %s attribute to swap" % (original, attr))
        before = attrs[attr]
        if type(before) not in ("list", "tuple"):
            fail("tauri_production_variant: %s's %s is a %s, not a plain list — its entries cannot " %
                 (name, attr, type(before)) +
                 "be swapped here (%s); report it and keep the copied rules" % before)
        attrs[attr] = _swap(before, dep_map)
        if list(attrs[attr]) == list(before):
            fail("tauri_production_variant: swapped nothing in %s's %s: %s named no dependency it " %
                 (name, attr, dep_map) +
                 "holds (%s) — update dep_map in the annotation in MODULE.bazel" % (before,))

    if feature != None:
        # Sorted, as crate_universe sorts the generated feature list, so the variant matches the
        # generated rule feature for feature rather than appending.
        attrs["crate_features"] = sorted(list(attrs.get("crate_features", [])) + [feature])

    attrs["name"] = name
    # The crate name every consumer names (`use tauri::…`): the generated rule's own, or the rule's
    # target name when crate_universe leaves the attribute unset (`native.existing_rule` reports an
    # unset attribute as its empty default, and rust_library would otherwise derive the crate name
    # from the target name, which `_production` must not change).
    attrs["crate_name"] = source.get("crate_name") or original

    _RULE_KINDS = {
        "library": rust_library,
        "proc_macro": rust_proc_macro,
    }
    if kind not in _RULE_KINDS:
        fail("tauri_production_variant: kind %s is not one of %s" % (kind, _RULE_KINDS.keys()))
    _RULE_KINDS[kind](**attrs)

def swap_to_production_tauri(deps):
    """`deps` with every development Tauri crate replaced by its `custom-protocol` variant.

    Every mapping below must be exercised: the production library reaches all four crates, so a
    dependency list that no longer names one of them (a version bump that renames the generated
    target) fails here instead of leaving the development Tauri — which embeds no dashboard and
    loads `localhost:5173` — in the shipped binary.
    """
    mappings = [
        ("tauri-2.12.5:tauri-2.12.5", "@@rules_rust++crate+crates__tauri-2.12.5//:tauri_production"),
        ("tauri-plugin-notification-2.8.0:tauri-plugin-notification-2.8.0",
         "@@rules_rust++crate+crates__tauri-plugin-notification-2.8.0//:tauri_plugin_notification_production"),
        ("tauri-plugin-opener-2.5.5:tauri-plugin-opener-2.5.5",
         "@@rules_rust++crate+crates__tauri-plugin-opener-2.5.5//:tauri_plugin_opener_production"),
    ]
    swapped = []
    matched = []
    for dep in deps:
        sdep = str(dep)
        replacement = None
        for index, (suffix, production) in enumerate(mappings):
            if sdep.endswith("/" + suffix):
                replacement = production
                matched.append(index)
                break
        swapped.append(replacement if replacement != None else dep)
    unmatched = [mappings[index][0] for index in range(len(mappings)) if index not in matched]
    if unmatched:
        fail("swap_to_production_tauri did not find: " + ", ".join(unmatched) +
             "; the dependency lists of crate_universe's generated rules moved — " +
             "update the mapping in bazel/tauri_production.bzl from the generated BUILD files")
    return swapped
