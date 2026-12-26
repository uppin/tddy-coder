# 2026-12-26 — A configured server's launch spec is boxed

**Type:** Refactor

`ServerChoice::Configured` holds `launch: Box<LaunchSpec>`: the variant was several times the size of the others
(clippy `large_enum_variant`). `ServerChoice::launch()` still returns `Option<&LaunchSpec>`.
