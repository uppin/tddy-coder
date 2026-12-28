# tddy-daemon-kernel-privilege

Flat-dependency class: `library`.

Becoming another OS user: resolving the account ([`TargetAccount`], [`ResolvedPtyUser`], [`EffectiveIdentity`],
[`home_dir_for_user`] — the passwd and group reads), planning the drop ([`plan_privilege_change_from`],
[`pty_requires_privilege_drop`], [`wrap_argv_for_privilege_drop`]), and the environment and `PATH` a child
impersonating them runs with ([`pty_user_env_overrides`], [`merge_spawn_child_path`], the per-user
`~/.tddy/config.yaml` read [`spawn_path_extra_for_home`], [`find_program_on_spawn_child_path`], and
[`resolve_tool_path`]'s anchoring to the daemon's own toolchain root).

Everything here is stateless: a pure function of its arguments, or a libc value lookup — it holds nothing
between calls, takes no injected port, and names no deep module and no interface, so a deep module may reach
for it directly instead of through the kernel. Lifted from `tddy-daemon-kernel`'s `privilege_drop`,
`spawn_as_user` (its pure half) and `user_paths` (the per-user settings read) by `#flat-ports` p10; the kernel
re-exports every name, so `tddy_daemon_kernel::privilege_drop::…` and `…::user_paths::…` keep resolving.
